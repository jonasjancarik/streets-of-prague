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
    pub(super) parked: Option<crowd::ParkedPerson>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct MissionPerson {
    pub id: CityActorId,
    pub x: f64,
    pub y: f64,
    pub state: crowd::State,
    pub held: bool,
}
impl NativeCrowd {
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
        if self.mission.is_some()
            || self.spare_ejections() <= protected_ejections
            || self.ids.available() <= protected_ejections
        {
            return Err(NetworkError::Limit("mission/ejection capacity"));
        }
        self.core.preflight_spawn_at(graph, &self.ids)?;
        let serial = self
            .mission_serial
            .checked_add(1)
            .ok_or(NetworkError::Limit("mission reservation serial"))?;
        let lease = self.ids.allocate()?;
        self.mission_serial = serial;
        self.mission = Some(Reservation {
            serial,
            active: None,
            lease: Some(lease),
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
        self.check_mission(t)?;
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
        if self.mission.as_ref().is_some_and(|r| r.parked.is_some()) {
            self.core
                .restore_parked(&mut self.mission.as_mut().expect("reservation").parked)?;
        }
        let env = NativeEnvironment {
            ground,
            traffic: None,
            velocities: &[],
            foreground: [0.; 2],
        };
        self.core
            .prepare_spawn_at_with_work_limit(graph, &env, point, None, wardrobe, random, work)?;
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
            match self.ids.allocate() {
                Ok(l) => r.lease = Some(l),
                Err(e) => self.fault = Some(e),
            }
        }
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
        self.core.source_passenger_approach(id, car)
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
        self.core.source_passenger_depart(id, velocity)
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
            velocities: &[],
            foreground: [0.; 2],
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
