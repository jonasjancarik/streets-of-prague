//! Explicit Native envelopes, including the existing fixed pool carve.
//! These are admission ceilings, not measured VRAM use or a platform-fit claim.
//! R201 retained 905,471,832B before the real 85,983,232B manual Ultra lamp
//! replacement. Full old/new maps + aux + target require 1,031,905,384B,
//! exceeding the old 949,402,044B Cache. The unchanged 124,339,780B fixed
//! carve leaves 1,217,837,500B in the explicit full-city profile. Custom and
//! larger real cohorts still pass through the same per-owner fit/refusal.
#[derive(Clone, Copy)]
pub(super) enum Profile {
    Historical,
    FullCity,
}
impl Profile {
    pub(super) const fn for_full_city(r2: bool) -> Self {
        if r2 { Self::FullCity } else { Self::Historical }
    }
    pub(super) const fn bytes(self) -> usize {
        match self {
            Self::Historical => 1024 * 1024 * 1024,
            Self::FullCity => 1280 * 1024 * 1024,
        }
    }
    pub(super) const fn tag(self) -> &'static str {
        match self {
            Self::Historical => "native_1024mib",
            Self::FullCity => "native_full_city_1280mib",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Cache};

    #[test]
    fn actual_r201_shadow_overlap_retains_every_owner_inside_named_native_profile() {
        // Immutable R201 F11 capture: full current cohort, real four RGBA16F
        // 2048 lamp maps, candidate aux and target. Sun/close maps are reused.
        const CARVE: usize = 124_339_780;
        const CURRENT: usize = 905_471_832;
        const LAMPS: usize = 85_983_232;
        const AUX: usize = 4_915_760;
        const TARGET: usize = 35_534_560;
        let old = Profile::for_full_city(false);
        assert_eq!((old.tag(), old.bytes()), ("native_1024mib", 1_073_741_824));
        let historical = Cache::<()>::new(Budget { gpu_bytes: old.bytes()-CARVE, ..Default::default() }).unwrap();
        let kept = historical.reserve_temporary_gpu(CURRENT).unwrap();
        assert!(historical.reserve_temporary_gpu(LAMPS).is_none());
        assert_eq!(kept.bytes(), CURRENT, "refusal never refunds the accepted scene");
        let profile = Profile::for_full_city(true);
        assert_eq!((profile.tag(), profile.bytes()), ("native_full_city_1280mib", 1_342_177_280));
        let capacity = profile.bytes()-CARVE;
        assert_eq!(capacity, 1_217_837_500);
        let cache = Cache::<()>::new(Budget { gpu_bytes: capacity, ..Default::default() }).unwrap();
        let current = cache.reserve_temporary_gpu(CURRENT).unwrap();
        let maps = cache.reserve_temporary_gpu(LAMPS).unwrap();
        let aux = cache.reserve_temporary_gpu(AUX).unwrap();
        let target = cache.reserve_temporary_gpu(TARGET).unwrap();
        assert_eq!(cache.gpu_limit(), 185_932_116);
        assert!(cache.reserve_temporary_gpu(cache.gpu_limit()+1).is_none());
        // An unresolved submission retains all its actual owners. Cancellation
        // only returns them after the production Queue/lost-device path drops.
        let unresolved = (maps, aux, target);
        assert_eq!(cache.gpu_limit(), capacity-CURRENT-LAMPS-AUX-TARGET);
        drop(unresolved);
        assert_eq!(cache.gpu_limit(), capacity-CURRENT);
        assert_eq!(current.bytes(), CURRENT);
        drop(current);
        assert_eq!(cache.gpu_limit(), capacity);
    }
}
