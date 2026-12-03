//! One actual late Source callback, over the existing Crowd/CityIds only.
//! Count, topology and byte credits precede callback RNG; birth stays at Source.
use super::*;
use sop_core::{
    city_identity::{ActorCapacity, ActorLease},
    driving::cycle::RiderLook,
    network::GraphMemory,
};
use std::sync::{
    Weak,
    atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SourceBirthKey {
    pub epoch: u32,
    pub stamp: u64,
    pub source: CityActorId,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceBirthKind {
    Base,
    FireDriver,
}
impl SourceBirthKind {
    fn tag(self) -> u64 {
        match self {
            Self::Base => 1,
            Self::FireDriver => 2,
        }
    }
}

/// Non-Clone callback ownership. Dropping an uncommitted token releases only
/// its own parked constructor, unused count credit and metadata marker.
pub(crate) struct SourceBirth {
    key: SourceBirthKey,
    kind: SourceBirthKind,
    owner: Weak<()>,
    marker: Option<Weak<AtomicU64>>,
    serial: u64,
    capacity: ActorCapacity,
    lease: Option<ActorLease>,
    request: Option<([f64; 2], Option<RiderLook>)>,
    cursor: Option<crowd::SpawnAtCursor>,
    parked: Option<crowd::ParkedPerson>,
    region: Option<[[f64; 2]; 2]>,
    ready: bool,
    published: bool,
    _memory: GraphMemory,
}
impl SourceBirth {
    pub(crate) fn pending(&self) -> Option<&Person> {
        self.parked.as_ref().map(|p| p.person())
    }
    pub(crate) fn support_region(&self) -> Option<[[f64; 2]; 2]> {
        self.region
    }
    pub(crate) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.cursor.as_ref().map_or(0, |c| {
                c.retained_bytes() - std::mem::size_of::<crowd::SpawnAtCursor>()
            })
    }
    fn release_marker(&mut self) {
        if let Some(marker) = self.marker.take().and_then(|w| w.upgrade()) {
            let _ = marker.compare_exchange(self.serial, 0, Ordering::AcqRel, Ordering::Acquire);
        }
    }
}
impl Drop for SourceBirth {
    fn drop(&mut self) {
        self.release_marker();
    }
}

impl NativeCrowd {
    pub(super) fn source_birth_kind(&self) -> Option<SourceBirthKind> {
        match self.source_birth_marker.load(Ordering::Acquire) & 3 {
            1 => Some(SourceBirthKind::Base),
            2 => Some(SourceBirthKind::FireDriver),
            _ => None,
        }
    }
    fn check_source_birth(&self, b: &SourceBirth, key: SourceBirthKey) -> Result<(), NetworkError> {
        if b.key != key
            || b.published
            || !b
                .owner
                .ptr_eq(&std::sync::Arc::downgrade(&self.mission_owner))
            || self.source_birth_marker.load(Ordering::Acquire) != b.serial
        {
            return Err(NetworkError::Invalid("actual Source birth key/owner/phase"));
        }
        Ok(())
    }
    /// None means genuine unconsumed backpressure. No ID or RNG was issued.
    /// A sealed World prefix must never wait for ordinary retirement to create
    /// a missing count credit; reserve it before committing that event.
    pub(crate) fn reserve_source_birth(
        &mut self,
        graph: &WalkGraph,
        key: SourceBirthKey,
        kind: SourceBirthKind,
        protected_riders: usize,
    ) -> Result<Option<SourceBirth>, NetworkError> {
        if key.epoch == 0 || key.stamp == 0 {
            return Err(NetworkError::Invalid("actual Source birth stamp"));
        }
        if self.source_birth_kind().is_some()
            || self.pending().is_some()
            || self.ids.available() == 0
        {
            return Ok(None);
        }
        let available = match kind {
            SourceBirthKind::Base => {
                self.spare_ejections() > protected_riders.saturating_sub(self.r2_ejection_count())
            }
            SourceBirthKind::FireDriver => self.fire_driver_available() > 0,
        };
        if !available {
            return Ok(None);
        }
        self.core.preflight_spawn_at(graph, &self.ids)?;
        let memory = graph
            .budget()
            .reserve_memory(std::mem::size_of::<SourceBirth>())?;
        let capacity = self.ids.reserve_capacity(1)?;
        self.source_birth_serial = self
            .source_birth_serial
            .checked_add(1)
            .filter(|n| *n <= u64::MAX >> 2)
            .ok_or(NetworkError::Limit("Source callback lifetime"))?;
        let serial = (self.source_birth_serial << 2) | kind.tag();
        self.source_birth_marker.store(serial, Ordering::Release);
        Ok(Some(SourceBirth {
            key,
            kind,
            owner: std::sync::Arc::downgrade(&self.mission_owner),
            marker: Some(std::sync::Arc::downgrade(&self.source_birth_marker)),
            serial,
            capacity,
            lease: None,
            request: None,
            cursor: None,
            parked: None,
            region: None,
            ready: false,
            published: false,
            _memory: memory,
        }))
    }
    /// Pure pre-RNG topology/heap preparation. Fire calls this at StageAdvance
    /// after count reservation and before consuming its first fuse draw.
    /// point/rider are the actual immutable callback inputs, never a fake seed.
    pub(crate) fn begin_source_birth(
        &mut self,
        b: &mut SourceBirth,
        key: SourceBirthKey,
        graph: &WalkGraph,
        point: [f64; 2],
        rider: Option<RiderLook>,
    ) -> Result<(), NetworkError> {
        self.check_source_birth(b, key)?;
        if let Some(old) = b.request {
            if old != (point, rider) {
                return Err(NetworkError::Invalid("actual Source birth request changed"));
            }
            return Ok(());
        }
        self.core
            .preflight_spawn_at_with_capacity(graph, &self.ids, &b.capacity)?;
        let cursor = self.core.begin_spawn_at_cursor(graph, point, rider)?;
        b.request = Some((point, rider));
        b.cursor = Some(cursor);
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual callback key and existing Source constructor/support/picture providers"
    )]
    pub(crate) fn advance_source_birth(
        &mut self,
        b: &mut SourceBirth,
        key: SourceBirthKey,
        graph: &WalkGraph,
        world: &impl Ground,
        point: [f64; 2],
        rider: Option<RiderLook>,
        wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
        ready_support: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
        ready_picture: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<bool, NetworkError> {
        self.check_source_birth(b, key)?;
        self.begin_source_birth(b, key, graph, point, rider)?;
        b.ready = false;
        b.region = None;
        if let Some(cursor) = &mut b.cursor {
            let env = NativeEnvironment {
                ground: world,
                traffic: None,
                velocities: &[],
                foreground: None,
            };
            let progress =
                self.core
                    .advance_spawn_at_cursor(cursor, &env, wardrobe, random, ready_support);
            if cursor.complete() && self.core.prepared_spawn_at_matches(point, rider) {
                b.parked = self.core.park_pending()?;
                b.cursor = None;
            }
            match progress? {
                crowd::SpawnProgress::Support(bounds) => {
                    b.region = Some(bounds);
                    return Ok(false);
                }
                crowd::SpawnProgress::Ready => {}
            }
        }
        let p = b.pending().ok_or(NetworkError::Invalid(
            "actual Source callback constructor absent",
        ))?;
        let bounds = [[p.x - 8., p.y - 8.], [p.x + 8., p.y + 8.]];
        if !ready_support(bounds) || support(world, p)?.is_none() {
            b.region = Some(bounds);
            return Ok(false);
        }
        b.ready = ready_picture(p);
        Ok(b.ready)
    }
    /// Caller has prepared this exact constructor and its real FigureKit in
    /// the same Main phase. Source flee assignment advances neither RNG nor
    /// animation; Crowd.update remains the only movement owner.
    pub(crate) fn publish_source_birth_flee(
        &mut self,
        b: &mut SourceBirth,
        key: SourceBirthKey,
        world: &impl Ground,
        velocity: [f64; 2],
        seconds: f64,
    ) -> Result<CityActorId, NetworkError> {
        self.check_source_birth(b, key)?;
        if !b.ready || !velocity.into_iter().chain([seconds]).all(f64::is_finite) || seconds < 0. {
            return Err(NetworkError::Invalid("actual Source callback publication"));
        }
        let supported = support(
            world,
            b.pending()
                .ok_or(NetworkError::Invalid("actual Source callback pending"))?,
        )?
        .ok_or(NetworkError::Invalid(
            "actual Source callback support changed",
        ))?;
        self.core.restore_parked(&mut b.parked)?;
        if b.lease.is_none() {
            b.lease = Some(self.ids.allocate_reserved(&mut b.capacity)?);
        }
        let id = self
            .core
            .admit_reserved(&self.ids, &mut b.lease, &mut |_| true)?
            .ok_or(NetworkError::Invalid(
                "actual Source callback admission absent",
            ))?;
        self.core.alighter(id, velocity, seconds)?;
        let i = self
            .core
            .people()
            .iter()
            .position(|p| p.id() == id)
            .unwrap();
        *self.core.people_mut()[i].support_mut() = supported;
        self.held[i] = false;
        if b.kind == SourceBirthKind::FireDriver {
            self.note_shared_person(id, super::shared_admission::Role::FireDriver)?;
        }
        b.ready = false;
        b.published = true;
        b.release_marker();
        self.prepared = false;
        Ok(id)
    }
    pub(crate) fn cancel_source_birth(&mut self, b: SourceBirth) -> Result<(), NetworkError> {
        if !b
            .owner
            .ptr_eq(&std::sync::Arc::downgrade(&self.mission_owner))
        {
            return Err(NetworkError::Invalid(
                "foreign Source callback cancellation",
            ));
        }
        drop(b);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Flat(Cell<bool>);
    impl Ground for Flat {
        fn height(&self,_:f64,_:f64)->f64{0.}
        fn solid(&self,_:f64,_:f64)->bool{false}
        fn ready_region(&self,_:[[f64;2];2])->bool{self.0.get()}
        fn road_at(&self,_:f64,_:f64)->Option<bool>{Some(false)}
    }
    #[test]
    fn actual_callback_retains_choice_without_identity_and_cancel_never_clears_a_new_token(){
        let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
        let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
        let ids=CityIds::new(graph.budget(),64).unwrap();let source=ids.allocate().unwrap();let key=SourceBirthKey{epoch:3,stamp:7,source:source.id()};
        let world=Flat(Cell::new(false));let p=graph.edges()[0].path().at(2.);let point=[p.x,p.y];
        let mut c=NativeCrowd::new_with_capacity(&graph,ids.clone(),0,8).unwrap();let baseline=ids.available();
        assert!(c.reserve_source_birth(&graph,key,SourceBirthKind::FireDriver,0).unwrap().is_none(),"unadmitted Fire bank cannot borrow baseline or transit places");
        let mut birth=c.reserve_source_birth(&graph,key,SourceBirthKind::Base,0).unwrap().unwrap();assert_eq!(ids.available(),baseline-1);assert!(c.core.people().is_empty());
        c.begin_source_birth(&mut birth,key,&graph,point,None).unwrap();let bytes=birth.retained_bytes();let mut draws=0;
        assert!(!c.advance_source_birth(&mut birth,key,&graph,&world,point,None,Wardrobe::default(),&mut||{draws+=1;0.4},&mut|_|false,&mut|_|true).unwrap());
        let held=draws;for _ in 0..3{assert!(!c.advance_source_birth(&mut birth,key,&graph,&world,point,None,Wardrobe::default(),&mut||panic!("held actual choice cannot reroll"),&mut|_|false,&mut|_|true).unwrap());}
        assert_eq!(draws,held);assert_eq!(birth.retained_bytes(),bytes);assert!(birth.support_region().is_some());assert!(c.core.people().is_empty());assert_eq!(ids.available(),baseline-1);
        world.0.set(true);assert!(!c.advance_source_birth(&mut birth,key,&graph,&world,point,None,Wardrobe::default(),&mut||{draws+=1;0.4},&mut|_|true,&mut|_|false).unwrap());
        let heading=birth.pending().unwrap().heading;let prepared=draws;
        assert!(c.advance_source_birth(&mut birth,key,&graph,&world,point,None,Wardrobe::default(),&mut||panic!("parked constructor cannot draw again"),&mut|_|true,&mut|_|true).unwrap());
        let id=c.publish_source_birth_flee(&mut birth,key,&world,[5.,0.],3.).unwrap();assert_eq!(draws,prepared);assert_eq!(ids.available(),baseline-1);
        let person=c.core.people().iter().find(|p|p.id()==id).unwrap().person();assert_eq!((person.state,person.time,person.vx,person.vy,person.heading),(crowd::State::Flee,3.,5.,0.,heading));
        let next=c.reserve_source_birth(&graph,SourceBirthKey{stamp:8,..key},SourceBirthKind::Base,0).unwrap().unwrap();
        c.cancel_source_birth(birth).unwrap();assert_eq!(c.source_birth_kind(),Some(SourceBirthKind::Base));assert!(ids.is_live(id));
        c.cancel_source_birth(next).unwrap();assert_eq!(c.source_birth_kind(),None);assert_eq!(ids.available(),baseline-1);
        eprintln!("actual callback retained{bytes}B, constructor draws{draws}, no ID until publication, exact Flee3s/5m/s, cancel preserves next token and born actor");
    }
}
