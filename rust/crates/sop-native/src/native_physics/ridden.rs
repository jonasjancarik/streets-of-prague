//! Retained Source Bike/Motos and player-admitted road profiles in the SAME world;
//! Source AI supplies intent. Bus admission remains the separate owned-only path.
//! No actor constructor, lease owner, second step, pose servo or velocity clamp.
use super::{owned::Controller, *};
use sop_core::{
    city_identity::CityActorId,
    driving::{Car, Controls},
    traffic::CityVehicle,
};

use super::driver::Intent;

// Only the Source32 road +16 police slots can own vehicle controllers.
// The17 people and Walker retain their existing proxy/person slots separately.
pub const CAPACITY: usize = actors::contact_capacity::CARS;
/// Genuine mutable leases borrowed once across the sole Scene step. Fields are
/// native-only; the test API never supplies an actor ID, pose or intent here.
pub struct Input<'a> {
    pub vehicle: &'a mut CityVehicle,
    pub matrix: [[f64; 4]; 4],
    pub intent: Option<Intent>,
}
pub struct Prepared<'a> {
    pub vehicle: &'a CityVehicle,
    pub matrix: [[f64; 4]; 4],
    pub intent: Option<Intent>,
}
pub type PreparedInputs<'a> = [Option<Prepared<'a>>; CAPACITY];
pub type Inputs<'a> = [Option<Input<'a>>; CAPACITY];
pub(super) struct Rider {
    pub id: CityActorId,
    pub bike: Controller,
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
    pub fn take(&mut self, id: CityActorId) -> Option<Controller> {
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
                if !admitted_for(&p.vehicle.car,epoch,id)
                    || input[..i].iter().flatten().any(|q| q.vehicle.id() == id)
                {
                    return Err(Error::ForeignSource);
                }
                if let Some(old)=self.slots.iter().flatten().find(|r|r.id==id) {
                    if !old.bike.matches(&p.vehicle.car){return Err(Error::ForeignSource);}
                    if old.bike.legacy_import_pending() {
                        old.bike.validate_import(backend,&p.vehicle.car)?;
                    } else if p.vehicle.car.external_motion.is_none_or(|m| {
                        m.owner != epoch
                            || m.sequence != sequence
                            || m.wheel_count != old.bike.wheel_count()
                            || !m.valid_wheels()
                    }) {
                        return Err(Error::ForeignSource);
                    }
                } else if p.vehicle.car.external_motion.is_some()
                    || (p.vehicle.car.two_wheel().is_some() && p.vehicle.car.cycle_rider().is_none())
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
            let mut bike = Controller::insert_near(backend, &p.vehicle.car, p.matrix, sequence)?;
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
        input: &mut Inputs<'_>,
        road: sop_core::vehicle::RoadConditions,
    ) -> Result<(), Error> {
        for r in self.slots.iter_mut().flatten() {
            let p = input
                .iter_mut()
                .flatten()
                .find(|p| p.vehicle.id() == r.id)
                .ok_or(Error::ForeignSource)?;
            r.bike.commit_import(backend,&mut p.vehicle.car)?;
            let ctl = controls(&p.vehicle.car, p.intent)?;
            let tires = r.bike.tire_targets(road, ctl.is_some())?;
            r.bike.update(
                backend,
                ctl,
                tires,
                &p.vehicle.car,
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
pub(super) fn controls(car: &Car, intent: Option<Intent>) -> Result<Option<Controls>, Error> {
    if car.burnt==Some(true)&&!live_burn_profile(car){return Err(Error::ForeignSource);}
    let i = match intent {None=>return Ok(None),Some(Intent::Police(controls))=>{
        if !police_profile(car){return Err(Error::ForeignSource);}
        if controls.is_some_and(|c|![c.throttle,c.steer].into_iter().chain(c.cap).chain(c.aim.into_iter().flat_map(|a|[a.h,a.mag])).all(f64::is_finite)){return Err(Error::Invalid);}
        return Ok(controls);
    },Some(Intent::Medical(controls))=>{
        if !medical_profile(car){return Err(Error::ForeignSource);}
        if controls.is_some_and(|c|![c.throttle,c.steer].into_iter().chain(c.cap).chain(c.aim.into_iter().flat_map(|a|[a.h,a.mag])).all(f64::is_finite)){return Err(Error::Invalid);}
        return Ok(controls);
    },Some(Intent::Fire(controls))=>{
        if !fire_profile(car){return Err(Error::ForeignSource);}
        if controls.is_some_and(|c|![c.throttle,c.steer].into_iter().chain(c.cap).chain(c.aim.into_iter().flat_map(|a|[a.h,a.mag])).all(f64::is_finite)){return Err(Error::Invalid);}
        return Ok(controls);
    },Some(Intent::Traffic(i))=>i};
    if car.two_wheel().is_some() && car.cycle_rider().is_none() {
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
    let (wheelbase,limit)=if let Some(c)=car.four_wheel(){
        let wb=c.axles.front-c.axles.rear;
        (wb,(wb/c.physical_spec.radius).atan().min(0.065+(wb*12./(car.speed().powi(2)+1.)).atan()))
    }else{
        let sop_core::driving::VehicleKind::TwoWheel(kind)=car.kind()else{return Err(Error::ForeignSource)};
        let profile=sop_core::two_wheel::profile(kind);
        let geometry=sop_world::models::cycles::wheel_geometry(kind);
        let wb=geometry.front-geometry.rear;
        (wb,(wb/profile.spec().radius).atan().min((wb*9.81*profile.ride().lean.tan()/(car.speed().powi(2)+1.)).atan()))
    };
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
pub(crate) fn admitted(car:&Car)->bool{
    live_burn_profile(car)||responder_profile(car) || (car.physical.is_none() && match car.kind(){
        sop_core::driving::VehicleKind::TwoWheel(_)=>true,
        sop_core::driving::VehicleKind::FourWheel(_)=>sop_core::traffic::CityVehicle::supported_player_four_wheel(car),
    })
}
fn admitted_for(car:&Car,epoch:u64,id:CityActorId)->bool{
    if car.burnt==Some(true){u32::try_from(epoch).is_ok_and(|epoch|car.source_burn_matches(epoch,sop_core::fire::Key::City(id)))}else{admitted(car)}
}
pub(super) fn live_burn_profile(car:&Car)->bool{car.source_burn_owner().is_some()}

pub(crate) fn responder_profile(car:&Car)->bool{police_profile(car)||medical_profile(car)||fire_profile(car)}
pub(crate) fn medical_profile(car:&Car)->bool{sop_core::traffic::CityVehicle::supported_ambulance_body(car)||live_burn_profile(car)&&car.four_wheel().is_some_and(|c|c.class==sop_core::vehicle::FourWheelClass::Ambulance)}
pub(crate) fn fire_profile(car:&Car)->bool{sop_core::traffic::CityVehicle::supported_fire_body(car)||live_burn_profile(car)&&car.four_wheel().is_some_and(|c|c.class==sop_core::vehicle::FourWheelClass::Fire)}

/// Exact Source police profiles only; player/Bus admission is unchanged.
pub(crate) fn police_profile(car:&Car)->bool {
    (car.burnt!=Some(true)||live_burn_profile(car))&&car.four_wheel().is_some_and(|c|c.class==sop_core::vehicle::FourWheelClass::Police&&c.variant.is_none()
        &&matches!(c.body_style,sop_core::vehicle::BodyStyle::Default|sop_core::vehicle::BodyStyle::PoliceCity))&&sop_core::vehicle::matches_car(car)
}

#[cfg(test)]
mod tests{
    use super::*;
    struct Flat;
    impl sop_core::play::Ground for Flat{
        fn height(&self,_:f64,_:f64)->f64{0.}
        fn solid(&self,_:f64,_:f64)->bool{false}
    }
    #[test]
    fn sedan_admission_never_erases_a_live_legacy_solver(){
        let mut car=Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Sedan,None).unwrap(),0.,0.,0.).unwrap();
        car.physical=Some(Box::new(sop_core::physical::Physics::new(&mut car,&Flat).unwrap()));
        let original=std::ptr::from_ref(car.physical.as_deref().unwrap());
        let mut backend=Backend::new();assert!(!admitted(&car));
        assert!(matches!(Controller::insert_near(&mut backend,&car,glam::DMat4::IDENTITY.to_cols_array_2d(),0),Err(Error::ForeignSource)));
        assert_eq!(std::ptr::from_ref(car.physical.as_deref().unwrap()),original);
        assert_eq!(backend.world.bodies.len(),0);assert_eq!(backend.world.colliders.len(),0);
    }
}
