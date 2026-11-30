//! One foreground player and car; reference dt clamp and ordered updates.
pub use crate::camera::{Chase, Spring};
use crate::driving::{Car, Controls};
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
    /// None means absent tile data; false means loaded dry/closed water.
    fn water_at(&self, _x: f64, _y: f64) -> Option<bool> {
        None
    }
    fn water_height(&self, _x: f64, _y: f64) -> f64 {
        f64::NAN
    }
    fn rooftop_at(&self, _x: f64, _y: f64) -> f64 {
        f64::NEG_INFINITY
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
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        (**self).water_at(x, y)
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        (**self).water_height(x, y)
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        (**self).rooftop_at(x, y)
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
pub use crate::player::Walker;
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    #[default]
    Third,
    Overhead,
    Eye,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayOptions {
    /// Host proves the visible canopy's retained resources are prepared.
    pub canopy_ready: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub walker: Walker,
    pub car: Car,
    #[serde(default)]
    pub walker_support: crate::support::Support,
    #[serde(default)]
    pub car_support: crate::support::Support,
    #[serde(default)]
    pub boarding: crate::boarding::Boarding,
    #[serde(skip)]
    pub player_outcomes: crate::flight::PlayerOutcomes,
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
    pub(crate) orbit_age: f64,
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
                ..Default::default()
            },
            car: Car::new(1., -179., std::f64::consts::FRAC_PI_2),
            walker_support: Default::default(),
            car_support: Default::default(),
            boarding: Default::default(),
            player_outcomes: Default::default(),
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
    /// Source player's E: doors and approach are played out.
    pub fn interact(&mut self, ground: &impl Ground) -> bool {
        self.interact_mode(ground, false)
    }
    /// Source internal/test enterOrExit(quick=true), explicitly requested by caller.
    pub fn interact_quick(&mut self, ground: &impl Ground) -> bool {
        self.interact_mode(ground, true)
    }
    fn sync_boarding_doors(&mut self, previous: u8) {
        for n in 1..=4 {
            let on = self.boarding.open_doors.contains(&n);
            if on != (previous & (1 << (n - 1)) != 0) {
                self.car.open_door(n, on);
            }
        }
    }
    fn boarding_camera_transition(&mut self) {
        self.orbit_yaw = 0.;
        self.orbit_pitch = 0.;
        self.camera.blend = self.camera.last;
        self.camera.blend_time = 0.;
        self.camera.fresh = true;
    }
    fn leave_car(&mut self, ground: &impl Ground, at: [f64; 2]) {
        [self.walker.x, self.walker.y] = at;
        self.walker.h = self.car.h;
        self.walker_support = self.car_support.clone();
        self.walker_support.track(ground, at[0], at[1]);
        self.driving = false;
        self.boarding_camera_transition();
    }
    fn interact_mode(&mut self, ground: &impl Ground, quick: bool) -> bool {
        if self.paused || self.walker.flight.is_some() {
            return false;
        }
        if self.boarding.active() {
            if quick || self.boarding.walking() {
                let previous = self.boarding.door_mask();
                self.boarding.cancel(&self.car, &mut self.walker);
                self.sync_boarding_doors(previous);
            }
            if !quick {
                return true;
            }
        }
        self.refresh_support(ground);
        let Some(plan) = self.interaction_plan(ground) else {
            return false;
        };
        let previous = self.boarding.door_mask();
        match plan {
            crate::interaction::Plan::Enter { approach, .. } => {
                if !quick && let Some(approach) = approach {
                    // There is no produced occupant in the foreground hatch yet.
                    self.boarding.enter(&self.walker, approach.door, false);
                } else {
                    self.walker.perch = 0.;
                    self.driving = true;
                    self.boarding_camera_transition();
                }
            }
            crate::interaction::Plan::Exit { approach, .. } => {
                if !quick {
                    self.boarding.exit(&self.car, approach.door);
                } else {
                    self.leave_car(ground, approach.beside);
                }
            }
        }
        self.sync_boarding_doors(previous);
        true
    }
    /// Source CarPool.render door clock; never advances player/physics clocks.
    /// Returns source door-shut events for an eventual audio consumer.
    pub fn advance_presentation(&mut self, dt: f64) -> u8 {
        if !dt.is_finite() || dt < 0. {
            return 0;
        }
        self.car.swing_doors(dt)
    }
    fn boarding_ready(&self, ground: &impl Ground) -> bool {
        let Some(play) = self.boarding.play else {
            return true;
        };
        let v = self.car.interaction_vehicle();
        let door = play.door();
        let seat = v.seat(door);
        let beside = v.beside(door, 0.55);
        let points = if matches!(play, crate::boarding::Play::In { .. }) {
            [
                seat,
                beside,
                [self.walker.x, self.walker.y],
                v.goal(door, [self.walker.x, self.walker.y]),
            ]
        } else {
            [seat, beside, seat, beside]
        };
        ground.ready(self.car.x, self.car.y)
            && points.iter().all(|p| {
                [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
                    .iter()
                    .all(|d| ground.ready(p[0] + d[0], p[1] + d[1]))
            })
    }
    /// Source selection/approach geometry consumed by timed and quick boarding.
    /// It returns owned values and never retains tile/world references.
    pub fn interaction_plan(&self, ground: &impl Ground) -> Option<crate::interaction::Plan> {
        use crate::interaction::{Plan, reachable};
        if self.paused
            || self.walker.flight.is_some()
            || self.boarding.active()
            || !ground.ready(self.car.x, self.car.y)
            || !self.car.interaction_geometry.valid()
        {
            return None;
        }
        let mut car_support = self.car_support.clone();
        car_support.track(ground, self.car.x, self.car.y);
        let vehicle = self.car.interaction_vehicle();
        let ready = |x: f64, y: f64| {
            [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
                .iter()
                .all(|d| ground.ready(x + d[0], y + d[1]))
        };
        if self.driving {
            let view = car_support.view(ground);
            let door = vehicle.exit_door(|[x, y]| !ready(x, y) || foot_blocked(&view, x, y))?;
            let mut approach = vehicle.approach(door, [self.car.x, self.car.y]);
            approach.goal = approach.beside;
            Some(Plan::Exit {
                approach,
                support_level: car_support.level,
            })
        } else {
            if self.walker.down > 0.
                || self.walker_support.level == Some(crate::support::ROOFTOP)
                || !ground.ready(self.walker.x, self.walker.y)
            {
                return None;
            }
            let mut walker_support = self.walker_support.clone();
            walker_support.track(ground, self.walker.x, self.walker.y);
            if walker_support.level == Some(crate::support::ROOFTOP)
                || !reachable(
                    vehicle,
                    [self.walker.x, self.walker.y],
                    walker_support.height,
                    car_support.height,
                )
            {
                return None;
            }
            let view = walker_support.view(ground);
            let approach = vehicle
                .entry_door([self.walker.x, self.walker.y], |[x, y]| {
                    !ready(x, y) || foot_blocked(&view, x, y)
                })
                .map(|door| vehicle.approach(door, [self.walker.x, self.walker.y]));
            Some(Plan::Enter {
                approach,
                support_level: car_support.level,
            })
        }
    }
    pub fn tick(&mut self, ground: &impl Ground, ctl: Controls, dt: f64) {
        self.tick_with_options(ground, ctl, dt, PlayOptions::default());
    }
    /// Shared preflight lets host Clock/Health run before movement without
    /// advancing them on a native streaming/paused admission failure.
    pub fn step_ready(&self, ground: &impl Ground, dt: f64) -> bool {
        !self.paused
            && dt.is_finite()
            && dt > 0.
            && (!self.boarding.active() || self.walker.down > 0. || self.boarding_ready(ground))
    }
    pub fn tick_with_options(
        &mut self,
        ground: &impl Ground,
        ctl: Controls,
        dt: f64,
        options: PlayOptions,
    ) {
        self.player_outcomes = Default::default();
        if !self.step_ready(ground, dt) {
            return;
        }
        let dt = dt.min(0.05);
        let scripted = self.boarding.active();
        self.elapsed += dt;
        self.orbit_age += dt;
        self.last_impact = 0.;
        self.refresh_support(ground);
        let ctl = if scripted {
            let previous = self.boarding.door_mask();
            if self.walker.down > 0. {
                self.boarding.cancel(&self.car, &mut self.walker);
            } else {
                let events = self.boarding.update(
                    &mut self.car,
                    &mut self.walker,
                    dt,
                    if self.view == View::Overhead {
                        1.35
                    } else {
                        1.
                    },
                    |_| false,
                );
                if let Some(at) = events.left {
                    self.leave_car(ground, at);
                }
                if events.seated {
                    self.walker.perch = 0.;
                    self.driving = true;
                    self.boarding_camera_transition();
                }
            }
            self.sync_boarding_doors(previous);
            if !self.driving && ground.ready(self.walker.x, self.walker.y) {
                self.walker_support
                    .track(ground, self.walker.x, self.walker.y);
            }
            Controls {
                handbrake: true,
                ..Default::default()
            }
        } else {
            ctl
        };
        let landing = self
            .car
            .velocity(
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
            )
            .expect("the current MVP admits a validated four-wheel car only");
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
        if !self.driving && !scripted {
            let ctl = self.on_foot_controls(ctl);
            let collision_support = self.walker_support.clone();
            let walk_ground = collision_support.view(ground);
            let w = &mut self.walker;
            let car_apart = self
                .walker_support
                .height
                .zip(self.car_support.height)
                .is_some_and(|(a, b)| (a - b).abs() > 3.);
            let car_solid = |x: f64, y: f64| {
                let shape = self.car.dimensions();
                // main.ts apart(): traffic on another deck cannot touch a walker.
                if car_apart {
                    return false;
                }
                let (c, s) = (self.car.h.cos(), self.car.h.sin());
                let (dx, dy) = (x - self.car.x, y - self.car.y);
                (dx * c + dy * s).abs() < shape.length / 2. + 0.25
                    && (-dx * s + dy * c).abs() < shape.width / 2. + 0.25
            };
            let before = [w.x, w.y];
            self.player_outcomes = w.update_world(
                dt,
                ctl,
                &mut self.walker_support,
                ground,
                |x, y| foot_blocked(&walk_ground, x, y) || car_solid(x, y),
                crate::flight::MotionOptions {
                    figure_size: if self.view == View::Overhead {
                        1.35
                    } else {
                        1.
                    },
                    allow_deploy: options.canopy_ready,
                },
            );
            let distance = (w.x - before[0]).hypot(w.y - before[1]);
            self.distance_walked += distance;
            if ground.ready(w.x, w.y) {
                self.walker_support.track(ground, w.x, w.y);
            }
        }
    }
    /// Source host composition shared by keyboard, touch, gamepad and replay.
    /// Street views move across the screen; looking turns the on-foot body.
    pub fn on_foot_controls(&mut self, mut ctl: Controls) -> Controls {
        if self.view == View::Overhead {
            return ctl;
        }
        if self.walker.flight.is_none()
            && let Some(aim) = ctl.aim
        {
            ctl.throttle = aim.h.sin() * aim.mag;
            ctl.steer = -aim.h.cos() * aim.mag;
            ctl.run |= aim.mag > 0.9;
            ctl.aim = None;
        }
        if self.orbit_yaw != 0. && self.walker.down <= 0. {
            self.walker.h += self.orbit_yaw;
            self.orbit_yaw = 0.;
        }
        ctl.strafe = true;
        ctl
    }
}
fn foot_blocked(g: &impl Ground, x: f64, y: f64) -> bool {
    [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
        .iter()
        .any(|p| g.solid(x + p[0], y + p[1]))
}
