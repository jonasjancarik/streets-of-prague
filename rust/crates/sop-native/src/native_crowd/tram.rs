//! Actual passengers.ts spawnAt and flee intents over the SAME Crowd and IDs.
use super::*;
use sop_core::city_identity::ActorLease;
pub(super) struct Spawn {
    lease: Option<ActorLease>,
    parked: Option<crowd::ParkedPerson>,
    point: [f64; 2],
    angle: f64,
    seconds: Option<f64>,
}
impl NativeCrowd {
    pub(crate) fn tram_pending(&self) -> Option<&Person> {
        self.tram_spawn
            .as_ref()
            .and_then(|s| s.parked.as_ref())
            .map(|p| p.person())
    }
    pub(crate) fn tram_candidates(
        &self,
    ) -> impl Iterator<Item = (CityActorId, [f64; 2], crowd::State, bool)> + '_ {
        self.core.people().iter().enumerate().map(|(i, a)| {
            let p = a.person();
            (
                a.id(),
                [p.x, p.y],
                p.state,
                !self.held[i] && self.mission.as_ref().and_then(|r| r.active) != Some(a.id()),
            )
        })
    }
    pub(crate) fn tram_flee(
        &mut self,
        id: CityActorId,
        velocity: [f64; 2],
        seconds: f64,
    ) -> Result<(), NetworkError> {
        self.core.alighter(id, velocity, seconds)?;
        self.prepared = false;
        Ok(())
    }
    pub(crate) fn tram_release(&mut self, id: CityActorId) -> Result<(), NetworkError> {
        self.core.source_passenger_release(id)?;
        self.prepared = false;
        Ok(())
    }
    pub(crate) fn tram_scare(
        &mut self,
        point: [f64; 2],
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let people = self
            .tram_candidates()
            .filter(|(_, p, state, _)| {
                matches!(
                    state,
                    crowd::State::Walk | crowd::State::Rejoin | crowd::State::Hold
                ) && (p[0] - point[0]).hypot(p[1] - point[1]) <= 10.
            })
            .collect::<Vec<_>>();
        for (id, p, _, _) in people {
            let a = (p[1] - point[1]).atan2(p[0] - point[0]) + (random() - 0.5) * 0.8;
            let speed = 5. + random();
            let seconds = 2.5 + random() * 2.;
            self.core
                .alighter(id, [a.cos() * speed, a.sin() * speed], seconds)?;
        }
        self.prepared = false;
        Ok(())
    }
    pub(crate) fn tram_cancel_spawn(&mut self) {
        self.tram_spawn = None;
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual shared spawnAt providers and a retained Source constructor"
    )]
    pub(crate) fn tram_alighter(
        &mut self,
        graph: &WalkGraph,
        world: &impl Ground,
        point: [f64; 2],
        angle: f64,
        wardrobe: Wardrobe,
        protected: usize,
        random: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<Option<CityActorId>, NetworkError> {
        if self.core.pending().is_some() {
            return Ok(None);
        }
        if self.tram_spawn.is_none() {
            if self.pending().is_some()
                || self.spare_ejections() <= protected
                || !world.ready(point[0], point[1])
            {
                return Ok(None);
            }
            self.core.preflight_spawn_at(graph, &self.ids)?;
            self.tram_spawn = Some(Spawn {
                lease: Some(self.ids.allocate()?),
                parked: None,
                point,
                angle,
                seconds: None,
            });
        }
        let s = self.tram_spawn.as_mut().unwrap();
        if s.point != point || s.angle != angle {
            return Err(NetworkError::Invalid("tram alighter constructor identity"));
        }
        if s.parked.is_some() {
            self.core.restore_parked(&mut s.parked)?;
        }
        let env = NativeEnvironment {
            ground: world,
            traffic: None,
            velocities: &[],
            foreground: None,
        };
        self.core
            .prepare_spawn_at(graph, &env, point, None, wardrobe, random)?;
        if s.seconds.is_none() {
            s.seconds = Some(2. + random());
        }
        let Some(support) = support(world, self.core.pending().unwrap())? else {
            s.parked = self.core.park_pending()?;
            return Ok(None);
        };
        let Some(id) = self.core.admit_reserved(&self.ids, &mut s.lease, ready)? else {
            s.parked = self.core.park_pending()?;
            return Ok(None);
        };
        let seconds = s.seconds.unwrap();
        self.core
            .alighter(id, [angle.sin() * 1.5, -angle.cos() * 1.5], seconds)?;
        let i = self
            .core
            .people()
            .iter()
            .position(|a| a.id() == id)
            .unwrap();
        *self.core.people_mut()[i].support_mut() = support;
        self.held[i] = false;
        self.note_shared_person(id, super::shared_admission::Role::Stop)?;
        self.tram_spawn = None;
        self.prepared = false;
        Ok(Some(id))
    }
}
