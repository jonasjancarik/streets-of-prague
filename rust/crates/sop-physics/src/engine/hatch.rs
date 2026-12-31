//! R2 Original Hatch and Source-admitted road cars. Updates never step the Scene.
//! Map/render coordinates are [east,up,-north]; model +X forward,+Y up.
use super::{Error, backend::Backend, raycast_vehicle::*};
use rapier3d_f64::{
    control::WheelTuning,
    math::{Pose, Rotation, Vector},
};
use sop_core::{
    driving::{Car, Controls, ExternalMotion},
    vehicle::{Drive, FourWheelClass},
};

#[path="skid.rs"]
mod skid;
#[path="police_handoff.rs"]
mod police_handoff;
#[path="police_mass.rs"]pub(super) mod police_mass;
/// The loose chassis still knows who is pressing which brake. Only a
/// confirmed driver may use the service pedal after a contact.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hold {
    Free,
    Parked,
    Seated,
}

pub struct Hatch {
    class: FourWheelClass,
    reference_up: f64,
    importing: bool,
    vehicle: RaycastVehicle,
    spec: sop_core::vehicle::PhysicalSpec,
    tires: super::tires::Tires,
    wheel_damage:Option<super::wheel_damage::Cache>,
    axles: sop_core::vehicle::Axles,
    mass: f64,
    base_props:rapier3d_f64::prelude::MassProperties,
    neutral: [f64; 4],
    prepared: bool,
    had_ground: bool,
    landing: Option<sop_core::physical::Landing>,
    steer: f64,
    pedal: f64,
    gear: f64,
    reverse_wait: f64,
    braking: bool,
    contact_driver_ticks: u8,
    rear_lock:f64,
    skid:[f64;2],
    sequence: u64,
    pub(super) tipped_still:f64,
}

struct Suspension {
    cg: Vector,
    inertia: Vector,
    ground_floor: f64,
    rest: f64,
    tuning: [WheelTuning; 4],
    neutral: [f64; 4],
}
fn mass_layout(spec: sop_core::vehicle::PhysicalSpec, axles: sop_core::vehicle::Axles, d: sop_core::vehicle::Dimensions) -> (Vector, f64, f64) {
    let tall = ((spec.height - 1.45) / 0.85).clamp(0., 1.);
    let share = match spec.drive {
        Drive::Fwd => 0.6,
        Drive::Rwd => 0.51,
        Drive::Awd => 0.55,
    };
    let cg = Vector::new(
        axles.rear + share * (axles.front - axles.rear),
        d.height * (0.36 + 0.06 * tall),
        0.,
    );
    (cg, tall, share)
}

/// Bound every chassis corner by translation of the mass centre plus
/// its rotational arc. ExternalMotion stores velocity at the model origin.
pub(super) fn corner_speed(car: &Car, matrix: glam::DMat4) -> Option<f64> {
    let (velocity, spin, radius) = corner_motion(car, matrix)?;
    Some(velocity.length() + spin * radius)
}

/// A standing-contact box expands along each world axis. For every time
/// in this tick the centre translates at most |v_i| * DT along axis i.
/// A point on the chassis moves relative to that centre by at most the
/// chord of the integrated angle, or the diameter after half a turn.
/// This also encloses intermediate orientations, not just the end pose.
pub(super) fn corner_axis_travel(car: &Car, matrix: glam::DMat4) -> Option<f64> {
    let (velocity, spin, radius) = corner_motion(car, matrix)?;
    if !velocity.is_finite() || !spin.is_finite() || !radius.is_finite() {
        return None;
    }
    let angle = (spin * super::DT).min(std::f64::consts::PI);
    Some(velocity.abs().max_element() * super::DT + 2. * radius * (angle * 0.5).sin())
}

fn corner_motion(car: &Car, matrix: glam::DMat4) -> Option<(glam::DVec3, f64, f64)> {
    let motion = car.external_motion?;
    let chassis = car.four_wheel()?;
    let d = car.dimensions();
    let (cg, _, _) = mass_layout(chassis.physical_spec, chassis.axles, d);
    let render = |[x,y,z]: [f64;3]| glam::DVec3::new(x,z,-y);
    let omega = render(motion.angular_velocity);
    let offset = matrix.transform_vector3(glam::DVec3::from_array(cg.to_array()));
    let velocity = render(motion.linear_velocity) + omega.cross(offset);
    let radius = glam::DVec3::new(
        d.length * 0.5 + cg.x.abs(),
        cg.y.abs().max((d.height - cg.y).abs()),
        d.width * 0.5 + cg.z.abs(),
    ).length();
    Some((velocity, omega.length(), radius))
}

fn suspension(spec: sop_core::vehicle::PhysicalSpec, axles: sop_core::vehicle::Axles, d: sop_core::vehicle::Dimensions) -> Result<Suspension, Error> {
    let mass = spec.mass;
    let (cg, tall, share) = mass_layout(spec, axles, d);
    let inertia = Vector::new(
        0.8 * mass * (d.width * d.width + d.height * d.height) / 12.,
        0.9 * mass * (d.length * d.length + d.width * d.width) / 12.,
        0.85 * mass * (d.length * d.length + d.height * d.height) / 12.,
    );
    let ground_floor = (d.height * 0.12).clamp(0.15, 0.26);
    // Source supplies the real per-axle mass shares, ride frequencies and
    // damping ratios. Rapier multiplies these coefficients by TOTAL mass.
    let travel = 0.08 + 0.04 * tall;
    let droop = 0.12 + 0.05 * tall;
    let rest = travel + droop;
    let tuning = std::array::from_fn(|i| {
        let load = if i < 2 { share / 2. } else { (1. - share) / 2. };
        let frequency = if i < 2 {
            1.35 + 0.3 * tall
        } else {
            1.5 + 0.35 * tall
        };
        let stiffness = load * (2. * std::f64::consts::PI * frequency).powi(2);
        let critical = 2. * (stiffness * load).sqrt();
        WheelTuning {
            suspension_stiffness: stiffness,
            suspension_compression: 0.28 * critical,
            suspension_damping: 0.5 * critical,
            max_suspension_travel: travel + droop,
            max_suspension_force: mass * 9.81 * load * 3.,
            friction_slip: spec.grip / 9.81,
            ..WheelTuning::default()
        }
    });
    // Unlike Source's preloaded spring, the public Rapier controller obtains
    // load through spring sag. Author hardpoints from the actual static load
    // so the neutral model origin and wheel centres are preserved. Rapier's
    // symmetric ray-travel clamp is an explicit native adaptation.
    let neutral = std::array::from_fn(|i| {
        rest - if i < 2 { share / 2. } else { (1. - share) / 2. } * 9.81
            / tuning[i].suspension_stiffness
    });
    if neutral.iter().any(|v| !v.is_finite() || *v <= 0.) {
        return Err(Error::Invalid);
    }
    Ok(Suspension { cg, inertia, ground_floor, rest, tuning, neutral })
}

#[path="taxi_refit.rs"]
mod taxi_refit;
enum Birth { Current, Parked, Returned(super::backend::Body) }
impl Hatch {
    pub(super) fn from_retired_deck(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],old:super::backend::Body)->Result<Self,Error>{
        let sequence=car.external_motion.ok_or(Error::ForeignSource)?.sequence;
        let class=car.four_wheel().ok_or(Error::ForeignSource)?.class;
        let mut h=Self::insert_class_policy(backend,car,matrix,class,false,Birth::Returned(old))?;
        h.sequence=sequence;
        Ok(h)
    }
    pub(super) fn query_aabb(&self, b: &Backend) -> Result<rapier3d_f64::parry::bounding_volume::Aabb, Error> {
        self.vehicle.query_aabb(&b.world).map_err(|_| Error::Backend)
    }
    /// Cold actual-profile preparation. No generic prototype test tuning.
    #[cfg(test)]
    pub(super) fn insert(
        backend: &mut Backend,
        car: &Car,
        matrix: [[f64; 4]; 4],
    ) -> Result<Self, Error> {
        Self::insert_at_scene_step(backend,car,matrix,0)
    }
    pub(super) fn insert_at_scene_step(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],sequence:u64)->Result<Self,Error>{
        let mut vehicle=Self::insert_class(backend,car,matrix,FourWheelClass::Hatch,false)?;
        vehicle.sequence=sequence;
        Ok(vehicle)
    }
    /// Same controller, only for exact profiles already admitted by the game.
    /// City lease/role and complete source support are the host's preflight.
    pub(super) fn insert_owned_four_wheel(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],sequence:u64)->Result<Self,Error>{
        Self::insert_source_four_wheel(backend,car,matrix,sequence)
    }
    pub(super) fn class(&self)->FourWheelClass{self.class}
    pub(super) fn observation(&self,backend:&Backend,epoch:u64)->serde_json::Value{
        self.vehicle.snapshot_after_step(&backend.world).map_or(serde_json::Value::Null,|s|{
            let q=glam::DQuat::from_array(s.pose.rotation.to_array());let t=glam::DVec3::from_array(s.pose.translation.to_array());
            let b=&backend.world.bodies[self.body()];let v=b.velocity_at_point(s.pose.translation);
            serde_json::json!({"owner":epoch,"sequence":self.sequence,"kind":self.class.body_key(),"wheel_count":s.wheel_count,"mass":b.mass(),"model":glam::DMat4::from_rotation_translation(q,t).to_cols_array_2d(),"linear_velocity":[v.x,-v.z,v.y],"angular_velocity":[s.angvel.x,-s.angvel.z,s.angvel.y],"wheel_rotation":s.wheels.map(|w|w.rotation),"wheel_steering":s.wheels.map(|w|w.steering),"wheel_contact":s.wheels.map(|w|w.in_contact),"suspension_length":s.wheels.map(|w|w.suspension_length),"sleeping":b.is_sleeping()})
        })
    }
    pub(super) fn matches(&self,car:&Car)->bool{
        car.four_wheel().is_some_and(|c|c.class==self.class&&c.physical_spec==self.spec&&c.axles==self.axles)
    }
    pub(super) fn stopped_reference_up(&self)->f64{self.reference_up}
    pub(super) fn restore_stopped_reference(&mut self,reference_up:f64)->Result<(),Error>{if !reference_up.is_finite()||!(0. ..=self.spec.height).contains(&reference_up){return Err(Error::ForeignSource);}self.reference_up=reference_up;Ok(())}
    pub(super) fn source_reference(&self,backend:&Backend)->rapier3d_f64::math::Vector{
        let b=&backend.world.bodies[self.body()];b.position().translation+b.rotation()*Vector::Y*self.reference_up
    }
    pub(super) fn insert_parked_snapshot(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],sequence:u64)->Result<Self,Error>{
        let class=car.four_wheel().ok_or(Error::ForeignSource)?.class;
        let mut h=Self::insert_class_policy(backend,car,matrix,class,false,Birth::Parked)?;h.sequence=sequence;
        if let Some(m)=car.external_motion{for (i,w) in h.vehicle.controller_mut().wheels_mut().iter_mut().enumerate(){w.rotation=m.wheel_rotation[i];w.steering=m.wheel_steering[i];}}
        if let Some(m)=car.external_motion{let b=&mut backend.world.bodies[h.body()];let w=Vector::new(m.angular_velocity[0],m.angular_velocity[2],-m.angular_velocity[1]);let velocity=Vector::new(m.linear_velocity[0],m.linear_velocity[2],-m.linear_velocity[1])+w.cross(b.center_of_mass()-b.position().translation);b.set_angvel(w,false);b.set_linvel(velocity,false);if m.sleeping{b.sleep();}}
        Ok(h)
    }
    pub(super) fn pending_landing(&self)->bool{self.landing.is_some()}
    fn insert_class(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],class:FourWheelClass,importing:bool)->Result<Self,Error>{
        Self::insert_class_policy(backend,car,matrix,class,importing,Birth::Current)
    }
    fn insert_class_policy(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],class:FourWheelClass,importing:bool,birth:Birth)->Result<Self,Error>{
        let c = car.four_wheel().ok_or(Error::Invalid)?;
        if c.class != class
            || (class==FourWheelClass::Van&&(c.variant.is_some()||!(sop_core::traffic::CityVehicle::supported_player_four_wheel(car)||sop_core::traffic::CityVehicle::supported_bus_body(car)||sop_core::traffic::CityVehicle::supported_heavy_road_body(car))))
            || car.external_motion.is_some()&&matches!(birth,Birth::Current)
            || (car.physical.is_some() && !importing)
        {
            return Err(Error::ForeignSource);
        }
        let spec = c.physical_spec;
        let axles = c.axles;
        let d = car.dimensions();
        let mass = spec.mass;
        let Suspension { cg, inertia, ground_floor, rest, tuning, neutral } = suspension(spec, axles, d)?;
        let m = glam::DMat4::from_cols_array_2d(&matrix);
        let (_, q, t) = m.to_scale_rotation_translation();
        let hardpoints_cs = std::array::from_fn(|i| {
            Vector::new(
                if i < 2 { axles.front } else { axles.rear },
                axles.radius + neutral[i],
                if i % 2 == 0 {
                    -axles.track / 2.
                } else {
                    axles.track / 2.
                },
            )
        });
        let tires = super::tires::Tires::new(&tuning)?;
        let config = VehicleConfig {
            wheel_count:4,
            half_extents: Vector::new(d.length / 2., (d.height - ground_floor) / 2., d.width / 2.),
            mass,
            collider_offset: Vector::new(0., (d.height + ground_floor) / 2., 0.),
            centre_of_mass: cg,
            inertia,
            initial_pose: Pose::from_parts(
                Vector::from_array(t.to_array()),
                Rotation::from_array(q.to_array()),
            ),
            hardpoints_cs,
            suspension_direction_cs: Vector::NEG_Y,
            axle_cs: Vector::Z,
            suspension_rest_length: rest,
            wheel_radius: axles.radius,
            tuning,
        };
        // Source ends PhysicalHandling in water. Validate the entire cold
        // four-wheel configuration before retiring its one live owner.
        if let Birth::Returned(old)=birth {
            config.validate().map_err(|_|Error::Invalid)?;
            backend.remove(old);
        }
        let vehicle =
            RaycastVehicle::insert(&mut backend.world, &config).map_err(|_| Error::Invalid)?;
        backend.world.colliders[vehicle.collider_handle()].user_data=super::bridge_opening::SOURCE_ORIGIN;
        let body = &mut backend.world.bodies[vehicle.chassis_handle()];
        if !matches!(birth,Birth::Returned(_)) {
        let omega = Vector::new(0., car.w, 0.);
        // Car velocities describe its model origin. Rapier linvel belongs to COM.
        body.set_linvel(
            Vector::new(car.vx, 0., -car.vy) + omega.cross(body.rotation() * cg),
            false,
        );
        body.set_angvel(omega, false);
        }
        let base_props=backend.world.colliders[vehicle.collider_handle()].mass_properties();
        Ok(Self {
            class,
            reference_up: 0.,
            importing,
            vehicle,
            spec,
            tires,
            wheel_damage:None,
            axles,
            mass,
            base_props,
            neutral,
            prepared: false,
            had_ground: false,
            landing: None,
            steer: car.steer,
            pedal: 0.,
            gear: 1.,
            reverse_wait: 0.,
            braking: false,
            contact_driver_ticks: 0,
            rear_lock:0.,skid:[0.;2],
            sequence: 0,
            tipped_still:0.,
        })
    }
    pub(super) fn queries_prepared(&self) -> bool {
        self.prepared
    }
    pub(super) fn prepare_queries(&mut self, backend: &mut Backend) -> Result<(), Error> {
        if !self.prepared {
            self.vehicle
                .prepare_scratch(&mut backend.world)
                .map_err(|_| Error::Backend)?;
            self.prepared = true;
        }
        Ok(())
    }
    pub(super) fn take_landing(&mut self) -> Option<sop_core::physical::Landing> {
        self.landing.take()
    }
    pub(super) fn body(&self) -> rapier3d_f64::dynamics::RigidBodyHandle {
        self.vehicle.chassis_handle()
    }
    pub(super) fn collider(&self) -> rapier3d_f64::geometry::ColliderHandle {
        self.vehicle.collider_handle()
    }
    pub(super) fn tire_targets(
        &self,
        road: sop_core::vehicle::RoadConditions,
        driven: bool,
    ) -> Result<super::tires::Targets, Error> {
        if self.vehicle.controller().wheels().len() != 4 {
            return Err(Error::Backend);
        }
        self.tires.targets(self.spec, road, driven)
    }
    pub(super) fn source_tire_targets(&self,car:&Car,road:sop_core::vehicle::RoadConditions,driven:bool)->Result<super::tires::Targets,Error>{
        let damage=super::wheel_damage::Cache::preview(self.wheel_damage,car)?;
        let mut target=self.tire_targets(road,driven)?;
        for (f,w) in target.friction_slip.iter_mut().zip(damage.wheels){*f*=w.grip;}
        Ok(target)
    }
    pub(super) fn tires_status(&self) -> serde_json::Value {
        let mut value=self.tires.status();
        value["source_wheel_damage"]=self.wheel_damage.map(|c|serde_json::json!({"version":c.version,"wheels":c.wheels})).unwrap_or(serde_json::Value::Null);value
    }
    pub(in super::super) fn validate_controls(controls:Option<Controls>)->Result<(),Error>{
        if ![
            controls.unwrap_or_default().throttle,
            controls.unwrap_or_default().steer,
        ]
        .into_iter()
        .all(f64::is_finite)
            || controls.and_then(|c| c.cap).is_some_and(|v| !v.is_finite())
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
    #[cfg(test)]
    pub(super) fn update(
        &mut self,
        backend: &mut Backend,
        controls: Option<Controls>,
        tires: super::tires::Targets,
        source:&Car,
    ) -> Result<(), Error> {
        self.update_with_sources(backend,controls,tires,source,&[])
    }
    pub(super) fn update_with_sources(
        &mut self,
        backend: &mut Backend,
        controls: Option<Controls>,
        tires: super::tires::Targets,
        source:&Car,
        chunks:&[super::Chunk],
    ) -> Result<(), Error> {
        self.wheel_step(backend, controls, tires, source, chunks, Hold::Free)
    }

    /// Keep a Source parking brake applied through physical promotion.
    /// The empty car still uses its unattended tyre/weather targets and
    /// the ordinary rear axle. It has neither a driver nor a brake lamp.
    pub(super) fn update_parked(
        &mut self,
        backend: &mut Backend,
        tires: super::tires::Targets,
        source: &Car,
        chunks: &[super::Chunk],
    ) -> Result<(), Error> {
        self.wheel_step(backend, None, tires, source, chunks, Hold::Parked)
    }

    /// The original driver remains in the cab after contact release.
    /// Hold a slow car immediately. Give the driver time to react to
    /// a moving impact before applying the same service brake.
    pub(super) fn update_after_contact(
        &mut self,
        backend: &mut Backend,
        tires: super::tires::Targets,
        source: &Car,
        chunks: &[super::Chunk],
    ) -> Result<(), Error> {
        self.wheel_step(backend, None, tires, source, chunks, Hold::Seated)
    }

    fn wheel_step(
        &mut self,
        backend: &mut Backend,
        controls: Option<Controls>,
        tires: super::tires::Targets,
        source: &Car,
        chunks: &[super::Chunk],
        hold: Hold,
    ) -> Result<(), Error> {
        let dt = backend.world.integration_parameters.dt;
        Self::validate_controls(controls)?;
        backend.world.colliders[self.collider()].user_data=super::bridge_opening::source_origin_tag(self.reference_up);
        let damage=super::wheel_damage::Cache::preview(self.wheel_damage,source)?;
        // Use the last accepted chassis state. Only the retained Rapier wheels
        // supply lateral impulses and contacts during the next world step.
        let mut tires = tires;
        let chassis = &backend.world.bodies[self.body()];
        let body_forward = chassis.rotation() * Vector::X;
        let horizontal = body_forward.x.hypot(body_forward.z);
        let direction = if horizontal > 0. {
            Vector::new(body_forward.x, 0., body_forward.z) / horizontal
        } else {
            Vector::ZERO
        };
        let signed_forward = chassis.linvel().dot(direction);
        let lateral = chassis.linvel().dot(Vector::Y.cross(direction));
        let grip = sop_core::physical::cornering_grip(self.class, signed_forward.abs());
        for side in &mut tires.side_friction_stiffness {
            *side *= grip;
        }
        if self.tires.apply(self.vehicle.controller_mut(), tires.for_solve(dt))? {
            backend.world.wake_up(self.body(), true);
        }
        let body = &backend.world.bodies[self.body()];
        let velocity = body.linvel();
        let omega = body.angvel();
        let com = body.center_of_mass();
        let forward = body.rotation() * Vector::X;
        let speed = body.linvel().dot(forward);
        let abs = speed.abs();
        let ctl = controls.unwrap_or(Controls { handbrake: hold == Hold::Parked, ..Default::default() });
        // At Olšanská a coasting truck took nearly 250 m to slow to
        // walking pace. Charge reaction once per city tick, never once
        // per wheel substep. The solver still owns the entire impulse.
        const REACTION: u8 = 45;
        let seated = hold == Hold::Seated && source.burnt != Some(true);
        if !seated {
            self.contact_driver_ticks = 0;
        } else if !backend.second_half() {
            self.contact_driver_ticks = self.contact_driver_ticks.saturating_add(1).min(REACTION);
        }
        let foot = seated && (velocity.length_squared() <= 1.5 * 1.5
            || self.contact_driver_ticks == REACTION);
        // Per-step driver commands never change the chassis identity used
        // by import, handoff, suspension and damage validation.
        let tune = tires.driver;
        let mut spec = self.spec;
        spec.radius *= tune.radius;
        spec.response *= tune.response;
        spec.accel *= tune.accel;
        spec.brake *= tune.brake;
        spec.drag *= tune.drag;
        spec.vmax *= tune.vmax;
        let wb = self.axles.front - self.axles.rear;
        self.steer = sop_core::physical::steering_step(
            spec, wb, [signed_forward, lateral], ctl.steer, self.steer, dt,
        );
        let input = ctl.throttle.clamp(-1., 1.);
        let direction = input.signum();
        // Gear selection is a city-tick decision, even with two wheel solves.
        if !backend.second_half() {
            if input != 0. && direction != self.gear && abs < 0.25 && !ctl.handbrake {
                self.reverse_wait += FIXED_DT;
                if self.reverse_wait >= 0.2 {
                    self.gear = direction;
                    self.pedal = 0.;
                }
            } else {
                self.reverse_wait = 0.;
            }
        }
        let brake = if foot {
            0.6
        } else if input != 0. && (direction != self.gear || input * speed < -0.25) {
            input.abs()
        } else {
            0.
        };
        let gas = if brake > 0. {
            0.
        } else {
            input
                * if input > 0. {
                    ctl.cap.map_or(1., |cap| ((cap - speed) / 2.).clamp(0., 1.))
                } else {
                    1.
                }
        };
        if controls.is_none() {
            // Residual engine force would override the parking brake in Rapier.
            self.pedal = 0.;
        } else {
            self.pedal +=
                (gas - self.pedal) * (1. - (-(if gas != 0. { 9. } else { 22. }) * dt).exp());
        }
        let reverse = self.gear < 0.;
        let max = if reverse {
            (spec.vmax * spec.reverse).min(10.)
        } else {
            spec.vmax
        };
        let pull = if brake > 0. { 0. } else { self.pedal }
            * spec.accel
            * if reverse { 0.31 } else { 0.7 }
            / (1. + abs / if reverse { 7. } else { 19. })
            * (1. - (abs / max).powi(4)).max(0.)
            * self.mass;
        let over = ctl.cap.map_or(0., |cap| (speed - cap).max(0.));
        self.braking = foot || (controls.is_some() && (brake > 0. || ctl.handbrake || over > 0.));
        let braking = self.mass * (brake * spec.brake * 0.62).max((over * 2.).min(3.));
        // Match the unattended 5 m/s² stop in car.ts through the tyre contacts.
        let engine = self.mass * if controls.is_none() {
            5.
        } else {
            (1. - self.pedal.abs()) * spec.drag * 0.65
        };
        let front = match spec.drive {
            Drive::Fwd => 1.,
            Drive::Rwd => 0.,
            Drive::Awd => 0.48,
        };
        // The controller resolves suspension and traction together. Limit
        // demand with the last completed ray loads, never a second contact solve.
        let front_share = match spec.drive {
            Drive::Fwd => 0.6,
            Drive::Rwd => 0.51,
            Drive::Awd => 0.55,
        };
        let tyre_grip = (1.02 * spec.grip * tune.grip / 8.5).clamp(0.85, 1.1);
        let command = VehicleCommand {
            steering: std::array::from_fn(|i|if i<2{self.steer+damage.wheels[i].toe}else{damage.wheels[i].toe}),
            engine_force: std::array::from_fn(|i| {
                // Rapier chooses engine_force INSTEAD OF brake when nonzero.
                // Logical pedal smoothing stays intact; the real rear handbrake
                // must still reach its wheels, including the RWD Van axle.
                if ctl.handbrake && i >= 2 {0.}else{
                    let demand = pull * if i < 2 { front / 2. } else { (1. - front) / 2. };
                    let share = if i < 2 { front_share } else { 1. - front_share };
                    let static_load = self.mass * 9.81 * share * 0.5;
                    let wheel = &self.vehicle.controller().wheels()[i];
                    let load = wheel.wheel_suspension_force.min(wheel.max_suspension_force)
                        .clamp(0., 3.5 * static_load);
                    let peak = tyre_grip * damage.wheels[i].grip * tires.multiplier
                        * (1. - 0.05 * (load / static_load - 1.)).clamp(0.88, 1.04) * load;
                    sop_core::physical::traction_control(demand, peak, tires.multiplier)
                }
            }),
            brake: std::array::from_fn(|i| {
                ((braking + engine) / 4.
                    + if ctl.handbrake && i >= 2 {
                        self.mass * spec.brake / 2.
                    } else {
                        0.
                    })
                    * dt
            }),
        };
        let origin=self.source_reference(backend).to_array();
        let bounds=self.vehicle.source_ray_bounds(&backend.world);
        let hooks=super::bridge_opening::Hooks{chunks};
        self.vehicle
            .update_before_step_filtered(&mut backend.world, dt, &command,&|h,c|hooks.wheel(origin,bounds,h,c))
            .map_err(|_| Error::Backend)?;
        super::wheel_damage::scrub(&mut self.vehicle,&mut backend.world,damage.wheels,self.mass,if self.spec.drive==Drive::Fwd{0.6}else if self.spec.drive==Drive::Rwd{0.51}else{0.55})?;
        self.sample_skid(skid::Inputs{velocity,omega,com,speed:abs,brake,handbrake:ctl.handbrake,
            pull,braking,engine,driven_front:front,road:tires.multiplier},damage.wheels,dt);
        self.wheel_damage=Some(damage);
        if !backend.second_half() { self.landing = None; }
        let wheels = self.vehicle.controller().wheels();
        let ground = wheels.iter().any(|w| w.raycast_info().is_in_contact);
        if !self.had_ground && ground {
            for w in wheels {
                let hit = w.raycast_info();
                if hit.is_in_contact {
                    let speed = -(velocity + omega.cross(hit.contact_point_ws - com))
                        .dot(hit.contact_normal_ws);
                    if speed > 0.8 && self.landing.is_none_or(|old| speed > old.speed) {
                        self.landing = Some(sop_core::physical::Landing {
                            speed,
                            x: hit.contact_point_ws.x,
                            y: -hit.contact_point_ws.z,
                        });
                    }
                }
            }
        }
        self.had_ground = ground;
        Ok(())
    }
    pub(super) fn publish(
        &mut self,
        backend: &Backend,
        epoch: u64,
        car: &mut Car,
    ) -> Result<(), Error> {
        self.readback(backend,epoch,car,true)
    }
    /// Once-only Source effects occur after the actual solver step. Refresh
    /// that same readback without inventing another fixed-step sequence.
    pub(super) fn refresh_source_effect(&mut self,backend:&Backend,epoch:u64,car:&mut Car)->Result<(),Error>{
        self.readback(backend,epoch,car,false)
    }
    fn readback(&mut self,backend:&Backend,epoch:u64,car:&mut Car,advance:bool)->Result<(),Error>{
        let s = self
            .vehicle
            .snapshot_after_step(&backend.world)
            .map_err(|_| Error::Backend)?;
        let q = glam::DQuat::from_array(s.pose.rotation.to_array());
        let t = glam::DVec3::from_array(s.pose.translation.to_array());
        let m = glam::DMat4::from_rotation_translation(q, t);
        let map = |v: glam::DVec4| [v.x, -v.z, v.y];
        let pose = sop_core::presentation::Transform {
            origin: map(m.w_axis),
            axes: [map(m.x_axis), map(-m.z_axis), map(m.y_axis)],
        };
        let body = &backend.world.bodies[self.body()];
        let v = body.velocity_at_point(s.pose.translation);
        if !m.is_finite() || !v.is_finite() {
            return Err(Error::Backend);
        }
        if advance{
            self.sequence = self.sequence.checked_add(1).ok_or(Error::Limit)?;
            // physicalHandling.ts advances still exactly once per real step,
            // never on a deferred effect refresh or a render readback.
            self.tipped_still=if pose.axes[2][2]<0.5 && v.length()<0.35 && s.angvel.length()<0.35 {
                self.tipped_still+super::DT
            }else{0.};
        }
        if car.physical.is_some() || self.importing { return Err(Error::ForeignSource); }
        car.origin = pose.origin;
        car.axes = pose.axes;
        let reference=t+q*glam::DVec3::Y*self.reference_up;
        let reference_velocity=body.velocity_at_point(Vector::from_array(reference.to_array()));
        car.x = reference.x;
        car.y = -reference.z;
        let f = q * glam::DVec3::X;
        if f.x.hypot(f.z) > 0.15 {
            car.h = (-f.z).atan2(f.x);
        }
        car.vx = reference_velocity.x;
        car.vy = -reference_velocity.z;
        car.w = s.angvel.y;
        car.steer = self.steer;
        car.braking = self.braking;
        [car.skid_front,car.skid_back] = self.skid;
        car.pitch = f.y.atan2(f.x.hypot(f.z));
        car.roll = pose.axes[1][2].atan2(pose.axes[2][2]);
        car.travel = std::array::from_fn(|i| self.neutral[i] - s.wheels[i].suspension_length);
        car.external_motion = Some(ExternalMotion {wheel_count:4,
            owner: epoch,
            sequence: self.sequence,
            linear_velocity: [v.x, -v.z, v.y],
            angular_velocity: [s.angvel.x, -s.angvel.z, s.angvel.y],
            wheel_rotation: std::array::from_fn(|i| s.wheels[i].rotation),
            wheel_steering: std::array::from_fn(|i| s.wheels[i].steering),
            wheel_contact: std::array::from_fn(|i| s.wheels[i].in_contact),
            suspension_length: std::array::from_fn(|i| s.wheels[i].suspension_length),
            up: pose.axes[2][2],
            sleeping: body.is_sleeping(),
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rapier3d_f64::prelude::ColliderBuilder;
    mod parking_approaches { include!("parking_approaches.rs"); }
    mod parking_brake { include!("parking_brake.rs"); }
    #[test]
    fn spinning_car_sweep_contains_intermediate_refuse_truck_corners() {
        use glam::{DMat4, DQuat, DVec3};
        let profile = sop_core::vehicle::profile(FourWheelClass::Garbage, None).unwrap();
        let mut car = Car::from_profile(profile, 0., 0., 0.).unwrap();
        let d = car.dimensions();
        let chassis = car.four_wheel().unwrap();
        let (cg, _, _) = mass_layout(chassis.physical_spec, chassis.axles, d);
        let m = DMat4::from_rotation_y(0.9) * DMat4::from_rotation_z(-0.2);
        let offset = m.transform_vector3(DVec3::from_array(cg.to_array()));
        for spin in [0., 36.2667, 210.] {
            let omega = DVec3::new(1., -3., 2.).normalize() * spin;
            let v = DVec3::new(-34.5, 0.57, -32.9);
            car.external_motion = Some(ExternalMotion {
                owner:1, sequence:1, linear_velocity:[v.x,-v.z,v.y],
                angular_velocity:[omega.x,-omega.z,omega.y], wheel_rotation:[0.;4],
                wheel_steering:[0.;4], wheel_contact:[false;4], suspension_length:[0.;4],
                up:0., sleeping:false, wheel_count:4,
            });
            let bound = corner_axis_travel(&car, m).unwrap();
            for i in 0..=60 {
                let t = super::super::DT * f64::from(i) / 60.;
                let rotation = DQuat::from_scaled_axis(omega * t);
                let translation = (v + omega.cross(offset)) * t;
                for x in [-d.length/2.,d.length/2.] {
                    for y in [0.,d.height] {
                        for z in [-d.width/2.,d.width/2.] {
                            let r = m.transform_vector3(DVec3::new(x,y,z)) - offset;
                            let travel = translation + (rotation * r - r);
                            assert!(travel.abs().max_element() <= bound + 1e-10);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn driver_adjustments_are_transient_and_exclude_unattended_wheels() {
        let (_backend, hatch, car) = fixture();
        let road = sop_core::vehicle::RoadConditions { wet: 1., snow: 1., street_snow: 1., driven: true };
        let tune = sop_core::vehicle::DriverTune { weather: 10., grip: 0.1, ..Default::default() };
        let idle = hatch.source_tire_targets(&car, road, false).unwrap();
        let driven = hatch.source_tire_targets(&car, road, true).unwrap();
        assert_eq!(idle.player(&car, tune).unwrap().friction_slip, idle.friction_slip);
        assert_eq!(driven.player(&car, tune).unwrap().friction_slip, [0.; 4]);
        assert!(driven.friction_slip.iter().all(|v| *v > 0.));
        assert_eq!(hatch.source_tire_targets(&car, road, true).unwrap().player(&car, Default::default()).unwrap().friction_slip, driven.friction_slip);
    }
    fn fixture() -> (Backend, Hatch, Car) {fixture_car(Car::new(0.,0.,0.))}
    fn fixture_car(c:Car) -> (Backend, Hatch, Car) { fixture_at(c, 0.) }
    fn fixture_at(c:Car, altitude:f64) -> (Backend, Hatch, Car) {
        let mut b = Backend::new();
        // Explicit primitive controller/unit fixture, never a Prague receipt.
        let floor = b.insert_static(
            ColliderBuilder::cuboid(100., 0.1, 100.)
                .translation(Vector::new(0., -0.1, 0.))
                .build(),
        );
        let aabb = b.world.colliders[floor].compute_aabb();
        b.world
            .broad_phase
            .set_aabb(&b.world.integration_parameters, floor, aabb);
        let initial = glam::DMat4::from_translation(glam::DVec3::Y * altitude).to_cols_array_2d();
        let mut h = if c.four_wheel().unwrap().class!=FourWheelClass::Hatch{Hatch::insert_owned_four_wheel(&mut b,&c,initial,0).unwrap()}else{Hatch::insert(&mut b, &c, initial).unwrap()};
        h.prepare_queries(&mut b).unwrap();
        (b, h, c)
    }
    fn step(b: &mut Backend, h: &mut Hatch, c: &mut Car, ctl: Option<Controls>) {
        let tires = h.source_tire_targets(c,Default::default(), ctl.is_some()).unwrap();
        h.update(b, ctl, tires,c).unwrap();
        b.step();
        h.publish(b, 7, c).unwrap();
    }
    #[test]
    fn raised_patch_compresses_only_the_wheel_above_it() {
        // Compare the first suspension solve, before chassis roll can transfer
        // load to the other wheels. Exercise both axles and both sides.
        let sample = |raised: Option<usize>| {
            let (mut b, mut h, mut car) = fixture();
            let patch = raised.map(|i| {
                let wheel = &h.vehicle.controller().wheels()[i];
                let at = *b.world.bodies[h.body()].position() * wheel.chassis_connection_point_cs;
                let handle = b.insert_static(
                    ColliderBuilder::cuboid(0.18, 0.02, 0.18)
                        .translation(Vector::new(at.x, 0.02, at.z))
                        .build(),
                );
                let bounds = b.world.colliders[handle].compute_aabb();
                b.world.broad_phase.set_aabb(&b.world.integration_parameters, handle, bounds);
                handle
            });
            let tires = h.source_tire_targets(&car, Default::default(), false).unwrap();
            h.update(&mut b, None, tires, &car).unwrap();
            b.step();
            h.publish(&b, 7, &mut car).unwrap();
            std::array::from_fn::<_, 4, _>(|i| {
                let wheel = &h.vehicle.controller().wheels()[i];
                let hit = wheel.raycast_info();
                assert!(hit.is_in_contact);
                assert_eq!(hit.ground_object == patch, raised == Some(i));
                assert_eq!(car.external_motion.unwrap().suspension_length[i], hit.suspension_length);
                (car.travel[i], wheel.wheel_suspension_force)
            })
        };
        let flat = sample(None);
        for i in 0..4 {
            let raised = sample(Some(i));
            for j in 0..4 {
                if i == j {
                    assert!((raised[j].0 - flat[j].0 - 0.04).abs() < 1e-8);
                    assert!(raised[j].1 > flat[j].1);
                } else {
                    assert_eq!(raised[j], flat[j]);
                }
            }
        }
    }

    #[test]
    fn parked_car_slides_then_stops_after_a_bumper_hit() {
        let (mut b, mut h, mut car) = fixture();
        for _ in 0..120 {
            step(&mut b, &mut h, &mut car, None);
        }
        let start = car.x;
        let body = &mut b.world.bodies[h.body()];
        body.apply_impulse(Vector::X * (body.mass() * 3.), true);
        for _ in 0..120 {
            step(&mut b, &mut h, &mut car, None);
        }
        let distance = car.x - start;
        assert!((0.4..1.5).contains(&distance), "travelled {distance} m");
        assert!(car.speed() < 0.05, "still moving at {} m/s", car.speed());
    }
    #[test]
    fn gravity_landing_uses_raw_damage_but_a_single_scaled_blow_for_dents_and_feedback() {
        use sop_core::driving::motion::{Impact, ImpactKind};
        for height in [1., 3., 6.] {
            let mut reference = None;
            for touch in [false, true] {
                let (mut b, mut h, mut car) = fixture_at(Car::new(0., 0., 0.), height);
                car.set_touch_driver(touch);
                let owner = h.body();
                let mut landing = None;
                for _ in 0..180 {
                    step(&mut b, &mut h, &mut car, Some(Controls::default()));
                    assert_eq!(owner, h.body());
                    if let Some(hit) = h.take_landing() {
                        landing = Some(hit);
                        break;
                    }
                }
                let hit = landing.expect("real suspension contact");
                assert!(hit.speed > 3.);
                let before = car.external_motion;
                let raw = Impact { x: hit.x, y: hit.y, speed: hit.speed, mass: car.mass(), kind: ImpactKind::Car };
                let blow = super::super::r2::apply_landing(&mut car, Some(raw)).unwrap().unwrap();
                assert_eq!(blow.speed, hit.speed * 2.2);
                assert_eq!(car.damage, hit.speed * 2. * if touch { 0.7 } else { 0.85 });
                assert_eq!(car.damage_state().unwrap().version(), 1);
                assert_eq!(before, car.external_motion);
                assert!(h.take_landing().is_none());
                let observed = (before, hit.speed, hit.x, hit.y);
                assert_eq!(*reference.get_or_insert(observed), observed);
            }
        }
    }
    #[test]
    fn crash_camera_watches_actual_rapier_approach_and_impact(){
        use sop_core::crash_camera::{CrashCamera,Moment};
        struct Road;
        impl sop_core::play::Ground for Road{
            fn height(&self,_:f64,_:f64)->f64{0.}
            fn solid(&self,x:f64,_:f64)->bool{x>=55.}
        }
        let (mut b,mut h,mut car)=fixture();
        let body=h.body();
        let wall=b.insert_static(ColliderBuilder::cuboid(0.5,4.,10.).translation(Vector::new(55.5,4.,0.)).build());
        let bounds=b.world.colliders[wall].compute_aabb();
        b.world.broad_phase.set_aabb(&b.world.integration_parameters,wall,bounds);
        let mut camera=CrashCamera::default();
        let dt=1./60.;
        let mut peak=0f64;
        for _ in 0..720 {
            camera.step(dt,true);
            let before=car.vx;
            step(&mut b,&mut h,&mut car,Some(Controls{throttle:1.,..Default::default()}));
            peak=peak.max(car.vx);
            camera.notice(Some((1,&car)),dt,&Road);
            assert_eq!(h.body(),body);
            assert!(car.physical.is_none());
            if camera.moment().is_some(){
                assert!(car.x>50.&&before-car.vx>11.,"x={} vx {} -> {}",car.x,before,car.vx);
                assert_eq!(camera.moment(),Some(Moment::Hit));
                return;
            }
        }
        panic!("no physical impact, x={} peak={peak}",car.x);
    }
    #[test]
    fn all_fifteen_source_sedan_profiles_keep_actual_mass_drive_and_wheels(){
        let mut count=0;
        for p in sop_core::vehicle::profiles().filter(|p|p.class==FourWheelClass::Sedan){
            let c=Car::from_profile(p.clone(),0.,0.,0.).unwrap();
            let(mut b,mut h,mut c)=fixture_car(c);
            assert!((b.world.bodies[h.body()].mass()-p.spec.mass).abs()<1e-8);
            for _ in 0..120{step(&mut b,&mut h,&mut c,None);}
            for _ in 0..120{step(&mut b,&mut h,&mut c,Some(Controls{throttle:0.35,..Default::default()}));}
            assert!(c.speed()>0.5,"actual Sedan {:?} drive failed",p.variant);
            assert_eq!(c.four_wheel().unwrap().variant,p.variant);
            assert_eq!(c.external_motion.unwrap().wheel_count,4);
            let wheels=h.vehicle.snapshot_after_step(&b.world).unwrap().wheels;
            assert_eq!(wheels[0].engine_force>0.,p.spec.drive!=Drive::Rwd);
            assert_eq!(wheels[2].engine_force>0.,p.spec.drive!=Drive::Fwd);
            count+=1;
        }
        assert_eq!(count,15);
    }
    #[test]
    fn admitted_four_wheel_profiles_drive_steer_and_stop(){
        for (class,name) in [
            (FourWheelClass::Sedan,"Schade|Avanta|1.4 T"),
            (FourWheelClass::Suv,"Schade|Vexa|1.5 T"),
            (FourWheelClass::Estate,"Schade|Avanta Kombi|1.4 T"),
            (FourWheelClass::Coupe,"Kronberg|Silhouette|3.0 S"),
            (FourWheelClass::Pickup,"Prairie|Rancher|5.0 V8"),
            (FourWheelClass::Taxi,"Schade|Avanta|1.5 T"),
        ]{
            let profile=sop_core::vehicle::profile(class,Some(name)).unwrap();
            let c=Car::from_profile(profile,0.,0.,0.).unwrap();
            assert!(sop_core::traffic::CityVehicle::supported_player_four_wheel(&c));
            let(mut b,mut h,mut c)=fixture_car(c);let body=h.body();
            assert_eq!(h.spec,c.four_wheel().unwrap().physical_spec);
            for _ in 0..180{step(&mut b,&mut h,&mut c,None);}
            for _ in 0..120{step(&mut b,&mut h,&mut c,Some(Controls{throttle:0.35,..Default::default()}));}
            assert!(c.speed()>0.5,"{class:?} actual drive speed={}",c.speed());
            let heading=c.h;
            for _ in 0..24{step(&mut b,&mut h,&mut c,Some(Controls{throttle:0.1,steer:0.15,..Default::default()}));}
            assert!((c.h-heading).abs()>1e-5,"{class:?} actual steering");
            for _ in 0..204{step(&mut b,&mut h,&mut c,Some(Controls{handbrake:true,..Default::default()}));}
            assert!(c.speed()<0.05,"{class:?} braking speed={}",c.speed());
            assert_eq!(h.body(),body);assert!(h.matches(&c));
            assert_eq!(c.external_motion.unwrap().wheel_count,4);
            assert_eq!(h.tire_targets(Default::default(),true).unwrap().multiplier,1.);
        }
    }
    #[test]
    fn actual_three_source_heavy_profiles_keep_single_body_and_two_logical_axles(){
        for class in [FourWheelClass::Truck,FourWheelClass::Artic,FourWheelClass::Garbage]{
            let profile=sop_core::vehicle::profile(class,None).unwrap();
            let c=Car::from_profile(profile.clone(),0.,0.,0.).unwrap();
            assert!(sop_core::traffic::CityVehicle::supported_heavy_road_body(&c));
            let(mut b,mut h,mut c)=fixture_car(c);let body=h.body();
            assert!((b.world.bodies[body].mass()-profile.spec.mass).abs()<1e-8);
            for _ in 0..180{step(&mut b,&mut h,&mut c,None);}
            for _ in 0..180{step(&mut b,&mut h,&mut c,Some(Controls{throttle:0.65,..Default::default()}));}
            assert!(c.speed()>0.5,"{class:?} actual drive speed={}",c.speed());
            let heading=c.h;
            for _ in 0..60{step(&mut b,&mut h,&mut c,Some(Controls{throttle:0.1,steer:0.2,..Default::default()}));}
            assert!((c.h-heading).abs()>1e-5,"{class:?} actual steering");
            for _ in 0..300{step(&mut b,&mut h,&mut c,Some(Controls{handbrake:true,..Default::default()}));}
            assert!(c.speed()<0.05,"{class:?} actual brake speed={}",c.speed());
            assert_eq!(h.body(),body);assert!(h.matches(&c));assert_eq!(c.four_wheel().unwrap().axles,profile.axles);
            assert_eq!(c.external_motion.unwrap().wheel_count,4);
        }
    }
    #[test]
    fn actual_rwd_van_handbrake_stops_same_body_after_real_drive(){
        let c=Car::from_profile(sop_core::vehicle::profile(FourWheelClass::Van,None).unwrap(),0.,0.,0.).unwrap();
        let(mut b,mut h,mut c)=fixture_car(c);let body=h.body();
        assert_eq!(h.spec.mass,2200.);assert_eq!(h.spec.drive,Drive::Rwd);
        for _ in 0..180{step(&mut b,&mut h,&mut c,None);}
        for _ in 0..120{step(&mut b,&mut h,&mut c,Some(Controls{throttle:0.65,..Default::default()}));}
        assert!(c.speed()>2.&&c.x>2.,"actual RWD drive speed={} x={}",c.speed(),c.x);
        let speed=c.speed();let wheel=h.vehicle.snapshot_after_step(&b.world).unwrap();
        assert!(wheel.wheels[2..].iter().all(|w|w.engine_force>0.));
        step(&mut b,&mut h,&mut c,Some(Controls{handbrake:true,..Default::default()}));
        let first=h.vehicle.snapshot_after_step(&b.world).unwrap();
        eprintln!("Van brake first speed={} smoothed_pedal={} rear_engine={:?} rear_brake={:?}",c.speed(),h.pedal,[first.wheels[2].engine_force,first.wheels[3].engine_force],[first.wheels[2].brake,first.wheels[3].brake]);
        assert!(h.pedal>0.,"logical Source pedal smoothing must remain intact");
        for _ in 1..204{step(&mut b,&mut h,&mut c,Some(Controls{handbrake:true,..Default::default()}));}
        assert_eq!(body,h.body());assert!(c.external_motion.unwrap().wheel_contact.into_iter().all(|v|v));
        assert!(c.speed()<0.05,"actual RWD Van handbrake speed={} after204steps; initial={speed}",c.speed());
        assert!(first.wheels[2..].iter().all(|w|w.engine_force==0.&&w.brake>0.));
        let(mut f,mut h,c)=fixture();let t=h.source_tire_targets(&c,Default::default(),true).unwrap();
        h.update(&mut f,Some(Controls{throttle:0.65,handbrake:true,..Default::default()}),t,&c).unwrap();
        let driven=h.vehicle.snapshot_after_step(&f.world).unwrap();
        assert!(driven.wheels[..2].iter().all(|w|w.engine_force>0.),"FWD front drive must remain available");
        assert!(driven.wheels[2..].iter().all(|w|w.engine_force==0.&&w.brake>0.));
    }
    #[test]
    fn weather_source_targets_restore_baseline_without_changing_wheel_or_body_state() {
        use sop_core::vehicle::RoadConditions;
        let (mut b, mut h, mut c) = fixture();
        for _ in 0..120 {
            step(
                &mut b,
                &mut h,
                &mut c,
                Some(Controls {
                    throttle: 0.4,
                    steer: 0.2,
                    ..Default::default()
                }),
            );
        }
        let owner = h.body();
        let before = h.vehicle.snapshot_after_step(&b.world).unwrap();
        let clear = RoadConditions {
            street_snow: 1.,
            ..Default::default()
        };
        let baseline = h.tire_targets(clear, true).unwrap();
        assert_eq!(baseline.multiplier, 1.);
        assert_eq!(
            h.spec.weather, 1.,
            "genuine default Hatch Source weather factor"
        );
        for (road, multiplier) in [
            (RoadConditions { wet: 1., ..clear }, 0.75),
            (RoadConditions { snow: 1., ..clear }, 0.55),
            (
                RoadConditions {
                    snow: 1.,
                    street_snow: 0.,
                    ..clear
                },
                0.75,
            ),
            (clear, 1.),
        ] {
            let target = h.tire_targets(road, true).unwrap();
            assert!((target.multiplier - multiplier).abs() < 1e-14);
            assert_eq!(
                target.friction_slip,
                baseline.friction_slip.map(|v| v * multiplier)
            );
            assert_eq!(
                target.side_friction_stiffness,
                baseline.side_friction_stiffness
            );
            h.tires.apply(h.vehicle.controller_mut(), target).unwrap();
            assert!(
                !h.tires.apply(h.vehicle.controller_mut(), target).unwrap(),
                "unchanged targets must not wake a sleeping owner repeatedly"
            );
            assert_eq!(h.body(), owner);
            assert_eq!(h.vehicle.snapshot_after_step(&b.world).unwrap(), before);
            for (i, wheel) in h.vehicle.controller().wheels().iter().enumerate() {
                assert_eq!(wheel.friction_slip, target.friction_slip[i]);
                assert_eq!(
                    wheel.side_friction_stiffness,
                    baseline.side_friction_stiffness[i]
                );
            }
        }
        let parked = h
            .tire_targets(
                RoadConditions {
                    wet: 1.,
                    snow: 1.,
                    ..clear
                },
                false,
            )
            .unwrap();
        assert!(
            !parked.conditions.driven,
            "post-boarding parked role overrides an earlier driven view"
        );
        assert_eq!(parked.multiplier, 1.);
        assert_eq!(parked.friction_slip, baseline.friction_slip);
    }
    #[test]
    fn weather_rejects_all_invalid_targets_before_mutating_any_actual_wheel() {
        use sop_core::vehicle::RoadConditions;
        let (b, mut h, _) = fixture();
        let target = h.tire_targets(RoadConditions::default(), true).unwrap();
        h.tires.apply(h.vehicle.controller_mut(), target).unwrap();
        let state = h.vehicle.snapshot_after_step(&b.world).unwrap();
        let status = h.tires.status();
        let fields = || {
            h.vehicle
                .controller()
                .wheels()
                .iter()
                .map(|w| (w.friction_slip, w.side_friction_stiffness))
                .collect::<Vec<_>>()
        };
        let original = fields();
        let mut bad = target;
        bad.friction_slip[0] *= 0.5;
        bad.side_friction_stiffness[3] = f64::NAN;
        assert!(h.tires.apply(h.vehicle.controller_mut(), bad).is_err());
        assert_eq!(h.tires.status(), status);
        assert_eq!(h.vehicle.snapshot_after_step(&b.world).unwrap(), state);
        assert_eq!(
            h.vehicle
                .controller()
                .wheels()
                .iter()
                .map(|w| (w.friction_slip, w.side_friction_stiffness))
                .collect::<Vec<_>>(),
            original
        );
        for value in [f64::NAN, f64::INFINITY, -0.01, 1.01] {
            for road in [
                RoadConditions {
                    wet: value,
                    ..Default::default()
                },
                RoadConditions {
                    snow: value,
                    ..Default::default()
                },
                RoadConditions {
                    street_snow: value,
                    ..Default::default()
                },
            ] {
                assert!(h.tire_targets(road, true).is_err());
            }
        }
        assert_eq!(h.tires.status(), status);
    }
    #[test]
    fn rapier_substeps_match_small_slip_more_closely_than_two_full_impulses() {
        fn lateral(solves: u32, full_impulse: bool) -> f64 {
            let (mut b, mut h, mut c) = fixture();
            for _ in 0..180 {
                step(&mut b, &mut h, &mut c, None);
            }
            let owner = h.body();
            b.world.bodies[owner].set_linvel(Vector::new(0., 0., 0.025), true);
            b.world.integration_parameters.dt = super::super::DT / f64::from(solves);
            let mut tires = h.tire_targets(Default::default(), true).unwrap();
            if full_impulse {
                // Invert the small-slip half-step mapping so each test
                // solve starts with the original 60 Hz lateral stiffness.
                let original = tires.side_friction_stiffness;
                for side in &mut tires.side_friction_stiffness {
                    *side *= 2. - 0.2 * f64::from(tires.wheel_count) * *side;
                }
                let actual = tires.for_solve(super::super::DT * 0.5).side_friction_stiffness;
                for (a, b) in actual.into_iter().zip(original) {
                    assert!((a - b).abs() < 1e-12);
                }
            }
            for _ in 0..solves {
                h.update(&mut b, Some(Controls::default()), tires, &c).unwrap();
                b.step();
            }
            b.world.bodies[owner].linvel().z
        }
        let one = lateral(1, false);
        let split = lateral(2, false);
        let doubled = lateral(2, true);
        eprintln!("lateral m/s after 1/60 s: one={one} split={split} doubled={doubled}");
        assert!((split - one).abs() < (doubled - one).abs());
    }

    #[test]
    fn weather_same_controller_uses_source_snow_grip_limit_during_real_lateral_slip() {
        use sop_core::vehicle::RoadConditions;
        fn lateral(road: RoadConditions) -> (f64, f64) {
            let (mut b, mut h, mut c) = fixture();
            for _ in 0..180 {
                step(&mut b, &mut h, &mut c, None);
            }
            let owner = h.body();
            b.world.bodies[owner].set_linvel(Vector::new(0., 0., 8.), true);
            let target = h.tire_targets(road, true).unwrap();
            h.update(&mut b, Some(Controls::default()), target,&c).unwrap();
            b.step();
            assert_eq!(h.body(), owner);
            let remaining = b.world.bodies[owner].linvel().z.abs();
            (8. - remaining, target.multiplier)
        }
        let (dry, dry_factor) = lateral(RoadConditions::default());
        let (snow, snow_factor) = lateral(RoadConditions {
            snow: 1.,
            street_snow: 1.,
            ..Default::default()
        });
        assert_eq!(dry_factor, 1.);
        assert_eq!(snow_factor, 0.55);
        assert!(
            dry > snow && snow > 0.,
            "actual controller lateral speed reduction: dry={dry}, snow={snow}"
        );
    }
    #[test]
    fn actual_hatch_coefficients_query_before_first_step_without_consuming_state() {
        let (mut b, mut h, mut c) = fixture();
        let before = h.vehicle.snapshot_after_step(&b.world).unwrap();
        assert!(
            (b.world.bodies[h.body()].mass() - 1100.).abs() < 1e-8,
            "actual mass before first step"
        );
        assert_eq!(before.pose, Pose::IDENTITY);
        assert_eq!(before.linvel, Vector::ZERO);
        assert!(before.wheels.iter().all(|w| w.rotation == 0.));
        let tires = h.tire_targets(Default::default(), false).unwrap();
        h.update(&mut b, None, tires,&c).unwrap();
        let queried = h.vehicle.snapshot_after_step(&b.world).unwrap();
        assert!(queried.wheels.iter().all(|w| w.in_contact));
        assert_eq!(queried.pose, before.pose);
        for _ in 0..600 {
            step(&mut b, &mut h, &mut c, None);
        }
        assert!(
            c.origin[2].abs() < 0.015,
            "neutral source model height {:?}",
            c.origin
        );
        assert!(
            c.travel.iter().all(|v| v.abs() < 0.015),
            "static travel {:?}",
            c.travel
        );
        assert!(
            c.external_motion
                .unwrap()
                .wheel_contact
                .into_iter()
                .all(|v| v)
        );
    }
    #[test]
    fn drive_steer_brake_and_origin_velocity_are_actual_same_body_readback() {
        let (mut b, mut h, mut c) = fixture();
        for _ in 0..180 {
            step(
                &mut b,
                &mut h,
                &mut c,
                Some(Controls {
                    throttle: 0.6,
                    ..Default::default()
                }),
            );
        }
        assert!(
            c.x > 3. && c.vx > 1.,
            "positive control did not drive model +X: {:?}",
            [c.x, c.vx]
        );
        let m = c.external_motion.unwrap();
        assert!(m.wheel_rotation.iter().all(|a| *a > 1.));
        for _ in 0..120 {
            step(
                &mut b,
                &mut h,
                &mut c,
                Some(Controls {
                    throttle: 0.2,
                    steer: 0.5,
                    ..Default::default()
                }),
            );
        }
        assert!(
            c.h > 0.1 && c.y > 0.,
            "positive steer must turn toward map north: {:?}",
            [c.h, c.y]
        );
        let body = &b.world.bodies[h.body()];
        let actual = body.velocity_at_point(body.position().translation);
        let m = c.external_motion.unwrap();
        assert_eq!(m.linear_velocity, [actual.x, -actual.z, actual.y]);
        assert_eq!(c.vx, actual.x);
        assert_eq!(c.vy, -actual.z);
        let owner = h.body();
        for _ in 0..300 {
            step(
                &mut b,
                &mut h,
                &mut c,
                Some(Controls {
                    handbrake: true,
                    ..Default::default()
                }),
            );
        }
        assert_eq!(owner, h.body());
        assert!(c.speed() < 0.2, "ordinary brake speed {}", c.speed());
        // Parked updates remain the same dynamic body, never NullControl movement.
        let sequence = c.external_motion.unwrap().sequence;
        step(&mut b, &mut h, &mut c, None);
        assert_eq!(c.external_motion.unwrap().sequence, sequence + 1);
        assert_eq!(owner, h.body());
    }
}

#[cfg(test)]
mod source_damage_tests{
    use super::*;
    #[test]
    fn authentic_source_dents_keep_cold_and_live_coefficients_on_same_wheels(){
        let mut source=Car::new(0.,0.,0.);
        let shape=source.dimensions();
        source.dent_at(source.four_wheel().unwrap().axles.front,shape.width/2.,2.5,Some([-0.5,-1.])).unwrap();
        let state=source.damage_state().unwrap();
        let expected=state.wheel_dynamics(source.four_wheel().unwrap().axles).unwrap();
        assert!(expected.iter().any(|w|w.grip<1.&&w.scrub>0.));
        let saved=sop_core::damage::DentState::from_saved(Some(state.blows()),state.broken(),state.ram()).unwrap();
        let mut cold=Car::new(0.,0.,0.);cold.restore_dents(saved).unwrap();
        assert_eq!(cold.damage_state().unwrap().wheel_dynamics(cold.four_wheel().unwrap().axles).unwrap(),expected);
        let mut backend=Backend::new();
        let mut h=Hatch::insert(&mut backend,&cold,glam::DMat4::IDENTITY.to_cols_array_2d()).unwrap();
        let body=h.body();let baseline=h.tire_targets(Default::default(),true).unwrap();
        let target=h.source_tire_targets(&cold,Default::default(),true).unwrap();
        assert!(h.wheel_damage.is_none(),"read-only preparation cannot consume the dent version");
        for (i,w) in expected.iter().enumerate(){assert_eq!(target.friction_slip[i],baseline.friction_slip[i]*w.grip);}
        h.prepare_queries(&mut backend).unwrap();
        h.update(&mut backend,None,target,&cold).unwrap();
        let first=h.wheel_damage.unwrap();assert_eq!(first.wheels,expected);
        for (i,w) in h.vehicle.controller().wheels().iter().enumerate(){assert_eq!(w.steering,expected[i].toe);}
        assert_eq!(h.body(),body);assert!(cold.physical.is_none());
        let snapshot=cold.damage_state().unwrap().version();
        cold.dent_at(cold.four_wheel().unwrap().axles.rear,-shape.width/2.,2.5,Some([0.5,1.])).unwrap();
        assert!(cold.damage_state().unwrap().version()>snapshot);
        let next=h.source_tire_targets(&cold,Default::default(),true).unwrap();
        h.update(&mut backend,None,next,&cold).unwrap();
        assert_eq!(h.wheel_damage.unwrap().version,cold.damage_state().unwrap().version());
        assert_eq!(h.wheel_damage.unwrap().wheels,cold.damage_state().unwrap().wheel_dynamics(cold.four_wheel().unwrap().axles).unwrap());
        assert_eq!(h.body(),body);assert_eq!(h.vehicle.controller().wheels().len(),4);
        // Handoff is a bounded transient value; the per-controller cache is
        // included by sizeof(Hatch/Controller/Rider) in the preallocation quote.
        assert!(std::mem::size_of::<sop_core::physical::Handoff>()<=512);
    }
}
