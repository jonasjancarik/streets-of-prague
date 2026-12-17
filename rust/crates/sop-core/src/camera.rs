//! Foreground camera state and chase calculation; gameplay retains the Game::camera API.
mod eye;
use crate::{
    Camera,
    play::{Game, Ground, View},
};
pub use eye::*;
pub const WALK_CAMERA_HEIGHT: f64 = 90.;
impl Game {
    pub fn camera(&mut self, ground: &impl Ground, dt: f64) -> Camera {
        let view = if self.driving {
            self.car_support.view(ground)
        } else {
            self.walker_support.view(ground)
        };
        let ground = &view;
        let (x, y, h) = if self.driving {
            (self.car.x, self.car.y, self.car.h)
        } else {
            (self.walker.x, self.walker.y, self.walker.h)
        };
        let shape = self.car.dimensions();
        let z = ground.height(x, y);
        // main.ts: the shoulder camera rises partway with a captured jump;
        // eye view follows the full offset. Overhead remains ground-relative.
        let z = if !self.driving && (self.view != View::Overhead || self.walker.flight.is_some()) {
            z + self.walker.perch
                + self.walker.z
                    * if self.view == View::Eye || self.walker.flight.is_some() {
                        1.
                    } else {
                        0.35
                    }
        } else {
            z
        };
        if self.view == View::Overhead {
            return Camera {
                eye: [x, z + WALK_CAMERA_HEIGHT, -y + 0.001],
                target: [x, z, -y],
                up: [0., 0., -1.],
                fov: 55.,
                near: 1.,
            };
        }
        if self.view == View::Eye && !self.driving {
            let aim = h + self.orbit_yaw;
            return Camera {
                eye: [x, z + 1.6, -y],
                target: [
                    x + aim.cos() * 10.,
                    z + 1.6 + self.orbit_pitch.tan() * 10.,
                    -(y + aim.sin() * 10.),
                ],
                up: [0., 1., 0.],
                fov: 55.,
                near: 0.2,
            };
        }
        if self.driving && self.orbit_age > 0.4 && self.car.speed() > 0.3 {
            self.orbit_yaw *= (-6. * dt).exp();
            self.orbit_pitch *= (-6. * dt).exp();
        }
        let c = &mut self.camera;
        let fresh = c.fresh || c.mode != self.driving;
        if fresh {
            c.heading.reset(h);
            c.height.reset(z);
            c.reach.reset(if self.driving {
                shape.length / 2. + 5.5
            } else {
                3.6
            });
            c.wide.reset(0.);
            c.mode = self.driving;
            c.fresh = false;
        }
        let slip = if self.driving && self.car.speed() > 1. {
            let raw = (self.car.vy.atan2(self.car.vx) - h)
                .sin()
                .atan2((self.car.vy.atan2(self.car.vx) - h).cos());
            if self.car.forward() > 0. { raw } else { 0. }
        } else {
            0.
        };
        let slip = c.slip.to(slip, dt, 6.);
        let heading = if self.driving {
            c.heading.turn(
                h + 0.55 * slip,
                dt,
                5. + (self.car.speed() / 10.).clamp(0., 2.5),
            )
        } else {
            h
        };
        let aim = heading + self.orbit_yaw;
        let (ca, sa) = (aim.cos(), aim.sin());
        if (z - c.height.x).abs() > 5. {
            c.height.reset(z);
        }
        let z = c.height.to(z, dt, if self.driving { 7. } else { 10. });
        let fast = if self.driving {
            ((self.car.speed() - 0.15) / (28. - 0.15)).clamp(0., 1.)
        } else {
            0.
        };
        let wide = c.wide.to(fast, dt, 2.);
        let limit = if self.driving {
            shape.length / 2. + 5.5 + 1.2 * wide
        } else {
            3.6
        };
        // Source main disables the ground-wall test when on a roof/in flight:
        // the wall below an airborne camera is not an obstacle at its height.
        let ground_collision = self.driving
            || (self.walker.flight.is_none()
                && self.walker_support.level != Some(crate::support::ROOFTOP));
        let mut back = limit;
        let mut d = 0.1;
        while d <= limit {
            if ground_collision && ground.solid(x - ca * d, y - sa * d) {
                back = (d - 0.4_f64).max(0.1);
                break;
            }
            d += 0.1;
        }
        if back < c.reach.x {
            c.reach.reset(back);
        } else {
            c.reach.to(back, dt, if self.driving { 3. } else { 5. });
        }
        back = c.reach.x;
        let shoulder = if self.driving
            || (ground_collision
                && ground.solid(x - ca * back + sa * 0.65, y - sa * back - ca * 0.65))
        {
            0.
        } else {
            0.35 * (back / 3.6).clamp(0., 1.)
        };
        let (sx, sy) = (sa * shoulder, -ca * shoulder);
        let eye_height = if self.driving {
            shape.height + 1.9
        } else {
            let t = ((back - 0.6) / 3.).clamp(0., 1.);
            1.75 + 0.035 + 0.79 * t * t * (3. - 2. * t)
        };
        let ahead = if self.driving { shape.length } else { 4. };
        let into = if self.driving {
            (c.heading.v * 0.12).clamp(-0.3, 0.3)
        } else {
            0.
        };
        let mut result = Camera {
            eye: [x - ca * back + sx, z + eye_height, -(y - sa * back + sy)],
            target: [
                x + (aim + into).cos() * ahead + sx,
                z + if self.driving {
                    shape.height * 0.5
                } else {
                    1.75 - 0.55
                } + self.orbit_pitch.tan() * (back + ahead),
                -(y + (aim + into).sin() * ahead + sy),
            ],
            up: [0., 1., 0.],
            fov: 55. + 7. * wide,
            near: 0.2,
        };
        if let Some(from) = c.blend {
            c.blend_time += dt;
            let t = (c.blend_time / 0.5).clamp(0., 1.);
            let t = t * t * (3. - 2. * t);
            for k in 0..3 {
                result.eye[k] = from.eye[k] + (result.eye[k] - from.eye[k]) * t;
                result.target[k] = from.target[k] + (result.target[k] - from.target[k]) * t;
            }
            result.fov = from.fov + (result.fov - from.fov) * t;
            if c.blend_time >= 0.5 {
                c.blend = None;
            }
        }
        // A transition can sweep across a corner. Clamp its final eye ray too.
        let dx = result.eye[0] - x;
        let dy = -result.eye[2] - y;
        let len = dx.hypot(dy);
        let steps = (len / 0.1).ceil().max(1.) as usize;
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            if ground_collision && ground.solid(x + dx * t, y + dy * t) {
                let safe = ((i as f64 - 3.).max(0.) / steps as f64).max(0.);
                result.eye[0] = x + dx * safe;
                result.eye[2] = -(y + dy * safe);
                break;
            }
        }
        c.last = Some(result);
        result
    }
}
#[derive(Clone, Debug, Default)]
pub struct Spring {
    pub x: f64,
    pub v: f64,
}
impl Spring {
    pub fn reset(&mut self, x: f64) {
        self.x = x;
        self.v = 0.;
    }
    pub fn to(&mut self, target: f64, dt: f64, omega: f64) -> f64 {
        if dt <= 0. {
            return self.x;
        }
        let k = omega * dt;
        let e = 1. / (1. + k + 0.48 * k * k + 0.235 * k * k * k);
        let change = self.x - target;
        let temp = (self.v + omega * change) * dt;
        self.v = (self.v - omega * temp) * e;
        self.x = target + (change + temp) * e;
        self.x
    }
    pub fn turn(&mut self, target: f64, dt: f64, omega: f64) -> f64 {
        self.to(
            self.x + (target - self.x).sin().atan2((target - self.x).cos()),
            dt,
            omega,
        )
    }
}
#[derive(Clone, Debug)]
pub struct Chase {
    pub fresh: bool,
    mode: bool,
    heading: Spring,
    height: Spring,
    reach: Spring,
    wide: Spring,
    slip: Spring,
    pub(crate) last: Option<Camera>,
    pub(crate) blend: Option<Camera>,
    pub(crate) blend_time: f64,
}
impl Default for Chase {
    fn default() -> Self {
        Self {
            fresh: true,
            mode: false,
            heading: Spring::default(),
            height: Spring::default(),
            reach: Spring::default(),
            wide: Spring::default(),
            slip: Spring::default(),
            last: None,
            blend: None,
            blend_time: 0.,
        }
    }
}
