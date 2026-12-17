//! Source physical.rs sliding intensity evaluated from the accepted R2 rays.
//! This is read-only presentation data. No second tire solve or body writes.
use super::{Drive, FIXED_DT, Hatch, Vector};
use sop_core::damage::WheelDamage;

pub(super) struct Inputs {
    pub velocity: Vector,
    pub omega: Vector,
    pub com: Vector,
    pub speed: f64,
    pub brake: f64,
    pub handbrake: bool,
    pub pull: f64,
    pub braking: f64,
    pub engine: f64,
    pub driven_front: f64,
    pub road: f64,
}
impl Hatch {
    pub(super) fn sample_skid(&mut self, input: Inputs, damage: [WheelDamage; 4]) {
        self.rear_lock +=
            (f64::from(input.handbrake) - self.rear_lock) * (1. - (-14. * FIXED_DT).exp());
        let tall = ((self.spec.height - 1.45) / 0.85).clamp(0., 1.);
        let front_share = match self.spec.drive {
            Drive::Fwd => 0.6,
            Drive::Rwd => 0.51,
            Drive::Awd => 0.55,
        };
        let grip = (1.02 * self.spec.grip / 8.5).clamp(0.85, 1.1);
        self.skid = [0.; 2];
        for (i, wheel) in self.vehicle.controller().wheels().iter().enumerate() {
            let hit = wheel.raycast_info();
            if !hit.is_in_contact || wheel.wheel_suspension_force <= 0. {
                continue;
            }
            let front = i < 2;
            let share = if front { front_share } else { 1. - front_share };
            let static_load = self.mass * 9.81 * share * 0.5;
            let load = wheel
                .wheel_suspension_force
                .min(wheel.max_suspension_force)
                .min(3.5 * static_load);
            let normal = hit.contact_normal_ws;
            let axis = normal.cross(wheel.axle());
            let norm = axis.length();
            if norm == 0. {
                continue;
            }
            let heading = axis / norm;
            let velocity = input.velocity + input.omega.cross(hit.contact_point_ws - input.com);
            let along = velocity.dot(heading);
            let across = velocity.dot(normal.cross(heading));
            let most = grip
                * damage[i].grip
                * input.road
                * (1. - 0.05 * (load / static_load - 1.)).clamp(0.88, 1.04)
                * load;
            if most <= 0. {
                continue;
            }
            let driven = if front {
                input.driven_front
            } else {
                1. - input.driven_front
            };
            let drive = sop_core::physical::traction_control(input.pull * driven * 0.5, most, input.road);
            let resist = input.braking
                * if front {
                    0.67
                } else {
                    0.33 * (1. - self.rear_lock)
                }
                * 0.5
                + (0.016 + damage[i].scrub) * load
                + input.engine * driven * 0.5;
            let stop = resist
                .min(0.97 * most)
                .min(along.abs() * self.mass / 4. / FIXED_DT);
            let u = (drive - along.signum() * stop) / most;
            let shape = if front { 1.45 } else { 1.2 };
            let stiff = (std::f64::consts::PI / (2. * shape)).tan();
            let sx = if u.abs() <= 1. {
                (u.abs().asin() / shape).tan() / stiff
            } else {
                1. + (u.abs() - 1.) * 3.
            };
            let angle = if front {
                8.5 + 2. * tall
            } else {
                6. + 1.5 * tall
            };
            let peak = angle.to_radians().tan() * (load / static_load).clamp(0.3, 3.).sqrt();
            let sy = across / (along.abs().max(2.) * peak);
            let mut slide = ((sx.hypot(sy) - 1.1) * 1.4).clamp(0., 1.)
                * (along.hypot(across) / 3.).clamp(0., 1.);
            if !front {
                slide = slide.max(self.rear_lock * (input.speed / 4.).clamp(0., 0.92));
            }
            if input.brake > 0. && input.speed > 4. {
                slide = slide.max(0.3 * input.brake);
            }
            self.skid[i / 2] = self.skid[i / 2].max(slide);
        }
    }
}
