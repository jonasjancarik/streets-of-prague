//! Source Car.update two-wheel branch and Car.move/collideGrid ownership.
use super::{Car, Chassis, Controls};
use crate::{interaction::distance, play::Ground, two_wheel, vehicle::RoadConditions};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImpactKind {
    Car,
    Wall,
    Post,
    Fence,
    Hedge,
    Rail,
}
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub x: f64,
    pub y: f64,
    pub speed: f64,
    pub normal: Option<[f64; 2]>,
}
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub speed: f64,
    pub kind: ImpactKind,
    pub x: f64,
    pub y: f64,
    pub mass: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionError {
    Bridge(super::bridge::Error),
    Rim(crate::physical::RimError),
    Rollover(crate::rollover::Error),
    Damage(crate::damage::DamageError),
    Invalid,
    Unready,
    Limit,
    Controller,
}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub substeps: usize,
    pub outline_samples: usize,
    pub physics_substeps: usize,
    pub rollover_substeps: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            substeps: 1024,
            outline_samples: 256,
            physics_substeps: 4096,
            rollover_substeps: 4096,
        }
    }
}

/// Required source producers, not optional empty defaults. The host prepares the
/// selected-level view and every query/collision resource before mutation. `at`
/// includes source tree escape/rim exemptions when those producers are present.
/// `prepare` must reject an unavailable producer; empty fixture scenes can
/// explicitly certify their empty registries. There is no live empty adapter.
pub trait MotionWorld: Ground {
    fn prepare(&mut self, car: &Car, dt: f64) -> Result<(), MotionError>;
    fn has_height(&self) -> bool;
    fn at(&self, car: &Car, x: f64, y: f64) -> u8;
    fn furniture(&mut self, car: &mut Car);
    fn glass(&mut self, car: &mut Car);
    fn posts(&mut self, car: &mut Car) -> f64;
    fn fences(&mut self, car: &mut Car) -> (f64, ImpactKind);
    fn tree_begin(&mut self, car: &mut Car, direction: f64);
    fn tree_end(&mut self, car: &mut Car, dt: f64);
    /// Notification AFTER Car has applied owned source dent/lamp state.
    /// An observer must not apply the same knock a second time.
    fn knock(&mut self, car: &mut Car, contact: Contact);
    fn crash(&mut self, car: &Car, impact: Impact);
}
// Exact source grid.height ?? FLAT for Physical, only when the optional source
// callback is actually absent. Unready present terrain never selects this path.
struct PhysicalHeight<'a, W>(&'a W);
impl<W: MotionWorld> Ground for PhysicalHeight<'_, W> {
    fn height(&self, x: f64, y: f64) -> f64 {
        if self.0.has_height() {
            self.0.height(x, y)
        } else {
            0.
        }
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.0.solid(x, y)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerInput {
    pub controls: Controls,
    pub dt: f64,
    pub conditions: RoadConditions,
    pub tuning: two_wheel::Tuning,
    pub touch_driving: bool,
    pub limits: Limits,
}
impl Default for PlayerInput {
    fn default() -> Self {
        Self {
            controls: Controls::default(),
            dt: 1. / 60.,
            conditions: RoadConditions::default(),
            tuning: two_wheel::Tuning::default(),
            touch_driving: false,
            limits: Limits::default(),
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Step {
    pub impact: f64,
    pub landing_speed: f64,
    pub landing: Option<crate::physical::Landing>,
    pub fall: Option<two_wheel::Fall>,
    pub rollover: Option<crate::rollover::Step>,
    pub handed_to_rollover: bool,
}

fn steps(car: &Car, dt: f64, limits: Limits) -> Result<usize, MotionError> {
    if ![car.x, car.y, car.h, car.vx, car.vy, car.w, car.damage, dt]
        .into_iter()
        .all(f64::is_finite)
        || dt < 0.
    {
        return Err(MotionError::Invalid);
    }
    let shape = car.dimensions();
    if ![shape.length, shape.width]
        .into_iter()
        .all(|v| v.is_finite() && v > 0.)
    {
        return Err(MotionError::Invalid);
    }
    let samples = 2. * ((shape.length / 0.4).ceil() + 1.) + 2. * ((shape.width / 0.4).ceil() - 1.);
    if samples > limits.outline_samples as f64
        || (dt * 240. - 1e-9).ceil().max(1.) > limits.physics_substeps as f64
    {
        return Err(MotionError::Limit);
    }
    substeps(car.vx, car.vy, dt, limits)
}
fn substeps(vx: f64, vy: f64, dt: f64, limits: Limits) -> Result<usize, MotionError> {
    let n = (distance(vx, vy) * dt / 0.25).ceil().max(1.);
    if !n.is_finite() || n > limits.substeps as f64 || limits.substeps == 0 {
        return Err(MotionError::Limit);
    }
    Ok(n as usize)
}
impl Car {
    pub fn collision_toughness(&self) -> f64 {
        match &self.chassis {
            Chassis::FourWheel(c) => c.toughness,
            Chassis::TwoWheel(k, _) => two_wheel::profile(*k).spec().toughness,
        }
    }
    /// Source controller dispatch followed by the SAME position/collision owner.
    /// Four-wheel hard-landing contact/dent, rim/overboard and rollover producers
    /// remain separate qualification gates; this does not qualify those branches.
    pub fn update_player(
        &mut self,
        world: &mut impl MotionWorld,
        input: PlayerInput,
    ) -> Result<Step, MotionError> {
        self.bridge_motion_ready().map_err(MotionError::Bridge)?;
        let ctl = input.controls;
        if ![
            ctl.throttle,
            ctl.steer,
            input.conditions.wet,
            input.conditions.snow,
            input.conditions.street_snow,
        ]
        .into_iter()
        .all(f64::is_finite)
            || ctl.cap.is_some_and(|v| !v.is_finite())
            || !input.conditions.driven
        {
            return Err(MotionError::Invalid);
        }
        steps(self, input.dt, input.limits)?;
        world.prepare(self, input.dt)?;
        if self.rollover().is_some() {
            return self.rolling_prepared(world, input);
        }
        // Source computes this before choosing Physical or TwoWheel, even when
        // the selected controller does not consume the result.
        let length = self.dimensions().length;
        let slope = if world.has_height() {
            let (fx, fy) = (self.h.cos(), self.h.sin());
            (world.height(self.x + fx * length / 2., self.y + fy * length / 2.)
                - world.height(self.x - fx * length / 2., self.y - fy * length / 2.))
                / length
        } else {
            0.
        };
        if !slope.is_finite() {
            return Err(MotionError::Unready);
        }
        let mut out = Step::default();
        let mut thrust = ctl.throttle;
        if let Some(cap) = ctl.cap.filter(|_| ctl.throttle > 0.) {
            thrust = thrust.min(((cap - self.forward()) / 2.).clamp(0., 1.));
        }
        match &self.chassis {
            Chassis::FourWheel(_) => {
                out.landing = self
                    .velocity_contact_on(ctl, &PhysicalHeight(world), input.dt, input.conditions)
                    .map_err(|e| match e {
                        super::VelocityError::Bridge(e) => MotionError::Bridge(e),
                        super::VelocityError::RequiresFourWheel => MotionError::Controller,
                        super::VelocityError::RolloverActive => MotionError::Controller,
                        super::VelocityError::Damage(e) => MotionError::Damage(e),
                        super::VelocityError::Rim(e) => MotionError::Rim(e),
                    })?;
                out.landing_speed = out.landing.map_or(0., |l| l.speed);
                if let Chassis::FourWheel(c) = &mut self.chassis {
                    c.lean = 0.;
                }
                if let Some(l) = out.landing.filter(|l| l.speed > 0.8) {
                    let hit = l.speed * 2.2;
                    self.damage += l.speed * 2. * if input.touch_driving { 0.7 } else { 0.85 };
                    self.knock_dent(l.x, l.y, hit, None)
                        .map_err(MotionError::Damage)?;
                    if hit >= 3. {
                        world.knock(
                            self,
                            Contact {
                                x: l.x,
                                y: l.y,
                                speed: hit,
                                normal: None,
                            },
                        );
                    }
                    world.crash(
                        self,
                        Impact {
                            speed: hit,
                            kind: ImpactKind::Car,
                            x: l.x,
                            y: l.y,
                            mass: self.mass(),
                        },
                    );
                    out.impact = hit;
                }
                if let Some(ph) = self
                    .physical
                    .as_ref()
                    .filter(|p| p.tipped() && p.still() > 0.6)
                {
                    let r = crate::rollover::Rollover::lying_ordinary(
                        self.dimensions(),
                        ph.roll_angle(),
                    )
                    .map_err(MotionError::Rollover)?;
                    if let Chassis::FourWheel(c) = &mut self.chassis {
                        c.rollover = Some(r);
                        c.lean = -r.snapshot().angle;
                    }
                    self.physical = None;
                    self.vx = 0.;
                    self.vy = 0.;
                    self.w = 0.;
                    out.handed_to_rollover = true;
                }
            }
            Chassis::TwoWheel(kind, old) => {
                let kind = *kind;
                let mut state = *old;
                let p = two_wheel::profile(kind);
                let spec = p.spec();
                let road = 1.
                    - spec.weather
                        * (0.25 * input.conditions.wet)
                            .max(0.45 * input.conditions.snow * input.conditions.street_snow)
                            .max(0.25 * input.conditions.snow);
                let (mut h, mut w, mut vx, mut vy, mut braking, mut sf, mut sb) = (
                    self.h,
                    self.w,
                    self.vx,
                    self.vy,
                    self.braking,
                    self.skid_front,
                    self.skid_back,
                );
                let mut height = |x, y| world.height(x, y);
                let fall = state
                    .wheels
                    .get_or_insert_default()
                    .step(
                        p,
                        two_wheel::Rider {
                            x: self.x,
                            y: self.y,
                            h: &mut h,
                            w: &mut w,
                            vx: &mut vx,
                            vy: &mut vy,
                            braking: &mut braking,
                            skid_front: &mut sf,
                            skid_back: &mut sb,
                            lean: &mut state.lean,
                            pedaling: &mut state.pedaling,
                        },
                        two_wheel::Inputs {
                            controls: ctl,
                            thrust,
                            road,
                            slope,
                            dt: input.dt,
                            tuning: input.tuning,
                        },
                        if world.has_height() {
                            Some(&mut height)
                        } else {
                            None
                        },
                    )
                    .map_err(|_| MotionError::Controller)?;
                if let Some(fall) = fall {
                    state.fell = Some(fall);
                    state.tipped = Some(if state.lean >= 0. { 1 } else { -1 });
                    let keep = if fall == two_wheel::Fall::Over {
                        0.2
                    } else {
                        0.8
                    };
                    vx *= keep;
                    vy *= keep;
                }
                substeps(vx, vy, input.dt, input.limits)?;
                self.h = h;
                self.w = w;
                self.vx = vx;
                self.vy = vy;
                self.braking = braking;
                self.skid_front = sf;
                self.skid_back = sb;
                out.fall = fall;
                self.chassis = Chassis::TwoWheel(kind, state);
            }
        }
        // Source TreeEscape.begin/end enclose movement, after velocity handling.
        let two = self.two_wheel().is_some();
        if two {
            world.tree_begin(
                self,
                if !ctl.handbrake && thrust.abs() >= 0.2 {
                    thrust.signum()
                } else {
                    0.
                },
            );
        }
        out.impact = out.impact.max(self.move_prepared(
            world,
            input.dt,
            input.limits,
            input.touch_driving,
        )?);
        if two {
            world.tree_end(self, input.dt);
        } else if self.physical.is_some() && world.has_height() {
            // Source overSide reads the selected-level ground even before its
            // optional rim/overboard branches. Those producers remain gated.
            world.height(self.x, self.y);
        }
        Ok(out)
    }
    fn rolling_prepared(
        &mut self,
        world: &mut impl MotionWorld,
        input: PlayerInput,
    ) -> Result<Step, MotionError> {
        let Some(old) = self.rollover().copied() else {
            return Err(MotionError::Controller);
        };
        let mut next = old;
        let rolled = next
            .step(input.dt, input.limits.rollover_substeps)
            .map_err(MotionError::Rollover)?;
        let speed = distance(self.vx, self.vy);
        let scrape = if old.face() == crate::rollover::Face::Wheels && !old.snapshot().moving {
            2.
        } else {
            6.
        };
        let keep = if speed > 0. {
            0_f64.max(speed - scrape * input.dt) / speed
        } else {
            0.
        };
        self.vx *= keep;
        self.vy *= keep;
        self.w *= (-3. * input.dt).exp();
        self.h += self.w * input.dt;
        self.braking = false;
        self.skid_back = 0.;
        self.skid_front = 0.;
        if let Chassis::FourWheel(c) = &mut self.chassis {
            c.rollover = Some(next);
        }
        if let Some([across, up, angle]) = rolled.corner {
            self.landed_dent(across, up, angle, rolled.landing)
                .map_err(MotionError::Damage)?;
        }
        self.x += -self.h.sin() * rolled.across;
        self.y += self.h.cos() * rolled.across;
        if let Chassis::FourWheel(c) = &mut self.chassis {
            c.lean = -next.snapshot().angle;
        }
        if rolled.landing > 0.5 {
            self.damage += rolled.landing * 2. * if input.touch_driving { 0.7 } else { 0.85 };
            let speed = rolled.landing * 2.2;
            if speed >= 1.2 {
                world.crash(
                    self,
                    Impact {
                        speed,
                        kind: ImpactKind::Car,
                        x: self.x,
                        y: self.y,
                        mass: self.mass(),
                    },
                );
            }
        }
        if !next.snapshot().moving
            && next.face() == crate::rollover::Face::Wheels
            && let Chassis::FourWheel(c) = &mut self.chassis
        {
            c.rollover = None;
            c.lean = 0.;
        }
        let impact = self
            .move_prepared(world, input.dt, input.limits, input.touch_driving)?
            .max(rolled.landing * 2.2);
        Ok(Step {
            impact,
            rollover: Some(rolled),
            ..Step::default()
        })
    }
    /// Source main throwOff clears this before exit/hurt/knock. Consuming it is
    /// not itself a rider transition; the host must run that shared flow.
    pub fn take_bike_fall(&mut self) -> Option<two_wheel::Fall> {
        match &mut self.chassis {
            Chassis::TwoWheel(_, c) => c.fell.take(),
            _ => None,
        }
    }
    /// Source Car.move for either chassis, independent of velocity ownership.
    pub fn move_body(
        &mut self,
        world: &mut impl MotionWorld,
        dt: f64,
        limits: Limits,
        touch_driving: bool,
    ) -> Result<f64, MotionError> {
        self.bridge_motion_ready().map_err(MotionError::Bridge)?;
        steps(self, dt, limits)?;
        world.prepare(self, dt)?;
        self.move_prepared(world, dt, limits, touch_driving)
    }
    fn move_prepared(
        &mut self,
        world: &mut impl MotionWorld,
        dt: f64,
        limits: Limits,
        touch: bool,
    ) -> Result<f64, MotionError> {
        let n = steps(self, dt, limits)?;
        let (mut impact, mut struck) = (0., ImpactKind::Wall);
        for _ in 0..n {
            self.x += self.vx * dt / n as f64;
            self.y += self.vy * dt / n as f64;
            world.furniture(self);
            world.glass(self);
            let post = world.posts(self);
            let (fence, kind) = world.fences(self);
            let wall = self.collide_grid(world, touch)?;
            if post > impact {
                impact = post;
                struck = ImpactKind::Post;
            }
            if fence > impact {
                impact = fence;
                struck = kind;
            }
            if wall > impact {
                impact = wall;
                struck = ImpactKind::Wall;
            }
        }
        if impact >= 1.2 {
            world.crash(
                self,
                Impact {
                    speed: impact,
                    kind: struck,
                    x: self.x,
                    y: self.y,
                    mass: self.mass(),
                },
            );
        }
        Ok(impact)
    }
    fn collide_grid(
        &mut self,
        world: &mut impl MotionWorld,
        touch: bool,
    ) -> Result<f64, MotionError> {
        let (mut nx, mut ny, mut hits, mut cx, mut cy) = (0., 0., 0., 0., 0.);
        for [x, y] in self.outline() {
            if world.at(self, x, y) == 0 {
                continue;
            }
            nx += (world.at(self, x - 0.7, y) != 0) as u8 as f64
                - (world.at(self, x + 0.7, y) != 0) as u8 as f64;
            ny += (world.at(self, x, y - 0.7) != 0) as u8 as f64
                - (world.at(self, x, y + 0.7) != 0) as u8 as f64;
            cx += x;
            cy += y;
            hits += 1.;
        }
        if hits == 0. {
            return Ok(0.);
        }
        let mut len = distance(nx, ny);
        if len < 1e-6 {
            nx = -self.vx;
            ny = -self.vy;
            len = distance(nx, ny);
            if len == 0. {
                len = 1.;
            }
        }
        nx /= len;
        ny /= len;
        for _ in 0..30 {
            self.x += nx * 0.06;
            self.y += ny * 0.06;
            if !self.outline().any(|[x, y]| world.at(self, x, y) != 0) {
                break;
            }
        }
        let vn = self.vx * nx + self.vy * ny;
        if vn >= 0. {
            return Ok(0.);
        }
        self.vx -= 1.3 * vn * nx;
        self.vy -= 1.3 * vn * ny;
        self.vx *= 0.92;
        self.vy *= 0.92;
        self.w += ((cx / hits - self.x) * ny - (cy / hits - self.y) * nx) * vn * 0.09;
        let two = self.two_wheel().is_some();
        self.damage += (-vn - self.collision_toughness()).max(0.)
            * if two {
                1.
            } else if touch {
                0.7
            } else {
                0.85
            };
        self.knock_dent(cx / hits, cy / hits, -vn, Some([nx, ny]))
            .map_err(MotionError::Damage)?;
        if !two && -vn >= 3. {
            world.knock(
                self,
                Contact {
                    x: cx / hits,
                    y: cy / hits,
                    speed: -vn,
                    normal: Some([nx, ny]),
                },
            );
        }
        Ok(-vn)
    }
}
