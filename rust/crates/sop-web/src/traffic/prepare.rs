//! Same one-step body/actor admission, before any controls or Source effects.
use super::*;
use anyhow::Context;
use sop_app::road_motion::Key;
use sop_core::{
    play::{Game, Ground},
    presentation::car_transform,
};
use sop_physics::{
    actors::{Key as ActorKey, Primitive, Snapshot},
    people_primitives::PeoplePrimitives,
};
impl City {
    pub fn prepare(
        &mut self,
        physics: &mut crate::rapier::State,
        mvp: &sop_app::mvp::Mvp,
        game: &Game,
        world: &impl Ground,
    ) -> Result<bool> {
        if !physics.credit_ready(){self.wait=Some("capturing_worker_shape_credit");return Ok(false);}

        ensure!(
            self.epoch == physics.epoch && !physics.scene.r2_pending_contacts(),
            "actual traffic pre-solve epoch/phase"
        );
        self.crowd.prepare_source_support(world)?;
        self.people_support=None;
        // Cold Scene has no R2 authority yet: owner.ready below installs the
        // real first bodies, then the contact bank gets its genuine stamp.
        // Only a published post-solve birth needs the previous-frame release;
        // it must still fail if that same Scene has lost its R2 provenance.
        if self.runtime.traffic.police_birth_pending()||self.wanted.police().is_some_and(|p|p.owner.source_births_pending()){
            let next=physics.scene.r2_next_sequence().map_err(|e|anyhow::anyhow!("Police pending birth next actual sole solve: {e:?}"))?;
            let waiting=self.runtime.traffic.release_police_birth(world,self.epoch,next)?;
            let waiting=if waiting.is_some(){waiting}else if let Some(p)=self.wanted.police_mut(){p.owner.release_source_births(world,u32::try_from(self.epoch)?,next)?}else{None};
            if let Some(point)=waiting{if let Some(p)=self.wanted.police_mut(){p.owner.shot_readiness(Some(point));}self.wait=Some("actual_police_first_physical_support");return Ok(false);}
        }
        let owner = physics
            .owner
            .as_mut()
            .context("actual same-namespace player owner")?;
        owner.player.prepare_cabin_source_order(game,&owner.motion)
            .map_err(|e|anyhow::anyhow!("actual pre-solve cabin Source order: {e:?}"))?;
        if !game.step_ready_with_options(
            world,
            1. / 60.,
            owner.player.play_options(Default::default()),
        ) || owner.id.is_some()
            && !sop_core::play::native_car::ready(owner.body(game)?.0, world, 1. / 60.)
        {
            self.wait = Some("actual_player_support");
            return Ok(false);
        }
        if let Some(police)=self.wanted.police_mut(){
            let target=Self::police_target(owner,game,world)?;
            if let Some(point)=police.owner.sight_support(&self.runtime.traffic,world,&self.coverage,target.point,&self.crowd)?{
                police.owner.shot_readiness(Some(point));self.wait=Some("actual_police_sight_support");return Ok(false);
            }
        }
        let original = owner
            .player
            .body(game, Key::Foreground)
            .map(|(c, s)| {
                car_transform(c, s, world).map(|m| (c, m.render_matrix_f64().to_cols_array_2d()))
            })
            .transpose()
            .map_err(|e| anyhow::anyhow!("traffic Original pose: {e:?}"))?;
        let owned = owner
            .id
            .map(|id| {
                owner.body(game).map(|(c, s)| {
                    car_transform(c, s, world)
                        .map(|m| (id, c, m.render_matrix_f64().to_cols_array_2d()))
                        .map_err(|e| anyhow::anyhow!("traffic owned pose: {e:?}"))
                })
            })
            .transpose()?
            .transpose()?;
        let at = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        let centres = [at, original.map_or(at, |(c, _)| [c.x, c.y])];
        let primaries = [
            original.map(|(c, m)| (c, m[3][1])),
            owned.map(|(_, c, m)| (c, m[3][1])),
        ];
        if !self.plan.prepare(
            &physics.scene,
            &self.runtime.traffic,
            &owner.motion,
            self.wanted.police().map(|p|&*p.owner),
            owner.id,
            centres,
            primaries,
            world,
        )? {
            self.wait = Some("actual_finite_traffic_support");
            return Ok(false);
        }
        physics.input.clear();
        physics
            .input
            .bind_city_namespace(&self.ids)
            .map_err(|e| anyhow::anyhow!("actual traffic namespace: {e:?}"))?;
        if !self.plan.proxies(
            &physics.scene,
            self.epoch,
            &self.runtime.traffic,
            &owner.motion,
            self.wanted.police().map(|p|&*p.owner),
            owner.id,
            primaries,
            world,
            &mut physics.input,
        )? {
            self.wait = Some("actual_traffic_proxy_support");
            return Ok(false);
        }
        if self
            .primitives
            .as_ref()
            .is_none_or(|p| !p.owns(&mvp.avatar))
        {
            self.primitives = Some(PeoplePrimitives::prepare(&mvp.avatar)?);
        }
        let model = self
            .primitives
            .as_ref()
            .expect("prepared actual Figure primitives");
        let walker = if !game.driving && !game.boarding.active() && !self.buses.as_ref().is_some_and(|b|b.active()) {
            let w = &game.walker;
            if w.flight.is_some() || w.perch.abs() > 0.05 || (w.base_scale - 1.35).abs() > 1e-8 {
                self.wait = Some("actual_walker_unsupported_primitive");
                return Ok(false);
            }
            let Some(height) = game.walker_support.height else {
                self.wait = Some("actual_walker_support");
                return Ok(false);
            };
            Some(Snapshot {
                key: ActorKey::Walker,
                primitive: model.primitive(w.down > 0., w.animation),
                matrix: glam::DMat4::from_rotation_translation(
                    glam::DQuat::from_rotation_y(w.h),
                    glam::DVec3::new(w.x, height + w.visual_offset(), -w.y),
                )
                .to_cols_array_2d(),
                velocity: [w.vx, 0., -w.vy],
                angular_velocity: [0.; 3],
                mass: 0.,
            })
        } else {
            None
        };
        physics
            .scene.checked_mut()?
            .begin_r2_person_queries(self.epoch, &self.plan.plan, original.is_some(), owner.id)
            .map_err(|e| anyhow::anyhow!("traffic actual person query: {e:?}"))?;
        for (id, c, m) in original
            .map(|(c, m)| (None, c, m))
            .into_iter()
            .chain(owned.map(|(id, c, m)| (Some(id), c, m)))
        {
            physics
                .scene.checked_mut()?
                .r2_person_query_cold_car(self.epoch, id, c, Some(m[3][1]))
                .map_err(|e| anyhow::anyhow!("actual primary person query: {e:?}"))?;
        }
        for id in self.plan.plan.ids() {
            let v = self
                .runtime
                .traffic
                .vehicle(id)
                .or_else(|| owner.motion.vehicle(id)).or_else(||self.wanted.police()?.owner.vehicle(id))
                .context("actual finite person query owner")?;
            physics
                .scene.checked_mut()?
                .r2_person_query_cold_car(self.epoch, Some(id), &v.car, v.support.height)
                .map_err(|e| anyhow::anyhow!("actual finite person query: {e:?}"))?;
        }
        for s in physics.input.iter() {
            if let ActorKey::Car(Some(id)) = s.key {
                let v = self
                    .runtime
                    .traffic
                    .vehicle(id)
                    .or_else(|| owner.motion.vehicle(id)).or_else(||self.wanted.police()?.owner.vehicle(id))
                    .context("actual proxy person query owner")?;
                physics
                    .scene.checked_mut()?
                    .r2_person_query_cold_car(self.epoch, Some(id), &v.car, Some(s.matrix[3][1]))
                    .map_err(|e| anyhow::anyhow!("actual proxy person query: {e:?}"))?;
            }
        }
        if let Some(w) = &walker {
            physics
                .scene.checked_mut()?
                .r2_person_query_snapshot(self.epoch, w)
                .map_err(|e| anyhow::anyhow!("actual walker query: {e:?}"))?;
        }
        let mut ids = [None; crate::native_crowd::CONTACT_QUERIES];
        let mut count = 0;
        for (id, p, held) in self.crowd.contact_people() {
            if self.crowd.source_point_absent([p.x, p.y]) {
                continue;
            }
            let primitive = model.primitive(p.state == sop_core::crowd::State::Down, p.animation);
            let Some(height) = p.support.height else {
                let radius = match primitive {
                    Primitive::Capsule { radius, .. } | Primitive::Cylinder { radius, .. } => {
                        radius
                    }
                    Primitive::Box { half, offset } => {
                        half[0].hypot(half[2]) + offset[0].hypot(offset[2])
                    }
                } + p.vx.hypot(p.vy) / 60.;
                if physics
                    .scene
                    .r2_person_unknown_relevant(self.epoch, id, [p.x, p.y], radius)
                    .map_err(|e| anyhow::anyhow!("actual unknown person query: {e:?}"))?
                {
                    self.people_support=Some([[p.x-8.,p.y-8.],[p.x+8.,p.y+8.]]);
                    self.wait = Some("actual_person_support");
                    return Ok(false);
                }
                continue;
            };
            let candidate = Snapshot {
                key: ActorKey::Person(id),
                primitive,
                matrix: glam::DMat4::from_rotation_translation(
                    glam::DQuat::from_rotation_y(p.heading),
                    glam::DVec3::new(p.x, height + p.z, -p.y),
                )
                .to_cols_array_2d(),
                velocity: [p.vx, 0., -p.vy],
                angular_velocity: [0.; 3],
                mass: 0.,
            };
            if !physics
                .scene
                .r2_person_proxy_relevant(self.epoch, &candidate)
                .map_err(|e| anyhow::anyhow!("actual person relevance: {e:?}"))?
            {
                continue;
            }
            if held {
                self.people_support=Some([[p.x-8.,p.y-8.],[p.x+8.,p.y+8.]]);
                self.wait = Some("actual_person_support");
                return Ok(false);
            }
            ensure!(count < ids.len(), "actual local civilian union");
            ids[count] = Some(id);
            count += 1;
            physics
                .input
                .push(candidate)
                .map_err(|e| anyhow::anyhow!("actual person union: {e:?}"))?;
        }
        if !self.prepare_police_people(&physics.scene,&mut physics.input,world)?{return Ok(false);}
        if let Some(w) = walker {
            physics
                .input
                .push(w)
                .map_err(|e| anyhow::anyhow!("actual walker union: {e:?}"))?;
        }
        let prepared = self
            .plan
            .prepared(&self.runtime.traffic, &owner.motion,self.wanted.police().map(|p|&*p.owner),world)?;
        physics
            .scene.checked_mut()?
            .set_r2_ridden_footprints(&prepared)
            .map_err(|e| anyhow::anyhow!("actual finite footprints: {e:?}"))?;
        if !owner.ready(physics.scene.checked_mut()?, game, world, &physics.input)? {
            self.wait = Some("actual_traffic_scene_support");
            return Ok(false);
        }
        match physics
            .scene.checked_mut()?
            .prepare_r2_ridden(self.epoch, &prepared, &self.plan.plan.retired[..])
        {
            Ok(()) => {}
            Err(sop_physics::Error::Support(_)) => {
                self.wait = Some("actual_traffic_scene_support");
                return Ok(false);
            }
            Err(e) => anyhow::bail!("actual finite admission: {e:?}"),
        }
        let stamp = (
            self.epoch,
            physics
                .scene
                .r2_next_sequence()
                .map_err(|e| anyhow::anyhow!("actual next contact stamp: {e:?}"))?,
        );
        let revisions = std::array::from_fn(|i| {
            ids[i]
                .and_then(|id| self.crowd.contact_revision(id))
                .unwrap_or_default()
        });
        self.crowd
            .rigid_contacts
            .begin_with_revisions(stamp, ids, revisions)?;
        self.begin_police_people(&physics.input,stamp)?;
        let requests = super::ridden::sources(&self.runtime.traffic, &owner.motion,self.wanted.police().map(|p|&*p.owner))
            .filter(|c| {
                Some(c.vehicle.id()) != owner.id
                    && c.vehicle.car.cycle_rider().is_some()
                    && (c.loose
                        || self.plan.plan.contains(c.vehicle.id())
                        || super::ridden::sources(&self.runtime.traffic, &owner.motion,self.wanted.police().map(|p|&*p.owner)).any(|p| {
                            p.vehicle.id() != c.vehicle.id()
                                && sop_physics::driver::contact_reachable(
                                    &c.vehicle.car,
                                    c.vehicle.support.height,
                                    &p.vehicle.car,
                                    p.vehicle.support.height,
                                )
                        }))
            })
            .filter_map(|c| {
                c.vehicle.car.cycle_rider().map(|rider| {
                    crate::native_crowd::rider_reservation::Request {
                        id: c.vehicle.id(),
                        rider,
                        bag: c.vehicle.car.courier.is_some(),
                        region: [[c.vehicle.car.x, c.vehicle.car.y]; 2],
                    }
                })
            });
        self.contacts
            .reserve_external_iter(
                stamp,
                &mut self.crowd,
                &self.roads.walk,
                world,
                requests,
                &mut |b| world.ready_region(b),
            )
            .map_err(|e| anyhow::anyhow!("actual rider reservation: {e:?}"))?;
        owner
            .motion
            .preflight_external_contacts(
                physics
                    .scene
                    .r2_prepared_car_pairs()
                    .context("actual sparse pair proof")?,
            )
            .map_err(|e| anyhow::anyhow!("actual sparse consumer: {e:?}"))?;
        // This profile preflights the same Scene here instead of State::ready.
        // Its completed preflight also retires the previous Physics refusal.
        physics.wait = None;
        self.wait = None;
        Ok(true)
    }
}
