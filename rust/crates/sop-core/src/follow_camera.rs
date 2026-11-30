//! Exact source followCamera.ts controller, independent of Game's MVP camera.
//! Geometry preparation and actual rendered incoming pose belong to the host.
use crate::{Camera, interaction::distance};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU64;
#[path = "follow_camera_host.rs"]
pub mod host;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowKey {
    host: NonZeroU64,
    object: NonZeroU64,
}
impl FollowKey {
    /// Source object identity, not a recyclable render ID. The host must preserve
    /// it for the object's lifetime and never reuse a retired (host, object).
    pub fn new(host: u64, object: u64) -> Option<Self> {
        Some(Self {
            host: NonZeroU64::new(host)?,
            object: NonZeroU64::new(object)?,
        })
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Followed {
    pub key: FollowKey,
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub vx: f64,
    pub vy: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Foot {
    pub x: f64,
    pub y: f64,
    pub h: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Incoming {
    pub position: [f64; 3],
    pub direction: [f64; 3],
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ChaseOptions {
    pub ground: f64,
    pub len: f64,
    pub tall: f64,
    pub car: bool,
    pub tram: bool,
    pub forward_speed: f64,
    pub slide: bool,
    pub yaw: f64,
    pub pitch: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct FootOptions {
    pub base: f64,
    pub yaw: f64,
    pub pitch: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Unready,
    Invalid,
    Limit,
}
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub centre: [f64; 2],
    pub radius: f64,
    pub max_queries: usize,
}
/// Pure prepared base-world-grid queries. No actor mutations/RNG; repeated same
/// input after a camera rollback must be equivalent. Missing data is an error.
pub trait Blocked {
    fn prepare(&mut self, bounds: Bounds) -> Result<(), Error>;
    fn at(&mut self, x: f64, y: f64) -> Result<bool, Error>;
}
pub enum Collision<'a> {
    /// Only a source-absent callback (roof/flight/deep/covered), not missing data.
    Absent,
    Prepared(&'a mut dyn Blocked),
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Spring {
    pub x: f64,
    pub v: f64,
    pub omega: f64,
}
impl Spring {
    const fn new(omega: f64) -> Self {
        Self {
            x: 0.,
            v: 0.,
            omega,
        }
    }
    fn reset(&mut self, x: f64) {
        self.x = x;
        self.v = 0.;
    }
    fn to(&mut self, target: f64, dt: f64, omega: f64) -> f64 {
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
    fn toward(&mut self, target: f64, dt: f64) -> f64 {
        self.to(target, dt, self.omega)
    }
    fn turn(&mut self, target: f64, dt: f64, omega: f64) -> f64 {
        self.to(self.x + turn(self.x, target), dt, omega)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Chase,
    Foot,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Snapshot {
    pub position: [f64; 3],
    pub target: [f64; 3],
    pub fov: f64,
    pub chased: Option<FollowKey>,
    pub mode: Option<Mode>,
    pub heading: Spring,
    pub height: Spring,
    pub reach: Spring,
    pub wide: Spring,
    pub slip: f64,
    pub last_x: f64,
    pub last_y: f64,
    pub foot_height: Spring,
    pub foot_back: Spring,
    pub shoulder: Spring,
    pub from_pos: [f64; 3],
    pub from_target: [f64; 3],
    pub blend: f64,
    pub look_yaw: Spring,
    pub look_pitch: Spring,
}
#[derive(Clone, Copy, Debug)]
pub struct FollowCamera {
    state: Snapshot,
}
impl Default for FollowCamera {
    fn default() -> Self {
        Self {
            state: Snapshot {
                position: [0.; 3],
                target: [0.; 3],
                fov: 55.,
                chased: None,
                mode: None,
                heading: Spring::new(5.),
                height: Spring::new(7.),
                reach: Spring::new(3.),
                wide: Spring::new(2.),
                slip: 0.,
                last_x: 0.,
                last_y: 0.,
                foot_height: Spring::new(10.),
                foot_back: Spring::new(5.),
                shoulder: Spring::new(5.),
                from_pos: [0.; 3],
                from_target: [0.; 3],
                blend: 0.,
                look_yaw: Spring::new(6.),
                look_pitch: Spring::new(6.),
            },
        }
    }
}
fn turn(a: f64, b: f64) -> f64 {
    (b - a).sin().atan2((b - a).cos())
}
fn finite(values: impl IntoIterator<Item = f64>) -> Result<(), Error> {
    if values.into_iter().all(f64::is_finite) {
        Ok(())
    } else {
        Err(Error::Invalid)
    }
}
fn dt_ok(dt: f64) -> Result<(), Error> {
    finite([dt])?;
    if dt < 0. { Err(Error::Invalid) } else { Ok(()) }
}
struct Queries<'a> {
    provider: Option<&'a mut dyn Blocked>,
    remaining: usize,
}
impl<'a> Queries<'a> {
    fn new(collision: Collision<'a>, bounds: Bounds, limit: usize) -> Result<Self, Error> {
        finite([bounds.centre[0], bounds.centre[1], bounds.radius])?;
        if bounds.radius < 0. {
            return Err(Error::Invalid);
        }
        let provider = match collision {
            Collision::Absent => None,
            Collision::Prepared(p) => {
                if bounds.max_queries > limit {
                    return Err(Error::Limit);
                }
                p.prepare(bounds)?;
                Some(p)
            }
        };
        Ok(Self {
            provider,
            remaining: limit,
        })
    }
    fn enabled(&self) -> bool {
        self.provider.is_some()
    }
    fn at(&mut self, x: f64, y: f64) -> Result<bool, Error> {
        finite([x, y])?;
        self.remaining = self.remaining.checked_sub(1).ok_or(Error::Limit)?;
        self.provider.as_mut().ok_or(Error::Invalid)?.at(x, y)
    }
}
impl FollowCamera {
    fn check(&self) -> Result<(), Error> {
        let s = self.state;
        for v in [
            s.heading,
            s.height,
            s.reach,
            s.wide,
            s.foot_height,
            s.foot_back,
            s.shoulder,
            s.look_yaw,
            s.look_pitch,
        ] {
            finite([v.x, v.v, v.omega])?;
        }
        finite(s.position)?;
        finite(s.target)?;
        finite(s.from_pos)?;
        finite(s.from_target)?;
        finite([s.fov, s.slip, s.last_x, s.last_y, s.blend])
    }
    pub fn snapshot(&self) -> Snapshot {
        self.state
    }
    pub fn rest(&mut self) {
        self.state.mode = None;
        self.state.chased = None;
        self.state.blend = 0.;
    }
    pub fn recentre(&mut self, eyes: &mut host::Eyes, dt: f64) -> Result<(), Error> {
        dt_ok(dt)?;
        finite([eyes.yaw, eyes.pitch, eyes.still.unwrap_or(1.)])?;
        let mut candidate = *self;
        let mut next = *eyes;
        candidate.recentre_inner(&mut next, dt);
        candidate.check()?;
        finite([next.yaw, next.pitch, next.still.unwrap_or(1.)])?;
        *self = candidate;
        *eyes = next;
        Ok(())
    }
    fn recentre_inner(&mut self, eyes: &mut host::Eyes, dt: f64) {
        let s = &mut self.state;
        eyes.still = Some(eyes.still.unwrap_or(1.) + dt);
        if eyes.still.unwrap() <= 0.4 {
            s.look_yaw.reset(eyes.yaw);
            s.look_pitch.reset(eyes.pitch);
            return;
        }
        if s.look_yaw.x != eyes.yaw {
            s.look_yaw.reset(eyes.yaw);
        }
        if s.look_pitch.x != eyes.pitch {
            s.look_pitch.reset(eyes.pitch);
        }
        eyes.yaw = if eyes.yaw.abs() < 0.05 {
            0.
        } else {
            s.look_yaw.toward(0., dt)
        };
        eyes.pitch = if eyes.pitch.abs() < 0.05 {
            0.
        } else {
            s.look_pitch.toward(0., dt)
        };
        if eyes.yaw == 0. {
            s.look_yaw.reset(0.);
        }
        if eyes.pitch == 0. {
            s.look_pitch.reset(0.);
        }
    }
    fn begin(&mut self, mode: Mode, incoming: Option<Incoming>) -> Result<bool, Error> {
        let s = &mut self.state;
        if s.mode == Some(mode) {
            return Ok(false);
        }
        if s.mode.is_some() {
            let old = incoming.ok_or(Error::Unready)?;
            finite(old.position)?;
            finite(old.direction)?;
            if (crate::damage::length3(old.direction[0], old.direction[1], old.direction[2]) - 1.)
                .abs()
                > 1e-6
            {
                return Err(Error::Invalid);
            }
            s.from_pos = old.position;
            for i in 0..3 {
                s.from_target[i] = old.direction[i] * 8. + old.position[i];
            }
            s.blend = 1.;
        } else {
            s.blend = 0.;
        }
        s.mode = Some(mode);
        Ok(true)
    }
    fn apply(&mut self, dt: f64) -> Result<Camera, Error> {
        let s = &mut self.state;
        if s.blend > 0. {
            s.blend = (s.blend - dt / 0.5).max(0.);
            let k = s.blend * s.blend * (3. - 2. * s.blend);
            let d = [
                s.from_pos[0] - s.position[0],
                s.from_pos[1] - s.position[1],
                s.from_pos[2] - s.position[2],
            ];
            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > 30. * 30. {
                s.blend = 0.;
            } else {
                for i in 0..3 {
                    s.position[i] += (s.from_pos[i] - s.position[i]) * k;
                    s.target[i] += (s.from_target[i] - s.target[i]) * k;
                }
            }
        }
        finite(s.position)?;
        finite(s.target)?;
        finite([s.fov])?;
        Ok(Camera {
            eye: s.position,
            target: s.target,
            up: [0., 1., 0.],
            fov: s.fov,
            near: 0.2,
        })
    }
    pub fn chase(
        &mut self,
        dt: f64,
        v: Followed,
        o: ChaseOptions,
        incoming: Option<Incoming>,
        collision: Collision<'_>,
        max_queries: usize,
    ) -> Result<Camera, Error> {
        dt_ok(dt)?;
        finite([
            v.x,
            v.y,
            v.h,
            v.vx,
            v.vy,
            o.ground,
            o.len,
            o.tall,
            o.forward_speed,
            o.yaw,
            o.pitch,
        ])?;
        if o.len <= 0. || o.tall < 0. {
            return Err(Error::Invalid);
        }
        let mut candidate = *self;
        let camera = candidate.chase_inner(dt, v, o, incoming, collision, max_queries)?;
        candidate.check()?;
        *self = candidate;
        Ok(camera)
    }
    fn chase_inner(
        &mut self,
        dt: f64,
        v: Followed,
        o: ChaseOptions,
        incoming: Option<Incoming>,
        collision: Collision<'_>,
        max_queries: usize,
    ) -> Result<Camera, Error> {
        let moved = distance(v.x - self.state.last_x, v.y - self.state.last_y);
        self.state.last_x = v.x;
        self.state.last_y = v.y;
        let fresh =
            self.begin(Mode::Chase, incoming)? || self.state.chased != Some(v.key) || moved > 30.;
        let speed = distance(v.vx, v.vy);
        let sliding = if !o.slide || o.forward_speed <= 2. {
            0.
        } else if o.forward_speed >= 5. {
            1.
        } else {
            let x = (o.forward_speed - 2.) / (5. - 2.);
            x * x * (3. - 2. * x)
        };
        let slip = if sliding > 0. {
            turn(v.h, v.vy.atan2(v.vx)).clamp(-0.85, 0.85) * sliding
        } else {
            0.
        };
        let back0 = o.len / 2.
            + if o.tram {
                10.
            } else if o.car {
                5.5
            } else {
                10.
            };
        let s = &mut self.state;
        if fresh {
            s.chased = Some(v.key);
            s.heading.reset(v.h);
            s.height.reset(o.ground);
            s.reach.reset(back0);
            s.wide.reset(0.);
            s.slip = slip;
        }
        if (o.ground - s.height.x).abs() > 5. {
            s.height.reset(o.ground);
        }
        s.slip += (slip - s.slip) * (1. - (-6. * dt).exp());
        let h = s
            .heading
            .turn(v.h + 0.55 * s.slip, dt, 5. + (speed / 10.).clamp(0., 2.5));
        s.height.toward(o.ground, dt);
        let fast = if o.car {
            ((speed - 0.15) / (28. - 0.15)).clamp(0., 1.)
        } else {
            0.
        };
        s.wide.toward(fast, dt);
        if fast == 0. && s.wide.x < 0.0001 && s.wide.v.abs() < 0.001 {
            s.wide.reset(0.);
        }
        let up = o.tall
            + if o.tram {
                4.5
            } else if o.car {
                1.9 + 0.2 * (o.len - 6.).max(0.)
            } else {
                4.
            };
        let mut back = back0 + 1.2 * s.wide.x;
        let aim = h + o.yaw;
        let (ca, sa) = (aim.cos(), aim.sin());
        let start = o.len / 2. + 0.5;
        finite([back, start])?;
        if start <= back && start + 0.5 == start {
            return Err(Error::Invalid);
        }
        let count = if start > back {
            0.
        } else {
            ((back - start) / 0.5).ceil() + 1.
        };
        if !count.is_finite() || count >= usize::MAX as f64 {
            return Err(Error::Limit);
        }
        let mut queries = Queries::new(
            collision,
            Bounds {
                centre: [v.x, v.y],
                radius: back,
                max_queries: count as usize,
            },
            max_queries,
        )?;
        if queries.enabled() {
            let mut d = start;
            while d <= back {
                if queries.at(v.x - ca * d, v.y - sa * d)? {
                    back = (o.len / 2. + 1.).max(d - 0.8);
                    break;
                }
                d += 0.5;
            }
        }
        if back < s.reach.x {
            s.reach.reset(back);
        } else {
            s.reach.toward(back, dt);
        }
        back = s.reach.x;
        let z = s.height.x;
        s.position = [v.x - ca * back, z + up, -(v.y - sa * back)];
        let into = (s.heading.v * 0.12).clamp(-0.3, 0.3);
        let look = aim + into;
        s.target = [
            v.x + look.cos() * o.len,
            z + o.tall * 0.5 + o.pitch.tan() * (back + o.len),
            -(v.y + look.sin() * o.len),
        ];
        s.fov = 55. + 7. * s.wide.x;
        self.apply(dt)
    }
    pub fn foot(
        &mut self,
        dt: f64,
        me: Foot,
        o: FootOptions,
        incoming: Option<Incoming>,
        collision: Collision<'_>,
        max_queries: usize,
    ) -> Result<Camera, Error> {
        dt_ok(dt)?;
        finite([me.x, me.y, me.h, o.base, o.yaw, o.pitch])?;
        let mut candidate = *self;
        let camera = candidate.foot_inner(dt, me, o, incoming, collision, max_queries)?;
        candidate.check()?;
        *self = candidate;
        Ok(camera)
    }
    fn foot_inner(
        &mut self,
        dt: f64,
        me: Foot,
        o: FootOptions,
        incoming: Option<Incoming>,
        collision: Collision<'_>,
        max_queries: usize,
    ) -> Result<Camera, Error> {
        let fresh = self.begin(Mode::Foot, incoming)?;
        let s = &mut self.state;
        s.chased = None;
        if fresh {
            s.foot_height.reset(o.base);
            s.foot_back.reset(3.6);
            s.shoulder.reset(0.35);
        }
        if (o.base - s.foot_height.x).abs() > 3. {
            s.foot_height.reset(o.base);
        }
        let aim = me.h + o.yaw;
        let (ca, sa) = (aim.cos(), aim.sin());
        let (mut back, mut side) = (3.6, 0.35);
        let mut queries = Queries::new(
            collision,
            Bounds {
                centre: [me.x, me.y],
                radius: 3.6 + 0.35 + 0.3,
                max_queries: 35,
            },
            max_queries,
        )?;
        if queries.enabled() {
            let mut d = 0.3;
            while d <= 3.6 {
                if queries.at(me.x - ca * d, me.y - sa * d)? {
                    back = 0.6_f64.max(d - 0.4);
                    break;
                }
                d += 0.1;
            }
            if queries.at(
                me.x - ca * back + sa * (0.35 + 0.3),
                me.y - sa * back - ca * (0.35 + 0.3),
            )? {
                side = 0.;
            }
        }
        if back < s.foot_back.x {
            s.foot_back.reset(back);
        } else {
            s.foot_back.toward(back, dt);
        }
        back = s.foot_back.x;
        side = s.shoulder.toward(side * (back / 3.6).clamp(0., 1.), dt);
        let z = s.foot_height.toward(o.base, dt);
        let t = ((back - 0.6) / 3.).clamp(0., 1.);
        let up = 0.035 + 0.79 * t * t * (3. - 2. * t);
        let (sx, sy) = (sa * side, -ca * side);
        s.position = [me.x - ca * back + sx, z + up, -(me.y - sa * back + sy)];
        s.target = [
            me.x + ca * 4. + sx,
            z - 0.55 + o.pitch.tan() * (back + 4.),
            -(me.y + sa * 4. + sy),
        ];
        s.fov = 55.;
        self.apply(dt)
    }
}
