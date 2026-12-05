//! Linear continuation of the actual sole solve and Source city tail.
//! Holds retain the original camera/frame/Population; no control/RNG replay.
use super::*;
use anyhow::Context;
use sop_app::road_motion::{self as motion, Key};
use sop_core::{Camera, driving::Controls, play::Game, vehicle::RoadConditions};
#[derive(Clone, Copy)]
pub(crate) struct Scope {
    pub epoch: u64,
    pub clock: f64,
    pub camera: Camera,
    pub radius: f64,
    pub wardrobe: sop_core::crowd::Wardrobe,
    pub foot_before: [f64; 2],
}
pub(super) struct Pending {
    pub(super) started: bool,
    scope: Scope,
    population: Option<shared::Population>,
    contacts: bool,
    updated: bool,
}
impl City {
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Scene, Source body owners, immutable picture receipts and the sole shared session cursor"
    )]
    pub fn tick(
        &mut self,
        physics: &mut crate::rapier::State,
        mvp: &sop_app::mvp::Mvp,
        assets: &assets::Assets,
        roads: &crate::van::Assets,
        game: &mut Game,
        world: &impl Ground,
        controls: Controls,
        road: RoadConditions,
        scope: Scope,
        random: &mut SessionRandom,
    ) -> Result<bool> {
        ensure!(
            scope.epoch == self.epoch && self.epoch == physics.epoch,
            "actual city/Scene epoch"
        );
        let (scope, controls, road) = *self.control.get_or_insert((scope, controls, road));
        let density = shared::Density {
            graphics: 1.,
            country: 1.,
            quiet: false,
        };
        let admission = shared::VehicleAdmission {
            wardrobe: scope.wardrobe,
            spare_ejections: self.crowd.shared_rider_admission(
                false,
                false,
                self.runtime.traffic.mounted_riders()
                    + physics
                        .owner
                        .as_ref()
                        .map_or(0, |o| o.motion.mounted_riders()),
            ),
        };
        let mut ready = |need| assets.supports(mvp, need, roads);
        if self.pending.is_none() {
            self.held = true;
            {
                let owner = physics
                    .owner
                    .as_ref()
                    .context("same driver preparation owner")?;
                if !self.prepare_driver(owner, mvp, assets, game, world, scope.wardrobe, random)? {
                    return Ok(false);
                }
            }
            if self.take.cancelling() {
                let owner = physics
                    .owner
                    .as_mut()
                    .context("same driver cancellation owner")?;
                let mut published = None;
                game.cancel_boarding_with_driver(|_| {
                    let driver = self
                        .take
                        .driver()
                        .expect("actual prepared cancelling driver");
                    match self
                        .crowd
                        .publish_ordinary_driver(driver, world, &mut || random.draw())
                    {
                        Ok((id, shared)) => {
                            published = Some(Ok(id));
                            shared
                        }
                        Err(e) => {
                            published = Some(Err(e));
                            false
                        }
                    }
                });
                if let Some(id) = published {
                    self.finish_driver(owner, game, world, random, id?)?;
                }
                owner
                    .player
                    .reconcile_boarding(game, &mut owner.motion)
                    .map_err(|e| anyhow::anyhow!("same cancelled return: {e:?}"))?;
            }
            if !self.prepare(physics, mvp, game, world)? {
                return Ok(false);
            }
            let owner = physics
                .owner
                .as_mut()
                .context("same actual player/motion owner")?;
            owner
                .player
                .prepare_boarding_step(game, &owner.motion)
                .map_err(|e| anyhow::anyhow!("actual boarding preparation: {e:?}"))?;
            {
                let (mut finite, owned) = self.plan.borrow(
                    &mut self.runtime.traffic,
                    &mut owner.motion,
                    world,
                    owner.id,
                )?;
                let mut published = None;
                crate::van::solve_with_boarding(
                    &mut physics.scene,
                    game,
                    world,
                    &mut owner.player,
                    owned,
                    &physics.input,
                    controls,
                    road,
                    self.epoch,
                    &mut finite,
                    |_| {
                        if !self.take.active() {
                            return false;
                        }
                        let driver = self.take.driver().expect("actual prepared ordinary driver");
                        match self
                            .crowd
                            .publish_ordinary_driver(driver, world, &mut || random.draw())
                        {
                            Ok((id, shared)) => {
                                published = Some(Ok(id));
                                shared
                            }
                            Err(e) => {
                                published = Some(Err(e));
                                false
                            }
                        }
                    },
                )?;
                drop(finite);
                if let Some(id) = published {
                    self.finish_driver(owner, game, world, random, id?)?;
                }
            }
            let stamp = physics
                .scene
                .r2_contacts_stamp()
                .map_err(|e| anyhow::anyhow!("sole solved city stamp: {e:?}"))?;
            self.runtime
                .traffic
                .install_r2_movers(stamp.0, stamp.1, self.plan.plan.ids())?;
            let records = physics.scene.r2_contacts().filter_map(|c| {
                if let sop_physics::actors::Key::Car(Some(other)) = c.key {
                    Some(Some(motion::CarContact {
                        source: c.source.map_or(Key::Foreground, Key::City),
                        other: Key::City(other),
                        response: if c.already_solved {
                            motion::ExternalResponse::AlreadySolved
                        } else {
                            motion::ExternalResponse::LegacyRelay
                        },
                        contact: sop_core::driving::body_contact::Contact {
                            hit: c.closing_speed,
                            point: [c.point[0], -c.point[2]],
                            normal: [c.normal[0], -c.normal[2]],
                            impulse: true,
                        },
                        impulse: [c.impulse[0], -c.impulse[2]],
                        incoming_velocity: [c.hatch_velocity[0], -c.hatch_velocity[2]],
                        other_velocity: [c.other_velocity[0], -c.other_velocity[2]],
                    }))
                } else {
                    None
                }
            });
            owner
                .motion
                .queue_car_contacts_iter(stamp.0, stamp.1, records)
                .map_err(|e| anyhow::anyhow!("actual solved city contacts: {e:?}"))?;
            self.at = if game.driving {
                [game.car.x, game.car.y]
            } else {
                [game.walker.x, game.walker.y]
            };
            self.pending = Some(Pending {
                scope,
                population: None,
                contacts: false,
                updated: false,
                started: false,
            });
        }
        if !self
            .pending
            .as_ref()
            .expect("actual solved continuation")
            .started
        {
            let scope = self
                .pending
                .as_ref()
                .expect("actual solved continuation")
                .scope;
            if self.roads.missing(&self.coverage, self.at)?.is_some() {
                self.wait = Some("actual_post_solve_source_streets");
                return Ok(false);
            }
            self.update_wanted(game, world, random)?;
            let edges = self.roads.candidates(&self.coverage, self.at)?;
            let owner = physics
                .owner
                .as_mut()
                .context("same post-solve Source body owner")?;
            self.runtime.traffic.set_signal_time(scope.clock)?;
            self.crowd.prepare_frame(world)?;
            owner
                .motion
                .advance_loose_guarded(world, 1. / 60., false)
                .map_err(|e| anyhow::anyhow!("same loose Source phase: {e:?}"))?;
            owner
                .player
                .advance_parked(game, world, 1. / 60.)
                .map_err(|e| anyhow::anyhow!("same parked Source phase: {e:?}"))?;
            let mut offscreen = |x: f64, y: f64| {
                (x - scope.camera.eye[0]).hypot(y + scope.camera.eye[2]) > scope.radius
            };
            let bodies = owner.player.bodies(game);
            let mut frame = shared::Frame {
                game: bodies.game(),
                dt: 1. / 60.,
                clock: scope.clock,
                density,
                edges: shared::Candidates::Ready(&edges.values),
                offscreen: &mut offscreen,
                profile: shared::Profile::NativeKnownActors,
            };
            let mut deferred = self.bridge.step_traffic_owned_deferred(
                &self.roads.drive,
                world,
                &mut self.runtime.traffic,
                &owner.motion,
                &bodies,
                &mut frame,
                self.crowd.pre_traffic(),
                &mut || random.draw(),
                admission,
                &mut ready,
            )?;
            let receipt = deferred.receipt();
            self.crowd.update_owned_before_contacts(
                &self.roads.walk,
                world,
                &bodies,
                &self.runtime.traffic,
                &owner.motion,
                1. / 60.,
                receipt.updated,
                if mvp.detailed_avatar.is_some() {
                    1.
                } else {
                    1.35
                },
                false,
                &mut || random.draw(),
                &mut |x, y| !offscreen(x, y),
            )?;
            let pending = self
                .pending
                .as_mut()
                .expect("actual solved-before-Source credit");
            pending.population = deferred.take_population();
            pending.updated = receipt.updated;
            pending.started = true;
        }
        let pending = self.pending.as_mut().expect("actual solved continuation");
        ensure!(
            pending.scope.epoch == physics.epoch && physics.scene.r2_pending_contacts(),
            "actual held solved city phase"
        );
        let scope = pending.scope;
        let owner = physics
            .owner
            .as_mut()
            .context("same held city player owner")?;
        if !pending.contacts {
            let mut person_ready = |p: &sop_core::crowd::Person| assets.person(mvp, p);
            let mut draw = || random.draw();
            let mut inputs = crate::native_motion_bridge::cycles::Inputs {
                crowd: &mut self.crowd,
                graph: &self.roads.walk,
                wardrobe: scope.wardrobe,
                random: &mut draw,
                ready: &mut person_ready,
            };
            match self.bridge.collide_owned_with_contacts(
                &mut owner.motion,
                &mut self.runtime.traffic,
                &mut owner.player.bodies(game),
                world,
                Some((&mut self.contacts, &mut inputs)),
                |_, _, _, _| Ok(()),
                |_, _, _, _, _| Ok(()),
            ) {
                Ok(()) => {}
                Err(crate::native_motion_bridge::Error::Held) => {
                    self.wait = Some("actual_contact_source_readiness");
                    return Ok(false);
                }
                Err(e) => return Err(e.into()),
            }
            let stamp = physics
                .scene
                .r2_contacts_stamp()
                .map_err(|e| anyhow::anyhow!("actual person effect stamp: {e:?}"))?;
            let hurt = crate::native_rigid_person_effects::apply(
                stamp,
                || physics.scene.r2_contacts(),
                Some(&mut self.crowd),
                game,
                &mut || random.draw(),
            )?;
            self.hurt = self.hurt.max(hurt);
            self.people.step_owned(
                &mut self.crowd,
                &mut owner.player.bodies(game),
                &self.runtime.traffic,
                &owner.motion,
                world,
                1. / 60.,
                pending.updated,
                &mut || random.draw(),
            )?;
            pending.contacts = true;
        }
        if let Some(population) = pending.population.take() {
            let edges = self.roads.candidates(&self.coverage, self.at)?;
            let mut offscreen = |x: f64, y: f64| {
                (x - scope.camera.eye[0]).hypot(y + scope.camera.eye[2]) > scope.radius
            };
            let mut frame = shared::Frame {
                game,
                dt: 1. / 60.,
                clock: scope.clock,
                density,
                edges: shared::Candidates::Ready(&edges.values),
                offscreen: &mut offscreen,
                profile: shared::Profile::NativeKnownActors,
            };
            let rest = self.bridge.finish_population_polling(
                &mut self.runtime.traffic,
                &mut owner.motion,
                population,
                &self.roads.drive,
                world,
                &mut frame,
                &mut || random.draw(),
                admission,
                &mut ready,
                |_, _, _| Ok(true),
                None,
                &mut |v| {
                    drop(v);
                    Ok(())
                },
                |_,_,_,_,_|Ok(true),
            )?;
            if let Some(population) = rest {
                pending.population = Some(population);
                self.wait = Some("actual_source_population");
                return Ok(false);
            }
        }
        let props = physics
            .scene
            .take_r2_prop_impacts(self.epoch)
            .map_err(|e| anyhow::anyhow!("actual city prop effects: {e:?}"))?;
        ensure!(
            props.records().next().is_none(),
            "actual additional prop effect consumer required"
        );
        physics
            .scene
            .acknowledge_r2(self.epoch)
            .map_err(|e| anyhow::anyhow!("actual city acknowledge: {e:?}"))?;
        owner
            .player
            .reconcile_boarding(game, &mut owner.motion)
            .map_err(|e| anyhow::anyhow!("actual city boarding reconcile: {e:?}"))?;
        owner
            .player
            .prepare_original(game, world)
            .map_err(|e| anyhow::anyhow!("actual Original publication: {e:?}"))?;
        self.contacts.refresh_poses()?;
        self.bridge.refresh_poses_owned_with_cycles(
            &owner.motion,
            &mut self.runtime.traffic,
            &mut owner.player.bodies(game),
            world,
            &mut self.contacts,
        )?;
        self.pending = None;
        self.wait = None;
        Ok(true)
    }
}
