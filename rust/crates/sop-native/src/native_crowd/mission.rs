//! One native mission reservation. No person/model is created for its vacant
//! future identity; it becomes an actor only through real source spawnAt/admit.
use super::*;
use sop_core::city_identity::ActorLease;
use std::sync::Arc;
pub(crate) struct MissionToken {
    owner: Arc<()>,
    serial: u64,
}
pub(super) struct Reservation {
    serial: u64,
    pub(super) active: Option<CityActorId>,
    lease: Option<ActorLease>,
    spare: Option<ActorLease>,
    request: Option<([f64; 2], Option<bool>)>,
    look: Option<sop_core::driving::cycle::RiderLook>,
    pub(super) parked: Option<crowd::ParkedPerson>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct MissionPerson {
    pub id: CityActorId,
    pub x: f64,
    pub y: f64,
    pub state: crowd::State,
    pub held: bool,
    pub look: crowd::Look,
    pub time: f64,
}
impl Reservation {
    pub(super) fn future_count(&self) -> usize {
        usize::from(self.lease.is_some()) + usize::from(self.spare.is_some())
    }
}
impl NativeCrowd {
    /// Full configured Crowd envelope includes vacant ambient/contact slots,
    /// retained people and pending constructors; never just last-frame poses.
    pub(crate) fn picture_capacity_bound(&self) -> usize {
        self.capacity
    }
    fn check_mission(&self, t: &MissionToken) -> Result<(), NetworkError> {
        self.check_mission_owner(t)?;
        if let Some(e) = self.fault() {
            return Err(e);
        }
        Ok(())
    }
    fn check_mission_owner(&self, t: &MissionToken) -> Result<(), NetworkError> {
        if !Arc::ptr_eq(&self.mission_owner, &t.owner)
            || self.mission.as_ref().is_none_or(|r| r.serial != t.serial)
        {
            return Err(NetworkError::Invalid("foreign/stale mission reservation"));
        }
        Ok(())
    }
    pub(crate) fn reserve_mission(
        &mut self,
        graph: &WalkGraph,
        protected_ejections: usize,
    ) -> Result<MissionToken, NetworkError> {
        self.reserve_mission_count(graph, protected_ejections, 1)
    }
    pub(crate) fn reserve_contact_mission(
        &mut self,
        graph: &WalkGraph,
        protected_ejections: usize,
    ) -> Result<MissionToken, NetworkError> {
        self.reserve_mission_count(graph, protected_ejections, 2)
    }
    fn reserve_mission_count(
        &mut self,
        graph: &WalkGraph,
        protected_ejections: usize,
        count: usize,
    ) -> Result<MissionToken, NetworkError> {
        let required = protected_ejections
            .saturating_sub(self.r2_ejection_count())
            .checked_add(count)
            .ok_or(NetworkError::Limit("mission capacity sum"))?;
        if self.mission.is_some()
            || self.spare_ejections() < required
            || self.ids.available() < required
        {
            return Err(NetworkError::Limit("mission/ejection capacity"));
        }
        self.core.preflight_spawn_at(graph, &self.ids)?;
        let serial = self
            .mission_serial
            .checked_add(1)
            .ok_or(NetworkError::Limit("mission reservation serial"))?;
        let lease = self.ids.allocate()?;
        let spare = if count == 2 {
            Some(self.ids.allocate()?)
        } else {
            None
        };
        self.mission_serial = serial;
        self.mission = Some(Reservation {
            serial,
            active: None,
            lease: Some(lease),
            spare,
            request: None,
            look: None,
            parked: None,
        });
        Ok(MissionToken {
            owner: self.mission_owner.clone(),
            serial,
        })
    }
    pub(crate) fn mission_person(
        &self,
        t: &MissionToken,
    ) -> Result<Option<MissionPerson>, NetworkError> {
        self.check_mission(t)?;
        let Some(id) = self.mission.as_ref().and_then(|r| r.active) else {
            return Ok(None);
        };
        Ok(self
            .core
            .people()
            .iter()
            .enumerate()
            .find(|(_, a)| a.id() == id)
            .map(|(i, a)| {
                let p = a.person();
                MissionPerson {
                    id,
                    x: p.x,
                    y: p.y,
                    state: p.state,
                    held: self.held[i],
                    look: p.appearance.look,
                    time: p.time,
                }
            }))
    }
    /// Distinct from ambient admission; preserves exact candidate until ready.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_mission(
        &mut self,
        t: &MissionToken,
        graph: &WalkGraph,
        ground: &impl Ground,
        point: [f64; 2],
        wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut(&Person) -> bool,
        work: usize,
    ) -> Result<Option<CityActorId>, NetworkError> {
        self.spawn_mission_impl(t, graph, ground, point, wardrobe, random, ready, work, None)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_contact_mission(
        &mut self,
        t: &MissionToken,
        graph: &WalkGraph,
        ground: &impl Ground,
        point: [f64; 2],
        pickup: bool,
        wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut(&Person) -> bool,
        work: usize,
    ) -> Result<Option<CityActorId>, NetworkError> {
        self.spawn_mission_impl(
            t,
            graph,
            ground,
            point,
            wardrobe,
            random,
            ready,
            work,
            Some(pickup),
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn spawn_mission_impl(
        &mut self,
        t: &MissionToken,
        graph: &WalkGraph,
        ground: &impl Ground,
        point: [f64; 2],
        wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut(&Person) -> bool,
        work: usize,
        pickup: Option<bool>,
    ) -> Result<Option<CityActorId>, NetworkError> {
        self.check_mission(t)?;
        if self.waiting_pending().is_some(){return Ok(None);}
        if !point.into_iter().all(|v| v.is_finite() && v.abs() < 1e8) {
            return Err(NetworkError::Invalid("mission spawn point"));
        }
        if self.mission.as_ref().is_some_and(|r| r.active.is_some()) {
            return Err(NetworkError::Invalid("mission already has actor"));
        }
        for dx in [-8., 0., 8.] {
            for dy in [-8., 0., 8.] {
                if !ground.ready(point[0] + dx, point[1] + dy) {
                    return Ok(None);
                }
            }
        }
        if self.core.pending().is_some() {
            // A genuine protected ejection owns the global staging slot now.
            // Retain the mission receipt; never replace the other constructor.
            return Ok(None);
        }
        let request = (point, pickup);
        if self
            .mission
            .as_ref()
            .and_then(|r| r.request)
            .is_some_and(|r| r != request)
        {
            return Err(NetworkError::Invalid("foreign pending mission request"));
        }
        if self.mission.as_ref().is_some_and(|r| r.request.is_none()) {
            let look = if let Some(pickup) = pickup {
                let mut draws = [0.; 5];
                for v in &mut draws {
                    *v = random();
                }
                Some(sop_core::driving::cycle::RiderLook {
                    look: crowd::courier_look(
                        draws,
                        wardrobe,
                        if pickup { 0xdf921e } else { 0x31858c },
                    )?,
                    seed: None,
                })
            } else {
                None
            };
            let r = self.mission.as_mut().expect("validated reservation");
            r.request = Some(request);
            r.look = look;
        }
        if self.mission.as_ref().is_some_and(|r| r.parked.is_some()) {
            self.core
                .restore_parked(&mut self.mission.as_mut().expect("reservation").parked)?;
        }
        let env = NativeEnvironment {
            ground,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        self.core.prepare_spawn_at_with_work_limit(
            graph,
            &env,
            point,
            self.mission.as_ref().and_then(|r| r.look),
            wardrobe,
            random,
            work,
        )?;
        self.pending_mission = Some(t.serial);
        let Some(s) = support(ground, self.core.pending().expect("candidate"))? else {
            self.mission.as_mut().expect("reservation").parked = self.core.park_pending()?;
            return Ok(None);
        };
        let id = self.core.admit_reserved(
            &self.ids,
            &mut self.mission.as_mut().expect("reservation").lease,
            ready,
        )?;
        if let Some(id) = id {
            self.mission.as_mut().expect("reservation").active = Some(id);
            self.pending_mission = None;
            let i = self
                .core
                .people()
                .iter()
                .position(|a| a.id() == id)
                .expect("admitted actor");
            *self.core.people_mut()[i].support_mut() = s;
            self.held[i] = false;
            self.prepared = false;
            self.refresh(ground)?;
        } else {
            self.mission.as_mut().expect("reservation").parked = self.core.park_pending()?;
        }
        Ok(id)
    }
    pub(super) fn mission_retired(&mut self, id: CityActorId) {
        if let Some(r) = &mut self.mission
            && r.active == Some(id)
        {
            r.active = None;
            r.request = None;
            r.look = None;
            match r
                .spare
                .take()
                .map(Ok)
                .unwrap_or_else(|| self.ids.allocate())
            {
                Ok(l) => r.lease = Some(l),
                Err(e) => self.fault = Some(e),
            }
        }
    }
    /// Renew only genuinely spare future capacity after Source releases a
    /// contact. It never evicts people or consumes protected rider obligations.
    pub(crate) fn ensure_contact_capacity(
        &mut self,
        t: &MissionToken,
        graph: &WalkGraph,
        remaining: usize,
        protected: usize,
    ) -> Result<bool, NetworkError> {
        self.check_mission(t)?;
        if !(1..=2).contains(&remaining) {
            return Err(NetworkError::Invalid("contact obligations"));
        }
        let held = self.mission.as_ref().expect("reservation").future_count();
        let extra = remaining.saturating_sub(held);
        let required = extra
            .checked_add(protected)
            .ok_or(NetworkError::Limit("contact capacity sum"))?;
        if extra == 0 {
            return Ok(true);
        }
        if self.spare_ejections() < required
            || self.ids.available() < required
            || self.core.pending().is_some()
        {
            return Ok(false);
        }
        self.core.preflight_spawn_at(graph, &self.ids)?;
        for _ in 0..extra {
            let l = self.ids.allocate()?;
            let r = self.mission.as_mut().expect("reservation");
            if r.lease.is_none() {
                r.lease = Some(l)
            } else if r.spare.is_none() {
                r.spare = Some(l)
            } else {
                return Err(NetworkError::Invalid("contact reservation accounting"));
            }
        }
        Ok(true)
    }
    pub(crate) fn hold_contact_mission(
        &mut self,
        t: &MissionToken,
        point: [f64; 2],
        me: [f64; 2],
        world: &impl Ground,
    ) -> Result<(), NetworkError> {
        self.check_mission(t)?;
        let id = self
            .mission
            .as_ref()
            .and_then(|r| r.active)
            .ok_or(NetworkError::Invalid("missing contact actor"))?;
        self.core.source_hand_parcel_hold(id, point, me)?;
        self.prepared = false;
        self.refresh(world)
    }
    /// Pure cleanup availability for the SAME retained constructor. Does not
    /// restore/adopt it, consume RNG or borrow another actor's staging slot.
    pub(crate) fn contact_cleanup_ready(
        &self,
        t: &MissionToken,
        world: &impl Ground,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<bool, NetworkError> {
        self.check_mission(t)?;
        if self.pending_mission != Some(t.serial) {
            return Ok(true);
        }
        let r = self.mission.as_ref().expect("validated reservation");
        if r.parked.is_some() && self.core.pending().is_some() {
            return Ok(false);
        }
        let p = r
            .parked
            .as_ref()
            .map(|p| p.person())
            .or_else(|| self.core.pending())
            .ok_or(NetworkError::Invalid(
                "missing retained contact constructor",
            ))?;
        if support(world, p)?.is_none() {
            return Ok(false);
        }
        Ok(ready(p))
    }
    /// Same actor remains in Crowd; only its Source contact role is released.
    pub(crate) fn release_contact_mission(
        &mut self,
        t: &MissionToken,
    ) -> Result<Option<MissionPerson>, NetworkError> {
        self.check_mission(t)?;
        if self.pending_mission == Some(t.serial) {
            return Err(NetworkError::Invalid(
                "pending contact needs actual admission",
            ));
        }
        if let Some(id) = self.mission.as_ref().and_then(|r| r.active) {
            self.core.source_passenger_release(id)?;
        }
        let actual = self.mission_person(t)?;
        let r = self.mission.as_mut().expect("reservation");
        r.active = None;
        r.request = None;
        r.look = None;
        if r.lease.is_none() {
            r.lease = r.spare.take();
        }
        Ok(actual)
    }
    pub(crate) fn retire_mission(&mut self, t: &MissionToken) -> Result<(), NetworkError> {
        self.check_mission(t)?;
        if let Some(id) = self.mission.as_ref().and_then(|r| r.active) {
            self.retire(id);
        }
        if let Some(e) = self.fault() {
            return Err(e);
        }
        Ok(())
    }
    pub(crate) fn wait_mission(
        &mut self,
        t: &MissionToken,
        stand: [f64; 2],
        me: [f64; 2],
        world: &impl Ground,
    ) -> Result<(), NetworkError> {
        self.check_mission(t)?;
        let id = self
            .mission
            .as_ref()
            .and_then(|r| r.active)
            .ok_or(NetworkError::Invalid("missing waiting person"))?;
        self.core.source_passenger_wait(id, stand, me)?;
        self.prepared = false;
        self.refresh(world)
    }
    pub(crate) fn approach_mission(
        &mut self,
        t: &MissionToken,
        car: [f64; 2],
    ) -> Result<(), NetworkError> {
        self.check_mission(t)?;
        let id = self
            .mission
            .as_ref()
            .and_then(|r| r.active)
            .ok_or(NetworkError::Invalid("missing approaching person"))?;
        self.core.source_passenger_approach(id, car)?;
        self.publish_passenger_motion(id)
    }
    pub(crate) fn depart_mission(
        &mut self,
        t: &MissionToken,
        velocity: [f64; 2],
    ) -> Result<(), NetworkError> {
        self.check_mission(t)?;
        let id = self
            .mission
            .as_ref()
            .and_then(|r| r.active)
            .ok_or(NetworkError::Invalid("missing departing person"))?;
        self.core.source_passenger_depart(id, velocity)?;
        self.publish_passenger_motion(id)
    }
    // Approach and departure change state and velocity without changing support.
    // Publish before the next traffic query, including newly off-sidewalk actors.
    fn publish_passenger_motion(&mut self, id: CityActorId) -> Result<(), NetworkError> {
        let i = self.indices[id.slot() as usize] as usize;
        let actor = self.core.people().get(i).filter(|a| a.id() == id)
            .ok_or(NetworkError::Invalid("passenger motion identity"))?;
        let row = self.pose_indices[id.slot() as usize] as usize;
        let pose = self.poses.get_mut(row).filter(|p| p.id == id)
            .ok_or(NetworkError::Invalid("passenger motion pose"))?;
        if !pose.held {
            pose.revision = actor.pose_revision();
            pose.state = actor.person().state;
        }
        self.prepared = false;
        self.rebuild_people();
        Ok(())
    }
    pub(crate) fn release_waiting_mission(&mut self, t: &MissionToken) -> Result<(), NetworkError> {
        self.check_mission(t)?;
        if self.pending_mission == Some(t.serial) {
            return Err(NetworkError::Invalid(
                "pending mission appearance needs genuine admission before normal release",
            ));
        }
        if let Some(id) = self.mission.as_ref().and_then(|r| r.active) {
            self.core.source_passenger_release(id)?
        }
        Ok(())
    }
    /// Dropoff releases its NEW actor to ordinary Crowd, retaining that same
    /// actor lease; only the now-vacant reserved capacity is removed.
    pub(crate) fn finish_mission(&mut self, t: &MissionToken) -> Result<(), NetworkError> {
        self.check_mission(t)?;
        if self.pending_mission == Some(t.serial) {
            return Err(NetworkError::Invalid("pending mission construction"));
        }
        self.mission = None;
        Ok(())
    }
    /// Whole scene replacement only. Never used for a normal job cancellation.
    pub(crate) fn abandon_mission_epoch(&mut self, t: &MissionToken) -> Result<(), NetworkError> {
        self.check_mission_owner(t)?;
        if self.pending_mission == Some(t.serial) {
            self.pending_mission = None;
        }
        self.mission = None;
        Ok(())
    }
    pub(crate) fn mission_work(&self) -> usize {
        self.core.last_work()
    }
    pub(crate) fn mission_pending(&self, t: &MissionToken) -> Result<bool, NetworkError> {
        self.check_mission(t)?;
        Ok(self.pending_mission == Some(t.serial))
    }
    pub(crate) fn mission_status(&self) -> serde_json::Value {
        serde_json::json!({"reserved":self.mission.is_some(),"vacant":self.mission.as_ref().is_some_and(|r|r.active.is_none()),"active":self.mission.as_ref().and_then(|r|r.active),"pending":self.pending_mission.is_some()})
    }
    #[cfg(test)]
    pub(crate) fn test_advance_existing_flee(
        &mut self,
        graph: &WalkGraph,
        world: &impl Ground,
        dt: f64,
    ) -> Result<(), NetworkError> {
        // Explicit Flee-only carrier: the production movement algorithm remains
        // Crowd.update, with this scenario's certified empty threat registry.
        assert!(
            self.core
                .people()
                .iter()
                .all(|a| a.person().state == crowd::State::Flee)
        );
        let env = NativeEnvironment {
            ground: world,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        self.core.update(
            graph,
            &env,
            dt,
            &[],
            None,
            1.,
            &mut || panic!("Flee requires no RNG"),
            &mut |_| true,
            &mut |_, _| true,
        )?;
        self.refresh(world)
    }
}
