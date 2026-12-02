//! Source arrest.ts choreography. The host supplies the actual walker, officer,
//! cars and transition callbacks; this creates no actor or movement solver.
use crate::{
    boarding::{self, turn},
    driving::Car,
    interaction::{Door, Point},
    network::{NetworkError, clamp},
    player::{AnimationState, Clip, Walker},
};
use serde::Serialize;
const LED: f64 = 2.1;
const WALK_CLIP: f64 = 1.2;
const BEHIND: f64 = 0.62;
const ORBIT: f64 = 4.5;
const SCALE: f64 = 1.35;
fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

/// Mutable Source officer choreography fields. The native owner retains the
/// actual actor lease, Look, support, rigid root and the rest of police policy.
#[derive(Debug)]
pub struct Officer {
    pub point: Point,
    pub heading: f64,
    pub velocity: Point,
    pub led: bool,
    pub animation: AnimationState,
}
#[derive(Clone, Copy)]
pub struct Body {
    pub point: Point,
    pub heading: f64,
    pub width: f64,
    pub speed: f64,
    pub burnt: bool,
}
impl Body {
    pub fn from_car(car: &Car) -> Result<Self, NetworkError> {
        crate::driving::body_contact::validate(car)
            .map_err(|_| NetworkError::Invalid("arrest actual body"))?;
        Ok(Self {
            point: [car.x, car.y],
            heading: car.h,
            width: car.dimensions().width,
            speed: car.speed(),
            burnt: car.burnt == Some(true),
        })
    }
    fn local(self, x: f64, y: f64) -> Point {
        let (c, s) = (self.heading.cos(), self.heading.sin());
        [self.point[0] + c * x - s * y, self.point[1] + s * x + c * y]
    }
    fn beside(self, d: Door) -> Point {
        self.local(
            (d.front + d.back) / 2. - 0.25,
            d.side * (self.width / 2. + 0.55),
        )
    }
    fn seat(self, d: Door) -> Point {
        self.local((d.front + d.back) / 2. - 0.1, d.side * self.width * 0.24)
    }
}
pub trait Host {
    type Car: Copy + Eq;
    type Person: Copy + Eq;
    fn walker(&self) -> &Walker;
    fn walker_mut(&mut self) -> &mut Walker;
    fn officer(&self, id: Self::Person) -> Result<&Officer, NetworkError>;
    fn officer_mut(&mut self, id: Self::Person) -> Result<&mut Officer, NetworkError>;
    fn officer_car(&self, id: Self::Person) -> Result<Self::Car, NetworkError>;
    fn body(&self, key: Self::Car) -> Result<Body, NetworkError>;
    fn doors(&self, key: Self::Car) -> Result<&[Door], NetworkError>;
    fn blocked(&self, point: Point) -> Result<bool, NetworkError>;
    fn open(&mut self, key: Self::Car, door: u8, on: bool) -> Result<(), NetworkError>;
    fn with_car_walker<T>(
        &mut self,
        key: Self::Car,
        f: impl FnOnce(&Car, &mut Walker) -> T,
    ) -> Result<T, NetworkError>;
    fn leave(&mut self, key: Self::Car, at: Option<Point>) -> Result<(), NetworkError>;
    fn hold(&mut self, on: bool) -> Result<(), NetworkError>;
    fn fade(&mut self, on: bool) -> Result<(), NetworkError>;
    fn visible(&mut self, on: bool) -> Result<(), NetworkError>;
    fn taken(&mut self) -> Result<(), NetworkError>;
    fn done(&mut self) -> Result<(), NetworkError>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Door,
    Out,
    Down,
    Pin,
    Up,
    Hands,
    Cuff,
    Lead,
    Seat,
    Back,
}
#[derive(Debug)]
struct Scene<K, I> {
    phase: Phase,
    t: f64,
    officer: Option<I>,
    car: Option<K>,
    door: Option<Door>,
    out: bool,
    face: f64,
    ride: Option<(K, Door)>,
    from: Point,
    h0: f64,
    seated: bool,
    dark: Option<f64>,
    slide: f64,
    side: f64,
    done: bool,
}
pub struct Arrest<K, I> {
    now: Option<Scene<K, I>>,
    fault: Option<NetworkError>,
}
impl<K, I> Default for Arrest<K, I> {
    fn default() -> Self {
        Self {
            now: None,
            fault: None,
        }
    }
}
impl<K: Copy + Eq, I: Copy + Eq> Arrest<K, I> {
    pub fn active(&self) -> bool {
        self.now.is_some()
    }
    pub fn phase(&self) -> Option<Phase> {
        self.now.as_ref().map(|s| s.phase)
    }
    pub fn elapsed(&self) -> Option<f64> {
        self.now.as_ref().map(|s| s.t)
    }
    pub fn fault(&self) -> Option<NetworkError> {
        self.fault
    }
    pub fn dark(&self) -> Option<f64> {
        self.now.as_ref().and_then(|s| s.dark)
    }
    /// Host must certify actual appearance/geometry/transition resources before
    /// beginning. Any unexpected partial callback error is fused, never replayed.
    pub fn begin(
        &mut self,
        h: &mut impl Host<Car = K, Person = I>,
        officer: Option<I>,
        mut car: Option<K>,
        tackled: bool,
    ) -> Result<(), NetworkError> {
        if self.now.is_some() || self.fault.is_some() {
            return Err(NetworkError::Invalid("arrest already owned"));
        }
        let result = (|| {
            if let Some(id) = officer {
                h.officer_mut(id)?.led = true;
            }
            h.hold(true)?;
            let mut door = None;
            if let Some(key) = car {
                let body = h.body(key)?;
                let mut best = f64::INFINITY;
                let at = officer
                    .map(|id| h.officer(id).map(|p| p.point))
                    .transpose()?;
                let doors = h.doors(key)?;
                if doors.len() > 256 {
                    return Err(NetworkError::Limit("arrest doors"));
                }
                for d in doors.iter().filter(|d| d.n <= 2) {
                    let p = body.beside(*d);
                    if h.blocked(p)? {
                        continue;
                    }
                    let far = at.map_or(0., |o| (p[0] - o[0]).hypot(p[1] - o[1]));
                    if far < best {
                        best = far;
                        door = Some(*d);
                    }
                }
                if door.is_none() || officer.is_none() {
                    h.leave(key, None)?;
                    car = None;
                }
            }
            let w = h.walker_mut();
            w.down = 0.;
            let mut s = Scene {
                phase: if car.is_some() {
                    Phase::Door
                } else {
                    Phase::Hands
                },
                t: 0.,
                officer,
                car,
                door,
                out: false,
                face: w.h,
                ride: None,
                from: [w.x, w.y],
                h0: w.h,
                seated: false,
                dark: None,
                slide: 0.,
                side: 1.,
                done: false,
            };
            if tackled && officer.is_some() && car.is_none() {
                floor(&mut s, h)?;
            } else if car.is_none() {
                surrender(&mut s, h)?;
            }
            self.now = Some(s);
            Ok(())
        })();
        if let Err(e) = result {
            self.fault = Some(e);
        }
        result
    }
    pub fn update(
        &mut self,
        h: &mut impl Host<Car = K, Person = I>,
        dt: f64,
    ) -> Result<(), NetworkError> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(NetworkError::Invalid("arrest dt"));
        }
        let Some(mut s) = self.now.take() else {
            return Ok(());
        };
        let result = update(&mut s, h, dt);
        if result.is_err() || !s.done {
            self.now = Some(s);
        }
        if let Err(e) = result {
            self.fault = Some(e);
        }
        result
    }
}
fn kneel<K, I>(s: &Scene<K, I>, w: &Walker) -> (f64, f64, f64) {
    let (fx, fy) = (s.face.cos(), s.face.sin());
    (
        w.x + fx * 0.68 - fy * s.side * 0.85,
        w.y + fy * 0.68 + fx * s.side * 0.85,
        s.face - s.side * std::f64::consts::FRAC_PI_2,
    )
}
fn floor<K: Copy + Eq, I: Copy + Eq>(
    s: &mut Scene<K, I>,
    h: &mut impl Host<Car = K, Person = I>,
) -> Result<(), NetworkError> {
    let id = s.officer.expect("source floor requires actual officer");
    let at = h.officer(id)?.point;
    let w = h.walker_mut();
    let sp = w.vx.hypot(w.vy);
    s.phase = Phase::Down;
    s.t = 0.;
    s.face = if sp > 1. { w.vy.atan2(w.vx) } else { w.h };
    w.h = s.face;
    s.slide = sp.min(8.);
    let (lx, ly) = (-s.face.sin(), s.face.cos());
    s.side = if (at[0] - w.x) * lx + (at[1] - w.y) * ly >= 0. {
        1.
    } else {
        -1.
    };
    let (kx, ky, _) = kneel(s, h.walker());
    if h.blocked([kx, ky])? {
        s.side = -s.side;
    }
    let w = h.walker_mut();
    w.base_scale = SCALE;
    w.animation.play(Clip::Tackled, true, 0.06);
    Ok(())
}
fn surrender<K: Copy + Eq, I: Copy + Eq>(
    s: &mut Scene<K, I>,
    h: &mut impl Host<Car = K, Person = I>,
) -> Result<(), NetworkError> {
    s.phase = Phase::Hands;
    s.t = 0.;
    let w = h.walker();
    s.face = if let (Some(c), Some(d)) = (s.car, s.door) {
        h.body(c)?.heading - d.side * std::f64::consts::FRAC_PI_2
    } else if let Some(id) = s.officer {
        let o = h.officer(id)?;
        if (w.x - o.point[0]).hypot(w.y - o.point[1]) > 0.3 {
            (w.y - o.point[1]).atan2(w.x - o.point[0])
        } else {
            w.h
        }
    } else {
        w.h
    };
    let w = h.walker_mut();
    w.base_scale = SCALE;
    w.animation.play(Clip::Handsup, true, 0.15);
    Ok(())
}
fn send(o: &mut Officer, to: Point, speed: f64, dt: f64) -> bool {
    let (dx, dy) = (to[0] - o.point[0], to[1] - o.point[1]);
    let d = dx.hypot(dy);
    let step = d.min(speed * dt);
    if d > 0.03 {
        o.point[0] += dx / d * step;
        o.point[1] += dy / d * step;
        o.heading = turn(o.heading, dy.atan2(dx), (14. * dt).min(1.));
    }
    o.animation
        .locomote(dt, if d > 0.03 { speed } else { 0. }, SCALE);
    d <= 0.05
}
fn lead_off<K: Copy + Eq, I: Copy + Eq>(
    s: &mut Scene<K, I>,
    h: &mut impl Host<Car = K, Person = I>,
) -> Result<(), NetworkError> {
    s.phase = Phase::Lead;
    s.t = 0.;
    s.ride = None;
    if let Some(id) = s.officer {
        let key = h.officer_car(id)?;
        let c = h.body(key)?;
        let w = h.walker();
        let from = [w.x, w.y];
        if !c.burnt && c.speed <= 1. && (c.point[0] - from[0]).hypot(c.point[1] - from[1]) <= 28. {
            let mut best = f64::INFINITY;
            for d in h.doors(key)?.iter().filter(|d| d.n > 2) {
                let p = c.beside(*d);
                if !h.blocked(p)? {
                    let dist = (p[0] - from[0]).hypot(p[1] - from[1]);
                    if dist < best {
                        best = dist;
                        s.ride = Some((key, *d));
                    }
                }
            }
        }
    }
    if let (Some(key), Some(d)) = (s.car, s.door) {
        h.open(key, d.n, false)?;
    }
    h.walker_mut().animation.play(Clip::Cuffedwalk, true, 0.25);
    if let Some(id) = s.officer {
        h.officer_mut(id)?.animation.play(Clip::Escort, true, 0.25);
    }
    Ok(())
}
fn darken<K: Copy + Eq, I: Copy + Eq>(
    s: &mut Scene<K, I>,
    h: &mut impl Host<Car = K, Person = I>,
) -> Result<(), NetworkError> {
    s.dark = Some(0.);
    h.fade(true)
}
fn floored<K: Copy + Eq, I: Copy + Eq>(
    s: &mut Scene<K, I>,
    h: &mut impl Host<Car = K, Person = I>,
    dt: f64,
) -> Result<(), NetworkError> {
    h.walker_mut().animation.step(dt, 1.);
    if (s.phase != Phase::Up || s.t <= 0.45)
        && let Some(id) = s.officer
    {
        h.officer_mut(id)?.animation.step(dt, 1.);
    }
    let (fx, fy) = (s.face.cos(), s.face.sin());
    match s.phase {
        Phase::Down => {
            let w = h.walker();
            let v = s.slide * (1. - s.t / 0.35).max(0.);
            let p = [w.x + fx * v * dt, w.y + fy * v * dt];
            if !h.blocked(p)? {
                let w = h.walker_mut();
                [w.x, w.y] = p;
            }
            if let Some(id) = s.officer {
                let w = h.walker();
                let (kx, ky, kh) = kneel(s, w);
                let up = s.t > 0.7;
                let to = if up {
                    [kx, ky]
                } else {
                    [w.x - fx * 1.3, w.y - fy * 1.3]
                };
                let k = ((if up { 9. } else { 14. }) * dt).min(1.);
                let o = h.officer_mut(id)?;
                o.point[0] += (to[0] - o.point[0]) * k;
                o.point[1] += (to[1] - o.point[1]) * k;
                o.heading = turn(o.heading, if up { kh } else { s.face }, k);
            }
            if s.t > 1.2 {
                s.phase = Phase::Pin;
                s.t = 0.;
                h.walker_mut().animation.play(Clip::Pinned, true, 0.45);
                if let Some(id) = s.officer {
                    let (x, y, heading) = kneel(s, h.walker());
                    let o = h.officer_mut(id)?;
                    o.point = [x, y];
                    o.heading = heading;
                    o.animation.play(Clip::Pin, true, 0.15);
                }
            }
        }
        Phase::Pin => {
            if s.t > 1.3 {
                s.phase = Phase::Up;
                s.t = 0.;
                h.walker_mut().animation.play(Clip::Cuffedup, true, 0.15);
                if let Some(id) = s.officer {
                    h.officer_mut(id)?.animation.play(Clip::Idle, true, 0.45);
                }
            }
        }
        Phase::Up => {
            let (lx, ly) = (-fy * s.side, fx * s.side);
            let behind = s.t > 1.4 * 0.7;
            if s.t > 0.45
                && let Some(id) = s.officer
            {
                let w = h.walker();
                let to = if behind {
                    [w.x - fx * BEHIND + lx * 0.22, w.y - fy * BEHIND + ly * 0.22]
                } else {
                    [w.x + lx * 0.95, w.y + ly * 0.95]
                };
                send(h.officer_mut(id)?, to, if behind { 2.2 } else { 1.2 }, dt);
            }
            if s.t > 1.4 {
                lead_off(s, h)?;
            }
        }
        _ => unreachable!("source floored phases"),
    }
    Ok(())
}
fn update<K: Copy + Eq, I: Copy + Eq>(
    s: &mut Scene<K, I>,
    h: &mut impl Host<Car = K, Person = I>,
    dt: f64,
) -> Result<(), NetworkError> {
    s.t += dt;
    let w = h.walker_mut();
    w.z = 0.;
    w.speed = 0.;
    w.vx = 0.;
    w.vy = 0.;
    if let Some(t) = &mut s.dark {
        *t += dt;
    }
    if matches!(s.phase, Phase::Down | Phase::Pin | Phase::Up) {
        floored(s, h, dt)?;
        return Ok(());
    }
    if s.phase == Phase::Door
        && let (Some(key), Some(d), Some(id)) = (s.car, s.door, s.officer)
    {
        let c = h.body(key)?;
        let p = c.local(
            (d.front + d.back) / 2. - 0.95,
            d.side * (c.width / 2. + 0.8),
        );
        if send(h.officer_mut(id)?, p, 5.5, dt) || s.t > 1.5 {
            let o = h.officer_mut(id)?;
            o.point = p;
            o.heading = (c.point[1] - p[1]).atan2(c.point[0] - p[0]);
            h.open(key, d.n, true)?;
            h.officer_mut(id)?.animation.play(Clip::Pull, true, 0.1);
            s.phase = Phase::Out;
            s.t = 0.;
        }
        return Ok(());
    }
    if s.phase == Phase::Out
        && let (Some(key), Some(d)) = (s.car, s.door)
    {
        if let Some(id) = s.officer {
            h.officer_mut(id)?.animation.step(dt, 1.);
        }
        if s.t > 0.3 && !s.out {
            s.out = true;
            let seat = h.body(key)?.seat(d);
            h.leave(key, Some(seat))?;
            h.walker_mut().animation.play(Clip::Getin, true, 0.);
        }
        if s.out {
            let u = ((s.t - 0.3) / boarding::RISE).min(1.);
            h.with_car_walker(key, |c, w| boarding::rising(w, c, d, u))?;
            if u >= 1. {
                surrender(s, h)?;
            }
        }
        return Ok(());
    }
    match s.phase {
        Phase::Hands => {
            let w = h.walker_mut();
            w.h = turn(w.h, s.face, (9. * dt).min(1.));
            w.animation.step(dt, 1.);
            let to = [w.x - s.face.cos() * BEHIND, w.y - s.face.sin() * BEHIND];
            let there = if let Some(id) = s.officer {
                send(h.officer_mut(id)?, to, 3.2, dt)
            } else {
                true
            };
            if there && let Some(id) = s.officer {
                let o = h.officer_mut(id)?;
                o.heading = turn(o.heading, s.face, (12. * dt).min(1.));
            }
            if s.t > 0.55 && (there || s.t > 1.55) {
                s.phase = Phase::Cuff;
                s.t = 0.;
                h.walker_mut().animation.play(Clip::Cuffed, true, 0.3);
                if let Some(id) = s.officer {
                    let o = h.officer_mut(id)?;
                    o.point = to;
                    o.heading = s.face;
                    o.animation.play(Clip::Cuff, true, 0.15);
                }
            }
        }
        Phase::Cuff => {
            let w = h.walker_mut();
            w.h = s.face;
            w.animation.step(dt, 1.);
            if let Some(id) = s.officer {
                h.officer_mut(id)?.animation.step(dt, 1.);
            }
            if s.t > 1. {
                lead_off(s, h)?;
            }
        }
        Phase::Lead => {
            let to = if let Some((key, d)) = s.ride {
                h.body(key)?.beside(d)
            } else {
                let w = h.walker();
                [w.x - s.face.cos() * 50., w.y - s.face.sin() * 50.]
            };
            let w = h.walker_mut();
            let d = (to[0] - w.x).hypot(to[1] - w.y);
            let way = (to[1] - w.y).atan2(to[0] - w.x);
            w.h = turn(w.h, way, (5. * dt).min(1.));
            let pace = clamp(1.6 - 2. * wrap(way - w.h).abs(), 0., 1.);
            let step = d.min(LED * dt * pace);
            w.x += w.h.cos() * step;
            w.y += w.h.sin() * step;
            w.animation.step(dt, pace.max(0.4) * LED / WALK_CLIP);
            let p = [w.x, w.y];
            let heading = w.h;
            if let Some(id) = s.officer {
                let ex = p[0] - heading.cos() * BEHIND - heading.sin() * 0.22;
                let ey = p[1] - heading.sin() * BEHIND + heading.cos() * 0.22;
                let o = h.officer_mut(id)?;
                let now = (o.point[1] - p[1]).atan2(o.point[0] - p[0]);
                let want = (ey - p[1]).atan2(ex - p[0]);
                let r0 = (o.point[0] - p[0]).hypot(o.point[1] - p[1]);
                let r1 = (ex - p[0]).hypot(ey - p[1]);
                let ang = now + clamp(wrap(want - now), -ORBIT * dt, ORBIT * dt);
                let r = (r0 + clamp(r1 - r0, -dt, dt)).max(0.55);
                o.point = [p[0] + ang.cos() * r, p[1] + ang.sin() * r];
                o.heading = turn(o.heading, heading, (8. * dt).min(1.));
                o.animation.step(dt, pace.max(0.4) * LED / WALK_CLIP);
            }
            if s.dark.is_none() {
                if let Some((key, door)) = s.ride
                    && d < 0.3
                {
                    s.phase = Phase::Seat;
                    s.t = 0.;
                    s.from = p;
                    s.h0 = heading;
                    h.open(key, door.n, true)?;
                    h.walker_mut().animation.play(Clip::Cuffed, true, 0.2);
                    if let Some(id) = s.officer {
                        h.officer_mut(id)?.animation.play(Clip::Idle, false, 0.25);
                    }
                } else if s.t > if s.ride.is_some() { 3. } else { 1.3 } {
                    darken(s, h)?;
                }
            }
        }
        Phase::Seat => {
            if let Some((key, d)) = s.ride {
                if let Some(id) = s.officer {
                    h.officer_mut(id)?.animation.locomote(dt, 0., SCALE);
                }
                if s.t < 0.3 {
                    h.walker_mut().animation.step(dt, 1.);
                } else if !s.seated {
                    let a = &mut h.walker_mut().animation;
                    if a.name != Clip::Getin {
                        a.play(Clip::Getin, true, 0.12);
                    }
                    let u = ((s.t - 0.3) / boarding::SIT).min(1.);
                    h.with_car_walker(key, |c, w| boarding::ducking(w, c, d, s.from, s.h0, u))?;
                    let a = &mut h.walker_mut().animation;
                    a.step(dt, a.name.duration() / boarding::SIT);
                    if u >= 1. {
                        s.seated = true;
                        h.visible(false)?;
                        h.open(key, d.n, false)?;
                    }
                } else if s.t > 0.3 + boarding::SIT + 0.35 && s.dark.is_none() {
                    darken(s, h)?;
                }
            }
        }
        _ => {}
    }
    if s.dark.is_some_and(|t| t > 0.85) && s.phase != Phase::Back {
        let ride = if s.seated { s.ride } else { None };
        if let Some(id) = s.officer {
            h.officer_mut(id)?.led = false;
        }
        h.hold(false)?;
        h.walker_mut().base_scale = SCALE;
        h.visible(true)?;
        h.walker_mut().animation.play(Clip::Idle, true, 0.);
        if let Some((key, d)) = ride {
            let p = h.body(key)?.beside(d);
            let w = h.walker_mut();
            [w.x, w.y] = p;
        }
        s.officer = None;
        s.phase = Phase::Back;
        s.t = 0.;
        h.taken()?;
    }
    if s.phase == Phase::Back {
        h.walker_mut().animation.locomote(dt, 0., SCALE);
        if s.t > 0.6 {
            s.done = true;
            h.fade(false)?;
            h.done()?;
        }
    }
    Ok(())
}
