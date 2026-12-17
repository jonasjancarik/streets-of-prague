//! Direct construction in the already prepaid Scene allocation. In particular,
//! the complete Source footprint arrays must never be returned through a Wasm
//! stack temporary on the async WebGame preparation path.
use super::*;
use std::{mem, ptr};

/// Owns precisely one initialized field until the complete Scene is committed.
/// No reference to an uninitialized Scene is ever formed.
struct Field<T>(*mut T);
impl<T> Field<T> {
    /// `at` is a unique, aligned field in the still-live uninitialized Box.
    unsafe fn write(at: *mut T, value: T) -> Self {
        // SAFETY: the caller supplies the unique valid field address. `write`
        // initializes it without reading or dropping its prior storage.
        unsafe { at.write(value) };
        Self(at)
    }
}
impl<T> Drop for Field<T> {
    fn drop(&mut self) {
        // SAFETY: this guard exists only after its field is fully initialized,
        // and disarms by being forgotten only when ownership moves to Scene.
        unsafe { ptr::drop_in_place(self.0) };
    }
}
/// Initialize each Option separately, with no full-size array temporary. None
/// cannot panic and these Copy footprint elements own no destructors.
unsafe fn footprints<T: Copy,const N: usize>(
    at: *mut [Option<T>; N],
) -> Field<[Option<T>; N]> {
    let first = at.cast::<Option<T>>();
    for i in 0..N {
        // SAFETY: `at` names the complete aligned N-element destination array;
        // i is in bounds and each element is written exactly once.
        unsafe { first.add(i).write(None) };
    }
    Field(at)
}
impl Scene {
    /// Same fields, limits and retained invoice as `new`, constructed directly
    /// on the heap after the host has reserved the ordinary Scene credit.
    /// Initialization unwinding drops every completed field before the Box.
    #[inline(never)]
    pub fn new_boxed(
        epoch: u64,
        map: Arc<MapIndex>,
        assets: Arc<bins::Assets>,
        limits: Limits,
    ) -> Result<Box<Self>, Error> {
        Self::new_boxed_with_memory_profile(epoch, map, assets, limits, SceneMemoryProfile::Shared)
    }

    /// The native host reserves the same profile-specific records as the
    /// value constructor. Keep the two full footprint banks off its stack.
    #[inline(never)]
    pub fn new_boxed_with_memory_profile(
        epoch: u64,
        map: Arc<MapIndex>,
        assets: Arc<bins::Assets>,
        limits: Limits,
        memory_profile: SceneMemoryProfile,
    ) -> Result<Box<Self>, Error> {
        let pins = Self::new_pins(epoch, &map, limits, memory_profile)?;
        let mut storage = Box::<Self>::new_uninit();
        let at = storage.as_mut_ptr();
        macro_rules! fields {
            ($($name:ident: $value:expr),* $(,)?) => {
                // An added Scene field is a compile error here until its heap
                // initialization is supplied: assume_init cannot omit a field.
                let _: fn(Scene) = |Scene { $($name: _,)*
                    r2_ridden_footprints: _, r2_rail_footprints: _ }| {};
                // Tuple partial initialization drops its completed guards if a
                // later field expression unwinds; no field names shadow inputs.
                let guards = (
                    $(
                        // SAFETY: distinct actual fields of this exclusively
                        // owned allocation, initialized exactly once.
                        unsafe { Field::write(ptr::addr_of_mut!((*at).$name), $value) },
                    )*
                    // SAFETY: these are the two remaining distinct fields;
                    // element-wise None has no panic path.
                    unsafe { footprints(ptr::addr_of_mut!((*at).r2_ridden_footprints)) },
                    unsafe { footprints(ptr::addr_of_mut!((*at).r2_rail_footprints)) },
                );
                mem::forget(guards);
            }
        }
        fields! {
            epoch: epoch,
            map: map,
            limits: limits,
            memory_profile: memory_profile,
            backend: Backend::new(),
            assets: assets,
            catalogue: None,
            expected: Vec::with_capacity(limits.chunks),
            chunks: Vec::with_capacity(limits.chunks),
            props: Vec::with_capacity(limits.props),
            proxy: None,
            r2_budget: false,
            r2: None,
            player_air_hull: None,
            person_queries: None,
            r2_walker_support: None,
            r2_primary_footprints: [None;2],
            r2_primary_id:None,
            trunks: None,
            tree_frame_seconds: None,
            markets: Vec::new(),
            doorsteps: None,
            benches: None,
            pins: pins,
            poses: Vec::with_capacity(limits.props),
            knocks: Vec::with_capacity(limits.props),
            board_events: Default::default(),
            pole_events: Default::default(),
            lamp_events: Default::default(),sign_events:Default::default(),
            shelter_events: Default::default(),
            fence_history: Default::default(),
            steps: 0,
            fault: false,
            shape_credit:None,
        }
        // SAFETY: the exhaustive pattern and guards above establish every
        // actual field exactly once. Guards were disarmed only after the last
        // write; Box now takes sole ownership of the complete Scene.
        Ok(unsafe { storage.assume_init() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn initialized_fields_drop_once_when_next_field_unwinds() {
        struct Count(Arc<AtomicUsize>);
        impl Drop for Count {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        struct Partial {
            first: Count,
            second: Count,
        }
        let drops = Arc::new(AtomicUsize::new(0));
        let mut storage = Box::<Partial>::new_uninit();
        let at = storage.as_mut_ptr();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            fn fail() -> Field<Count> {
                panic!("a subsequent field failed");
            }
            // SAFETY: same unique field and partial-tuple initialization as the
            // real constructor. The third expression unwinds before commit.
            let _guards = (
                unsafe { Field::write(ptr::addr_of_mut!((*at).first), Count(drops.clone())) },
                unsafe { Field::write(ptr::addr_of_mut!((*at).second), Count(drops.clone())) },
                fail(),
            );
        }));
        assert!(result.is_err());
        assert_eq!(drops.load(Ordering::SeqCst), 2);
        drop(storage); // MaybeUninit must not drop initialized fields again.
        assert_eq!(drops.load(Ordering::SeqCst), 2);
        assert_eq!(Arc::strong_count(&drops), 1);
    }

    #[test]
    fn actual_scene_box_rejects_bad_epoch_and_releases_source_owners() {
        let map = Arc::new(MapIndex::decode(br#"{"format":2,"area":"scene-heap-construction","built":"primitive","size":[20,20],"origin":[0,0],"tile":20,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":3,"step":10}}"#).unwrap());
        let assets = Arc::new(
            bins::Assets::prepare(Arc::new(
                sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
            ))
            .unwrap(),
        );
        assert!(matches!(
            Scene::new_boxed(0, map.clone(), assets.clone(), Limits::default()),
            Err(Error::Epoch)
        ));
        assert_eq!(Arc::strong_count(&map), 1);
        assert_eq!(Arc::strong_count(&assets), 1);
        let boxed = Scene::new_boxed(1, map.clone(), assets.clone(), Limits::default()).unwrap();
        assert!(Arc::ptr_eq(&boxed.map, &map));
        assert!(boxed.owns_index(&map));
        assert!(!boxed.owns_index(&Arc::new((*map).clone())),"equal map fields cannot replace the canonical source Arc");
        assert!(Arc::ptr_eq(&boxed.assets, &assets));
        assert!(boxed.r2_ridden_footprints.iter().all(Option::is_none));
        assert!(boxed.r2_rail_footprints.iter().all(Option::is_none));
        assert_eq!(boxed.steps(), 0);
        assert_eq!(boxed.status().chunks, 0);
        assert_eq!(boxed.status().props, 0);
        assert_eq!(
            boxed.status().owned_bytes,
            Scene::new(1, map.clone(), assets.clone(), Limits::default())
                .unwrap()
                .status()
                .owned_bytes
        );
        drop(boxed);
        for profile in [SceneMemoryProfile::NativeFullCity, SceneMemoryProfile::NativeFullCityCache49] {
            let limits = Limits { chunks: profile.chunk_limit(), props: profile.prop_limit(),
                shape_bytes: profile.shape_limit(), ..Default::default() };
            let native = Scene::new_boxed_with_memory_profile(1, map.clone(), assets.clone(), limits, profile).unwrap();
            assert_eq!(native.memory_profile(), profile);
            assert_eq!(native.status().owned_bytes,
                Scene::new_with_memory_profile(1, map.clone(), assets.clone(), limits, profile).unwrap().status().owned_bytes);
            let overflow = Limits { chunks: limits.chunks + 1, ..limits };
            assert!(matches!(Scene::new_boxed_with_memory_profile(1, map.clone(), assets.clone(), overflow, profile), Err(Error::Limit)));
        }
        assert_eq!(Arc::strong_count(&map), 1);
        assert_eq!(Arc::strong_count(&assets), 1);
    }
}
