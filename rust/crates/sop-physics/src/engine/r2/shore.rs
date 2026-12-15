//! Source car.ts overSide discards PhysicalHandling on a genuine water
//! crossing. Keep the last actually planted deck transform and its support
//! until the old body's contacts have been consumed. Never move a live body.
use super::super::{Error, Scene, backend::Body, hatch::Hatch, owned::Controller, pins::Footprint};
use super::{R2, Readback, readback, source_support_footprint};
use sop_core::{
    city_identity::CityActorId,
    driving::{
        Car,
        bridge::{Shore, World},
    },
    support::Support,
};

#[derive(Clone, Copy)]
pub(super) struct Visit {
    actor: Option<CityActorId>,
    handle: rapier3d_f64::dynamics::RigidBodyHandle,
    deck: Shore,
    matrix: [[f64; 4]; 4],
    pin: Footprint,
    pub(super) checked: u64,
    pub(super) crossing: bool,
}
impl R2 {
    pub(in super::super) fn shore_pin(&self) -> Option<Footprint> {
        self.visit.map(|p| p.pin)
    }
    fn driver(
        &mut self,
        actor: Option<CityActorId>,
    ) -> Result<(&mut Hatch, &mut Option<Readback>), Error> {
        if let Some(id) = actor {
            let v = self
                .owned
                .as_mut()
                .filter(|v| v.id == id)
                .ok_or(Error::ForeignSource)?;
            let Controller::FourWheel(h) = &mut v.hatch else {
                return Err(Error::ForeignSource);
            };
            Ok((h, &mut v.last))
        } else {
            Ok((
                self.hatch.as_mut().ok_or(Error::ForeignSource)?,
                &mut self.last,
            ))
        }
    }
}
fn same(a: Shore, b: Shore) -> bool {
    a.x == b.x && a.y == b.y && a.h == b.h && a.level == b.level && a.gz == b.gz
}
impl Scene {
    pub fn r2_over_side(
        &mut self,
        epoch: u64,
        actor: Option<CityActorId>,
        car: &mut Car,
        world: &mut impl World,
    ) -> Result<f64, Error> {
        self.check_epoch(epoch)?;
        let r = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if !r.pending_sequence(self.steps)
            || r.visit
                .is_some_and(|p| p.checked == self.steps || p.crossing)
        {
            return Err(Error::ForeignSource);
        }
        let (h, last) = r.driver(actor)?;
        let last = last.ok_or(Error::ForeignSource)?;
        if !h.matches(car)
            || Some(last.motion) != car.external_motion
            || last.position != [car.x, car.y]
            || last.motion.owner != epoch
        {
            return Err(Error::ForeignSource);
        }
        let handle = h.body();
        let step = car
            .external_over_side_with_rest(world, car.touch_driver(), h.tipped_still)
            .map_err(|_| Error::BackendAt("occupied bridge landing"))?;
        let state = car.bridge().ok_or(Error::ForeignSource)?.snapshot();
        let anchor = r
            .visit
            .filter(|p| p.handle == handle && p.actor == actor && p.checked + 1 == self.steps);
        if step.impact < 0. {
            r.visit = anchor
                .filter(|p| step.shore.is_some_and(|s| same(s, p.deck)))
                .map(|p| Visit {
                    crossing: true,
                    checked: self.steps,
                    ..p
                });
            if r.visit.is_none() {
                return Err(Error::BackendAt("splash without a retained planted deck"));
            }
        } else if let Some(deck) = state.ashore.filter(|s| {
            (s.level <= 0 || state.last_deck.is_some())
                && state.overboard.is_none()
                && last.motion.up > 0.9
                && last.motion.wheel_contact.iter().all(|v| *v)
                && [s.x, s.y] == last.position
                && s.h == last.heading
        }) {
            r.visit = Some(Visit {
                actor,
                handle,
                deck,
                matrix: last.model,
                pin: source_support_footprint(car, last.model)?,
                checked: self.steps,
                crossing: false,
            });
        } else {
            r.visit = anchor
                .filter(|p| state.ashore.is_some_and(|s| same(s, p.deck)))
                .map(|p| Visit {
                    checked: self.steps,
                    ..p
                });
        }
        Ok(step.impact.max(0.))
    }
    pub fn finish_r2_splash(
        &mut self,
        epoch: u64,
        actor: Option<CityActorId>,
        car: &mut Car,
        support: &mut Support,
    ) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        let Some(p) = self
            .r2
            .as_ref()
            .and_then(|r| r.visit)
            .filter(|p| p.crossing)
        else {
            return Ok(false);
        };
        if p.actor != actor
            || p.checked != self.steps
            || !self.r2_acknowledged(epoch)?
            || self.fault
            || !car
                .bridge()
                .and_then(|b| b.snapshot().ashore)
                .is_some_and(|s| same(s, p.deck))
        {
            return Err(Error::ForeignSource);
        }
        let mut next = self.r2_primary_footprints;
        next[usize::from(actor.is_some())] = Some(p.pin);
        self.prepare_pins_pair(None, None, next[0], next[1])?;
        let r = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        let (h, last) = r.driver(actor)?;
        if h.body() != p.handle
            || !h.matches(car)
            || car.physical.is_some()
            || !last.is_some_and(|l| Some(l.motion) == car.external_motion)
        {
            return Err(Error::ForeignSource);
        }
        let old = Body {
            body: h.body(),
            collider: h.collider(),
        };
        *h = Hatch::from_retired_deck(&mut self.backend, car, p.matrix, old)?;
        h.refresh_source_effect(&self.backend, epoch, car)?;
        *last = Some(readback(car)?);
        if !support.restore_surface(p.deck.x, p.deck.y, p.deck.level, p.deck.gz) {
            return Err(Error::Invalid);
        }
        support.overboard = None;
        r.visit = None;
        self.r2_primary_footprints = next;
        Ok(true)
    }
}

// Finite fixture with a real end to the upper deck and a lower solid bed.
// Drive through the opening, fall under gravity, then compare water and land.
#[cfg(test)]
mod tests {
    use super::super::super::{CookLimits, Cooked, Limits, R2_SHAPE_BYTES, actors::Inputs, bins};
    use super::*;
    use sop_core::{
        driving::{
            Controls,
            bridge::{Error as QueryError, Surface},
        },
        physical::Rim,
    };
    use sop_world::{
        HeightGrid, MapIndex, Mesh, TileMetadata,
        bounded::{Tile, World as TileWorld},
        physics_source::{Collector, Kind, Provenance, Role},
        streaming::{Ticket, TileId},
    };
    use std::sync::Arc;
    struct River(bool, bool);
    impl World for River {
        fn prepare(&mut self, _: &Car) -> Result<(), QueryError> {
            Ok(())
        }
        fn surface(&mut self, _: &Car) -> Result<Surface, QueryError> {
            Ok(Surface {
                level: Some(1),
                gz: Some(10.),
            })
        }
        fn height(&mut self, _: &Car, x: f64, _: f64) -> Result<Option<f64>, QueryError> {
            Ok(Some(if x < 80. { 10. } else { -4. }))
        }
        fn rim(&mut self, _: &Car, x: f64, _: f64) -> Result<Option<Rim>, QueryError> {
            Ok(Some(if x >= 80. {
                Rim::Air
            } else if self.1 && x >= 79.65 {
                Rim::Wall {
                    top: 10.9,
                    foot: 9.,
                    nx: -1.,
                    ny: 0.,
                }
            } else {
                Rim::Clear
            }))
        }
        fn water(&mut self, _: &Car, x: f64, _: f64) -> Result<Option<f64>, QueryError> {
            Ok((self.0 && x >= 80.).then_some(0.))
        }
    }
    fn scene() -> Scene {
        let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"bridge-lifecycle-fixture","built":"primitive","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":3,"step":125}}"#).unwrap());
        let world = Arc::new(
            TileWorld::streamed_tile(
                index.clone(),
                Tile {
                    metadata: TileMetadata::decode(
                        br#"{"i":0,"j":0,"box":[0,0,250,250]}"#,
                        &index,
                        0,
                        0,
                    )
                    .unwrap(),
                    grid: HeightGrid {
                        n: 3,
                        step: 125.,
                        heights: vec![-4.; 9],
                        labels: None,
                    },
                },
                Mesh::default(),
                0,
                0,
            )
            .unwrap(),
        );
        let tile = TileId(0, 0);
        let mut source = Collector::new(
            index.clone(),
            tile,
            [17; 32],
            world.bounds,
            Default::default(),
        )
        .unwrap();
        for (kind, origin, level, x, h) in [
            (Kind::Terrain, Provenance::TerrainLattice, 0, 250., -4.),
            (Kind::BridgeDeck, Provenance::BridgeDeck, 1, 80., 10.),
        ] {
            for t in [
                [[0., 0., h], [x, 0., h], [0., 250., h]],
                [[x, 0., h], [x, 250., h], [0., 250., h]],
            ] {
                source
                    .triangle(kind, origin, level, Role::Solid, t)
                    .unwrap();
            }
            source.complete(kind).unwrap();
        }
        for kind in Kind::ALL {
            if !matches!(kind, Kind::Terrain | Kind::BridgeDeck) {
                source.absent(kind).unwrap();
            }
        }
        let source = source.finish(world).unwrap();
        let assets = Arc::new(
            bins::Assets::prepare(Arc::new(
                sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
            ))
            .unwrap(),
        );
        let mut scene = Scene::new(
            1,
            index,
            assets,
            Limits {
                shape_bytes: R2_SHAPE_BYTES,
                ..Default::default()
            },
        )
        .unwrap();
        scene.configure_r2_budget().unwrap();
        let ticket = Ticket {
            tile,
            generation: 1,
        };
        scene.expect(1, ticket).unwrap();
        scene
            .prepare_install(
                1,
                ticket,
                Cooked::prepare(&source, CookLimits::default(), || false).unwrap(),
            )
            .unwrap()
            .publish();
        scene
    }
    #[test]
    fn actual_gravity_crossing_retires_only_in_water_after_receipts() {
        let budget = sop_core::network::GraphBudget::new(sop_core::network::GraphLimits::default());
        let pool = sop_core::city_identity::CityIds::new(&budget, 1).unwrap();
        let lease = pool.allocate().unwrap();
        for (wet, actor, lip) in [
            (true, None, false),
            (false, None, false),
            (true, Some(lease.id()), false),
            (false, Some(lease.id()), false),
            (true, Some(lease.id()), true),
            (false, Some(lease.id()), true),
        ] {
            let mut s = scene();
            let mut car = Car::new(40., 100., 0.);
            let mut m =
                glam::DMat4::from_translation(glam::dvec3(40., 10., -100.)).to_cols_array_2d();
            let input = Inputs::default();
            let mut support = Support::default();
            let mut planted = None;
            let mut finished = false;
            let mut observed_fall = false;
            let mut inside = 0;
            for step in 1..=1000 {
                if let Some(id) = actor {
                    s.prepare_r2_original(1, None, &input).unwrap();
                    s.prepare_r2_owned_original(1, id, &car, m, None).unwrap();
                } else {
                    s.prepare_r2(1, &car, m, &input).unwrap();
                }
                let old = s.r2.as_mut().unwrap().driver(actor).unwrap().0.body();
                let ctl = Controls {
                    throttle: if finished {
                        0.
                    } else if lip {
                        ((5. - car.speed()) * 0.8).clamp(-1., 1.)
                    } else {
                        1.
                    },
                    handbrake: finished,
                    ..Default::default()
                };
                if let Some(id) = actor {
                    s.run_r2_without_original(
                        1,
                        Some((id, &mut car, Some(ctl))),
                        &input,
                        Default::default(),
                        &mut vec![],
                    )
                    .unwrap();
                } else {
                    s.run_r2(1, &mut car, Some(ctl), &input, Default::default())
                        .unwrap();
                }
                assert_eq!(s.steps(), step);
                s.r2_over_side(1, actor, &mut car, &mut River(wet, lip))
                    .unwrap();
                if lip && (79.65..80.).contains(&car.x) {
                    inside += 1;
                    assert!(car.bridge().unwrap().snapshot().overboard.is_some());
                }
                observed_fall |= car
                    .bridge()
                    .unwrap()
                    .snapshot()
                    .overboard
                    .is_some_and(|o| o.down);
                let crossing = s.r2.as_ref().unwrap().visit.is_some_and(|p| p.crossing);
                if crossing {
                    assert!(wet && car.origin[2] < 0.3 && car.x > 80.);
                    assert!(
                        s.finish_r2_splash(1, actor, &mut car, &mut support)
                            .is_err()
                    );
                    assert!(s.backend.world.bodies.contains(old));
                }
                s.take_r2_prop_impacts(1).unwrap();
                s.acknowledge_r2(1).unwrap();
                if crossing {
                    let foreign = if actor.is_some() {
                        None
                    } else {
                        Some(lease.id())
                    };
                    assert!(
                        s.finish_r2_splash(1, foreign, &mut car, &mut support)
                            .is_err()
                    );
                    assert!(s.backend.world.bodies.contains(old));
                }
                let returned = s
                    .finish_r2_splash(1, actor, &mut car, &mut support)
                    .unwrap();
                assert_eq!(returned, crossing);
                assert_eq!(s.steps(), step);
                assert_eq!(car.external_motion.unwrap().sequence, step);
                m = super::super::readback(&car).unwrap().model;
                if finished {
                    assert!(!returned && car.external_motion.unwrap().valid_wheels());
                    break;
                }
                if returned {
                    assert!(!s.backend.world.bodies.contains(old));
                    assert_eq!(s.backend.world.bodies.len(), 1);
                    let saved: Shore = planted.unwrap();
                    assert_eq!(
                        (support.level, support.height),
                        (Some(saved.level), Some(saved.gz))
                    );
                    assert!((car.x - saved.x).hypot(car.y - saved.y) < 1e-8 && car.speed() == 0.);
                    assert!(
                        !s.finish_r2_splash(1, actor, &mut car, &mut support)
                            .unwrap()
                    );
                    finished = true;
                } else if !wet
                    && lip
                    && observed_fall
                    && car.bridge().unwrap().snapshot().overboard.is_none()
                {
                    assert!(
                        car.overturned()
                            && s.r2.as_mut().unwrap().driver(actor).unwrap().0.tipped_still > 0.6
                    );
                    assert!(s.backend.world.bodies.contains(old) && car.x > 80.);
                    assert_eq!(car.bridge().unwrap().snapshot().dropped, 0.);
                    finished = true;
                    break;
                } else if !wet && !lip && car.bridge().unwrap().snapshot().dropped > 0. {
                    assert!(s.backend.world.bodies.contains(old) && car.x > 80.);
                    finished = true;
                    break;
                } else {
                    planted = car.bridge().unwrap().snapshot().ashore;
                }
            }
            if lip {
                assert!(inside >= 2, "inner strip must span multiple solves");
            }
            assert!(finished, "wet={wet} stopped at {:?}", car.origin);
        }
    }
}
