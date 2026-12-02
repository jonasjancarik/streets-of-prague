//! R2 integration inside the SAME Scene/world. Only run_r2 calls its fixed step;
//! the existing later host contact hook acknowledges/publishes without stepping.
use super::{
    actors::{Inputs, Proxies},
    hatch::Hatch,
    *,
};
use rapier3d_f64::math::Vector;
use sop_core::{
    driving::{Car, Controls, motion},
    play::native_car,
};
#[allow(dead_code,reason="Same exact native rider owner layouts; no native host is linked by the standalone physics carrier")]
#[path="../native_rider_capacity.rs"]
#[allow(clippy::duplicate_mod,reason="Exact pure native record layout without linking the Main host into the standalone physics carrier")]
mod rider_capacity;
/// Conservative logical reservation, not allocator/RSS measurement. Every
/// actual new primitive is <=128B including its shared-shape Arc header; the
/// fixed full capacity remains charged even with fewer live peer slots.
pub(super) const SHAPE_CAPACITY_BYTES: usize = (actors::CAPACITY + 1) * 128;
pub(super) fn records_capacity_bytes(limits: Limits) -> usize {
    use rapier3d_f64::{
        control::Wheel,
        dynamics::RigidBody,
        geometry::{Collider, ColliderHandle},
    };
    use std::mem::size_of;
    let bodies = limits.props + 1 + actors::CAPACITY + 1;
    let colliders = limits.colliders + bodies;
    size_of::<R2>()
        + size_of::<Inputs>()
        + 512
        + bodies.next_power_of_two() * (size_of::<RigidBody>() + 32)
        + colliders.next_power_of_two() * (size_of::<Collider>() + 32)
        + bodies * 4 * size_of::<ColliderHandle>()
        + 4 * size_of::<Wheel>()
        + 8 * size_of::<Vector>()
        + 2 * 32 * 128 // retained and temporary fixed host normal receipts
        + 2 * std::mem::size_of::<super::prop_impacts::Batch>()
        + 32 * std::mem::size_of::<super::prop_impacts::Motion>()
        + std::mem::size_of::<Option<u64>>() // fixed original prop audio sequence guard
        + rider_capacity::retained_capacity_bytes()
}
pub(super) struct R2 {
    hatch: Hatch,
    proxies: Proxies,
    pub(super) pending: bool,
    last: Option<Readback>,
    prop_effects: super::prop_impacts::Effects,
}
#[derive(Clone, Copy, serde::Serialize)]
struct Readback {
    model: [[f64; 4]; 4],
    motion: sop_core::driving::ExternalMotion,
    position: [f64; 2],
    heading: f64,
    travel: [f64; 4],
}
impl Scene {
    pub(super) fn r2_body(&self) -> Option<Body> {
        self.r2.as_ref().map(|r| Body {
            body: r.hatch.body(),
            collider: r.hatch.collider(),
        })
    }
    pub fn r2_status(&self) -> serde_json::Value {
        self.r2.as_ref().map_or(serde_json::Value::Null,|r|serde_json::json!({"active":true,"pending_contacts":r.pending,"readback":r.last,
            "tires":r.hatch.tires_status(),"contacts":r.proxies.contacts().collect::<Vec<_>>(),"proxies":r.proxies.snapshots().collect::<Vec<_>>(),"body_handle":r.hatch.body().into_raw_parts(),"known_record_capacity_bytes":records_capacity_bytes(self.limits),"primitive_shape_capacity_bytes":SHAPE_CAPACITY_BYTES,"proxy_slots":actors::CAPACITY,"temporary_kinematic_mass_approximation":true,"legacy_proxy_friction":0.,"legacy_receipt":"accumulated_solver_normal_only",
            "prop_impact_notices":true,"prop_impacts":r.prop_effects.status(),"pending_knock_confirmation":self.props.iter().filter(|p|p.pending_fixing.is_some()).count(),"tree_contacts":"canonical_mature_lower_stems_with_explicit_remaining_guards","tree_fall":false}))
    }
    /// NativeKnown standing trunks have a genuine 2D disk but no authored rigid
    /// height. Do not invent a cylinder: first-profile admission holds before a
    /// possible contact with that exact admitted disk. No tree falling claim.
    pub fn r2_standing_contact(
        &self,
        car: &Car,
        matrix: [[f64; 4]; 4],
        input: &Inputs,
    ) -> Result<Option<(sop_world::streaming::TileId, usize)>, Error> {
        let d = car.dimensions();
        let m = DMat4::from_cols_array_2d(&matrix);
        RigidPose::from_matrix(matrix)?;
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for x in [-d.length / 2., d.length / 2.] {
            for y in [0., d.height] {
                for z in [-d.width / 2., d.width / 2.] {
                    let p = m.transform_point3(DVec3::new(x, y, z));
                    let at = [p.x, -p.z];
                    for a in 0..2 {
                        min[a] = min[a].min(at[a]);
                        max[a] = max[a].max(at[a]);
                    }
                }
            }
        }
        let peer = input
            .iter()
            .map(|p| DVec3::from_array(p.velocity).length())
            .fold(0., f64::max);
        let spin = car.external_motion.map_or(car.w.abs(), |s| {
            DVec3::from_array(s.angular_velocity).length()
        });
        let accel = car
            .four_wheel()
            .ok_or(Error::Invalid)?
            .physical_spec
            .accel
            .abs();
        let extra = (car.speed() + 2.5 * peer + spin * d.length) * DT + 2. * accel * DT * DT + 0.05;
        if !extra.is_finite() || extra > 5. {
            return Err(Error::Limit);
        }
        let mut work = 0;
        for chunk in &self.chunks {
            if chunk.world.standing_request == sop_world::standing_trees::Request::Unrequested {
                continue;
            }
            let standing = chunk
                .world
                .standing
                .as_ref()
                .ok_or(Error::Support(chunk.ticket.tile))?;
            for (i, t) in standing.instances.matrices.iter().enumerate() {
                work += 1;
                if work > 65536 {
                    return Err(Error::Limit);
                }
                let r = 0.35
                    + 0.06 * DVec3::new(f64::from(t[0]), f64::from(t[1]), f64::from(t[2])).length();
                let x = f64::from(t[12]);
                let y = -f64::from(t[14]);
                let dx = x - x.clamp(min[0] - extra, max[0] + extra);
                let dy = y - y.clamp(min[1] - extra, max[1] + extra);
                if dx.hypot(dy) <= r + 1e-6 {
                    return Ok(Some((chunk.ticket.tile, i)));
                }
            }
        }
        Ok(None)
    }
    pub fn r2_contacts_stamp(&self) -> Result<(u64, u64), Error> {
        let r = self.r2.as_ref().ok_or(Error::ForeignSource)?;
        let m = r.last.ok_or(Error::ForeignSource)?.motion;
        Ok((m.owner, m.sequence))
    }
    pub fn r2_next_sequence(&self) -> Result<u64, Error> {
        self.r2
            .as_ref()
            .ok_or(Error::ForeignSource)?
            .hatch
            .next_sequence()
    }
    pub fn r2_active(&self) -> bool {
        self.r2.is_some()
    }
    /// Cold/pre-tick admission. Inputs have the exact current actor identity,
    /// source primitive, pose and velocity. Allocation happens only on change.
    pub fn prepare_r2(
        &mut self,
        epoch: u64,
        car: &Car,
        matrix: [[f64; 4]; 4],
        input: &Inputs,
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if epoch>u64::from(u32::MAX){return Err(Error::Limit);}
        if self.fault {
            return Err(Error::Backend);
        }
        RigidPose::from_matrix(matrix)?;
        if self.r2.as_ref().is_some_and(|r| r.pending) {
            return Err(Error::ForeignSource);
        }
        // Existing bins + dynamic Hatch use the actual whole-world support
        // receipts. These are source-owned pins, never wheel-ray fake floors.
        let half = legacy_hatch_half(car, LegacyHatchRole::NullControl)?;
        let r = DVec3::from_array(half).length() + 1.;
        let pos = [matrix[3][0], -matrix[3][2]];
        let speed = car.external_motion.map_or(car.speed(), |m| {
            DVec3::from_array(m.linear_velocity).length()
        });
        let pad = r + speed * DT;
        self.prepare_pins_with_footprint(
            None,
            None,
            Some(pins::Footprint {
                bounds: [pos[0] - pad, pos[1] - pad, pos[0] + pad, pos[1] + pad],
            }),
        )?;
        if r > 8. {
            return Err(Error::Limit);
        }
        if self.r2.is_none() {
            // All direct native records, canonical wheel arrays and conservative
            // public body/collider arena capacities stay inside the existing
            // owner1MiB. Actual backend scratch remains separately unmeasured.
            if self
                .status()
                .owned_bytes
                .checked_add(records_capacity_bytes(self.limits))
                .is_none_or(|n| n > 1024 * 1024)
                || self
                    .status()
                    .shape_reservation_bytes
                    .checked_add(SHAPE_CAPACITY_BYTES)
                    .is_none_or(|n| n > self.limits.shape_bytes)
            {
                return Err(Error::Limit);
            }
            let hatch = Hatch::insert(&mut self.backend, car, matrix)?;
            self.r2 = Some(Box::new(R2 {
                hatch,
                proxies: Proxies::default(),
                pending: false,
                last: None,
                prop_effects: Default::default(),
            }));
            if let Some((proxy, _)) = self.proxy {
                self.backend.disable_proxy(proxy);
            }
        }
        self.r2
            .as_mut()
            .unwrap()
            .proxies
            .prepare(&mut self.backend, input)?;
        // Register actual cooked static AABBs for first wheel queries without
        // running CollisionPipeline or consuming island modified-body flags.
        // PhysicsPipeline remains the sole simulation/island owner.
        if !self.r2.as_ref().unwrap().hatch.queries_prepared() {
            for chunk in &self.chunks {
                for &handle in &chunk.colliders {
                    let aabb = self.backend.world.colliders[handle].compute_aabb();
                    self.backend.world.broad_phase.set_aabb(
                        &self.backend.world.integration_parameters,
                        handle,
                        aabb,
                    );
                }
            }
            self.r2
                .as_mut()
                .unwrap()
                .hatch
                .prepare_queries(&mut self.backend)?;
        }
        Ok(())
    }
    pub fn run_r2(
        &mut self,
        epoch: u64,
        car: &mut Car,
        controls: Option<Controls>,
        input: &Inputs,
        road:sop_core::vehicle::RoadConditions,
    ) -> Result<native_car::Step, Error> {
        self.check_epoch(epoch)?;
        if self.fault || self.steps == u64::MAX {
            return Err(Error::Backend);
        }
        let r2 = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if r2.pending || car.external_motion.is_some_and(|s| s.owner != epoch) {
            return Err(Error::ForeignSource);
        }
        let tires=r2.hatch.tire_targets(road,controls.is_some())?;
        let chassis=Body{body:r2.hatch.body(),collider:r2.hatch.collider()};
        let mut prop_motion=[super::prop_impacts::Motion::default();super::prop_impacts::CAPACITY];
        let mut max_speed=super::prop_impacts::Motion::sample(&self.backend,chassis)?.bound(8.);
        for(i,p)in self.props.iter().enumerate(){prop_motion[i]=super::prop_impacts::Motion::sample(&self.backend,p.body)?;max_speed=max_speed.max(prop_motion[i].bound(8.));}
        r2.prop_effects.preflight(car,self.props.len(),max_speed*2.)?;
        r2.proxies.before(&mut self.backend, input)?;
        let handle = r2.hatch.body();
        let collider = r2.hatch.collider();
        let before = [car.x, car.y];
        r2.hatch.update(&mut self.backend, controls,tires)?;
        let body = &self.backend.world.bodies[handle];
        let (velocity, omega, com) = (body.linvel(), body.angvel(), body.center_of_mass());
        let hatch_motion=super::prop_impacts::Motion::sample(&self.backend,chassis)?;
        self.knocks.clear();
        for prop in &mut self.props {
            if !prop.detached {
                let chassis = Body {
                    body: handle,
                    collider,
                };
                // Pure current-pose contact preflight; a fixed Source bin does
                // not become dynamic until its actual source knock accepts.
                if let Some(hit) = self
                    .backend
                    .standing_contact(chassis, prop.body)
                    .map_err(|_| Error::Backend)?
                {
                    let speed = (velocity + omega.cross(Vector::from_array(hit.point) - com))
                        .dot(Vector::from_array(hit.normal))
                        .max(0.);
                    if bins::detaches(speed) {
                        self.backend.detach(prop.body);
                        prop.detached = true;
                        prop.pending_fixing=Some(speed);
                        self.knocks.push(Knock {
                            row: prop.row,
                            speed,
                            point: hit.point,
                            normal: hit.normal,
                        });
                    }
                }
            }
        }
        self.backend.step();
        self.steps += 1;
        if !self.backend.finite() {
            self.fault = true;
            return Err(Error::Backend);
        }
        r2.proxies.after(&self.backend, collider, velocity, omega)?;
        r2.hatch.publish(&self.backend, epoch, car)?;
        r2.pending = true;
        let model = sop_core::presentation::Transform {
            origin: car.origin,
            axes: car.axes,
        }
        .render_matrix_f64()
        .to_cols_array_2d();
        r2.last = Some(Readback {
            model,
            motion: car.external_motion.ok_or(Error::Backend)?,
            position: [car.x, car.y],
            heading: car.h,
            travel: car.travel,
        });
        let mut wall: Option<motion::Impact> = None;
        r2.prop_effects.begin();
        for(i,prop)in self.props.iter_mut().enumerate(){
            let(hit,knock)=r2.prop_effects.contact(&mut self.backend,prop,car,chassis,hatch_motion,prop_motion[i],self.steps)?;
            if let Some(k)=knock{self.knocks.push(k);}
            if let Some(hit)=hit&&wall.is_none_or(|old|hit.speed>old.speed){wall=Some(hit);}
        }
        r2.prop_effects.finish();
        let mut landing = r2.hatch.take_landing().map(|l| motion::Impact {
            speed: l.speed,
            kind: motion::ImpactKind::Car,
            x: l.x,
            y: l.y,
            mass: car.mass(),
        });
        let trunk_handles=self.trunks.as_ref().map_or([None;super::trunks::CAPACITY],|t|t.handles());
        if let Some(trunks)=self.trunks.as_mut(){trunks.begin();}
        // The same solver response and existing Source Wall notification path
        // owns mature fixed-stem impacts; no second shove or timber snap event.
        for other in self.chunks.iter().flat_map(|c|c.colliders.iter().copied()).chain(trunk_handles.into_iter().flatten()) {
                let Some(pair) = self
                    .backend
                    .world
                    .narrow_phase
                    .contact_pair(collider, other)
                else {
                    continue;
                };
                let first = pair.collider1 == collider;
                for m in pair.solver_manifolds() {
                    let sign = if first { 1. } else { -1. };
                    let normal = m.data.normal * sign;
                    for sc in &m.data.solver_contacts {
                        let i = (sc.contact_id[0] & 0x7fff_ffff) as usize;
                        let Some(p) = m.points.get(i) else {
                            self.fault = true;
                            return Err(Error::Backend);
                        };
                        if p.data.impulse <= 0. {
                            continue;
                        }
                        let (local, lever) = if first {
                            (p.local_p1, p.data.solver_dp1)
                        } else {
                            (p.local_p2, p.data.solver_dp2)
                        };
                        let point = self.backend.world.colliders[collider]
                            .position()
                            .transform_point(local);
                        let speed = (velocity + omega.cross(lever)).dot(normal).max(0.);
                        if let Some(trunks)=self.trunks.as_mut(){
                            trunks.contact((self.epoch,self.steps),other,point.to_array(),normal.to_array(),(normal*p.data.impulse).to_array(),speed);
                        }
                        let vertical = normal.y.abs() > 0.7;
                        let hit = motion::Impact {
                            speed,
                            kind: if vertical {
                                motion::ImpactKind::Car
                            } else {
                                motion::ImpactKind::Wall
                            },
                            x: point.x,
                            y: -point.z,
                            mass: car.mass(),
                        };
                        let slot = if vertical { &mut landing } else { &mut wall };
                        if speed > if vertical { 0.8 } else { 1.2 }
                            && slot.is_none_or(|old| speed > old.speed)
                        {
                            *slot = Some(hit);
                        }
                    }
                }
        }
        let wall_damage=wall.map_or(0.,|hit|(hit.speed-3.).max(0.)*0.85);
        if let Some(trunks)=self.trunks.as_mut(){trunks.finish(wall,controls.is_some(),wall_damage);}
        let collisions = u64::from(wall.is_some());
        let impact = wall
            .iter()
            .chain(landing.iter())
            .map(|r| r.speed)
            .fold(0., f64::max);
        if let Some(hit) = wall {
            car.damage += wall_damage;
            car.knock_dent(hit.x, hit.y, hit.speed, None)
                .map_err(|_| Error::Invalid)?;
        }
        if let Some(hit) = landing {
            car.damage += hit.speed * 2. * 0.85;
        }
        self.refresh_poses()?;
        let notices = if controls.is_some() {
            [
                landing.map(|mut l| {
                    l.speed *= 2.2;
                    l
                }),
                wall,
            ]
        } else {
            [None; 2]
        };
        Ok(native_car::Step {
            distance: if controls.is_some() {
                (car.x - before[0]).hypot(car.y - before[1])
            } else {
                0.
            },
            collisions,
            impact,
            impacts: native_car::Impacts::from_records(notices).map_err(|_| Error::Backend)?,
            ..Default::default()
        })
    }
    pub fn r2_contacts(&self) -> impl Iterator<Item = &actors::Contact> {
        self.r2.iter().flat_map(|r| r.proxies.contacts())
    }
    pub fn take_r2_prop_impacts(&mut self,epoch:u64)->Result<super::prop_impacts::Batch,Error>{
        self.check_epoch(epoch)?;
        let r=self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if !r.pending{return Err(Error::ForeignSource);}
        r.prop_effects.take(epoch,self.steps)
    }
    pub fn acknowledge_r2(&mut self, epoch: u64) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        let r = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if !r.pending || r.prop_effects.pending() {
            return Err(Error::ForeignSource);
        }
        r.proxies.acknowledge();
        r.pending = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_proxy_capacity_and_real_western_headroom_stay_inside_existing_scene() {
        let records = records_capacity_bytes(Limits::default());
        assert!(records < 1024 * 1024);
        const { assert!(65_990_496 + SHAPE_CAPACITY_BYTES <= 63 * 1024 * 1024); }
        use rapier3d_f64::parry::shape::{Capsule, Cuboid};
        assert!(std::mem::size_of::<Cuboid>() + 2 * std::mem::size_of::<usize>() <= 128);
        assert!(std::mem::size_of::<Capsule>() + 2 * std::mem::size_of::<usize>() <= 128);
        eprintln!(
            "R2 full known record capacity={records} primitive shape capacity={SHAPE_CAPACITY_BYTES}; prior complete Western shape=65990496 combined={}",
            65_990_496 + SHAPE_CAPACITY_BYTES
        );
    }
}
