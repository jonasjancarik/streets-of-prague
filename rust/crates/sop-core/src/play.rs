//! One foreground player and one hatchback; reference dt clamp and ordered updates.
use crate::{
    Camera,
    driving::{Car, Controls, HEIGHT, LENGTH, WIDTH},
};
use serde::{Deserialize, Serialize};
pub trait Ground {
    fn height(&self, x: f64, y: f64) -> f64;
    fn solid(&self, x: f64, y: f64) -> bool;
    fn ready(&self, _x: f64, _y: f64) -> bool {
        true
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        self.height(x, y)
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        if level == 0 {
            self.height(x, y)
        } else {
            f64::NAN
        }
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.level_height(x, y, level)
    }
    fn each_level(&self, _x: f64, _y: f64, _visit: &mut dyn FnMut(i32, f64)) {}
    fn has_levels(&self, _x: f64, _y: f64) -> bool {
        false
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        if self.solid(x, y) { 255 } else { 0 }
    }
    fn cell_at(&self, x: f64, y: f64, _level: i32, _z: f64) -> u8 {
        self.base_cell(x, y)
    }
    fn revision(&self, _x: f64, _y: f64) -> u64 {
        0
    }
}
impl<T: Ground + ?Sized> Ground for std::sync::Arc<T> {
    fn height(&self, x: f64, y: f64) -> f64 {
        (**self).height(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        (**self).solid(x, y)
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        (**self).ready(x, y)
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        (**self).terrain_height(x, y)
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        (**self).level_height(x, y, level)
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        (**self).raw_level_height(x, y, level)
    }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        (**self).each_level(x, y, visit)
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        (**self).has_levels(x, y)
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        (**self).base_cell(x, y)
    }
    fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        (**self).cell_at(x, y, level, z)
    }
    fn revision(&self, x: f64, y: f64) -> u64 {
        (**self).revision(x, y)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Walker {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub speed: f64,
    pub phase: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    #[default]
    Third,
    Overhead,
    Eye,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub walker: Walker,
    pub car: Car,
    #[serde(default)]
    pub walker_support: crate::support::Support,
    #[serde(default)]
    pub car_support: crate::support::Support,
    pub driving: bool,
    pub paused: bool,
    pub elapsed: f64,
    pub view: View,
    pub orbit_yaw: f64,
    pub orbit_pitch: f64,
    pub collisions: u64,
    pub last_impact: f64,
    pub distance_walked: f64,
    pub distance_driven: f64,
    #[serde(skip)]
    pub camera: Chase,
    #[serde(skip)]
    orbit_age: f64,
}
impl Default for Game {
    fn default() -> Self {
        Self {
            walker: Walker {
                x: 2.7,
                y: -184.,
                h: std::f64::consts::FRAC_PI_2,
                speed: 0.,
                phase: 0.,
            },
            car: Car::new(1., -179., std::f64::consts::FRAC_PI_2),
            walker_support: Default::default(),
            car_support: Default::default(),
            driving: false,
            paused: false,
            elapsed: 0.,
            view: View::default(),
            orbit_yaw: 0.,
            orbit_pitch: 0.,
            collisions: 0,
            last_impact: 0.,
            distance_walked: 0.,
            distance_driven: 0.,
            camera: Chase::default(),
            orbit_age: 0.,
        }
    }
}
impl Game {
    pub fn refresh_support(&mut self, ground: &impl Ground) {
        if ground.ready(self.car.x, self.car.y) {
            self.car_support.track(ground, self.car.x, self.car.y);
        }
        if ground.ready(self.walker.x, self.walker.y) {
            self.walker_support
                .track(ground, self.walker.x, self.walker.y);
        }
    }
    pub fn active_ground<'a, G: Ground>(&'a self, world: &'a G) -> crate::support::View<'a, G> {
        if self.driving {
            self.car_support.view(world)
        } else {
            self.walker_support.view(world)
        }
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn orbit(&mut self, yaw: f64, pitch: f64) {
        self.orbit_yaw = yaw;
        self.orbit_pitch = pitch.clamp(-0.65, 0.8);
        self.orbit_age = 0.;
    }
    pub fn interact(&mut self, ground: &impl Ground) -> bool {
        if self.paused || self.car.speed() > 1. {
            return false;
        }
        if !ground.ready(self.car.x, self.car.y) || !ground.ready(self.walker.x, self.walker.y) {
            return false;
        }
        self.refresh_support(ground);
        if !self.driving {
            if (self.walker.x - self.car.x).hypot(self.walker.y - self.car.y) > 4.5
                || self
                    .walker_support
                    .height
                    .zip(self.car_support.height)
                    .is_some_and(|(a, b)| (a - b).abs() > 3.)
            {
                return false;
            }
            self.driving = true;
        } else {
            let (c, s) = (self.car.h.cos(), self.car.h.sin());
            let mut exit = None;
            for side in [1., -1.] {
                for along in [0., -1.5, 1.5] {
                    let x = self.car.x + c * along - s * side * (WIDTH / 2. + 0.75);
                    let y = self.car.y + s * along + c * side * (WIDTH / 2. + 0.75);
                    if !foot_blocked(&self.car_support.view(ground), x, y) {
                        exit = Some((x, y));
                        break;
                    }
                }
                if exit.is_some() {
                    break;
                }
            }
            let Some((x, y)) = exit else {
                return false;
            };
            self.walker.x = x;
            self.walker.y = y;
            self.walker.h = self.car.h;
            self.walker.speed = 0.;
            self.walker_support = self.car_support.clone();
            self.walker_support.track(ground, x, y);
            self.driving = false;
        }
        self.orbit_yaw = 0.;
        self.orbit_pitch = 0.;
        self.camera.blend = self.camera.last;
        self.camera.blend_time = 0.;
        self.camera.fresh = true;
        true
    }
    pub fn tick(&mut self, ground: &impl Ground, ctl: Controls, dt: f64) {
        if self.paused || !dt.is_finite() || dt <= 0. {
            return;
        }
        let dt = dt.min(0.05);
        self.elapsed += dt;
        self.orbit_age += dt;
        self.last_impact = 0.;
        self.refresh_support(ground);
        let landing = self.car.velocity(
            if self.driving {
                ctl
            } else {
                Controls {
                    handbrake: true,
                    ..Default::default()
                }
            },
            &self.car_support.view(ground),
            dt,
        );
        if landing > 0.8 {
            self.last_impact = landing * 2.2;
            self.car.damage += landing * 2. * 0.85;
        }
        let before = [self.car.x, self.car.y];
        let steps = (self.car.speed() * dt / 0.25).ceil().max(1.) as usize;
        for _ in 0..steps {
            self.car.x += self.car.vx * dt / steps as f64;
            self.car.y += self.car.vy * dt / steps as f64;
            if ground.ready(self.car.x, self.car.y) {
                self.car_support.track(ground, self.car.x, self.car.y);
            }
            let car_ground = self.car_support.view(ground);
            let mut normal = [0., 0.];
            let mut count = 0.;
            let mut centre = [0., 0.];
            for [x, y] in self.car.outline() {
                if car_ground.solid(x, y) {
                    normal[0] += (car_ground.solid(x - 0.7, y) as u8 as f64)
                        - (car_ground.solid(x + 0.7, y) as u8 as f64);
                    normal[1] += (car_ground.solid(x, y - 0.7) as u8 as f64)
                        - (car_ground.solid(x, y + 0.7) as u8 as f64);
                    centre[0] += x;
                    centre[1] += y;
                    count += 1.;
                }
            }
            if count == 0. {
                continue;
            }
            let mut length = normal[0].hypot(normal[1]);
            if length < 1e-6 {
                normal = [-self.car.vx, -self.car.vy];
                length = normal[0].hypot(normal[1]).max(1.);
            }
            normal[0] /= length;
            normal[1] /= length;
            for _ in 0..30 {
                self.car.x += normal[0] * 0.06;
                self.car.y += normal[1] * 0.06;
                if !self.car.outline().any(|[x, y]| car_ground.solid(x, y)) {
                    break;
                }
            }
            let vn = self.car.vx * normal[0] + self.car.vy * normal[1];
            if vn < 0. {
                self.car.vx = (self.car.vx - 1.3 * vn * normal[0]) * 0.92;
                self.car.vy = (self.car.vy - 1.3 * vn * normal[1]) * 0.92;
                self.car.w += ((centre[0] / count - self.car.x) * normal[1]
                    - (centre[1] / count - self.car.y) * normal[0])
                    * vn
                    * 0.09;
                self.car.damage += (-vn - 3.).max(0.) * 0.85;
                self.last_impact = self.last_impact.max(-vn);
                self.collisions += 1;
            }
        }
        self.distance_driven += (self.car.x - before[0]).hypot(self.car.y - before[1]);
        if ground.ready(self.car.x, self.car.y) {
            self.car_support.track(ground, self.car.x, self.car.y);
        }
        if !self.driving {
            let walk_ground = self.walker_support.view(ground);
            let w = &mut self.walker;
            w.h += ctl.steer * (if ctl.run { 3.6 } else { 4.2 }) * dt;
            let target = if ctl.throttle > 0. {
                ctl.throttle * (if ctl.run { 7.5 } else { 3.6 })
            } else {
                ctl.throttle * 2.
            };
            w.speed += (target - w.speed) * (dt * 10.).min(1.);
            let (dx, dy) = (w.h.cos() * w.speed * dt, w.h.sin() * w.speed * dt);
            let car_solid = |x: f64, y: f64| {
                // main.ts apart(): traffic on another deck cannot touch a walker.
                if self
                    .walker_support
                    .height
                    .zip(self.car_support.height)
                    .is_some_and(|(a, b)| (a - b).abs() > 3.)
                {
                    return false;
                }
                let (c, s) = (self.car.h.cos(), self.car.h.sin());
                let (dx, dy) = (x - self.car.x, y - self.car.y);
                (dx * c + dy * s).abs() < LENGTH / 2. + 0.25
                    && (-dx * s + dy * c).abs() < WIDTH / 2. + 0.25
            };
            let before = [w.x, w.y];
            if !foot_blocked(&walk_ground, w.x + dx, w.y) && !car_solid(w.x + dx, w.y) {
                w.x += dx;
            }
            if !foot_blocked(&walk_ground, w.x, w.y + dy) && !car_solid(w.x, w.y + dy) {
                w.y += dy;
            }
            let distance = (w.x - before[0]).hypot(w.y - before[1]);
            self.distance_walked += distance;
            w.phase += distance / 1.6;
            if ground.ready(w.x, w.y) {
                self.walker_support.track(ground, w.x, w.y);
            }
        }
    }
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
        let z = ground.height(x, y);
        if self.view == View::Overhead {
            return Camera {
                eye: [x, z + 100., -y + 0.001],
                target: [x, z, -y],
                up: [0., 0., -1.],
                fov: 55.,
            };
        }
        if self.view == View::Eye {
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
            c.reach
                .reset(if self.driving { LENGTH / 2. + 5.5 } else { 3.6 });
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
            LENGTH / 2. + 5.5 + 1.2 * wide
        } else {
            3.6
        };
        let mut back = limit;
        let mut d = 0.1;
        while d <= limit {
            if ground.solid(x - ca * d, y - sa * d) {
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
        let shoulder =
            if self.driving || ground.solid(x - ca * back + sa * 0.65, y - sa * back - ca * 0.65) {
                0.
            } else {
                0.35 * (back / 3.6).clamp(0., 1.)
            };
        let (sx, sy) = (sa * shoulder, -ca * shoulder);
        let eye_height = if self.driving {
            HEIGHT + 1.9
        } else {
            let t = ((back - 0.6) / 3.).clamp(0., 1.);
            1.75 + 0.035 + 0.79 * t * t * (3. - 2. * t)
        };
        let ahead = if self.driving { LENGTH } else { 4. };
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
                    HEIGHT * 0.5
                } else {
                    1.75 - 0.55
                } + self.orbit_pitch.tan() * (back + ahead),
                -(y + (aim + into).sin() * ahead + sy),
            ],
            up: [0., 1., 0.],
            fov: 55. + 7. * wide,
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
            if ground.solid(x + dx * t, y + dy * t) {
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
fn foot_blocked(g: &impl Ground, x: f64, y: f64) -> bool {
    [[0., 0.], [0.25, 0.], [-0.25, 0.], [0., 0.25], [0., -0.25]]
        .iter()
        .any(|p| g.solid(x + p[0], y + p[1]))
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
    last: Option<Camera>,
    blend: Option<Camera>,
    blend_time: f64,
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
