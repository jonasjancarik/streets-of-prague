// Reused checked public prototype; provenance recorded in R2 documentation.
//! Thin owner of one dynamic chassis driven by Rapier's
//! `DynamicRayCastVehicleController`, inserted into a caller-provided, already
//! existing `rapier3d_f64` 0.36.1 `PhysicsWorld`.
//!
//! Per fixed tick the caller (who owns the world, its clock and its single step) does:
//! 1. `vehicle.update_before_step(&mut world, FIXED_DT, &command)?`
//! 2. `world.step()` -- exactly once, by the caller; this module never steps or integrates.
//! 3. `vehicle.snapshot_after_step(&world)?`
//!
//! World identity: Rapier handles are generational indices local to the sets that
//! issued them. A handle that happens to be live in a *different* `PhysicsWorld` is
//! indistinguishable from ours, so matching handles do NOT prove world identity. The
//! containing host must keep each `RaycastVehicle` paired with the one real world it
//! was inserted into (including any world reset/generation bookkeeping). This wrapper
//! has no application owner contract; it only detects handles that are no longer live
//! (or no longer linked to each other) in whatever world it is handed.
//!
//! Allocation: the four wheels are pushed into the controller once, at insertion.
//! Rapier's controller lazily resizes its own internal per-wheel scratch buffers during
//! its first `update_vehicle` call (and again only if the wheel count changed). This
//! module performs no per-step allocation of its own.
//!
//! Wheel rays exclude this chassis, sensors, people and horizontal post proxies.
//! Other dynamic bodies can act as ground.
//! Colliders inserted since the last `world.step()` may not yet be in the broad phase
//! and therefore may be invisible to wheel rays until the next step.

use core::fmt;

use rapier3d_f64::control::{DynamicRayCastVehicleController, Wheel, WheelTuning};
use rapier3d_f64::dynamics::{RigidBodyBuilder, RigidBodyHandle};
use rapier3d_f64::geometry::{ColliderBuilder, ColliderHandle};
use rapier3d_f64::math::{AngVector, Pose, Vector};
use rapier3d_f64::pipeline::{PhysicsWorld, QueryFilter};

/// Number of authored wheels owned by one vehicle.
pub const WHEEL_COUNT: usize = 4;
/// Source post/root-circle gameplay proxies have horizontal contacts only.
/// They are never physical wheel/ground support. No body identity is encoded.
pub(super) const SOURCE_ROOT_PROXY_TAG: u64 = 0x534f5054524f4f54;
pub(super) const FOOT_PROXY:u128=PERSON_PROXY|1;
pub(super) fn person_proxy(tag:u128)->bool {matches!(tag,PERSON_PROXY|FOOT_PROXY)}
pub(super) const PERSON_PROXY: u128 = 0x534f50504552534f_u128 << 64;
pub(super) fn support_collider(_: ColliderHandle, collider: &rapier3d_f64::geometry::Collider) -> bool {
    !collider.is_sensor() && !person_proxy(collider.user_data)
        && (collider.user_data >> 64) as u64 != SOURCE_ROOT_PROXY_TAG
}
/// The standard public controller timestep. The world's `integration_parameters.dt`
/// must equal it as well, so the controller impulses match the caller's step.
pub const FIXED_DT: f64 = 1.0 / 60.0;
/// Chassis-local up axis index (Y).
pub const UP_AXIS_INDEX: usize = 1;
/// Chassis-local forward axis index (X).
pub const FORWARD_AXIS_INDEX: usize = 0;

// Rejection bounds. They only reject absurd or non-physical input; they are not
// tuning recommendations and no value is ever clamped to them.
/// Largest accepted length (half-extent, hardpoint coordinate, rest length, radius), m.
pub const MAX_LENGTH: f64 = 1.0e3;
/// Largest accepted absolute initial translation coordinate, m.
pub const MAX_POSITION: f64 = 1.0e6;
/// Largest accepted chassis mass, kg.
pub const MAX_MASS: f64 = 1.0e7;
/// Largest accepted value of any `WheelTuning` field.
pub const MAX_TUNING: f64 = 1.0e9;
/// Largest accepted absolute steering angle, rad.
pub const MAX_STEERING: f64 = core::f64::consts::FRAC_PI_2;
/// Largest accepted absolute per-wheel engine force.
pub const MAX_ENGINE_FORCE: f64 = 1.0e7;
/// Largest accepted per-wheel brake impulse.
pub const MAX_BRAKE: f64 = 1.0e7;
/// Minimum cosine between the suspension direction and chassis-local -Y.
pub const MIN_DOWN_ALIGNMENT: f64 = 0.5;

const UNIT_TOLERANCE: f64 = 1.0e-6;
const ORTHOGONAL_TOLERANCE: f64 = 1.0e-6;
const DT_TOLERANCE: f64 = 1.0e-12;

/// Every failure leaves the world and the controller untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleError {
    /// A configuration field is non-finite, out of range or geometrically inconsistent.
    InvalidConfig(&'static str),
    /// The dt or a per-wheel command entry is non-finite or out of range.
    InvalidCommand(&'static str),
    /// The chassis handle is not a live dynamic body in the given world.
    StaleChassis,
    /// The chassis collider is not live or is no longer attached to the chassis.
    StaleCollider,
    /// Something else is attached to the chassis, so removal was refused.
    #[allow(dead_code,reason="Canonical foreign-handle removal proof remains a CPU test contract")]
    ForeignAttachment,
}

impl fmt::Display for VehicleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(field) => write!(f, "invalid vehicle config: {field}"),
            Self::InvalidCommand(field) => write!(f, "invalid vehicle command: {field}"),
            Self::StaleChassis => f.write_str("chassis body handle is stale in this world"),
            Self::StaleCollider => {
                f.write_str("chassis collider is stale or detached in this world")
            }
            Self::ForeignAttachment => {
                f.write_str("chassis has colliders not owned by this vehicle")
            }
        }
    }
}

impl std::error::Error for VehicleError {}

/// Authored vehicle description. All vectors are chassis-local (up = +Y, forward = +X).
#[derive(Clone, Copy, Debug)]
pub struct VehicleConfig {
    pub wheel_count: u8,
    /// Outer half-extents, including the two-wheeler's rounded border.
    pub half_extents: Vector,
    /// Total chassis mass, assigned to its single collider.
    pub mass: f64,
    pub collider_offset: Vector,
    pub centre_of_mass: Vector,
    pub inertia: Vector,
    /// Initial world pose of the chassis.
    pub initial_pose: Pose,
    /// Suspension hardpoints (ray origins), one per wheel.
    pub hardpoints_cs: [Vector; WHEEL_COUNT],
    /// Unit suspension direction, pointing down.
    pub suspension_direction_cs: Vector,
    /// Unit wheel axle, perpendicular to the suspension direction and to forward X.
    pub axle_cs: Vector,
    pub suspension_rest_length: f64,
    pub wheel_radius: f64,
    /// Passed to Rapier unchanged; this module never picks tuning.
    pub tuning: [WheelTuning; WHEEL_COUNT],
}

fn positive_bounded(value: f64, max: f64) -> bool {
    value.is_finite() && value > 0.0 && value <= max
}

fn non_negative_bounded(value: f64, max: f64) -> bool {
    value.is_finite() && value >= 0.0 && value <= max
}

fn bounded_vector(v: Vector, max: f64) -> bool {
    v.is_finite() && v.x.abs() <= max && v.y.abs() <= max && v.z.abs() <= max
}

fn unit_vector(v: Vector) -> bool {
    v.is_finite() && (v.length() - 1.0).abs() <= UNIT_TOLERANCE
}

impl VehicleConfig {
    /// Read-only validation; it never modifies or clamps anything.
    pub fn validate(&self) -> Result<(), VehicleError> {
        let ok = |cond: bool, field: &'static str| {
            if cond {
                Ok(())
            } else {
                Err(VehicleError::InvalidConfig(field))
            }
        };
        ok(matches!(self.wheel_count,2|4),"wheel_count")?;
        let h = self.half_extents;
        ok(
            positive_bounded(h.x, MAX_LENGTH)
                && positive_bounded(h.y, MAX_LENGTH)
                && positive_bounded(h.z, MAX_LENGTH),
            "half_extents",
        )?;
        ok(positive_bounded(self.mass, MAX_MASS), "mass")?;
        ok(
            bounded_vector(self.collider_offset, MAX_LENGTH)
                && bounded_vector(self.centre_of_mass, MAX_LENGTH),
            "mass offsets",
        )?;
        ok(
            self.inertia.is_finite() && self.inertia.min_element() > 0.,
            "principal inertia",
        )?;
        ok(
            bounded_vector(self.initial_pose.translation, MAX_POSITION),
            "initial_pose.translation",
        )?;
        let rotation = self.initial_pose.rotation;
        ok(
            rotation.is_finite() && (rotation.length() - 1.0).abs() <= UNIT_TOLERANCE,
            "initial_pose.rotation must be a unit quaternion",
        )?;
        ok(
            self.hardpoints_cs
                .iter()
                .all(|p| bounded_vector(*p, MAX_LENGTH)),
            "hardpoints_cs",
        )?;
        let dir = self.suspension_direction_cs;
        ok(
            unit_vector(dir),
            "suspension_direction_cs must be unit length",
        )?;
        ok(
            dir.dot(Vector::NEG_Y) >= MIN_DOWN_ALIGNMENT,
            "suspension_direction_cs must point down",
        )?;
        let axle = self.axle_cs;
        ok(unit_vector(axle), "axle_cs must be unit length")?;
        ok(
            axle.dot(dir).abs() <= ORTHOGONAL_TOLERANCE,
            "axle_cs must be perpendicular to suspension",
        )?;
        ok(
            axle.dot(Vector::X).abs() <= ORTHOGONAL_TOLERANCE,
            "axle_cs must be perpendicular to forward X",
        )?;
        ok(
            positive_bounded(self.suspension_rest_length, MAX_LENGTH),
            "suspension_rest_length",
        )?;
        ok(
            positive_bounded(self.wheel_radius, MAX_LENGTH),
            "wheel_radius",
        )?;
        for t in self.tuning.iter().take(usize::from(self.wheel_count)) {
            ok(
                positive_bounded(t.suspension_stiffness, MAX_TUNING),
                "tuning.suspension_stiffness",
            )?;
            ok(
                non_negative_bounded(t.suspension_compression, MAX_TUNING),
                "tuning.suspension_compression",
            )?;
            ok(
                non_negative_bounded(t.suspension_damping, MAX_TUNING),
                "tuning.suspension_damping",
            )?;
            ok(
                positive_bounded(t.max_suspension_travel, MAX_TUNING),
                "tuning.max_suspension_travel",
            )?;
            ok(
                non_negative_bounded(t.side_friction_stiffness, MAX_TUNING),
                "tuning.side_friction_stiffness",
            )?;
            ok(
                non_negative_bounded(t.friction_slip, MAX_TUNING),
                "tuning.friction_slip",
            )?;
            ok(
                positive_bounded(t.max_suspension_force, MAX_TUNING),
                "tuning.max_suspension_force",
            )?;
        }
        Ok(())
    }
}

/// Per-wheel inputs for one tick. Wheel order matches `VehicleConfig::hardpoints_cs`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleCommand {
    /// Steering angle in radians about the suspension direction.
    pub steering: [f64; WHEEL_COUNT],
    /// Engine force; the sign selects drive direction.
    pub engine_force: [f64; WHEEL_COUNT],
    /// Non-negative brake impulse cap, as interpreted by Rapier.
    pub brake: [f64; WHEEL_COUNT],
}

impl VehicleCommand {
    pub fn validate(&self) -> Result<(), VehicleError> {
        let ok = |cond: bool, field: &'static str| {
            if cond {
                Ok(())
            } else {
                Err(VehicleError::InvalidCommand(field))
            }
        };
        ok(
            self.steering
                .iter()
                .all(|s| s.is_finite() && s.abs() <= MAX_STEERING),
            "steering",
        )?;
        ok(
            self.engine_force
                .iter()
                .all(|f| f.is_finite() && f.abs() <= MAX_ENGINE_FORCE),
            "engine_force",
        )?;
        ok(
            self.brake
                .iter()
                .all(|b| non_negative_bounded(*b, MAX_BRAKE)),
            "brake",
        )?;
        Ok(())
    }
}

fn validate_dt(world: &PhysicsWorld, dt: f64) -> Result<(), VehicleError> {
    if !dt.is_finite() || ((dt - FIXED_DT).abs() > DT_TOLERANCE && dt != FIXED_DT * 0.5) {
        return Err(VehicleError::InvalidCommand(
            "invalid fixed Rapier timestep",
        ));
    }
    if !world.integration_parameters.dt.is_finite()
        || (world.integration_parameters.dt - dt).abs() > DT_TOLERANCE
    {
        return Err(VehicleError::InvalidCommand(
            "world integration_parameters.dt differs from dt",
        ));
    }
    Ok(())
}

/// Values read from Rapier's wheel state. Ray/contact/suspension values come from the
/// most recent `update_before_step` (i.e. before the following world step). The contact
/// point and normal are only meaningful while `in_contact` is true.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelSnapshot {
    pub in_contact: bool,
    pub ground_collider: Option<ColliderHandle>,
    pub contact_point_ws: Vector,
    pub contact_normal_ws: Vector,
    pub suspension_length: f64,
    pub suspension_force: f64,
    pub rotation: f64,
    pub steering: f64,
    pub engine_force: f64,
    pub brake: f64,
}

impl WheelSnapshot {
    const UNSET: Self = Self {
        in_contact: false,
        ground_collider: None,
        contact_point_ws: Vector::ZERO,
        contact_normal_ws: Vector::ZERO,
        suspension_length: 0.0,
        suspension_force: 0.0,
        rotation: 0.0,
        steering: 0.0,
        engine_force: 0.0,
        brake: 0.0,
    };

    fn from_wheel(wheel: &Wheel) -> Self {
        let info = wheel.raycast_info();
        Self {
            in_contact: info.is_in_contact,
            ground_collider: info.ground_object,
            contact_point_ws: info.contact_point_ws,
            contact_normal_ws: info.contact_normal_ws,
            suspension_length: info.suspension_length,
            suspension_force: wheel.wheel_suspension_force,
            rotation: wheel.rotation,
            steering: wheel.steering,
            engine_force: wheel.engine_force,
            brake: wheel.brake,
        }
    }
}

/// Fixed-size, read-only snapshot. Body pose and velocities are read from the actual
/// Rapier rigid body; call it after the caller's `world.step()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VehicleSnapshot {
    pub wheel_count: u8,
    pub pose: Pose,
    pub linvel: Vector,
    pub angvel: AngVector,
    pub wheels: [WheelSnapshot; WHEEL_COUNT],
}

/// Owns one chassis body, its single collider and one raycast controller with four
/// wheels. Not `Clone`, so one world entry never has two owners.
#[derive(Debug)]
pub struct RaycastVehicle {
    wheel_count: u8,
    chassis: RigidBodyHandle,
    collider: ColliderHandle,
    controller: DynamicRayCastVehicleController,
}

impl RaycastVehicle {
    /// The actual pinned controller rays at this current body pose. No wheel,
    /// broadphase, support or controller state is changed by this read.
    pub(super) fn query_aabb(&self, world: &PhysicsWorld) -> Result<rapier3d_f64::parry::bounding_volume::Aabb, VehicleError> {
        use rapier3d_f64::parry::bounding_volume::{Aabb, BoundingVolume};
        let body = world.bodies.get(self.chassis).ok_or(VehicleError::InvalidConfig("query body"))?;
        let mut bounds = Aabb::new_invalid();
        for wheel in self.controller.wheels() {
            let start = body.position().transform_point(wheel.chassis_connection_point_cs);
            let end = start + body.position().rotation * wheel.direction_cs * (wheel.suspension_rest_length + wheel.radius);
            bounds.merge(&Aabb::new(start.min(end), start.max(end)));
        }
        Ok(bounds)
    }
    /// Validates `config`, then inserts the chassis and its collider into the caller's
    /// existing `world` and authors the configured wheels. If it returns an error, nothing was inserted.
    pub fn insert(world: &mut PhysicsWorld, config: &VehicleConfig) -> Result<Self, VehicleError> {
        Self::insert_with_cycle_shape(world, config, None)
    }
    pub(super) fn insert_with_cycle_shape(
        world: &mut PhysicsWorld, config: &VehicleConfig,
        bicycle: Option<rapier3d_f64::prelude::SharedShape>,
    ) -> Result<Self, VehicleError> {
        config.validate()?;
        let h = config.half_extents;
        let body = RigidBodyBuilder::dynamic()
            .pose(config.initial_pose)
            .ccd_enabled(true)
            .build();
        // A cycle uses the shared bicycle hull or the rounded motorcycle
        // primitive. Both retain the configured extents and mass tensor.
        let shape = if let Some(shape) = bicycle {
            if config.wheel_count != 2 || (shape.compute_local_aabb().half_extents() - h).length() > 1e-10 {
                return Err(VehicleError::InvalidConfig("bicycle hull"));
            }
            ColliderBuilder::new(shape)
        } else if config.wheel_count == 2 {
            let r = config.wheel_radius;
            if r >= h.min_element() {
                return Err(VehicleError::InvalidConfig("cycle border radius"));
            }
            ColliderBuilder::round_cuboid(h.x - r, h.y - r, h.z - r, r)
        } else {
            ColliderBuilder::cuboid(h.x, h.y, h.z)
        };
        let collider = shape
            .translation(config.collider_offset)
            .mass_properties(rapier3d_f64::prelude::MassProperties::new(
                config.centre_of_mass - config.collider_offset,
                config.mass,
                config.inertia,
            ))
            .build();
        let (chassis, collider) = world.insert(body, collider);

        let mut controller = DynamicRayCastVehicleController::new(chassis);
        controller.index_up_axis = UP_AXIS_INDEX;
        controller.index_forward_axis = FORWARD_AXIS_INDEX;
        for (i, hardpoint) in config.hardpoints_cs.into_iter().take(usize::from(config.wheel_count)).enumerate() {
            let _ = controller.add_wheel(
                hardpoint,
                config.suspension_direction_cs,
                config.axle_cs,
                config.suspension_rest_length,
                config.wheel_radius,
                &config.tuning[i],
            );
        }
        Ok(Self {
            wheel_count:config.wheel_count,
            chassis,
            collider,
            controller,
        })
    }

    /// Coldly allocate Rapier's per-wheel scratch against genuine installed
    /// queries, restoring the exact unstepped body afterwards. No Scene step,
    /// game time, force debt, save state or body ownership changes.
    pub fn prepare_scratch(&mut self, world: &mut PhysicsWorld) -> Result<(), VehicleError> {
        self.check_live(world)?;
        let saved = world.bodies[self.chassis].clone();
        let wheels: [Option<Wheel>;4] = std::array::from_fn(|i|self.controller.wheels().get(i).copied());
        let speed = self.controller.current_vehicle_speed;
        let result = self.update_before_step(world, FIXED_DT, &VehicleCommand::default());
        world.bodies[self.chassis] = saved;
        for (out,saved) in self.controller.wheels_mut().iter_mut().zip(wheels.into_iter().flatten()){*out=saved;}
        self.controller.current_vehicle_speed = speed;
        result
    }
    pub fn chassis_handle(&self) -> RigidBodyHandle {
        self.chassis
    }

    pub fn collider_handle(&self) -> ColliderHandle {
        self.collider
    }

    /// Read-only access to the underlying Rapier controller.
    pub fn controller(&self) -> &DynamicRayCastVehicleController {
        &self.controller
    }

    pub(super) fn controller_mut(&mut self)->&mut DynamicRayCastVehicleController{&mut self.controller}

    /// Checks that our handles are live and linked in `world`. This cannot prove that
    /// `world` is the world this vehicle was inserted into; see the module docs.
    fn check_live(&self, world: &PhysicsWorld) -> Result<(), VehicleError> {
        if !matches!(self.wheel_count,2|4)||self.controller.wheels().len()!=usize::from(self.wheel_count){return Err(VehicleError::InvalidConfig("wheel_count"));}
        let body = world
            .bodies
            .get(self.chassis)
            .ok_or(VehicleError::StaleChassis)?;
        if !body.is_dynamic() {
            return Err(VehicleError::StaleChassis);
        }
        let collider = world
            .colliders
            .get(self.collider)
            .ok_or(VehicleError::StaleCollider)?;
        if collider.parent() != Some(self.chassis) || !body.colliders().contains(&self.collider) {
            return Err(VehicleError::StaleCollider);
        }
        Ok(())
    }

    /// Before-step half of a tick. Validates dt (it must be `FIXED_DT` and equal the
    /// world's integration dt), every command entry and the live handles before
    /// changing anything. It then writes the inputs to the wheels and calls Rapier's
    /// `update_vehicle` once, with ray queries that exclude this chassis. It does not
    /// step the world.
    pub fn update_before_step(
        &mut self,
        world: &mut PhysicsWorld,
        dt: f64,
        command: &VehicleCommand,
    ) -> Result<(), VehicleError> {
        // Only the private R2 path can request a half-step.
        if (dt - FIXED_DT).abs() > DT_TOLERANCE {
            return Err(VehicleError::InvalidCommand("dt must be the fixed 1/60 s step"));
        }
        self.update_before_step_filtered(world,dt,command,&support_collider)
    }
    /// Same four/two ray segments Rapier is about to cast, in map x/north.
    pub(super) fn source_ray_bounds(&self,world:&PhysicsWorld)->[f64;4]{
        let pose=world.bodies[self.chassis].position();
        let mut b=[f64::INFINITY,f64::INFINITY,f64::NEG_INFINITY,f64::NEG_INFINITY];
        for w in self.controller.wheels().iter().take(self.wheel_count as usize){
            let a=*pose*w.chassis_connection_point_cs;
            let end=a+pose.rotation*w.direction_cs*(w.suspension_rest_length+w.radius);
            for p in [a,end]{b[0]=b[0].min(p.x);b[1]=b[1].min(-p.z);b[2]=b[2].max(p.x);b[3]=b[3].max(-p.z);}
        }
        b
    }
    pub(super) fn update_before_step_filtered(
        &mut self,world:&mut PhysicsWorld,dt:f64,command:&VehicleCommand,
        support:&impl Fn(ColliderHandle,&rapier3d_f64::geometry::Collider)->bool,
    )->Result<(),VehicleError>{
        validate_dt(world, dt)?;
        command.validate()?;
        self.check_live(world)?;
        for i in usize::from(self.wheel_count)..WHEEL_COUNT{if command.steering[i]!=0.||command.engine_force[i]!=0.||command.brake[i]!=0.{return Err(VehicleError::InvalidCommand("unused_wheel"));}}

        for (wheel, i) in self.controller.wheels_mut().iter_mut().zip(0..WHEEL_COUNT) {
            wheel.steering = command.steering[i];
            wheel.engine_force = command.engine_force[i];
            wheel.brake = command.brake[i];
        }
        // Rapier's controller only wakes the chassis for positive engine force; also
        // wake it for reverse drive so a sleeping chassis responds either way.
        if command.engine_force.iter().any(|force| *force != 0.0) {
            world.wake_up(self.chassis, true);
        } else if world.bodies[self.chassis].is_sleeping() {
            let changed_support = self.controller.wheels().iter().any(|w| {
                w.raycast_info().ground_object.is_some_and(|h| {
                    world.colliders.get(h).is_none_or(|c| {
                        c.parent()
                            .and_then(|b| world.bodies.get(b))
                            .is_some_and(|b| {
                                b.linvel().length_squared() > 1e-12
                                    || b.angvel().length_squared() > 1e-12
                            })
                    })
                })
            });
            if changed_support {
                world.wake_up(self.chassis, true);
            } else {
                // Rapier's controller applies suspension impulses with wake=false.
                // Updating a sleeping chassis accumulates velocity without integrating
                // its pose. Retain the last wheel query until ordinary physics or a
                // powered command wakes this body; idle vehicles remain asleep.
                return Ok(());
            }
        }

        let filter = QueryFilter::default().exclude_rigid_body(self.chassis).predicate(support);
        let queries = world.broad_phase.as_query_pipeline_mut(
            world.narrow_phase.query_dispatcher(),
            &mut world.bodies,
            &mut world.colliders,
            filter,
        );
        self.controller.update_vehicle(dt, queries);
        Ok(())
    }

    /// After-step half of a tick: reads the actual body pose and velocities plus the
    /// controller's wheel state. Uses a fixed-size array and does not allocate.
    pub fn snapshot_after_step(
        &self,
        world: &PhysicsWorld,
    ) -> Result<VehicleSnapshot, VehicleError> {
        self.check_live(world)?;
        let body = world
            .bodies
            .get(self.chassis)
            .ok_or(VehicleError::StaleChassis)?;
        let mut wheels = [WheelSnapshot::UNSET; WHEEL_COUNT];
        for (slot, wheel) in wheels.iter_mut().zip(self.controller.wheels()) {
            *slot = WheelSnapshot::from_wheel(wheel);
        }
        Ok(VehicleSnapshot {
            wheel_count:self.wheel_count,
            pose: *body.position(),
            linvel: body.linvel(),
            angvel: body.angvel(),
            wheels,
        })
    }

    /// Consumes the owner and removes its chassis body together with its single
    /// collider. If a handle is stale, or another collider is attached to the chassis,
    /// nothing is removed and the owner is handed back with the reason, without panicking.
    #[allow(clippy::result_large_err,reason="Refusal must return the actual non-Clone retained vehicle owner without another allocation")]
    #[allow(dead_code,reason="Canonical explicit removal entry remains a CPU test contract")]
    pub fn remove(self, world: &mut PhysicsWorld) -> Result<(), (Self, VehicleError)> {
        if let Err(error) = self.check_live(world) {
            return Err((self, error));
        }
        let only_ours = world
            .bodies
            .get(self.chassis)
            .is_some_and(|body| matches!(body.colliders(), [only] if *only == self.collider));
        if !only_ours {
            return Err((self, VehicleError::ForeignAttachment));
        }
        // `remove_body` also removes attached colliders, which we just checked is only ours.
        let _ = world.remove_body(self.chassis);
        debug_assert!(!world.colliders.contains(self.collider));
        Ok(())
    }
}
