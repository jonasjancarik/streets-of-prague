//! Retained Source Bike/Motos and player-admitted road profiles in the SAME world;
//! Source AI supplies intent, including the authentic scheduled Bus/Minibus.
//! No actor constructor, lease owner, second step, pose servo or velocity clamp.
use super::{owned::Controller, *};
use sop_core::{
    city_identity::CityActorId,
    driving::{Car, Controls},
    traffic::CityVehicle,
};

use super::driver::Intent;

// Car-count storage stays independent of global pedestrian identity slots.
// People/Walker/rail retain their separately admitted kinematic owners.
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
pub type PreparedInputs<'a> = Vec<Option<Prepared<'a>>>;
pub type Inputs<'a> = Vec<Option<Input<'a>>>;
pub fn empty_prepared<'a>()->PreparedInputs<'a>{std::iter::repeat_with(||None).take(CAPACITY).collect()}
pub fn empty_inputs<'a>()->Inputs<'a>{std::iter::repeat_with(||None).take(CAPACITY).collect()}
/// Exact cold body witness. Resource/IO retries cannot demand a readback from
/// a body whose first solve has not yet been admitted.
#[derive(Clone,Copy)]
pub(super) struct Birth { id:CityActorId,epoch:u64,sequence:u64,matrix:[[f64;4];4],pose:[f64;10],external:Option<(u64,u64)> }
impl Birth {
    pub fn new(id:CityActorId,c:&Car,matrix:[[f64;4];4],epoch:u64,sequence:u64)->Self{Self{id,epoch,sequence,matrix,external:c.external_motion.map(|m|(m.owner,m.sequence)),pose:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.pitch,c.roll,c.lean(),c.mass()]}}
    pub fn matches(self,id:CityActorId,c:&Car,matrix:[[f64;4];4],epoch:u64,sequence:u64)->bool{c.external_motion.map(|m|(m.owner,m.sequence))==self.external&&c.physical.is_none()&&self.id==id&&self.epoch==epoch&&self.sequence==sequence&&self.matrix==matrix&&self.pose==Self::new(id,c,matrix,epoch,sequence).pose}
}
pub(super) struct Rider {
    pub id: CityActorId,
    pub bike: Controller,
    pub birth:Option<Birth>,
}
pub(super) struct Riders {
    // Full bank prepaid once. Only the prefix through the last occupied
    // slot is visited. Holes retain their indices and first-free order.
    pub slots: Vec<Option<Rider>>,
}
impl Default for Riders {
    fn default() -> Self {
        Self {
            slots: Vec::with_capacity(CAPACITY),
        }
    }
}
impl Riders {
    pub(super) fn vacancy(&self) -> Option<usize> {
        self.slots.iter().position(Option::is_none)
            .or_else(|| (self.slots.len() < CAPACITY).then_some(self.slots.len()))
    }
    pub(super) fn install(&mut self, slot: usize, rider: Rider) {
        if slot == self.slots.len() {
            assert!(slot < CAPACITY && slot < self.slots.capacity());
            self.slots.push(Some(rider));
        } else {
            assert!(self.slots[slot].is_none());
            self.slots[slot] = Some(rider);
        }
    }
    fn trim_vacancies(&mut self) {
        while self.slots.last().is_some_and(Option::is_none) {
            self.slots.pop();
        }
    }
    pub fn contains(&self, id: CityActorId) -> bool {
        self.slots.iter().flatten().any(|r| r.id == id)
    }
    pub fn ids(&self) -> impl Iterator<Item = CityActorId> + '_ {
        self.slots.iter().flatten().map(|r| r.id)
    }
    pub fn bodies(&self) -> impl Iterator<Item = (CityActorId, Body)> + Clone + '_ {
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
    pub fn take(&mut self, id: CityActorId) -> Option<(Controller,Option<Birth>)> {
        let i = self
            .slots
            .iter()
            .position(|r| r.as_ref().is_some_and(|r| r.id == id))?;
        let rider=self.slots[i].take()?;
        self.trim_vacancies();
        Some((rider.bike,rider.birth))
    }
    pub fn prepare(
        &mut self,
        backend: &mut Backend,
        input: &PreparedInputs<'_>,
        epoch: u64,
        sequence: u64,
        retired: &[Option<CityActorId>],
    ) -> Result<(), Error> {
        if input.len()>CAPACITY{return Err(Error::Limit);}
        for (i, p) in input.iter().enumerate() {
            if let Some(p) = p {
                let id = p.vehicle.id();
                if matches!(p.intent,Some(Intent::Parked))&&!p.vehicle.source_parked_origin(){return Err(Error::ForeignSource);}
                RigidPose::from_matrix(p.matrix)?;
                super::hatch::police_mass::validate_source_mass(&p.vehicle.car,epoch,id)?;
                if !admitted_for(&p.vehicle.car,epoch,id)
                    || input[..i].iter().flatten().any(|q| q.vehicle.id() == id)
                {
                    return Err(Error::ForeignSource);
                }
                if let Some(old)=self.slots.iter().flatten().find(|r|r.id==id) {
                    if !old.bike.matches(&p.vehicle.car){return Err(Error::ForeignSource);}
                    if old.bike.legacy_import_pending() {
                        old.bike.validate_import_at(backend,&p.vehicle.car,p.matrix)?;
                    } else if let Some(birth)=old.birth{
                        if !birth.matches(id,&p.vehicle.car,p.matrix,epoch,sequence){return Err(Error::ForeignSource);}
                    } else if p.vehicle.car.external_motion.is_none_or(|m| {
                        m.owner != epoch
                            || m.sequence != sequence
                            || m.wheel_count != old.bike.wheel_count()
                            || !m.valid_wheels()
                    }) {
                        return Err(Error::ForeignSource);
                    }
                } else if p.vehicle.car.external_motion.is_some()&&!p.vehicle.car.stopped_external_matches(Some(id),epoch)&&!((matches!(p.intent,Some(Intent::Parked))||p.vehicle.pavement_import(epoch,sequence))&&p.vehicle.source_parked_readback(epoch,sequence))
                    || (p.vehicle.car.two_wheel().is_some() && p.vehicle.car.cycle_rider().is_none()&&!matches!(p.intent,Some(Intent::SourceLoose|Intent::Parked)))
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
        for slot in self.slots.iter_mut() {
            if slot.as_ref().is_some_and(|r| retired.contains(&Some(r.id))) {
                let r = slot.take().unwrap();
                backend.remove(Body {
                    body: r.bike.body(),
                    collider: r.bike.collider(),
                });
            }
        }
        self.trim_vacancies();
        for p in input.iter().flatten() {
            let id = p.vehicle.id();
            if self.contains(id) {
                continue;
            }
            let i = self.vacancy().ok_or(Error::Limit)?;
            let mut bike = if p.vehicle.car.requires_external_import(){Controller::insert_stopped(backend,&p.vehicle.car,p.matrix,epoch,Some(id),sequence)?}else if matches!(p.intent,Some(Intent::Parked))||p.vehicle.pavement_import(epoch,sequence){Controller::insert_source_parked(backend,p.vehicle,p.matrix,epoch,sequence)?}else if matches!(p.intent,Some(Intent::SourceLoose)){Controller::insert_source_loose(backend,&p.vehicle.car,p.matrix,sequence)?}else{Controller::insert_near(backend, &p.vehicle.car, p.matrix, sequence)?};
            let body = Body {
                body: bike.body(),
                collider: bike.collider(),
            };
            // The lane follower stores horizontal velocity. At a cold
            // handoff its supported model already follows the road plane.
            // Carry that tangent into the initial vertical velocity too:
            // a horizontal launch into a rising ramp reads as a landing.
            // A live chassis or stopped import has its own full velocity.
            let car = &p.vehicle.car;
            if matches!(p.intent, Some(Intent::Traffic(_))) && car.four_wheel().is_some()
                && car.physical.is_none() && car.external_motion.is_none()
            {
                let b = &mut backend.world.bodies[body.body];
                let normal = b.rotation() * rapier3d_f64::math::Vector::Y;
                if normal.y > 0.9 {
                    let mut velocity = b.linvel();
                    velocity.y += (normal.z * car.vy - normal.x * car.vx) / normal.y;
                    b.set_linvel(velocity, false);
                }
            }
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
            if p.vehicle.car.requires_external_import()&&p.vehicle.car.claim_external_stop(Some(id),epoch).is_err(){backend.remove(body);return Err(Error::ForeignSource);}
            let birth=(!bike.legacy_import_pending()).then(||Birth::new(id,&p.vehicle.car,p.matrix,epoch,sequence));
            self.install(i, Rider { id, bike, birth });
        }
        for p in input.iter().flatten(){let id=p.vehicle.id();let rider=self.slots.iter_mut().flatten().find(|r|r.id==id).ok_or(Error::ForeignSource)?;rider.bike.sync_source_mass(backend,&p.vehicle.car,epoch,id)?;}
        Ok(())
    }
    #[cfg(test)]
    pub fn update(
        &mut self,
        backend: &mut Backend,
        input: &mut Inputs<'_>,
        road: sop_core::vehicle::RoadConditions,
    ) -> Result<(), Error> {
        self.update_with_sources(backend,input,road,&[])
    }
    pub fn update_with_sources(
        &mut self,
        backend: &mut Backend,
        input: &mut Inputs<'_>,
        road: sop_core::vehicle::RoadConditions,
        chunks:&[super::Chunk],
    ) -> Result<(), Error> {
        for r in self.slots.iter_mut().flatten() {
            let p = input
                .iter_mut()
                .flatten()
                .find(|p| p.vehicle.id() == r.id)
                .ok_or(Error::ForeignSource)?;
            if !backend.second_half() { r.bike.commit_import(backend,&mut p.vehicle.car)?; }
            let ctl = controls(&p.vehicle.car, p.intent)?;
            let tires = r.bike.tire_targets(&p.vehicle.car,road, ctl.is_some())?;
            match (&mut r.bike, p.intent) {
                (Controller::FourWheel(hatch), Some(Intent::Parked)) => {
                    hatch.update_parked(backend, tires, &p.vehicle.car, chunks)?;
                }
                (Controller::FourWheel(hatch), None) if p.vehicle.crashed_driver() => {
                    hatch.update_after_contact(backend, tires, &p.vehicle.car, chunks)?;
                }
                (bike, _) => bike.update(backend, ctl, tires, &p.vehicle.car, chunks)?,
            }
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
            p.vehicle.car.finish_external_stop(Some(r.id),epoch).map_err(|_|Error::ForeignSource)?;
            r.birth=None;
        }
        Ok(())
    }
}
/// Ordinary normalized pedals/steering. Speed error affects bounded drive/brake
/// forces through the existing controller; it never replaces solver velocity.
pub(super) fn controls(car: &Car, intent: Option<Intent>) -> Result<Option<Controls>, Error> {
    if car.burnt==Some(true)&&!live_burn_profile(car){return Err(Error::ForeignSource);}
    let i = match intent {None|Some(Intent::Parked)=>return Ok(None),Some(Intent::SourceLoose)=>{
        if car.two_wheel().is_none()||car.cycle_rider().is_some(){return Err(Error::ForeignSource);}
        return Ok(None);
    },Some(Intent::Police(controls))=>{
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
    // Signed Traffic speed is reserved for Source's genuine four-wheel retreat.
    // A cycle or foreign chassis must never interpret it as a new movement mode.
    if i.speed < 0. && car.four_wheel().is_none() {
        return Err(Error::Invalid);
    }
    if car.two_wheel().is_some() && car.cycle_rider().is_none() {
        return Ok(None);
    }
    let forward = car.vx * car.h.cos() + car.vy * car.h.sin();
    if !i
        .target
        .into_iter()
        .chain([i.heading, i.speed])
        .all(f64::is_finite)
        || i.speed < -1.2
        // A genuine post-contact overspeed may request deceleration. The
        // canonical controller still enforces vmax; this never sets velocity.
        || i.speed > car.vmax() && i.speed > forward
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
    if i.speed < 0. {
        // The Source clearance test supplies a bounded reverse request. The
        // existing controller engages its real reverse gear, brakes overshoot,
        // and publishes the same body's actual readback after the sole solve.
        let spec = car.four_wheel().ok_or(Error::ForeignSource)?.physical_spec;
        let acceleration = (i.speed - forward) / DT;
        let pedal = acceleration / if acceleration < 0. { spec.accel } else { spec.brake };
        return Ok(Some(Controls {
            throttle: pedal.clamp(-1., 1.),
            steer: steer.clamp(-1., 1.),
            ..Default::default()
        }));
    }
    // Source's requested speed already contains its acceleration/brake limit
    // for this actual readback. Translate that delta into the existing physical
    // pedals once; the player's soft cap would attenuate it a second time.
    let (accel, brake) = if let Some(c) = car.four_wheel() {
        (c.physical_spec.accel, c.physical_spec.brake)
    } else {
        let sop_core::driving::VehicleKind::TwoWheel(kind) = car.kind() else {
            return Err(Error::ForeignSource);
        };
        let spec = sop_core::two_wheel::profile(kind).spec();
        (spec.accel, spec.brake)
    };
    let mut acceleration = (i.speed - forward) / DT;
    // The target delta is a net acceleration. On an uphill start a loaded
    // truck can spend all of its requested 1.2 m/s² overcoming gravity.
    // Ask for the missing tractive effort through the same bounded pedal.
    if car.four_wheel().is_some() && i.speed > 0. && !i.braking && acceleration > 0. {
        acceleration += 9.81 * car.axes[0][2].max(0.);
    }
    let pedal = acceleration / if acceleration >= 0. { accel } else { brake };
    Ok(Some(Controls {
        throttle: pedal.clamp(-1., 1.),
        steer: steer.clamp(-1., 1.),
        handbrake: i.speed == 0.,
        ..Default::default()
    }))
}
pub fn four_wheel_profile(car:&Car)->bool{car.four_wheel().is_some()&&(live_burn_profile(car)||responder_profile(car)||sop_core::traffic::CityVehicle::supported_player_four_wheel(car)||sop_core::traffic::CityVehicle::supported_heavy_road_body(car)||sop_core::traffic::CityVehicle::supported_bus_body(car))}
pub fn admitted(car:&Car)->bool{
    four_wheel_profile(car)||(car.two_wheel().is_some()&&car.physical.is_none())
}
fn admitted_for(car:&Car,epoch:u64,id:CityActorId)->bool{
    if car.burnt==Some(true){u32::try_from(epoch).is_ok_and(|epoch|car.source_burn_matches(epoch,sop_core::fire::Key::City(id)))}else{admitted(car)}
}
pub(super) fn live_burn_profile(car:&Car)->bool{car.source_burn_owner().is_some()}

pub fn responder_profile(car:&Car)->bool{police_profile(car)||medical_profile(car)||fire_profile(car)}
pub(crate) fn medical_profile(car:&Car)->bool{sop_core::traffic::CityVehicle::supported_ambulance_body(car)||live_burn_profile(car)&&car.four_wheel().is_some_and(|c|c.class==sop_core::vehicle::FourWheelClass::Ambulance)}
pub(crate) fn fire_profile(car:&Car)->bool{sop_core::traffic::CityVehicle::supported_fire_body(car)||live_burn_profile(car)&&car.four_wheel().is_some_and(|c|c.class==sop_core::vehicle::FourWheelClass::Fire)}

/// Exact Source police profiles only; player/Bus admission is unchanged.
pub fn police_profile(car:&Car)->bool {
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
    fn hill_start_uses_the_pedal_without_releasing_a_hold_or_changing_reverse() {
        use sop_core::{traffic::MotionIntent, vehicle::{FourWheelClass, profile}};
        let mut car = Car::from_profile(profile(FourWheelClass::Sedan, None).unwrap(), 0., 0., 0.).unwrap();
        let pedal = |car: &Car, speed, braking| {
            controls(car, Some(Intent::Traffic(MotionIntent {
                target: [12., 0.], heading: 0., speed, braking,
            }))).unwrap().unwrap()
        };
        let request = 1.2 * DT;
        let level = pedal(&car, request, false).throttle;
        let reverse = pedal(&car, -request, false).throttle;
        let (s, c) = 0.1_f64.sin_cos();
        car.axes[0] = [c, 0., s];
        car.axes[2] = [-s, 0., c];
        let uphill = pedal(&car, request, false).throttle;
        assert!(uphill > level && uphill <= 1.);
        assert_eq!(pedal(&car, request, true).throttle, level);
        assert_eq!(pedal(&car, -request, false).throttle, reverse);
        assert_eq!(pedal(&car, 0., false).throttle, 0.);
        assert!(pedal(&car, 0., false).handbrake);
        car.axes[0] = [c, 0., -s];
        car.axes[2] = [s, 0., c];
        assert_eq!(pedal(&car, request, false).throttle, level);
    }
    #[test]
    fn captured_finite_sedan_moto_pair_keeps_both_masses_and_same_body_after_ejection(){
        finite_road_moto_pair(sop_core::vehicle::FourWheelClass::Sedan,None);
    }
    #[test]
    fn actual_hatch_finite_contact_retains_body_mass_and_ejected_peer(){for name in [None,Some("Schade|Vima|1.2"),Some("Dalmaji|Kuro|1.6 D")]{finite_road_moto_pair(sop_core::vehicle::FourWheelClass::Hatch,name);}}
    #[test]
    fn canonical_bus_minibus_share_finite_mass_contact_and_ejection_path(){
        // Existing primitive contact setup, with both genuine service profiles.
        // This is not a recorded Bus/Minibus trajectory or a second corpus.
        for class in [sop_core::vehicle::FourWheelClass::Bus,sop_core::vehicle::FourWheelClass::Minibus]{
            let mut car=Car::from_profile(sop_core::vehicle::profile(class,None).unwrap(),0.,0.,0.).unwrap();
            let intent=|speed|Some(Intent::Traffic(sop_core::traffic::MotionIntent{target:[10.,0.],heading:0.,speed,braking:false}));
            let first=controls(&car,intent(1.2*DT)).unwrap().unwrap();
            assert!(first.throttle>0.&&!first.handbrake&&first.cap.is_none(),"positive Source acceleration must release the stop brake");
            let reverse=controls(&car,intent(-1.2)).unwrap().unwrap();
            assert!(reverse.throttle<0.&&!reverse.handbrake&&reverse.cap.is_none(),"genuine four-wheel retreat uses the existing reverse gear, including service bodies");
            car.vx=30.;let before=(car.x,car.vx,car.damage);
            let brake=controls(&car,intent(30.-9.*DT)).unwrap().unwrap();
            assert!(brake.throttle<0.&&brake.cap.is_none());assert_eq!((car.x,car.vx,car.damage),before,"post-contact overspeed is braked through pedals, never clamped");
            finite_road_moto_pair(class,None);
        }
    }
    fn finite_road_moto_pair(class:sop_core::vehicle::FourWheelClass,name:Option<&str>){
        use sop_core::{city_identity::CityIds,network::{GraphBudget,GraphLimits},support::Support,vehicle};
        use rapier3d_f64::{prelude::ColliderBuilder,math::Vector};
        let graph=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&graph,4).unwrap();
        let car=Car::from_profile(vehicle::profile(class,name).unwrap(),-4365.344428791128,2333.5966250844263,0.2625).unwrap();
        let paint=if matches!(class,sop_core::vehicle::FourWheelClass::Bus|sop_core::vehicle::FourWheelClass::Minibus){CityVehicle::SOURCE_BUS_PAINT}else{"#123456"};
        let mut sedan=CityVehicle::from_restored_four_wheel(&graph,&ids,car,Support::default(),paint).unwrap();
        let car=Car::from_two_wheel(sop_core::two_wheel::Kind::Moto,-4367.114052558466,2335.566699666949,-1.4664054016347992).unwrap();
        let mut moto=CityVehicle::from_restored_cycle(&graph,&ids,car,Support::default(),"#123456").unwrap();moto.car.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();
        sedan.car.vx= -5.042222050720968;sedan.car.vy=27.005093989191813;moto.car.vx=0.16432528072982677;moto.car.vy= -1.5684115901058249;
        let mut backend=Backend::new();let floor=backend.insert_static(ColliderBuilder::cuboid(200.,0.1,200.).translation(Vector::new(-4365.,-0.1,-2335.)).build());let aabb=backend.world.colliders[floor].compute_aabb();backend.world.broad_phase.set_aabb(&backend.world.integration_parameters,floor,aabb);
        let mut riders=Riders::default();let matrix=|v:&CityVehicle|sop_core::presentation::car_transform(&v.car,&v.support,&Flat).unwrap().render_matrix_f64().to_cols_array_2d();
        let mut saw_contact=false;let mut handles=None;let mut max_moto:f64=0.;
        for step in 0..8 {
            let sm=matrix(&sedan);let mm=matrix(&moto);let mut prepared=empty_prepared();prepared[0]=Some(Prepared{vehicle:&sedan,matrix:sm,intent:None});prepared[1]=Some(Prepared{vehicle:&moto,matrix:mm,intent:None});
            riders.prepare(&mut backend,&prepared,2,step,&[]).unwrap();
            let sh=riders.slots.iter().flatten().find(|r|r.id==sedan.id()).unwrap().bike.body();let mh=riders.slots.iter().flatten().find(|r|r.id==moto.id()).unwrap().bike.body();
            if let Some(old)=handles{assert_eq!((sh,mh),old);}handles=Some((sh,mh));assert_eq!(backend.world.bodies[mh].mass(),260.);assert_eq!(backend.world.bodies[sh].mass(),sedan.car.mass());
            let mc=riders.slots.iter().flatten().find(|r|r.id==moto.id()).unwrap().bike.collider();
            let mut input=empty_inputs();input[0]=Some(Input{vehicle:&mut sedan,matrix:sm,intent:None});input[1]=Some(Input{vehicle:&mut moto,matrix:mm,intent:None});riders.update(&mut backend,&mut input,Default::default()).unwrap();backend.step();
            saw_contact|=backend.world.contact_pairs_with(mc).any(|p|p.collider1!=floor&&p.collider2!=floor&&p.has_any_active_contact());riders.publish(&backend,&mut input,2).unwrap();
            max_moto=max_moto.max(moto.car.speed());assert!(moto.car.speed()<60.,"same finite pair must not receive the old106m/s kinematic relay");
            if step==0{moto.car.leave_cycle().unwrap();moto.car.tip_cycle(1.,0.).unwrap();}
        }
        // A temporary takeover cannot compact or reorder surviving bodies.
        assert_eq!(riders.slots.len(),2);
        let bank=riders.slots.as_ptr();
        let (bike,birth)=riders.take(sedan.id()).unwrap();
        assert_eq!(riders.vacancy(),Some(0));
        assert_eq!(riders.slots[1].as_ref().unwrap().bike.body(),handles.unwrap().1);
        riders.install(0,Rider{id:sedan.id(),bike,birth});
        assert_eq!(riders.ids().collect::<Vec<_>>(),[sedan.id(),moto.id()]);
        assert_eq!(riders.take(moto.id()).unwrap().0.body(),handles.unwrap().1);
        assert_eq!(riders.slots.len(),1);
        assert_eq!(riders.take(sedan.id()).unwrap().0.body(),handles.unwrap().0);
        assert!(riders.slots.is_empty());
        assert_eq!(riders.slots.capacity(), CAPACITY);
        assert_eq!(riders.slots.as_ptr(),bank);
        assert!(saw_contact);assert!(moto.car.cycle_rider().is_none());assert!(moto.car.two_wheel().unwrap().tipped.is_some());assert!(ids.is_live(moto.id()));
        eprintln!("captured finite pair: Moto maxspeed={max_moto}; body retained through same Source ejection");
    }
    #[test]
    fn sedan_admission_never_erases_a_live_legacy_solver(){
        let mut car=Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Sedan,None).unwrap(),0.,0.,0.).unwrap();
        car.physical=Some(Box::new(sop_core::physical::Physics::new(&mut car,&Flat).unwrap()));
        let original=std::ptr::from_ref(car.physical.as_deref().unwrap());
        let mut backend=Backend::new();assert!(admitted(&car));
        let frame=car.physical.as_ref().unwrap().handoff(&car).unwrap();
        let matrix=sop_core::presentation::Transform{origin:frame.origin,axes:frame.axes}.render_matrix_f64().to_cols_array_2d();
        let mut wrong=matrix;wrong[3][0]+=10.;
        assert!(matches!(Controller::insert_near(&mut backend,&car,wrong,0),Err(Error::ForeignSource)));
        assert_eq!(std::ptr::from_ref(car.physical.as_deref().unwrap()),original);
        assert_eq!(backend.world.bodies.len(),0);assert_eq!(backend.world.colliders.len(),0);
        let candidate=Controller::insert_near(&mut backend,&car,matrix,0).unwrap();
        assert!(candidate.legacy_import_pending());candidate.validate_import_at(&backend,&car,matrix).unwrap();
        assert!(candidate.validate_import_at(&backend,&car,wrong).is_err());
        car.vx+=0.1;assert!(candidate.validate_import(&backend,&car).is_err());car.vx-=0.1;
        candidate.validate_import_at(&backend,&car,matrix).unwrap();
        // Cancellation removes only the unstepped replacement. The Source
        // owner was never cleared, moved or advanced by its preparation.
        backend.remove(Body{body:candidate.body(),collider:candidate.collider()});
        assert_eq!(std::ptr::from_ref(car.physical.as_deref().unwrap()),original);
        assert!(car.external_motion.is_none());assert_eq!(backend.world.bodies.len(),0);assert_eq!(backend.world.colliders.len(),0);
    }
}
