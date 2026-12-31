//! Source Bike/Moto in the existing Scene. Two real rays; no world step.
//! Source supplies mass, gameplay dimensions/RIDE and exact street wheel centres.
//! COM, uniform-box inertia, compliance and finite roll torque are native tuning.
use super::{Error, backend::Backend, raycast_vehicle::*};
use rapier3d_f64::{
    control::WheelTuning,
    math::{Pose, Rotation, Vector},
};
use sop_core::{
    driving::{Car, Controls, ExternalMotion},
    two_wheel::{Fall, Kind, Profile},
};
const COM_Y: f64 = 0.70;
const REST: f64 = 0.045;
const TRAVEL: f64 = 0.02;
// The bicycle should sit halfway into its 20 mm stroke at rest.
// A 10 Hz spring left only 2.5 mm of extension before a ray lost support.
const BIKE_SAG: f64 = TRAVEL / 2.;
// One immutable convex chassis per Scene. Keep the low points at the
// actual tyres and pedal sweep instead of extruding handlebar width to
// pavement level. Dimensions use make_bike, twoWheelerStreet and cycleCranks
// in the same metre frame as the wheel rays. The outer gameplay dimensions
// still bound the upper body and the ends of the wheel envelope.
fn bicycle_shape(config: &VehicleConfig) -> Result<rapier3d_f64::prelude::SharedShape, Error> {
    use rapier3d_f64::{parry::shape::ConvexPolyhedron, prelude::SharedShape};
    use std::mem::{size_of, size_of_val};
    let h = config.half_extents;
    let centre = config.collider_offset.y;
    let geometry = sop_world::models::cycles::wheel_geometry(Kind::Bike);
    let sections = [
        (-h.x, geometry.radius - centre, 0.024),
        (h.x, geometry.radius - centre, 0.024),
        (geometry.rear, -h.y, 0.024),
        (geometry.front, -h.y, 0.024),
        (-0.03 - 0.17 - 0.042, -h.y, 0.11 + 0.075 / 2.),
        (-0.03 + 0.17 + 0.042, -h.y, 0.11 + 0.075 / 2.),
        (-0.52, 0.66 - centre, 0.16),
        (0.37, 1.03 - centre, h.z),
        (-0.37, h.y, h.z),
        (0.37, h.y, h.z),
    ];
    let points: [Vector; 20] = std::array::from_fn(|i| {
        let (x, y, z) = sections[i / 2];
        Vector::new(x, y, if i % 2 == 0 { z } else { -z })
    });
    let hull = ConvexPolyhedron::from_convex_hull(&points).ok_or(Error::Invalid)?;
    // Same pinned Parry adjacency accounting as player_air. This tiny,
    // fixed input shares the prepaid R2 bank with the primitive slots.
    let arrays = size_of_val(hull.points()) + size_of_val(hull.vertices())
        + size_of_val(hull.edges()) + size_of_val(hull.faces())
        + size_of_val(hull.vertices_adj_to_face()) + size_of_val(hull.edges_adj_to_face())
        + 2 * size_of_val(hull.faces_adj_to_vertex());
    if size_of::<ConvexPolyhedron>() + 2 * arrays + 4096 > super::r2::BICYCLE_HULL_BYTES {
        return Err(Error::Limit);
    }
    Ok(SharedShape::new(hull))
}
pub(super) struct Bike {
    vehicle: RaycastVehicle,
    profile: Profile,
    tires: super::tires::Tires,
    neutral: [f64; 4],
    prepared: bool,
    sequence: u64,
    steer: f64,
    pedaling: bool,
    braking: bool,
    squeeze: f64,
    skid: [f64; 2],
    roll_target: f64,
    roll_impulse: f64,
    fall: Option<Fall>,
    had_ground: bool,
    stand_time: f64,
    recovering: u16,
    was_driven: bool,
    landing: Option<sop_core::physical::Landing>,
}
impl Bike {
    pub(super) fn query_aabb(&self, b: &Backend) -> Result<rapier3d_f64::parry::bounding_volume::Aabb, Error> {
        self.vehicle.query_aabb(&b.world).map_err(|_| Error::Backend)
    }
    pub fn insert(
        backend: &mut Backend,
        car: &Car,
        matrix: [[f64; 4]; 4],
        sequence: u64,
    ) -> Result<Self, Error> {
        Self::insert_policy(backend,car,matrix,sequence,false,false)
    }
    pub fn insert_ridden(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],sequence:u64)->Result<Self,Error>{
        if car.cycle_rider().is_none()&&!super::ridden::live_burn_profile(car){return Err(Error::ForeignSource);}
        Self::insert_policy(backend,car,matrix,sequence,true,false)
    }
    pub fn insert_source_loose(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],sequence:u64)->Result<Self,Error>{
        if car.two_wheel().is_none()||car.cycle_rider().is_some(){return Err(Error::ForeignSource);}
        Self::insert_policy(backend,car,matrix,sequence,true,true)
    }
    pub(super) fn insert_parked_snapshot(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],sequence:u64)->Result<Self,Error>{
        let mut bike=Self::insert_policy_parked(backend,car,matrix,sequence,true,true,true)?;bike.steer=car.steer;
        if let Some(m)=car.external_motion{for (i,w) in bike.vehicle.controller_mut().wheels_mut().iter_mut().enumerate(){w.rotation=m.wheel_rotation[i];w.steering=m.wheel_steering[i];}}
        if let Some(m)=car.external_motion{let b=&mut backend.world.bodies[bike.body()];let w=Vector::new(m.angular_velocity[0],m.angular_velocity[2],-m.angular_velocity[1]);let velocity=Vector::new(m.linear_velocity[0],m.linear_velocity[2],-m.linear_velocity[1])+w.cross(b.center_of_mass()-b.position().translation);b.set_angvel(w,false);b.set_linvel(velocity,false);if m.sleeping{b.sleep();}}
        Ok(bike)
    }
    pub(super) fn pending_landing(&self)->bool{self.landing.is_some()}
    fn insert_policy(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],sequence:u64,npc:bool,source_loose:bool)->Result<Self,Error>{
        Self::insert_policy_parked(backend,car,matrix,sequence,npc,source_loose,false)
    }
    fn insert_policy_parked(backend:&mut Backend,car:&Car,matrix:[[f64;4];4],sequence:u64,npc:bool,source_loose:bool,parked:bool)->Result<Self,Error>{
        let sop_core::driving::VehicleKind::TwoWheel(kind)=car.kind() else{return Err(Error::ForeignSource);};
        // Source courier boxes are visual attachments, with the SAME cycle
        // specification/mass/circles/wheels already used by admitted NPCs.
        if car.external_motion.is_some()&&!parked
            || car.physical.is_some()
            || car
                .two_wheel()
                .is_none_or(|s| s.wheels.is_some() && !npc || !source_loose&&!super::ridden::live_burn_profile(car)&&(s.fell.is_some() || s.tipped.is_some()) || s.tipped.is_some_and(|s|s!=1&&s!=-1))
        {
            return Err(Error::ForeignSource);
        }
        let profile = sop_core::two_wheel::profile(kind);
        let geometry=sop_world::models::cycles::wheel_geometry(kind);
        let spec = profile.spec();
        let mass = spec.mass;
        let d = car.dimensions();
        let cg = Vector::new(0., COM_Y, 0.);
        let inertia = Vector::new(
            mass * (d.width * d.width + d.height * d.height) / 12.,
            mass * (d.length * d.length + d.width * d.width) / 12.,
            mass * (d.length * d.length + d.height * d.height) / 12.,
        );
        let tuning = std::array::from_fn(|i| {
            let load = if i == 0 {
                -geometry.rear / (geometry.front - geometry.rear)
            } else {
                geometry.front / (geometry.front - geometry.rear)
            };
            let stiffness = load * if kind == Kind::Bike { 9.81 / BIKE_SAG }
                else { (2. * std::f64::consts::PI * 10.).powi(2) };
            let critical = 2. * (stiffness * load).sqrt();
            WheelTuning {
                suspension_stiffness: stiffness,
                suspension_compression: 0.6 * critical,
                suspension_damping: 0.8 * critical,
                max_suspension_travel: TRAVEL,
                max_suspension_force: mass * 9.81 * load * 4.,
                friction_slip: profile.ride().mu,
                ..WheelTuning::default()
            }
        });
        let neutral = std::array::from_fn(|i| {
            if i < 2 {
                REST - (if i == 0 { -geometry.rear } else { geometry.front }) / (geometry.front - geometry.rear) * 9.81
                    / tuning[i].suspension_stiffness
            } else {
                0.
            }
        });
        let m = glam::DMat4::from_cols_array_2d(&matrix);
        let (_, q, t) = m.to_scale_rotation_translation();
        // Source cycleCranks.ts and driving_cycle::crank_matrices: bottom
        // bracket minus crank reach and half the pedal thickness. The wheel
        // rays carry the tyres below this rigid envelope. In the fitted
        // motorcycle mesh the discs reach 0.182 m, the bottom of the
        // engine 0.219 m. A lower belly bridges raised track crossings
        // at Motol and unloads the driven wheel even at a standstill.
        let clearance = if kind == Kind::Bike { 0.30 - 0.17 - 0.020 / 2. } else { 0.18 };
        let config = VehicleConfig {
            wheel_count: 2,
            half_extents: Vector::new(d.length / 2., (d.height - clearance) / 2., d.width / 2.),
            collider_offset: Vector::new(0., (d.height + clearance) / 2., 0.),
            mass,
            centre_of_mass: cg,
            inertia,
            initial_pose: Pose::from_parts(
                Vector::from_array(t.to_array()),
                Rotation::from_array(q.to_array()),
            ),
            hardpoints_cs: std::array::from_fn(|i| {
                if i < 2 {
                    Vector::new(if i == 0 { geometry.front } else { geometry.rear }, geometry.radius + neutral[i], 0.)
                } else {
                    Vector::ZERO
                }
            }),
            suspension_direction_cs: Vector::NEG_Y,
            axle_cs: Vector::Z,
            suspension_rest_length: REST,
            wheel_radius: geometry.radius,
            tuning,
        };
        let tires = super::tires::Tires::new_count(&tuning, 2)?;
        let shape = if kind == Kind::Bike {
            if backend.bicycle_shape.is_none() {
                backend.bicycle_shape = Some(bicycle_shape(&config)?);
            }
            backend.bicycle_shape.clone()
        } else { None };
        let vehicle = RaycastVehicle::insert_with_cycle_shape(&mut backend.world, &config, shape)
            .map_err(|_| Error::Invalid)?;
        backend.world.colliders[vehicle.collider_handle()].user_data=super::bridge_opening::SOURCE_ORIGIN;
        let b = &mut backend.world.bodies[vehicle.chassis_handle()];
        let omega = Vector::new(0., car.w, 0.);
        b.set_linvel(
            Vector::new(car.vx, 0., -car.vy) + omega.cross(b.rotation() * cg),
            false,
        );
        b.set_angvel(omega, false);
        Ok(Self {
            vehicle,
            profile,
            tires,
            neutral,
            prepared: false,
            sequence,
            steer: 0.,
            pedaling: false,
            braking: false,
            squeeze: 0.,
            skid: [0.; 2],
            roll_target: 0.,
            roll_impulse: 0.,
            fall: if source_loose{car.two_wheel().and_then(|s|s.fell)}else{None},
            had_ground: false,
            stand_time: 0.,
            recovering: 0,
            was_driven: false,
            landing: None,
        })
    }
    pub fn observation(&self,backend:&Backend,epoch:u64)->serde_json::Value{
        self.vehicle.snapshot_after_step(&backend.world).map_or(serde_json::Value::Null,|s|{
            let q=glam::DQuat::from_array(s.pose.rotation.to_array());let t=glam::DVec3::from_array(s.pose.translation.to_array());
            let b=&backend.world.bodies[self.body()];let v=b.velocity_at_point(s.pose.translation);
            serde_json::json!({"owner":epoch,"sequence":self.sequence,"kind":self.profile.kind(),"wheel_count":s.wheel_count,"mass":b.mass(),"model":glam::DMat4::from_rotation_translation(q,t).to_cols_array_2d(),"linear_velocity":[v.x,-v.z,v.y],"angular_velocity":[s.angvel.x,-s.angvel.z,s.angvel.y],"wheel_rotation":s.wheels.map(|w|w.rotation),"wheel_steering":s.wheels.map(|w|w.steering),"wheel_contact":s.wheels.map(|w|w.in_contact),"suspension_length":s.wheels.map(|w|w.suspension_length),"sleeping":b.is_sleeping()})
        })
    }
    pub fn kind(&self)->Kind{self.profile.kind()}
    pub fn fallen(&self)->bool{self.fall.is_some()}
    pub fn player_adopted(&mut self){self.was_driven=false;}
    pub fn body(&self) -> rapier3d_f64::dynamics::RigidBodyHandle {
        self.vehicle.chassis_handle()
    }
    pub fn collider(&self) -> rapier3d_f64::geometry::ColliderHandle {
        self.vehicle.collider_handle()
    }
    pub fn prepare_queries(&mut self, backend: &mut Backend) -> Result<(), Error> {
        if !self.prepared {
            self.vehicle
                .prepare_scratch(&mut backend.world)
                .map_err(|_| Error::Backend)?;
            self.prepared = true;
        }
        Ok(())
    }
    pub fn tire_targets(
        &self,
        road: sop_core::vehicle::RoadConditions,
        driven: bool,
    ) -> Result<super::tires::Targets, Error> {
        self.tires
            .targets_weather(self.profile.spec().weather, road, driven)
    }
    pub fn tires_status(&self) -> serde_json::Value {
        serde_json::json!({"kind":self.profile.kind(),"spec":self.profile.spec(),"wheel_geometry":{"front":sop_world::models::cycles::wheel_geometry(self.profile.kind()).front,"rear":sop_world::models::cycles::wheel_geometry(self.profile.kind()).rear,"radius":sop_world::models::cycles::wheel_geometry(self.profile.kind()).radius},"tires":self.tires.status(),"roll_target":self.roll_target,"roll_torque_impulse":self.roll_impulse,"balance":"finite_contact_torque_native_tuning","fallen":self.fall,"recovery_steps_remaining":self.recovering})
    }
    pub fn take_landing(&mut self) -> Option<sop_core::physical::Landing> {
        self.landing.take()
    }
    #[cfg(test)]
    pub fn update(
        &mut self,
        backend: &mut Backend,
        controls: Option<Controls>,
        tires: super::tires::Targets,
        source_tip: Option<i8>,
    ) -> Result<(), Error> {
        self.update_with_sources(backend,controls,tires,source_tip,&[])
    }
    pub fn update_with_sources(
        &mut self,
        backend: &mut Backend,
        controls: Option<Controls>,
        tires: super::tires::Targets,
        source_tip: Option<i8>,
        chunks:&[super::Chunk],
    ) -> Result<(), Error> {
        let dt = backend.world.integration_parameters.dt;
        if source_tip.is_some_and(|s| s != -1 && s != 1) {
            return Err(Error::Invalid);
        }
        let ctl = controls.unwrap_or_default();
        if ![ctl.throttle, ctl.steer].into_iter().all(f64::is_finite)
            || ctl.cap.is_some_and(|v| !v.is_finite())
        {
            return Err(Error::Invalid);
        }
        if self.tires.apply(self.vehicle.controller_mut(), tires.for_solve(dt))? {
            backend.world.wake_up(self.body(), true);
        }
        // A leaning bicycle's wheel springs keep nudging it sideways even on
        // level ground. Let the stand take the load after both tyres settle.
        // Keep the dynamic body in the solver so a collision can wake it.
        let parked = self.profile.kind() == Kind::Bike && controls.is_none()
            && source_tip.is_none() && self.fall.is_none() && self.recovering == 0;
        if self.stand_time >= 0.6 {
            if parked && backend.world.bodies[self.body()].is_sleeping() {
                return Ok(());
            }
            backend.world.wake_up(self.body(), true);
            self.stand_time = 0.;
        }
        let body = &backend.world.bodies[self.body()];
        // The suspension still has vertical velocity between solver steps.
        let velocity = body.linvel();
        if parked && self.had_ground && velocity.x * velocity.x + velocity.z * velocity.z < 0.06_f64.powi(2)
            && velocity.y.abs() < 0.2
            && body.angvel().length_squared() < 0.04_f64.powi(2)
            && (body.rotation() * Vector::Y).y > 0.98
            && self.vehicle.controller().wheels().iter().all(|w| w.raycast_info().is_in_contact)
        {
            self.stand_time += dt;
            if self.stand_time >= 0.6 {
                backend.world.bodies[self.body()].sleep();
                self.roll_impulse = 0.;
                return Ok(());
            }
        } else {
            self.stand_time = 0.;
        }
        let b = &backend.world.bodies[self.body()];
        let forward = b.rotation() * Vector::X;
        let speed = b.linvel().dot(forward);
        let velocity = b.linvel();
        let omega = b.angvel();
        let com = b.center_of_mass();
        if controls.is_some() && !self.was_driven && self.fall.is_some() {
            self.fall = None;
            self.recovering = 120;
        }
        self.was_driven = controls.is_some();
        let tune = tires.driver;
        let mut spec = self.profile.spec();
        spec.radius *= tune.radius;
        spec.accel *= tune.accel;
        spec.vmax *= tune.vmax;
        spec.brake *= tune.brake;
        spec.drag *= tune.drag;
        let geometry=sop_world::models::cycles::wheel_geometry(self.profile.kind());
        let ride = self.profile.ride();
        // driveTune.ts BASE applies to the rider's radius, not the wheelbase.
        let radius = spec.radius * 1.65;
        let max_steer = ((geometry.front - geometry.rear) / radius)
            .atan()
            .min(((geometry.front - geometry.rear) * 9.81 * ride.lean.tan() / (speed * speed + 1.)).atan());
        let wanted = ctl.steer.clamp(-1., 1.) * max_steer;
        self.steer += (wanted - self.steer) * (1. - (-ride.rate * tune.response * 3. * dt).exp());
        let input = ctl.throttle.clamp(-1., 1.);
        // Source twoWheel.ts lever timing and RIDE limits at default tuning.
        // Rapier alone resolves the requested impulses at the two ray contacts.
        let braking = input < 0. && speed > 0.3;
        let squeeze = (self.squeeze + if braking { dt } else { -2. * dt } / 0.3)
            .clamp(0., 1.);
        let mu = ride.mu * tune.grip * tires.multiplier;
        let lateral = (speed * omega.y).abs() / 9.81;
        let room = ((0.88 * mu).powi(2) - lateral * lateral).max(0.).sqrt() * 9.81;
        let brake = squeeze * (ride.stop * tune.brake * 9.81).min(0.88 * mu * 9.81);
        let back = if ctl.handbrake && speed.abs() > 0.3 {
            (0.35 * mu * 9.81).min(room)
        } else {
            0.
        };
        let rolling_back = input > 0. && speed < -0.3;
        let bike = self.profile.kind() == Kind::Bike;
        let thrust = input.min(ctl.cap.map_or(1., |v| ((v - speed) / 2.).clamp(0., 1.)));
        let riding = controls.is_some() && self.fall.is_none() && !ctl.handbrake;
        let backing = riding && input < 0. && !braking;
        let gas = if riding && !rolling_back { thrust.max(0.) } else { 0. };
        // Source twoWheel.ts at stock tuning. A rider walks either machine
        // backwards. The speed gap limits the request, never the body velocity.
        let drive = if backing {
            -((speed + 1.2) / dt).clamp(0., 1.5)
        } else if bike {
            (250. * tune.accel * gas / (spec.mass * speed.abs().max(1.))).min(spec.accel).min(room)
        } else {
            (gas * spec.accel * (1. - (speed / spec.vmax).powi(2))).max(0.).min(room)
        };
        let resistance = if backing {
            0.
        } else if bike && controls.is_some() {
            0.6125 * 0.45 * speed.powi(2) / spec.mass + 0.006 * 9.81
        } else if gas == 0. {
            spec.drag
        } else {
            0.
        };
        // Rapier ignores a wheel's brake when its engine force is nonzero.
        // Consume resistance once, first against forward thrust and then as
        // rolling friction on both wheels when coasting.
        let opposed = drive.max(0.).min(resistance).min(speed.max(0.) / dt);
        let engine = (drive - opposed) * spec.mass;
        let mut over = ctl.cap.map_or(0., |v| (speed - v).max(0.));
        if bike && riding {
            // Source limits a fast descent to 2.2 times bicycle vmax.
            // Request braking at the wheels and retain the solver readback.
            over = over.max(speed - 2.2 * spec.vmax);
        }
        self.braking = controls.is_some() && (braking || rolling_back || ctl.handbrake || over > 0.);
        let stopping = if ctl.handbrake && speed.abs() <= 0.3 {
            spec.brake // retain the parking hold
        } else if rolling_back {
            spec.brake * 0.5
        } else {
            brake
        }.max((over * 2.).min(spec.brake));
        let rolling = (resistance - opposed) * spec.mass;
        let command = VehicleCommand {
            steering: [self.steer, 0., 0., 0.],
            engine_force: [0., engine, 0., 0.],
            brake: [
                (stopping * spec.mass * 0.6 + rolling * 0.5) * dt,
                ((stopping * 0.4 + back) * spec.mass + rolling * 0.5) * dt,
                0.,
                0.,
            ],
        };
        let origin=super::bridge_opening::origin(backend,self.body());
        let bounds=self.vehicle.source_ray_bounds(&backend.world);
        let hooks=super::bridge_opening::Hooks{chunks};
        self.vehicle
            .update_before_step_filtered(&mut backend.world, dt, &command,&|h,c|hooks.wheel(origin,bounds,h,c))
            .map_err(|_| Error::Backend)?;
        self.pedaling = bike && riding && thrust > 0.02;
        if !backend.second_half() { self.landing = None; }
        let wheels = self.vehicle.controller().wheels();
        self.squeeze = squeeze;
        self.skid = [
            if wheels[0].raycast_info().is_in_contact && squeeze > 0.8 && brake > 0.8 * mu * 9.81 {
                0.5
            } else {
                0.
            },
            if wheels[1].raycast_info().is_in_contact && speed.abs() > 1. && back > 0. {
                0.8
            } else {
                0.
            },
        ];
        let ground = wheels.iter().any(|w| w.raycast_info().is_in_contact);
        if ground && !self.had_ground {
            for w in wheels {
                let hit = w.raycast_info();
                if hit.is_in_contact {
                    let closing = -(velocity + omega.cross(hit.contact_point_ws - com))
                        .dot(hit.contact_normal_ws);
                    if closing > 0.8 && self.landing.is_none_or(|l| closing > l.speed) {
                        self.landing = Some(sop_core::physical::Landing {
                            speed: closing,
                            x: hit.contact_point_ws.x,
                            y: -hit.contact_point_ws.z,
                        });
                    }
                }
            }
        }
        self.had_ground = ground;
        // Tire impulses above establish real current contact. The balancing aid is
        // a bounded torque about the actual chassis forward axis, never a pose lock.
        let b = &backend.world.bodies[self.body()];
        let q = b.rotation();
        let side = q * Vector::Z;
        let up = q * Vector::Y;
        let f = q * Vector::X;
        let roll = (-side.y).atan2(up.y);
        let rate = b.angvel().dot(f);
        let supported = ground
            || backend
                .world
                .contact_pairs_with(self.collider())
                .any(|p| p.has_any_active_contact());
        let by = ((speed.abs() - 1.5) / 4.).clamp(0., 1.);
        let most = ride.lean.min((0.88 * ride.mu * tune.grip * tires.multiplier).atan());
        let direct = ctl.steer.clamp(-1., 1.) * speed / radius;
        if source_tip.is_some() && controls.is_none() {
            self.fall = Some(Fall::Over);
        }
        self.roll_target = if let Some(side) = source_tip.filter(|_| controls.is_none()) {
            -f64::from(side) * std::f64::consts::FRAC_PI_2
        } else if controls.is_none() {
            0.12
        } else {
            -((1. - by) * (speed * direct / 9.81).atan() + by * ctl.steer.clamp(-1., 1.) * most)
        };
        self.roll_impulse = 0.;
        if supported
            && (self.fall.is_none() || source_tip.is_some())
            && (up.y > 0.2 || self.recovering > 0 || source_tip.is_some())
        {
            let inertia = b.mass_properties().local_mprops.principal_inertia().x;
            let hz = 3.;
            let w = 2. * std::f64::consts::PI * hz;
            let gravity = spec.mass * 9.81 * COM_Y;
            let torque = (inertia * (w * w * (self.roll_target - roll) - 2. * w * rate)
                - gravity * roll.sin())
            .clamp(-2. * gravity, 2. * gravity);
            self.roll_impulse = torque * dt;
            backend.world.bodies[self.body()]
                .apply_torque_impulse(f * self.roll_impulse, self.roll_impulse.abs() > 1e-8);
        }
        Ok(())
    }
    pub fn publish(&mut self, backend: &Backend, epoch: u64, car: &mut Car) -> Result<(), Error> {
        self.readback(backend,epoch,car,true)
    }
    pub(super) fn refresh_source_effect(&mut self,backend:&Backend,epoch:u64,car:&mut Car)->Result<(),Error>{self.readback(backend,epoch,car,false)}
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
        let b = &backend.world.bodies[self.body()];
        let v = b.velocity_at_point(s.pose.translation);
        if !m.is_finite() || !v.is_finite() {
            return Err(Error::Backend);
        }
        if advance{self.sequence = self.sequence.checked_add(1).ok_or(Error::Limit)?;}
        car.physical = None;
        car.origin = pose.origin;
        car.axes = pose.axes;
        car.x = t.x;
        car.y = -t.z;
        let f = q * glam::DVec3::X;
        if f.x.hypot(f.z) > 0.15 {
            car.h = (-f.z).atan2(f.x);
        }
        car.vx = v.x;
        car.vy = -v.z;
        car.w = s.angvel.y;
        car.steer = self.steer;
        car.braking = self.braking;
        [car.skid_front, car.skid_back] = self.skid;
        car.pitch = f.y.atan2(f.x.hypot(f.z));
        car.roll = pose.axes[1][2].atan2(pose.axes[2][2]);
        car.travel = std::array::from_fn(|i| {
            if i < 2 {
                self.neutral[i] - s.wheels[i].suspension_length
            } else {
                0.
            }
        });
        car.external_motion = Some(ExternalMotion {
            wheel_count: 2,
            owner: epoch,
            sequence: self.sequence,
            linear_velocity: [v.x, -v.z, v.y],
            angular_velocity: [s.angvel.x, -s.angvel.z, s.angvel.y],
            wheel_rotation: std::array::from_fn(|i| s.wheels[i].rotation),
            wheel_steering: std::array::from_fn(|i| s.wheels[i].steering),
            wheel_contact: std::array::from_fn(|i| s.wheels[i].in_contact),
            suspension_length: std::array::from_fn(|i| s.wheels[i].suspension_length),
            up: pose.axes[2][2],
            sleeping: b.is_sleeping(),
        });
        // A real supported roll beyond the native balance envelope enters the SAME
        // Source SELF fall/quick-exit/health consumer. No artificial rider actor.
        if self.recovering > 0 {
            self.recovering -= 1;
        }
        let supported = self.had_ground
            || backend
                .world
                .contact_pairs_with(self.collider())
                .any(|p| p.has_any_active_contact());
        if self.fall.is_none()
            && self.recovering == 0
            && supported
            && (car.roll.abs() > 1.1 || car.pitch.abs() > 1.1)
        {
            self.fall = Some(Fall::Over);
        }
        car.publish_external_cycle(-car.roll, self.pedaling, self.fall)
            .map_err(|_| Error::Invalid)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rapier3d_f64::prelude::ColliderBuilder;
    fn fixture(kind:Kind) -> (Backend, Bike, Car) {
        let mut b = Backend::new();
        let h = b.insert_static(
            ColliderBuilder::cuboid(200., 0.1, 200.)
                .translation(Vector::new(0., -0.1, 0.))
                .build(),
        );
        let a = b.world.colliders[h].compute_aabb();
        b.world
            .broad_phase
            .set_aabb(&b.world.integration_parameters, h, a);
        let c = Car::from_two_wheel(kind, 0., 0., 0.).unwrap();
        let mut bike =
            Bike::insert(&mut b, &c, glam::DMat4::IDENTITY.to_cols_array_2d(), 0).unwrap();
        bike.prepare_queries(&mut b).unwrap();
        (b, bike, c)
    }
    fn step(b: &mut Backend, v: &mut Bike, c: &mut Car, ctl: Option<Controls>) {
        let t = v.tire_targets(Default::default(), ctl.is_some()).unwrap();
        v.update(b, ctl, t, c.two_wheel().unwrap().tipped).unwrap();
        b.step();
        v.publish(b, 7, c).unwrap();
    }
    #[test]
    fn resting_bicycle_stays_put_until_contact_or_mount() {
        let (mut b, mut v, mut c) = fixture(Kind::Bike);
        for _ in 0..300 { step(&mut b, &mut v, &mut c, None); }
        let h = v.body();
        assert!(b.world.bodies[h].is_sleeping(), "stand time {}, motion {:?}", v.stand_time, c.external_motion);
        let p = *b.world.bodies[h].position();
        for _ in 0..120 { step(&mut b, &mut v, &mut c, None); }
        assert_eq!(*b.world.bodies[h].position(), p);
        b.world.bodies[h].apply_impulse(Vector::X * 100., true);
        step(&mut b, &mut v, &mut c, None);
        assert!(!b.world.bodies[h].is_sleeping());
        assert_ne!(*b.world.bodies[h].position(), p);
    }
    #[test]
    fn cycle_chassis_preserves_source_envelope_and_sparse_admission() {
        for kind in [Kind::Bike, Kind::Moto] {
            let (b, v, car) = fixture(kind);
            let shape = b.world.colliders[v.collider()].shape();
            let d = car.dimensions();
            if kind == Kind::Moto {
                assert_eq!(shape.as_round_cuboid().unwrap().border_radius, sop_world::models::cycles::wheel_geometry(kind).radius);
            } else {
                assert!(shape.as_convex_polyhedron().is_some());
            }
            let clearance = if kind == Kind::Bike {
                let parts = sop_core::driving::cycle::crank_matrices(glam::DMat4::IDENTITY, 0., 1.).unwrap();
                let pedal = parts[3];
                // Pitch changes the vertical projection, not the physical pedal thickness.
                let half=glam::Vec3::from_slice(&pedal[4..7]).length()*0.5;
                f64::from(pedal[13] - half)
            } else {
                use sop_world::models::cycles::{Detail, Key, PreparedCycles, SOURCE_SCALE};
                let cycles = PreparedCycles::prepare().unwrap();
                let mesh = cycles.mesh(Key { kind, courier: None, detail: Detail::Fitted });
                // Ignore the 110 mm tyres that are carried by the suspension.
                // Round the lowest rigid fitting down to a whole centimetre.
                let lowest = mesh.vertices().iter()
                    .filter(|v| f64::from(v.position[2]).abs() > 0.06 * SOURCE_SCALE)
                    .map(|v| f64::from(v.position[1]) / SOURCE_SCALE)
                    .fold(f64::INFINITY, f64::min);
                (100. * lowest).floor() / 100.
            };
            let full = shape.compute_local_aabb().half_extents() * 2.;
            assert!((full - Vector::new(d.length, d.height - clearance, d.width)).length() < 1e-7);
            let body = super::super::Body { body: v.body(), collider: v.collider() };
            let bound = super::super::sparse_contacts::collider_aabb(&b, body, None, true).unwrap();
            assert!(bound.mins.y <= clearance && bound.maxs.y >= d.height);
        }
    }

    #[test]
    fn bicycles_share_only_the_shape_and_keep_low_pedal_contacts() {
        use rapier3d_f64::parry::query::PointQuery;
        use std::sync::Arc;
        let (mut b, first, _) = fixture(Kind::Bike);
        let car = Car::from_two_wheel(Kind::Bike, 4., 0., 0.).unwrap();
        let model = glam::DMat4::from_translation(glam::DVec3::X * 4.);
        let second = Bike::insert(&mut b, &car, model.to_cols_array_2d(), 0).unwrap();
        assert_ne!(first.body(), second.body());
        assert_ne!(first.collider(), second.collider());
        let a = &b.world.colliders[first.collider()];
        let other = &b.world.colliders[second.collider()];
        assert!(Arc::ptr_eq(&a.shared_shape().0, &other.shared_shape().0));
        let hull = a.shape().as_convex_polyhedron().unwrap();
        let inside = |point: Vector| hull.contains_point(a.position(), point);
        // Low pedal strike and wheel ends remain solid. The R417 corner at
        // tick 355 was behind the rear tyre and outside the pedal sweep.
        assert!(inside(Vector::new(-0.03, 0.13, 0.11)));
        assert!(inside(Vector::new(-0.52, 0.13, 0.)));
        assert!(inside(Vector::new(0.53, 0.13, 0.)));
        assert!(!inside(Vector::new(-0.9363620998290553, 0.19884997608161548, 0.24479437971925153)));
    }

    #[test]
    fn rider_walks_both_cycles_backwards_then_pulls_away_on_same_body() {
        for kind in [Kind::Moto, Kind::Bike] {
            let (mut b, mut v, mut c) = fixture(kind);
            let owner = v.body();
            for _ in 0..120 {
                step(&mut b, &mut v, &mut c, None);
            }
            let start = c.x;
            let drive = |throttle| Some(Controls { throttle, ..Default::default() });
            for _ in 0..120 {
                step(&mut b, &mut v, &mut c, drive(-1.));
                assert!(!c.two_wheel().unwrap().pedaling);
            }
            eprintln!("{kind:?} backing vx={} dx={}", c.vx, c.x-start);
            assert!((c.vx + 1.2).abs() < 0.05 && (c.x-start+1.93).abs() < 0.1);
            for _ in 0..90 {
                step(&mut b, &mut v, &mut c, drive(1.));
            }
            assert!(c.vx > 1. && v.fall.is_none());
            assert_eq!(c.two_wheel().unwrap().pedaling, kind == Kind::Bike);
            assert!(c.two_wheel().unwrap().wheels.is_none());
            assert_eq!(owner, v.body());
            assert_eq!(c.external_motion.unwrap().sequence, 330);
        }
    }

    #[test]
    fn slow_reverse_turn_uses_rider_radius_and_correct_yaw() {
        for kind in [Kind::Bike, Kind::Moto] {
            let (mut b, mut v, mut c) = fixture(kind);
            let reverse = |steer| Some(Controls { throttle: -1., steer, ..Default::default() });
            for _ in 0..120 {
                step(&mut b, &mut v, &mut c, reverse(0.));
            }
            for _ in 0..60 {
                step(&mut b, &mut v, &mut c, reverse(1.));
            }
            let mut travel = 0.;
            let start = c.h;
            for _ in 0..120 {
                step(&mut b, &mut v, &mut c, reverse(1.));
                travel += -(c.vx * c.h.cos() + c.vy * c.h.sin()) * FIXED_DT;
            }
            let radius = travel / (start - c.h);
            let target = v.profile.spec().radius * 1.65;
            eprintln!("{kind:?} reverse radius={radius} target={target} travel={travel}");
            assert!(travel > 2. && v.fall.is_none());
            assert!((radius / target - 1.).abs() < 0.1);
        }
    }

    #[test]
    fn bicycle_pedal_power_and_freewheel_match_level_source_ride() {
        let (mut b, mut v, mut c) = fixture(Kind::Bike);
        for _ in 0..120 {
            step(&mut b, &mut v, &mut c, None);
        }
        let mut reference: f64 = 0.;
        for tick in 1..=600 {
            let throttle = if tick <= 480 { 1. } else { 0. };
            let drive = 250. * throttle / (90. * reference.max(1.));
            let drag = 0.6125 * 0.45 * reference.powi(2) / 90. + 0.006 * 9.81;
            reference = (reference - drag * FIXED_DT).max(0.) + drive * FIXED_DT;
            step(&mut b, &mut v, &mut c, Some(Controls { throttle, ..Default::default() }));
            assert_eq!(c.two_wheel().unwrap().pedaling, throttle > 0.);
            if tick % 120 == 0 {
                eprintln!("pedal tick={tick} expected={reference} actual={}", c.vx);
                assert!((reference - c.vx).abs() < 0.01);
            }
        }
        assert!(v.fall.is_none());
    }

    #[test]
    fn moto_brake_squeeze_and_release_follow_supported_wheels() {
        let (mut b, mut v, mut c) = fixture(Kind::Moto);
        let owner = v.body();
        for _ in 0..120 {
            step(&mut b, &mut v, &mut c, None);
        }
        let drive = |throttle| Some(Controls { throttle, ..Default::default() });
        for _ in 0..150 {
            step(&mut b, &mut v, &mut c, drive(0.55));
        }
        for _ in 0..30 {
            step(&mut b, &mut v, &mut c, drive(0.));
        }
        assert!(c.vx > 9., "moto speed {}", c.vx);
        let mut skids = vec![];
        for _ in 0..18 {
            step(&mut b, &mut v, &mut c, drive(-1.));
            assert!(c.vx > 0.3);
            assert!(v.vehicle.controller().wheels()[0].raycast_info().is_in_contact);
            skids.push(c.skid_front);
            assert_eq!(c.skid_back, 0.);
        }
        assert_eq!(&skids[..16], &[0.; 16]);
        assert_eq!(&skids[16..], &[0.5; 2]);
        step(&mut b, &mut v, &mut c, drive(0.));
        assert_eq!(c.skid_front, 0.);
        let mut supported = false;
        for _ in 0..30 {
            step(&mut b, &mut v, &mut c, Some(Controls { handbrake: true, ..Default::default() }));
            let rear = v.vehicle.controller().wheels()[1].raycast_info().is_in_contact;
            assert_eq!(c.skid_back, if rear { 0.8 } else { 0. });
            supported |= rear;
        }
        assert!(supported);
        assert_eq!(v.body(), owner);
        assert_eq!(c.external_motion.unwrap().sequence, 349);
        let x = c.x;
        let speed = c.vx;
        for _ in 0..180 {
            if c.vx < 0.3 { break; }
            step(&mut b, &mut v, &mut c, drive(-1.));
            assert!(v.fall.is_none() && c.pitch.abs() < 0.4, "pitch={} vx={}", c.pitch, c.vx);
        }
        eprintln!("moto stop from {speed} m/s in {} m remaining {}", c.x-x, c.vx);
        assert!(c.vx.abs() <= 0.3 && c.x > x);
        assert_eq!(v.body(), owner);
    }
    #[test]
    fn actual_bare_source_moto_imports_tipped_pose_once_without_generic_rider_admission(){
        struct Flat;impl sop_core::play::Ground for Flat{fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}}
        let mut car=Car::from_two_wheel(Kind::Moto,0.,0.,0.4).unwrap();car.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();car.leave_cycle().unwrap();car.tip_cycle(1.,0.).unwrap();car.advance_cycle_lean(1./60.).unwrap();car.vx=2.;car.vy=1.;car.w=0.3;
        let matrix=sop_core::presentation::car_transform(&car,&sop_core::support::Support::default(),&Flat).unwrap().render_matrix_f64().to_cols_array_2d();let mut b=Backend::new();
        assert!(matches!(Bike::insert_ridden(&mut b,&car,matrix,3),Err(Error::ForeignSource)));assert!(b.world.bodies.is_empty());
        let mut bike=Bike::insert_source_loose(&mut b,&car,matrix,3).unwrap();bike.prepare_queries(&mut b).unwrap();let body=bike.body();let pose=*b.world.bodies[body].position();
        assert!((glam::DVec3::from_array(pose.translation.to_array())-glam::DMat4::from_cols_array_2d(&matrix).w_axis.truncate()).length()<1e-12);assert_eq!(b.world.bodies[body].mass(),260.);
        let targets=bike.tire_targets(Default::default(),false).unwrap();bike.update(&mut b,None,targets,car.two_wheel().unwrap().tipped).unwrap();b.step();bike.publish(&b,2,&mut car).unwrap();assert_eq!(bike.body(),body);assert_eq!(car.external_motion.unwrap().sequence,4);assert!(car.cycle_rider().is_none());assert!(car.two_wheel().unwrap().tipped.is_some());
        assert!(matches!(Bike::insert_source_loose(&mut b,&car,matrix,4),Err(Error::ForeignSource)));assert_eq!(b.world.bodies.len(),1);
    }
    #[test]
    fn actual_bike_two_rays_drive_balance_and_park_on_the_same_body(){cycle_drive_balance_park(Kind::Bike);}
    #[test]
    fn actual_moto_two_rays_drive_balance_and_park_on_the_same_body(){cycle_drive_balance_park(Kind::Moto);}
    #[test]
    fn rider_assist_tracks_bends_on_the_same_rapier_body() {
        use sop_core::{lane_assist::{Driver, State}, network::{DriveGraph, GraphBudget, GraphLimits}};
        for kind in [Kind::Bike, Kind::Moto] {
            for sign in [-1., 1.] {
                let (mut b, mut v, mut c) = fixture(kind);
                let body = v.body();
                let mut graph = DriveGraph::with_budget(GraphBudget::new(GraphLimits::default()));
                let batch = graph.add_batch(vec![serde_json::from_value(serde_json::json!({
                    "id":"bend","u":"a","v":"b","hw":"residential","width":6,"lanes":2,"maxspeed":18,
                    "pts":[[-20.,0.],[8.,0.],[18.,sign*2.],[30.,sign*7.],[85.,sign*30.]]
                })).unwrap()]).unwrap();
                let mut assist = State::new(&graph).unwrap();
                for _ in 0..540 {
                    let out = assist.steer(&graph, Driver::from_car(&c), 0.,
                        &mut |visit| visit(&batch.edges()[0])).unwrap().unwrap();
                    assert_eq!(out.cap, 5.);
                    step(&mut b, &mut v, &mut c, Some(Controls {
                        throttle: 0.8, steer: out.steer, cap: Some(out.cap), ..Default::default()
                    }));
                    assert_eq!(v.body(), body);
                    assert!(v.fall.is_none());
                }
                let lane = &batch.edges()[0];
                let p = sop_core::network::project(lane.path(), c.x, c.y, 0., lane.path().length());
                eprintln!("{kind:?} bend {sign} x={} y={} v={} heading={} error={}",c.x,c.y,c.speed(),c.h,p.d);
                assert!(c.x > 25. && sign*c.h > 0.2 && c.speed() <= 5.1 && p.d < 1.);
            }
        }
    }
    fn cycle_drive_balance_park(kind:Kind) {
        let (mut b, mut v, mut c) = fixture(kind);
        let body = v.body();
        let before = v.vehicle.snapshot_after_step(&b.world).unwrap();
        assert_eq!(v.vehicle.controller().wheels().len(), 2);
        assert_eq!(before.pose, Pose::IDENTITY);
        assert_eq!(b.world.bodies[body].mass(), if kind==Kind::Moto{260.}else{90.});
        let t = v.tire_targets(Default::default(), false).unwrap();
        v.update(&mut b, None, t, None).unwrap();
        assert!(
            v.vehicle
                .controller()
                .wheels()
                .iter()
                .all(|w| w.raycast_info().is_in_contact)
        );
        assert_eq!(*b.world.bodies[body].position(), before.pose);
        for _ in 0..180 {
            step(&mut b, &mut v, &mut c, None);
        }
        for _ in 0..240 {
            step(
                &mut b,
                &mut v,
                &mut c,
                Some(Controls {
                    throttle: 0.65,
                    cap: Some(5.),
                    ..Default::default()
                }),
            );
        }
        eprintln!(
            "Bike x={} y={} v={} roll={} height={} fall={:?}",
            c.x,
            c.y,
            c.speed(),
            c.roll,
            c.origin[2],
            v.fall
        );
        assert!(c.x > 8. && c.speed() > 2. && c.roll.abs() < 0.3 && v.fall.is_none());
        let m = c.external_motion.unwrap();
        assert_eq!(m.wheel_count, 2);
        assert!(m.valid_wheels());
        assert!(m.wheel_rotation[..2].iter().all(|r| *r > 1.));
        assert!(c.two_wheel().unwrap().wheels.is_none());
        let real = c.origin;
        let lean = c.lean();
        c.advance_cycle_lean(1. / 60.).unwrap();
        assert_eq!(c.lean(), lean);
        assert_eq!(c.origin, real);
        for _ in 0..120 {
            step(
                &mut b,
                &mut v,
                &mut c,
                Some(Controls {
                    throttle: 0.3,
                    steer: 0.2,
                    cap: Some(4.),
                    ..Default::default()
                }),
            );
        }
        assert!(
            c.h > 0.02 && v.fall.is_none(),
            "heading={} roll={}",
            c.h,
            c.roll
        );
        for _ in 0..240 {
            step(
                &mut b,
                &mut v,
                &mut c,
                Some(Controls {
                    handbrake: true,
                    ..Default::default()
                }),
            );
        }
        assert!(c.speed() < 0.2, "speed={}", c.speed());
        let sequence = c.external_motion.unwrap().sequence;
        for _ in 0..120 {
            step(&mut b, &mut v, &mut c, None);
        }
        assert_eq!(body, v.body());
        assert_eq!(c.external_motion.unwrap().sequence, sequence + 120);
        assert!(c.roll.abs() < 0.3);
    }
    #[test]
    fn real_supported_fall_exits_and_remount_rights_by_torque_without_replacing_body() {
        let (mut b, mut v, mut c) = fixture(Kind::Bike);
        c.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();
        let owner = v.body();
        for _ in 0..120 {
            step(&mut b, &mut v, &mut c, Some(Controls::default()));
        }
        b.world.bodies[owner].apply_torque_impulse(Vector::X * 300., true);
        for _ in 0..180 {
            step(&mut b, &mut v, &mut c, Some(Controls::default()));
            if c.two_wheel().unwrap().fell.is_some() {
                break;
            }
        }
        assert!(
            c.two_wheel().unwrap().fell.is_some(),
            "actual angular impact did not produce native fall"
        );
        c.clear_cycle_fall();
        c.leave_cycle().unwrap();
        c.tip_cycle(0., 1.).unwrap();
        for _ in 0..120 {
            step(&mut b, &mut v, &mut c, None);
        }
        assert_eq!(owner, v.body());
        c.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();
        for _ in 0..120 {
            step(
                &mut b,
                &mut v,
                &mut c,
                Some(Controls {
                    handbrake: true,
                    ..Default::default()
                }),
            );
        }
        assert!(
            c.roll.abs() < 0.3 && c.two_wheel().unwrap().fell.is_none(),
            "force recovery roll={} fall={:?}",
            c.roll,
            v.fall
        );
        assert_eq!(owner, v.body());
        assert!(c.external_motion.unwrap().valid_wheels());
    }
    #[test]
    fn supported_cycle_brakes_use_accepted_road_grip() {
        use sop_core::vehicle::RoadConditions;
        for kind in [Kind::Bike, Kind::Moto] {
            let mut distances = Vec::new();
            for (wet, snow) in [(0., 0.), (1., 0.), (0., 1.)] {
                let (mut b, mut v, mut c) = fixture(kind);
                let owner = v.body();
                for _ in 0..120 {
                    step(&mut b, &mut v, &mut c, None);
                }
                // The bicycle needs a longer run-up at the rider's 250 W
                // power limit. Keep the same minimum speed and stopping window.
                for _ in 0..if kind == Kind::Bike { 420 } else { 210 } {
                    step(&mut b, &mut v, &mut c, Some(Controls {
                        throttle: 0.6, cap: Some(6.), ..Default::default()
                    }));
                }
                let road = RoadConditions { wet, snow, street_snow: snow, ..Default::default() };
                let tires = v.tire_targets(road, true).unwrap();
                let x = c.x;
                let speed = c.vx;
                assert!(speed > 4.);
                let mut front_skid = false;
                for _ in 0..180 {
                    if c.vx < 0.3 { break; }
                    let ctl = Controls { throttle: -1., ..Default::default() };
                    v.update(&mut b, Some(ctl), tires, c.two_wheel().unwrap().tipped).unwrap();
                    b.step();
                    v.publish(&b, 7, &mut c).unwrap();
                    assert!(v.fall.is_none() && c.pitch.abs() < 0.4);
                    assert_eq!(c.skid_back, 0.);
                    if c.skid_front > 0. {
                        assert!(v.vehicle.controller().wheels()[0].raycast_info().is_in_contact);
                        front_skid = true;
                    }
                }
                eprintln!("{kind:?} wet={wet} snow={snow} from={speed} distance={} vx={} front={front_skid}", c.x-x, c.vx);
                assert!(c.vx.abs() <= 0.3 && c.x > x);
                assert_eq!(front_skid, kind == Kind::Moto || snow > 0.);
                assert_eq!(owner, v.body());
                distances.push(c.x - x);
            }
            assert!(distances[2] > distances[1] && distances[2] > distances[0]);
        }
    }
    #[test]
    fn bike_weather_targets_and_invalid_tail_are_atomic() {
        let (b, mut v, _) = fixture(Kind::Bike);
        let dry = v.tire_targets(Default::default(), true).unwrap();
        assert_eq!(dry.wheel_count, 2);
        assert_eq!(dry.friction_slip, [0.85, 0.85, 0., 0.]);
        let snow = v
            .tire_targets(
                sop_core::vehicle::RoadConditions {
                    snow: 1.,
                    street_snow: 1.,
                    ..Default::default()
                },
                true,
            )
            .unwrap();
        assert!((snow.multiplier - 0.415).abs() < 1e-14);
        let before = v.vehicle.snapshot_after_step(&b.world).unwrap();
        let mut bad = dry;
        bad.friction_slip[2] = 0.1;
        assert!(v.tires.apply(v.vehicle.controller_mut(), bad).is_err());
        assert_eq!(v.vehicle.snapshot_after_step(&b.world).unwrap(), before);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn actual_lidicka_cycle_descent() {
        use super::super::{CookLimits, Cooked};
        use sop_world::{AssetSource, ground_work::Profile, tile_job::TileBytes};
        use sop_world::{MapIndex, streaming::TileId};
        use std::sync::Arc;
        use std::{
            future::Future,
            path::PathBuf,
            task::{Context, Poll, Waker},
        };
        struct Files(PathBuf);
        impl AssetSource for Files {
            async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
                Ok(std::fs::read(self.0.join(p))?)
            }
            async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
                match std::fs::read(self.0.join(p)) {
                    Ok(v) => Ok(Some(v)),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(e.into()),
                }
            }
        }
        fn ready<F: Future>(f: F) -> F::Output {
            let mut f = std::pin::pin!(f);
            match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(v) => v,
                _ => panic!("immediate actual Source"),
            }
        }
        let public = std::env::var_os("SOP_NATIVE_PUBLIC_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let files = Files(public.join("data/praha_now"));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
        let mut bytes = ready(TileBytes::fetch(&files, &index, TileId(52, 58)))
            .unwrap()
            .with_ground_work(Profile::NativeFullCityCache49);
        ready(bytes.fetch_shell(&files, &index, sop_world::building_shell::Request::Requested));
        let tile = bytes
            .build_r1(index.clone(), Some(context), None, || false)
            .unwrap();
        let source = Arc::clone(tile.physics.as_ref().unwrap().as_ref().unwrap());
        let cooked = Cooked::prepare(&source, CookLimits::for_source(&source), || false).unwrap();
        let mut b = Backend::new();
        // Start from the measured stationary Lidicka location. Query actual
        // support and settle on the brakes before replaying the turn inputs.
        let (x, y, h) = (-4080.2358075311363, 1438.7389449943064, -2.9893086732471863);
        let ray = rapier3d_f64::prelude::Ray::new(Vector::new(x, 18., -y), Vector::NEG_Y);
        let mut height = f64::NEG_INFINITY;
        for c in cooked.colliders {
            if let Some(t) = c.shape().cast_ray(c.position(), &ray, 6., false) {
                height = height.max(18. - t);
            }
            let handle = b.insert_static(c);
            let a = b.world.colliders[handle].compute_aabb();
            b.world
                .broad_phase
                .set_aabb(&b.world.integration_parameters, handle, a);
        }
        assert!(height.is_finite());
        let mut car = Car::from_two_wheel(Kind::Bike, x, y, h).unwrap();
        let model = glam::DMat4::from_rotation_translation(
            glam::DQuat::from_rotation_y(h),
            glam::DVec3::new(x, height, -y),
        );
        let mut bike = Bike::insert(&mut b, &car, model.to_cols_array_2d(), 0).unwrap();
        bike.prepare_queries(&mut b).unwrap();
        let mut steer = 0.;
        let mut worst = 0f64;
        let mut top = 0f64;
        for i in 0..300 {
            if (24..168).contains(&i) && i % 6 == 0 {
                let delta = (car.h - h).sin().atan2((car.h - h).cos());
                steer = if car.y > y - 1.6 {
                    if delta < 0.84 { 0.8 } else { 0. }
                } else if delta > 0.12 {
                    -0.85
                } else {
                    0.
                };
            }
            let ctl = match i {
                24..168 => Controls {
                    throttle: 1.,
                    steer,
                    ..Default::default()
                },
                168..198 => Controls::default(),
                _ => Controls {
                    handbrake: true,
                    ..Default::default()
                },
            };
            let rb = &b.world.bodies[bike.body()];
            let (v, w) = (rb.linvel(), rb.angvel());
            step(&mut b, &mut bike, &mut car, Some(ctl));
            // Measure both wheel recontact and positive solver impulses,
            // matching the R2 closing-speed convention.
            let mut speed = bike.take_landing().map_or(0., |l| l.speed);

            for pair in b.world.contact_pairs_with(bike.collider()) {
                let first = pair.collider1 == bike.collider();
                for m in pair.solver_manifolds() {
                    let normal = m.data.normal * if first { 1. } else { -1. };
                    for sc in &m.data.solver_contacts {
                        let p = &m.points[(sc.contact_id[0] & 0x7fff_ffff) as usize];
                        if p.data.impulse <= 0. {
                            continue;
                        }
                        let lever = if first {
                            p.data.solver_dp1
                        } else {
                            p.data.solver_dp2
                        };
                        let closing = (v + w.cross(lever)).dot(normal);
                        if normal.y.abs() > 0.7 {
                            speed = speed.max(closing);
                        } else {
                            assert!(closing <= 1.5, "lateral {i} {closing}");
                        }
                    }
                }
            }
            if i >= 24 {
                worst = worst.max(speed);
                top = top.max(car.speed());
            }
            if i % 24 == 23 || speed > 0.8 {
                eprintln!(
                    "Lidicka i={i} x={} y={} v={} pitch={} hit={speed}",
                    car.x,
                    car.y,
                    car.speed(),
                    car.pitch
                );
            }
            assert!(!bike.fallen());
        }
        eprintln!(
            "Lidicka peak speed={top} peak landing={worst} end speed={}",
            car.speed()
        );
        assert!(top > 2. && car.y < y - 1.6 && car.speed() < 0.2);
        assert!(worst <= 0.8, "hard landing {worst}");
    }
}
