//! Dedicated source bicycle/motorbike dynamics. No actor or position ownership.
use crate::{driving::Controls, interaction::distance, network::NetworkError, vehicle::Dimensions};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Bike,
    Moto,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Spec {
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub mass: f64,
    pub accel: f64,
    pub vmax: f64,
    pub turn: f64,
    pub brake: f64,
    pub radius: f64,
    pub drag: f64,
    pub weather: f64,
    pub toughness: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Ride {
    pub lean: f64,
    pub rate: f64,
    pub mu: f64,
    pub flip: f64,
    pub stop: f64,
    pub hop: f64,
    pub hit: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    kind: Kind,
    spec: Spec,
    ride: Ride,
}
include!("two_wheel_profiles.rs");
pub fn profile(kind: Kind) -> Profile {
    match kind {
        Kind::Bike => BIKE,
        Kind::Moto => MOTO,
    }
}
impl Profile {
    pub fn kind(self) -> Kind {
        self.kind
    }
    pub fn body_key(self) -> &'static str {
        match self.kind {
            Kind::Bike => "bike",
            Kind::Moto => "moto",
        }
    }
    /// Exact authored Source RIDE values; no motion or tuning mutation.
    pub fn ride(self)->Ride {self.ride}
    pub fn spec(self) -> Spec {
        self.spec
    }
    pub fn dimensions(self) -> Dimensions {
        Dimensions {
            length: self.spec.length,
            width: self.spec.width,
            height: self.spec.height,
        }
    }
}
/// Actual DRIVE_TUNE inputs used by TwoWheel or by its drivingSpec argument.
/// BASE radius still multiplies radius by1.65; lean rate reads response directly.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Tuning {
    pub accel: f64,
    pub vmax: f64,
    pub brake: f64,
    pub grip: f64,
    pub radius: f64,
    pub response: f64,
    pub drag: f64,
}
impl Default for Tuning {
    fn default() -> Self {
        Self {
            accel: 1.,
            vmax: 1.,
            brake: 1.,
            grip: 1.,
            radius: 1.,
            response: 1.,
            drag: 1.,
        }
    }
}
impl Tuning {
    fn valid(self) -> bool {
        [self.accel, self.brake, self.grip, self.response, self.drag]
            .into_iter()
            .all(|v| v.is_finite() && v >= 0.)
            && self.vmax.is_finite()
            && self.vmax > 0.
            && self.radius.is_finite()
            && self.radius > 0.
    }
    fn spec(self, mut s: Spec) -> Spec {
        s.accel *= self.accel;
        s.vmax *= self.vmax;
        s.brake *= self.brake;
        s.radius *= self.radius * 1.65;
        s.drag *= self.drag;
        s
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub lean: f64,
    pub slip: f64,
    pub squeeze: f64,
    pub bump: f64,
}
impl State {
    fn valid(self) -> bool {
        [self.lean, self.slip, self.squeeze, self.bump]
            .into_iter()
            .all(f64::is_finite)
            && self.slip >= 0.
            && (0. ..=1.).contains(&self.squeeze)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fall {
    Slide,
    Over,
    Kerb,
}
/// Borrowed fields of the real rider vehicle. x/y are read-only this step:
/// source Car.move, never this controller, subsequently integrates position.
pub struct Rider<'a> {
    pub x: f64,
    pub y: f64,
    pub h: &'a mut f64,
    pub w: &'a mut f64,
    pub vx: &'a mut f64,
    pub vy: &'a mut f64,
    pub braking: &'a mut bool,
    pub skid_front: &'a mut f64,
    pub skid_back: &'a mut f64,
    pub lean: &'a mut f64,
    pub pedaling: &'a mut bool,
}
#[derive(Clone, Copy)]
struct Values {
    x: f64,
    y: f64,
    h: f64,
    w: f64,
    vx: f64,
    vy: f64,
    braking: bool,
    skid_front: f64,
    skid_back: f64,
    lean: f64,
    pedaling: bool,
}
impl Values {
    fn valid(self) -> bool {
        [
            self.x,
            self.y,
            self.h,
            self.w,
            self.vx,
            self.vy,
            self.skid_front,
            self.skid_back,
            self.lean,
        ]
        .into_iter()
        .all(f64::is_finite)
    }
}
impl Rider<'_> {
    fn read(&self) -> Values {
        Values {
            x: self.x,
            y: self.y,
            h: *self.h,
            w: *self.w,
            vx: *self.vx,
            vy: *self.vy,
            braking: *self.braking,
            skid_front: *self.skid_front,
            skid_back: *self.skid_back,
            lean: *self.lean,
            pedaling: *self.pedaling,
        }
    }
    fn write(self, v: Values) {
        *self.h = v.h;
        *self.w = v.w;
        *self.vx = v.vx;
        *self.vy = v.vy;
        *self.braking = v.braking;
        *self.skid_front = v.skid_front;
        *self.skid_back = v.skid_back;
        *self.lean = v.lean;
        *self.pedaling = v.pedaling;
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Inputs {
    pub controls: Controls,
    pub thrust: f64,
    pub road: f64,
    pub slope: f64,
    pub dt: f64,
    pub tuning: Tuning,
}
pub type Height<'a> = dyn FnMut(f64, f64) -> f64 + 'a;
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "State", into = "State")]
pub struct TwoWheel {
    state: State,
}
impl From<TwoWheel> for State {
    fn from(w: TwoWheel) -> Self {
        w.state
    }
}
impl TryFrom<State> for TwoWheel {
    type Error = NetworkError;
    fn try_from(s: State) -> Result<Self, Self::Error> {
        Self::from_state(s)
    }
}
impl TwoWheel {
    pub fn state(self) -> State {
        self.state
    }
    pub fn from_state(state: State) -> Result<Self, NetworkError> {
        if state.valid() {
            Ok(Self { state })
        } else {
            Err(NetworkError::Invalid("two-wheel state"))
        }
    }
    pub fn step(
        &mut self,
        profile: Profile,
        rider: Rider<'_>,
        input: Inputs,
        height: Option<&mut Height<'_>>,
    ) -> Result<Option<Fall>, NetworkError> {
        if !input.tuning.valid()
            || ![
                input.thrust,
                input.controls.steer,
                input.road,
                input.slope,
                input.dt,
            ]
            .into_iter()
            .all(f64::is_finite)
            || input.dt < 0.
        {
            return Err(NetworkError::Invalid("two-wheel inputs"));
        }
        let tuned = input.tuning.spec(profile.spec);
        if ![
            tuned.accel,
            tuned.vmax,
            tuned.brake,
            tuned.radius,
            tuned.drag,
        ]
        .into_iter()
        .all(f64::is_finite)
        {
            return Err(NetworkError::Invalid("two-wheel tuned spec"));
        }
        let mut body = rider.read();
        if !body.valid() {
            return Err(NetworkError::Invalid("two-wheel rider"));
        }
        let mut next = *self;
        let fall = next.advance(profile, &mut body, input, height)?;
        if !next.state.valid() || !body.valid() {
            return Err(NetworkError::Invalid("two-wheel derived state"));
        }
        // Missing terrain/invalid probes leave the real body and controller
        // untouched. Query callbacks are pure selected-level world samplers.
        *self = next;
        rider.write(body);
        Ok(fall)
    }
    fn advance(
        &mut self,
        p: Profile,
        car: &mut Values,
        i: Inputs,
        height: Option<&mut Height<'_>>,
    ) -> Result<Option<Fall>, NetworkError> {
        let spec = p.spec;
        let s = i.tuning.spec(spec);
        let ride = p.ride;
        let dt = i.dt;
        let throttle = i.thrust;
        let ctl = i.controls;
        let fx = car.h.cos();
        let fy = car.h.sin();
        let mut vf = car.vx * fx + car.vy * fy;
        let mut vl = car.vx * fy - car.vy * fx;
        let v = vf.abs();
        let mu = ride.mu * i.tuning.grip * i.road;
        let rate = ride.rate * i.tuning.response;
        let lat = (vf * car.w).abs() / 9.81;
        let room = ((0.88 * mu).powi(2) - lat * lat).max(0.).sqrt() * 9.81;
        let mut drive = 0.;
        if throttle > 0. && vf > -0.3 {
            drive = if p.kind == Kind::Bike {
                s.accel
                    .min((250. * (s.accel / spec.accel) * throttle) / (s.mass * v.max(1.)))
            } else {
                s.accel * throttle * (1. - (v / s.vmax).powi(2))
            };
            drive = drive.min(room);
        }
        car.pedaling = p.kind == Kind::Bike && throttle > 0.02 && !ctl.handbrake;
        let braking = throttle < 0. && vf > 0.3;
        self.state.squeeze = clamp(
            self.state.squeeze + if braking { dt } else { -2. * dt } / 0.3,
            0.,
            1.,
        );
        let flip = ride.flip + i.slope;
        let dare = (ride.stop * 9.81 * s.brake / spec.brake).min(0.88 * mu * 9.81);
        let brake = self.state.squeeze * dare;
        let back = if ctl.handbrake && v > 0.3 {
            (0.35 * mu * 9.81).min(room)
        } else {
            0.
        };
        car.braking = braking || back > 0.;
        let lon = (drive + brake + back) / 9.81;
        if throttle < 0. && vf <= 0.3 {
            vf = (-1.2_f64).max(vf - 1.5 * dt);
        } else if throttle > 0. && vf < -0.3 {
            vf = 0_f64.min(vf + s.brake * 0.5 * dt);
        } else {
            let resist = if p.kind == Kind::Bike {
                (0.6125 * 0.45 * v * v) / s.mass + 0.006 * 9.81
            } else if throttle > 0. {
                0.
            } else {
                s.drag
            };
            let slowing = (brake + back + resist) * dt;
            vf = if vf >= 0. {
                (vf - slowing).max(0.) + drive * dt
            } else {
                (vf + slowing).min(0.)
            };
        }
        if vf.abs() > 0.5 || throttle != 0. {
            vf -= 9.81 * i.slope * dt;
        }
        if p.kind == Kind::Bike {
            vf = vf.min(s.vmax * 2.2);
        }
        let most = ride.lean.min((0.88 * mu).atan());
        let by = clamp((v - 1.5) / 4., 0., 1.);
        let direct = ctl.steer * vf / s.radius;
        let want = (1. - by) * (vf * direct / 9.81).atan() + by * ctl.steer * most;
        self.state.lean += clamp(
            (want - self.state.lean) * (dt * 10.).min(1.),
            -rate * dt,
            rate * dt,
        );
        let leaned =
            (9.81 * self.state.lean.tan()) / v.max(0.5) * if vf == 0. { 1. } else { vf.signum() };
        car.w = (1. - by) * direct + by * leaned;
        car.h += car.w * dt;
        car.lean = self.state.lean;
        let used = distance(self.state.lean.abs().tan() * by + lat * (1. - by), lon);
        self.state.slip = if used > mu && v > 2. {
            self.state.slip + dt
        } else {
            (self.state.slip - 2. * dt).max(0.)
        };
        let over = p.kind == Kind::Bike && brake / 9.81 > flip && v > 2.;
        vl *= (-25. * dt).exp();
        car.skid_back = if back > 0. && v > 1. { 0.8 } else { 0. };
        car.skid_front = if self.state.squeeze > 0.8 && brake > 0.8 * mu * 9.81 {
            0.5
        } else {
            0.
        };
        let nx = car.h.cos();
        let ny = car.h.sin();
        car.vx = nx * vf + ny * vl;
        car.vy = ny * vf - nx * vl;
        if over {
            return Ok(Some(Fall::Over));
        }
        if self.state.slip > 0.12 {
            return Ok(Some(Fall::Slide));
        }
        self.state.bump -= dt;
        if v > 1.
            && let Some(height) = height
        {
            self.kerb(car, p, height)
        } else {
            Ok(None)
        }
    }
    fn kerb(
        &mut self,
        car: &mut Values,
        p: Profile,
        height: &mut Height<'_>,
    ) -> Result<Option<Fall>, NetworkError> {
        if self.state.bump > 0. {
            return Ok(None);
        }
        let mut height = |x: f64, y: f64| -> Result<f64, NetworkError> {
            if !x.is_finite() || !y.is_finite() {
                return Err(NetworkError::Invalid("two-wheel probe point"));
            }
            let z = height(x, y);
            if z.is_finite() {
                Ok(z)
            } else {
                Err(NetworkError::Invalid("unready two-wheel terrain"))
            }
        };
        let v = distance(car.vx, car.vy);
        let tx = car.vx / v;
        let ty = car.vy / v;
        let nose = p.spec.length / 2. - 0.3;
        let x = car.x + car.h.cos() * nose;
        let y = car.y + car.h.sin() * nose;
        let here = height(x, y)?;
        let slope = (here - height(x - tx * 2., y - ty * 2.)?) / 2.;
        let qx = x + tx * 0.5;
        let qy = y + ty * 0.5;
        if height(qx, qy)? - here - slope * 0.5 < 0.015 {
            return Ok(None);
        }
        let gx = height(qx + 0.2, qy)? - height(qx - 0.2, qy)?;
        let gy = height(qx, qy + 0.2)? - height(qx, qy - 0.2)?;
        let g = distance(gx, gy);
        if g == 0. {
            return Ok(None);
        }
        let nx = gx / g;
        let ny = gy / g;
        let head = tx * nx + ty * ny;
        if head < 0.1 {
            return Ok(None);
        }
        let mut at = |s: f64| height(qx + nx * s, qy + ny * s);
        let fall = (at(1.5)? - at(0.6)? + at(-0.6)? - at(-1.5)?) / 1.8;
        let step = at(0.3)? - at(-0.3)? - fall * 0.6;
        if step < 0.08 || step > 1. {
            return Ok(None);
        }
        if head < 0.35 {
            return Ok(if v > 2. { Some(Fall::Kerb) } else { None });
        }
        let whole = at(0.6)? - at(-0.6)? - fall * 1.2;
        if v > 2. && (whole > p.ride.hop || v * head > p.ride.hit * 0.12 / whole) {
            return Ok(Some(Fall::Over));
        }
        self.state.bump = 1.5 / v;
        let keep = 1. - 0.4_f64.min(step);
        car.vx *= keep;
        car.vy *= keep;
        Ok(None)
    }
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    b.min(a.max(v))
}
