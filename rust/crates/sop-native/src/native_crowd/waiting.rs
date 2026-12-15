//! Stop queues borrow the same civilians and constructor; never a second mover.
use super::*;
use sop_core::city_identity::ActorLease;
pub(super) struct Spawn {
    lease: Option<ActorLease>,
    parked: Option<crowd::ParkedPerson>,
    point: [f64; 2],
    normal: [f64; 2],
    motion: Option<([f64; 2], f64)>,
}
#[derive(Clone, Copy, serde::Serialize)]
pub(crate) struct Person {
    pub id: CityActorId,
    pub point: [f64; 2],
    pub state: crowd::State,
    pub hold: Option<crowd::Hold>,
    pub free: bool,
    pub pace: f64,
}
impl NativeCrowd {
    pub(crate) fn waiting_traffic_snapshot(
        &mut self,
        world: &impl Ground,
        traffic: &NativeTraffic,
    ) {
        self.people.retain(|p| {
            let held = self
                .core
                .people()
                .iter()
                .any(|a| a.id() == p.id && a.person().state == crowd::State::Hold);
            !held
                || world.road_at(p.x, p.y) != Some(false)
                || traffic.agents().iter().any(|a| {
                    a.on_pavement()
                        && (a.vehicle().car.x - p.x).abs() < 12.
                        && (a.vehicle().car.y - p.y).abs() < 12.
                })
        });
    }

    pub(crate) fn waiting_people(&self) -> impl Iterator<Item = Person> + '_ {
        (0..self.waiting_len()).map(|i|self.waiting_at(i).expect("actual Crowd ordinal"))
    }
    pub(crate) fn waiting_len(&self)->usize{self.core.people().len()}
    /// Same identity index as physical contacts. A compacted ordinal or a
    /// reused slot must never attach an old queue entry to another walker.
    pub(crate) fn waiting_person(&self, id: CityActorId) -> Option<Person> {
        let i = *self.indices.get(id.slot() as usize)? as usize;
        self.waiting_at(i).filter(|p| p.id == id)
    }
    pub(crate) fn waiting_at(&self,i:usize)->Option<Person>{
        self.core.people().get(i).map(|a| {
            let p = a.person();
            Person {
                id: a.id(),
                point: [p.x, p.y],
                state: p.state,
                hold: p.hold,
                free: !self.held[i]
                    && p.state == crowd::State::Walk
                    && p.hurt.is_none()
                    && !p.kept
                    && self.tours.as_ref().is_none_or(|t|!t.has_route(a.id(),p.serial))
                    && self.mission.as_ref().and_then(|r| r.active) != Some(a.id()),
                pace: p.pace,
            }
        })
    }
    pub(crate) fn waiting_hold(
        &mut self,
        id: CityActorId,
        hold: crowd::Hold,
        hidden: bool,
    ) -> Result<bool, NetworkError> {
        if !self.waiting_person(id).is_some_and(|p| p.free) {
            return Ok(false);
        }
        let out = self.core.hold_person(id, hold, hidden)?;
        self.prepared = false;
        Ok(out)
    }
    pub(crate) fn waiting_move(
        &mut self,
        id: CityActorId,
        hold: crowd::Hold,
    ) -> Result<bool, NetworkError> {
        self.core.move_hold(id, hold)
    }
    pub(crate) fn waiting_release(
        &mut self,
        graph: &WalkGraph,
        ground: &impl Ground,
        id: CityActorId,
        serial: u64,
        hidden: bool,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        let env = NativeEnvironment {
            ground,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        let out = self
            .core
            .release_hold(graph, &env, id, serial, hidden, random)?;
        self.prepared = false;
        Ok(out)
    }
    pub(crate) fn waiting_pending(&self) -> Option<&crowd::Person> {
        self.waiting_spawn
            .as_ref()
            .and_then(|s| s.parked.as_ref())
            .map(|p| p.person())
    }
    pub(crate) fn waiting_available(&self, protected: usize) -> bool {
        self.tram_reserved==0&&self.pending().is_none()
            && self.waiting_spawn.is_none()
            && self.spare_ejections() > protected
    }
    pub(crate) fn waiting_future(&self) -> usize {
        self.waiting_spawn
            .as_ref()
            .map_or(0, |s| usize::from(s.lease.is_some()))
    }
    /// Retain the exact constructor and reserved identity across asset/support holds.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn waiting_spawn(
        &mut self,
        graph: &WalkGraph,
        ground: &impl Ground,
        point: [f64; 2],
        normal: [f64; 2],
        wardrobe: Wardrobe,
        protected: usize,
        random: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut(&crowd::Person) -> bool,
    ) -> Result<Option<CityActorId>, NetworkError> {
        if self.core.pending().is_some() {
            return Ok(None);
        }
        if self.waiting_spawn.is_none() {
            if self.tram_reserved>0||self.pending().is_some() {
                return Ok(None);
            }
            if self.spare_ejections() <= protected || !ground.ready(point[0], point[1]) {
                return Ok(None);
            }
            self.core.preflight_spawn_at(graph, &self.ids)?;
            self.waiting_spawn = Some(Spawn {
                lease: Some(self.ids.allocate()?),
                parked: None,
                point,
                normal,
                motion: None,
            });
        }
        let s = self.waiting_spawn.as_mut().unwrap();
        if s.point != point {
            return Ok(None);
        }
        if s.parked.is_some() {
            self.core.restore_parked(&mut s.parked)?;
        }
        let env = NativeEnvironment {
            ground,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        self.core
            .prepare_spawn_at(graph, &env, s.point, None, wardrobe, random)?;
        if s.motion.is_none() {
            let along = (random() - 0.5) * 0.8;
            s.motion = Some((
                [
                    s.normal[0] * 1.2 - s.normal[1] * along,
                    s.normal[1] * 1.2 + s.normal[0] * along,
                ],
                1.4 + random() * 0.8,
            ));
        }
        let Some(support) = support(ground, self.core.pending().unwrap())? else {
            s.parked = self.core.park_pending()?;
            return Ok(None);
        };
        let Some(id) = self.core.admit_reserved(&self.ids, &mut s.lease, ready)? else {
            s.parked = self.core.park_pending()?;
            return Ok(None);
        };
        let (velocity, seconds) = s.motion.unwrap();
        self.note_shared_person(id,super::shared_admission::Role::Stop)?;
        self.core.alighter(id, velocity, seconds)?;
        let i = self
            .core
            .people()
            .iter()
            .position(|a| a.id() == id)
            .unwrap();
        *self.core.people_mut()[i].support_mut() = support;
        self.held[i] = false;
        self.indices[id.slot() as usize] = i as u32;
        self.waiting_spawn = None;
        self.prepared = false;
        Ok(Some(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Clear;
    impl Ground for Clear {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn road_at(&self, _: f64, _: f64) -> Option<bool> {
            Some(false)
        }
    }
    #[test]
    fn queue_uses_shared_lease_retirement_and_retained_source_alighter() {
        let f: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json"))
                .unwrap();
        let mut graph = WalkGraph::default();
        let _batch = graph
            .add_batch(
                serde_json::from_value(f["cases"][0]["definition"]["edges"].clone()).unwrap(),
            )
            .unwrap();
        let ids = CityIds::new(graph.budget(), 16).unwrap();
        let mut c = NativeCrowd::new_with_capacity(&graph, ids.clone(), 1, 8).unwrap();
        let at = graph.edges()[0].path().at(2.);
        c.prepare_first(
            &graph,
            &Clear,
            [at.x, at.y],
            Wardrobe::default(),
            &mut || 0.4,
        )
        .unwrap();
        let id = c.admit(&Clear, &mut |_| true).unwrap().unwrap();
        let p = c.waiting_people().find(|p| p.id == id).unwrap();
        assert!(
            c.waiting_hold(
                id,
                crowd::Hold {
                    key: sop_core::crowd::HoldKey::ORDINARY,
                    serial: 5,
                    x: p.point[0] + 1.,
                    y: p.point[1],
                    heading: 0.
                },
                false
            )
            .unwrap()
        );
        assert!(c.retire(id));
        assert!(!c.waiting_people().any(|p| p.id == id));
        assert!(
            !c.waiting_move(
                id,
                crowd::Hold {
                    key: sop_core::crowd::HoldKey::ORDINARY,
                    serial: 5,
                    x: 0.,
                    y: 0.,
                    heading: 0.
                }
            )
            .unwrap()
        );
        let free = ids.available();
        let mut draws = 0;
        assert!(
            c.waiting_spawn(
                &graph,
                &Clear,
                [at.x, at.y],
                [0., 1.],
                Wardrobe::default(),
                0,
                &mut || {
                    draws += 1;
                    0.4
                },
                &mut |_| false
            )
            .unwrap()
            .is_none()
        );
        let calls = draws;
        assert!(calls > 0);
        assert_eq!(ids.available(), free - 1);
        assert_eq!(c.waiting_future(), 1);
        let serial = c.waiting_pending().unwrap().serial;
        assert!(
            c.waiting_spawn(
                &graph,
                &Clear,
                [at.x, at.y],
                [0., 1.],
                Wardrobe::default(),
                0,
                &mut || {
                    draws += 1;
                    0.4
                },
                &mut |_| false
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(draws, calls);
        assert_eq!(c.waiting_pending().unwrap().serial, serial);
        let other = c
            .waiting_spawn(
                &graph,
                &Clear,
                [at.x, at.y],
                [0., 1.],
                Wardrobe::default(),
                0,
                &mut || {
                    draws += 1;
                    0.4
                },
                &mut |_| true,
            )
            .unwrap()
            .unwrap();
        assert_ne!(other, id);
        assert!(c.waiting_person(id).is_none());
        assert_eq!(c.waiting_person(other).unwrap().id, other);
        assert_eq!(draws, calls);
        assert_eq!(c.waiting_future(), 0);
        assert!(c.waiting_pending().is_none());
        let p = c.waiting_people().find(|p| p.id == other).unwrap();
        assert_eq!(p.state, crowd::State::Flee);
        assert!(c.retire(other));
        assert!(c.waiting_person(other).is_none());
    }
}
