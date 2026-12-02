//! Retained actual Source Bike/Motos in the SAME world; Source AI supplies intent.
//! No actor constructor, lease owner, second step, pose servo or velocity clamp.
use super::{bike::Bike, *};
use sop_core::{
    city_identity::CityActorId,
    driving::{Car, Controls},
    traffic::{CityVehicle, MotionIntent},
};

pub const CAPACITY: usize = actors::CAPACITY;
/// Genuine mutable leases borrowed once across the sole Scene step. Fields are
/// native-only; the test API never supplies an actor ID, pose or intent here.
pub struct Input<'a> {
    pub vehicle: &'a mut CityVehicle,
    pub matrix: [[f64; 4]; 4],
    pub intent: Option<MotionIntent>,
}
pub struct Prepared<'a> {
    pub vehicle: &'a CityVehicle,
    pub matrix: [[f64; 4]; 4],
    pub intent: Option<MotionIntent>,
}
pub type PreparedInputs<'a> = [Option<Prepared<'a>>; CAPACITY];
pub type Inputs<'a> = [Option<Input<'a>>; CAPACITY];
pub(super) struct Rider {
    pub id: CityActorId,
    pub bike: Bike,
}
pub(super) struct Riders {
    pub slots: [Option<Rider>; CAPACITY],
}
impl Default for Riders {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| None),
        }
    }
}
impl Riders {
    pub fn contains(&self, id: CityActorId) -> bool {
        self.slots.iter().flatten().any(|r| r.id == id)
    }
    pub fn ids(&self) -> impl Iterator<Item = CityActorId> + '_ {
        self.slots.iter().flatten().map(|r| r.id)
    }
    pub fn bodies(&self) -> impl Iterator<Item = (CityActorId, Body)> + '_ {
        self.slots.iter().flatten().map(|r| {
            (
                r.id,
                Body {
                    body: r.bike.body(),
                    collider: r.bike.collider(),
                },
            )
        })
    }
    pub fn take(&mut self, id: CityActorId) -> Option<Bike> {
        let i = self
            .slots
            .iter()
            .position(|r| r.as_ref().is_some_and(|r| r.id == id))?;
        Some(self.slots[i].take()?.bike)
    }
    pub fn prepare(
        &mut self,
        backend: &mut Backend,
        input: &PreparedInputs<'_>,
        epoch: u64,
        sequence: u64,
        retired: &[Option<CityActorId>],
    ) -> Result<(), Error> {
        for (i, p) in input.iter().enumerate() {
            if let Some(p) = p {
                let id = p.vehicle.id();
                RigidPose::from_matrix(p.matrix)?;
                if p.vehicle.car.two_wheel().is_none()
                    || input[..i].iter().flatten().any(|q| q.vehicle.id() == id)
                {
                    return Err(Error::ForeignSource);
                }
                if let Some(old)=self.slots.iter().flatten().find(|r|r.id==id) {
                    if p.vehicle.car.kind()!=sop_core::driving::VehicleKind::TwoWheel(old.bike.kind()){return Err(Error::ForeignSource);}
                    if p.vehicle.car.external_motion.is_none_or(|m| {
                        m.owner != epoch
                            || m.sequence != sequence
                            || m.wheel_count != 2
                            || !m.valid_wheels()
                    }) {
                        return Err(Error::ForeignSource);
                    }
                } else if p.vehicle.car.external_motion.is_some()
                    || p.vehicle.car.cycle_rider().is_none()
                {
                    return Err(Error::ForeignSource);
                }
                let _ = controls(&p.vehicle.car, p.intent)?;
            }
        }
        // A missing numeric key alone never authorizes destruction.
        for r in self.slots.iter().flatten() {
            if !input.iter().flatten().any(|p| p.vehicle.id() == r.id)
                && !retired.contains(&Some(r.id))
            {
                return Err(Error::ForeignSource);
            }
        }
        for slot in &mut self.slots {
            if slot.as_ref().is_some_and(|r| retired.contains(&Some(r.id))) {
                let r = slot.take().unwrap();
                backend.remove(Body {
                    body: r.bike.body(),
                    collider: r.bike.collider(),
                });
            }
        }
        for p in input.iter().flatten() {
            let id = p.vehicle.id();
            if self.contains(id) {
                continue;
            }
            let i = self
                .slots
                .iter()
                .position(Option::is_none)
                .ok_or(Error::Limit)?;
            let mut bike = Bike::insert_ridden(backend, &p.vehicle.car, p.matrix, sequence)?;
            let body = Body {
                body: bike.body(),
                collider: bike.collider(),
            };
            let pose = *backend.world.bodies[body.body].position();
            let c = &mut backend.world.colliders[body.collider];
            c.set_position(pose * *c.position_wrt_parent().ok_or(Error::Backend)?);
            backend.world.broad_phase.set_aabb(
                &backend.world.integration_parameters,
                body.collider,
                c.compute_aabb(),
            );
            if let Err(e) = bike.prepare_queries(backend) {
                backend.remove(body);
                return Err(e);
            }
            self.slots[i] = Some(Rider { id, bike });
        }
        Ok(())
    }
    pub fn update(
        &mut self,
        backend: &mut Backend,
        input: &Inputs<'_>,
        road: sop_core::vehicle::RoadConditions,
    ) -> Result<(), Error> {
        for r in self.slots.iter_mut().flatten() {
            let p = input
                .iter()
                .flatten()
                .find(|p| p.vehicle.id() == r.id)
                .ok_or(Error::ForeignSource)?;
            let ctl = controls(&p.vehicle.car, p.intent)?;
            let tires = r.bike.tire_targets(road, ctl.is_some())?;
            r.bike.update(
                backend,
                ctl,
                tires,
                p.vehicle.car.two_wheel().and_then(|s| s.tipped),
            )?;
        }
        Ok(())
    }
    pub fn publish(
        &mut self,
        backend: &Backend,
        input: &mut Inputs<'_>,
        epoch: u64,
    ) -> Result<(), Error> {
        for r in self.slots.iter_mut().flatten() {
            let p = input
                .iter_mut()
                .flatten()
                .find(|p| p.vehicle.id() == r.id)
                .ok_or(Error::ForeignSource)?;
            r.bike.publish(backend, epoch, &mut p.vehicle.car)?;
        }
        Ok(())
    }
}
/// Ordinary normalized pedals/steering. Speed error affects bounded drive/brake
/// forces through the existing controller; it never replaces solver velocity.
fn controls(car: &Car, intent: Option<MotionIntent>) -> Result<Option<Controls>, Error> {
    let Some(i) = intent else {
        return Ok(None);
    };
    if car.cycle_rider().is_none() {
        return Ok(None);
    }
    if !i
        .target
        .into_iter()
        .chain([i.heading, i.speed])
        .all(f64::is_finite)
        || i.speed < 0.
        || i.speed > car.vmax()
    {
        return Err(Error::Invalid);
    }
    let dx = i.target[0] - car.x;
    let dy = i.target[1] - car.y;
    let distance = dx.hypot(dy);
    let heading = if distance > 0.3 {
        dy.atan2(dx)
    } else {
        i.heading
    };
    let error = (heading - car.h).sin().atan2((heading - car.h).cos());
    let sop_core::driving::VehicleKind::TwoWheel(kind)=car.kind()else{return Err(Error::ForeignSource)};
    let profile=sop_core::two_wheel::profile(kind);
    let geometry=sop_world::models::cycles::wheel_geometry(kind);
    let ride = profile.ride();
    let wheelbase = geometry.front-geometry.rear;
    let limit = (wheelbase
        / profile.spec()
            .radius)
        .atan()
        .min((wheelbase * 9.81 * ride.lean.tan() / (car.speed().powi(2) + 1.)).atan());
    if !limit.is_finite() || limit <= 0. {
        return Err(Error::Invalid);
    }
    let steer = (2. * wheelbase * error.sin() / distance.max(1.5)).atan() / limit;
    Ok(Some(Controls {
        throttle: if i.speed > 0.05 { 1. } else { 0. },
        steer: steer.clamp(-1., 1.),
        cap: Some(i.speed),
        handbrake: i.speed <= 0.05,
        ..Default::default()
    }))
}
