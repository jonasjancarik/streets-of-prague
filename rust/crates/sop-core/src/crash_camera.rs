//! Source crashCam.ts. Only notice() advances observation time. Frame and
//! easing use real seconds and never modify a body or the fixed tick size.
use crate::{Camera, driving::Car, play::Ground};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Moment {
    Hit,
    Roll,
    Air,
    Over,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Angle {
    Side,
    Wide,
    Front,
    Low,
    Rear,
}
impl Angle {
    fn dimensions(self) -> [f64; 3] {
        match self {
            Self::Side => [2.5, 7., 1.1],
            Self::Wide => [5., 12., 2.6],
            Self::Front => [10., 3.5, 0.9],
            Self::Low => [7., 2., 0.45],
            Self::Rear => [-8., 4., 2.2],
        }
    }
}
impl Moment {
    fn suits(self) -> [Angle; 5] {
        use Angle::*;
        match self {
            Self::Hit => [Side, Front, Low, Wide, Rear],
            Self::Roll => [Side, Wide, Front, Rear, Low],
            Self::Air => [Wide, Side, Front, Rear, Low],
            Self::Over => [Wide, Side, Rear, Front, Low],
        }
    }
    fn hold(self) -> f64 {
        match self {
            Self::Hit => 1.3,
            Self::Roll => 1.6,
            Self::Air | Self::Over => 1.,
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Sample {
    key: u64,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    tipped: bool,
    over: bool,
    flying: bool,
    busy: bool,
}
#[derive(Clone, Copy)]
struct Shot {
    name: Angle,
    offset: [f64; 3],
    point: [f64; 3],
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Phase {
    #[default]
    Idle,
    In,
    Hold,
    Out,
}
#[derive(Default)]
pub struct CrashCamera {
    bars: f64,
    bars_from: f64,
    bars_t: f64,
    shown: bool,
    live: bool,
    phase: Phase,
    t: f64,
    pause: f64,
    air: f64,
    still: f64,
    was: Option<Sample>,
    moment: Option<Moment>,
    cut: bool,
    shot: Option<Shot>,
    last: Option<Angle>,
    retry: f64,
}
fn smooth(v: f64) -> f64 {
    let x = v.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
impl CrashCamera {
    pub fn moment(&self) -> Option<Moment> {
        self.moment
    }
    pub fn angle(&self) -> Option<Angle> {
        self.shot.filter(|_| self.cut).map(|s| s.name)
    }
    pub fn notice(&mut self, car: Option<(u64, &Car)>, dt: f64, g: &impl Ground) {
        let Some((key, c)) = car else {
            self.was = None;
            self.air = 0.;
            self.still = 0.;
            return;
        };
        let mut s = Sample {
            key,
            x: c.x,
            y: c.y,
            vx: c.vx,
            vy: c.vy,
            over: c.bridge().is_some_and(|b| b.snapshot().overboard.is_some()),
            tipped: c.rollover().is_some(),
            busy: c.rollover().is_some_and(|r| r.snapshot().moving),
            ..Default::default()
        };
        if self.was.is_none_or(|old| old.key != key) {
            self.still = 0.;
        }
        if let Some(m) = c.external_motion {
            let length = |[x, y, z]: [f64; 3]| crate::damage::length3(x, y, z);
            let tipped = m.up < 0.5;
            self.still = if tipped
                && length(m.linear_velocity) < 0.35
                && length(m.angular_velocity) < 0.35
            {
                self.still + dt
            } else {
                0.
            };
            s.tipped |= tipped;
            s.busy |= tipped && self.still < 0.2;
            s.flying = !m.wheel_contact.iter().any(|&v| v)
                && crate::physical::Physics::external_clearance(c, g).is_some_and(|v| v > 0.6);
        } else if let Some(p) = &c.physical {
            s.tipped |= p.tipped();
            s.busy |= p.tumbling();
            s.flying = !p.any_contact() && p.clearance(g) > 0.6;
        }
        self.observe(s, dt);
    }
    fn observe(&mut self, s: Sample, dt: f64) {
        let Some(old) = self
            .was
            .replace(s)
            .filter(|old| old.key == s.key && (s.x - old.x).hypot(s.y - old.y) <= 10.)
        else {
            self.air = 0.;
            return;
        };
        self.air = if s.flying { self.air + dt } else { 0. };
        if !self.live || self.pause > 0. {
            return;
        }
        let m = if s.over && !old.over {
            Moment::Over
        } else if self.air > 0.25 {
            Moment::Air
        } else if (s.vx - old.vx).hypot(s.vy - old.vy) > 11. && !old.over {
            Moment::Hit
        } else if s.tipped && !old.tipped && old.vx.hypot(old.vy) > 14. {
            Moment::Roll
        } else {
            return;
        };
        if self.phase != Phase::Idle {
            if self.phase == Phase::Hold {
                self.t = self.t.min(0.4);
            }
            return;
        }
        self.moment = Some(m);
        self.phase = Phase::In;
        self.t = 0.;
        self.cut = true;
        self.shot = None;
        self.retry = 0.;
    }
    pub fn step(&mut self, dt: f64, live: bool) -> f64 {
        self.live = live;
        if self.phase == Phase::Idle {
            self.pause = (self.pause - dt).max(0.);
            return 1.;
        }
        if !live {
            self.phase = Phase::Out;
        }
        self.t += dt;
        match self.phase {
            Phase::In => {
                let scale = 1. - 0.7 * smooth(self.t / 0.12);
                if self.t >= 0.12 {
                    self.phase = Phase::Hold;
                    self.t = 0.;
                }
                scale
            }
            Phase::Hold => {
                let busy = self.was.is_some_and(|s| s.over || self.air > 0. || s.busy);
                if (self.t >= self.moment.unwrap().hold() && !busy) || self.t >= 5. {
                    self.phase = Phase::Out;
                    self.t = 0.;
                }
                0.3
            }
            Phase::Out => {
                if self.t >= 0.35 {
                    self.phase = Phase::Idle;
                    self.moment = None;
                    self.cut = false;
                    self.shot = None;
                    self.pause = 10.;
                    1.
                } else {
                    0.3 + 0.7 * smooth(self.t / 0.35)
                }
            }
            Phase::Idle => unreachable!(),
        }
    }

    /// index.html .cinema uses 7vh with a 250ms CSS ease-out transition.
    pub fn bars(&mut self, dt: f64, followed: bool) -> f32 {
        let on = followed && self.angle().is_some();
        if self.shown != on {
            self.shown = on;
            self.bars_from = self.bars;
            self.bars_t = 0.;
        }
        let target = if on { 0.07 } else { 0. };
        if self.bars != target {
            self.bars_t = (self.bars_t + dt / 0.25).min(1.);
            if self.bars_t == 1. {
                self.bars = target;
            } else if self.bars_t > 0. {
                let (mut lo, mut hi) = (0., 1.);
                for _ in 0..18 {
                    let u = (lo + hi) * 0.5;
                    if u * u * (1.74 - 0.74 * u) < self.bars_t {
                        lo = u
                    } else {
                        hi = u
                    }
                }
                self.bars = self.bars_from + (target - self.bars_from) * smooth((lo + hi) * 0.5);
            }
        }
        self.bars as f32
    }
    pub fn pending_cut(&self) -> bool {
        self.cut
    }
    pub fn cancel_cut(&mut self) {
        self.cut = false;
    }
    pub fn frame(
        &mut self,
        key: u64,
        c: &Car,
        dt: f64,
        camera: &mut Camera,
        world: &impl Sight,
        mut draw: impl FnMut() -> f64,
    ) -> bool {
        if !self.cut || self.was.is_none_or(|s| s.key != key) {
            self.cut = false;
            return false;
        }
        let z = if c.external_motion.is_some() || c.physical.is_some() {
            c.origin[2]
        } else {
            world.floor(c.x, c.y)
        };
        let target = [c.x, c.y, z + 0.7];
        let height = |x, y, up: f64| {
            let h = world.floor(x, y);
            if h.is_finite() {
                (h + 0.4).max(z + up)
            } else {
                f64::NAN
            }
        };
        let blocked = |point: [f64; 3]| {
            !point.into_iter().all(f64::is_finite) || world.blocked(target, point)
        };
        self.retry = (self.retry - dt).max(0.);
        if let Some(s) = &mut self.shot {
            let k = 1. - (-1.2 * dt).exp();
            let [x, y, h] = &mut s.point;
            *x += (c.x + s.offset[0] - *x) * k;
            *y += (c.y + s.offset[1] - *y) * k;
            *h += (height(*x, *y, s.offset[2]) - *h) * (1. - (-2. * dt).exp());
            if blocked(s.point) {
                if self.retry > 0. {
                    self.cut = false;
                    return false;
                }
                self.shot = None;
                self.retry = 0.5;
            }
        }
        if self.shot.is_none() {
            let s = self.was.unwrap();
            let a = if s.vx.hypot(s.vy) > 2. {
                s.vy.atan2(s.vx)
            } else {
                c.h
            };
            let (fy, fx) = a.sin_cos();
            let order = self.moment.unwrap().suits();
            let choices = || order[..3].iter().copied().filter(|&n| Some(n) != self.last);
            let pick = choices()
                .nth((draw() * choices().count() as f64) as usize)
                .unwrap();
            let side = if draw() < 0.5 { 1. } else { -1. };
            'search: for near in [1., 0.7, 0.5] {
                for name in std::iter::once(pick).chain(order.into_iter().filter(|&n| n != pick)) {
                    for side in [side, -side] {
                        let [ahead, across, up] = name.dimensions();
                        let ox = (fx * ahead - fy * side * across) * near;
                        let oy = (fy * ahead + fx * side * across) * near;
                        let (x, y) = (c.x + ox, c.y + oy);
                        let point = [x, y, height(x, y, up)];
                        if blocked(point) {
                            continue;
                        }
                        self.last = Some(name);
                        self.shot = Some(Shot {
                            name,
                            point,
                            offset: [ox, oy, up],
                        });
                        break 'search;
                    }
                }
            }
        }
        let Some(shot) = self.shot else {
            self.cut = false;
            return false;
        };
        let [x, y, h] = shot.point;
        camera.eye = [x, h, -y];
        camera.target = [c.x, z + 0.7, -c.y];
        camera.up = [0., 1., 0.];
        camera.fov = 48.;
        true
    }
}
pub trait Sight {
    fn floor(&self, x: f64, y: f64) -> f64;
    fn blocked(&self, from: [f64; 3], to: [f64; 3]) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Road(Cell<usize>);
    impl Sight for Road {
        fn floor(&self, _: f64, _: f64) -> f64 {
            2.
        }
        fn blocked(&self, _: [f64; 3], _: [f64; 3]) -> bool {
            let n = self.0.get();
            self.0.set(n.saturating_sub(1));
            n > 0
        }
    }
    fn hit() -> CrashCamera {
        let mut c = CrashCamera::default();
        c.step(0., true);
        c.observe(
            Sample {
                vx: 12.,
                ..Default::default()
            },
            0.01,
        );
        c.observe(Sample::default(), 0.01);
        assert_eq!(c.moment(), Some(Moment::Hit));
        c
    }
    #[test]
    fn eased_clock_repeated_hit_cooldown_and_exit() {
        let mut c = hit();
        assert_eq!(c.step(0.06, true), 0.65);
        assert!((c.step(0.06, true) - 0.3).abs() < 1e-12);
        assert_eq!(c.step(1.2, true), 0.3);
        c.observe(
            Sample {
                vy: 15.,
                ..Default::default()
            },
            0.01,
        );
        assert_eq!(c.step(0.89, true), 0.3);
        assert_eq!(c.step(0.02, true), 0.3);
        assert!((c.step(0.175, true) - 0.65).abs() < 1e-12);
        assert_eq!(c.step(0.175, true), 1.);
        c.step(9.9, true);
        c.observe(Sample::default(), 0.01);
        assert_eq!(c.moment(), None);
        c.step(0.2, true);
        c.observe(
            Sample {
                vx: 12.,
                ..Default::default()
            },
            0.01,
        );
        assert_eq!(c.moment(), Some(Moment::Hit));
        assert_eq!(c.step(0.35, false), 1.);
    }
    #[test]
    fn trigger_order_air_hold_teleport_and_identity() {
        let mut c = CrashCamera::default();
        c.step(0., true);
        c.observe(
            Sample {
                vx: 30.,
                ..Default::default()
            },
            0.01,
        );
        c.observe(
            Sample {
                x: 11.,
                ..Default::default()
            },
            0.01,
        );
        c.observe(
            Sample {
                key: 1,
                x: 11.,
                vx: 30.,
                ..Default::default()
            },
            0.01,
        );
        assert_eq!(c.moment(), None);
        c.observe(
            Sample {
                key: 1,
                x: 11.,
                over: true,
                tipped: true,
                ..Default::default()
            },
            0.01,
        );
        assert_eq!(c.moment(), Some(Moment::Over));
        let mut c = CrashCamera::default();
        c.step(0., true);
        c.observe(Sample::default(), 0.01);
        let air = Sample {
            flying: true,
            ..Default::default()
        };
        c.observe(air, 0.25);
        assert_eq!(c.moment(), None);
        c.observe(air, 0.01);
        assert_eq!(c.moment(), Some(Moment::Air));
        c.step(0.12, true);
        c.step(2., true);
        assert_eq!(c.step(0.5, true), 0.3);
        let mut c = CrashCamera::default();
        c.step(0., true);
        c.observe(
            Sample {
                vx: 15.,
                ..Default::default()
            },
            0.01,
        );
        c.observe(
            Sample {
                vx: 15.,
                tipped: true,
                ..Default::default()
            },
            0.01,
        );
        assert_eq!(c.moment(), Some(Moment::Roll));
    }
    #[test]
    fn shot_mirror_retry_and_blocked_fallback_preserve_draw_order() {
        let mut c = hit();
        let car = Car::new(0., 0., 0.);
        let road = Road(Cell::new(1));
        let mut cam = Camera {
            eye: [0.; 3],
            target: [0.; 3],
            up: [0., 1., 0.],
            fov: 55.,
            near: 0.1,
        };
        let count = Cell::new(0);
        let random = || {
            count.set(count.get() + 1);
            0.
        };
        assert!(c.frame(0, &car, 0., &mut cam, &road, random));
        assert_eq!(cam.eye, [2.5, 3.1, 7.]);
        assert_eq!(cam.fov, 48.);
        assert!((0.035..0.07).contains(&c.bars(0.125, true)));
        assert_eq!(c.bars(0.125, true), 0.07);
        assert_eq!(c.bars(0.25, false), 0.);
        assert_eq!(count.get(), 2);
        assert!(c.frame(0, &car, 0.01, &mut cam, &road, random));
        assert_eq!(count.get(), 2);
        road.0.set(1);
        assert!(c.frame(0, &car, 0.01, &mut cam, &road, random));
        assert_eq!(c.angle(), Some(Angle::Front));
        assert_eq!(count.get(), 4);
        road.0.set(1);
        assert!(!c.frame(0, &car, 0.01, &mut cam, &road, random));
        assert_eq!(count.get(), 4);
        let mut c = hit();
        road.0.set(30);
        assert!(!c.frame(0, &car, 0.01, &mut cam, &road, random));
        assert_eq!(road.0.get(), 0);
        assert_eq!(count.get(), 6);
        assert_eq!(c.moment(), Some(Moment::Hit));
    }
}
