//! Source car.ts circle-body collision. The host supplies actual actor roles and
//! freezes A's circles once per outer actor, while B's circles stay live.
use super::{Car, Chassis};
use crate::{interaction::distance, rollover::Rollover};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Player,
    Traffic,
    Loose,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Unsupported,
    Rollover,
    Damage,
}
/// All currently admitted ordinary source bodies fit; never truncate a body.
pub const MAX_CIRCLES: usize = 8;
#[derive(Clone, Copy, Debug)]
pub struct Circles {
    points: [[f64; 2]; MAX_CIRCLES],
    len: usize,
    pub radius: f64,
}
impl Circles {
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points[..self.len]
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contact {
    pub hit: f64,
    pub point: [f64; 2],
    /// Source contact normal, from A to B.
    pub normal: [f64; 2],
    /// A real closing impulse called source crash(), before smash/damage.
    pub impulse: bool,
}
/// Prepared source main.ts traffic capsule, before any standing-hit resolution.
/// Unlike collideBodies, this probe intentionally uses squared distance/sqrt.
#[derive(Clone, Copy, Debug)]
pub struct StandingCapsule {
    x: f64,
    y: f64,
    fx: f64,
    fy: f64,
    end: f64,
    radius: f64,
    vx: f64,
    vy: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct StandingProbe {
    pub penetration: f64,
    pub closing: f64,
}
impl StandingCapsule {
    pub fn new(a: &Car) -> Result<Self, Error> {
        validate(a)?;
        let radius = a.collision_radius();
        let end = a.dimensions().length / 2. - radius;
        if end < 0. {
            return Err(Error::Unsupported);
        }
        Ok(Self {
            x: a.x,
            y: a.y,
            fx: a.h.cos(),
            fy: a.h.sin(),
            end,
            radius,
            vx: a.vx,
            vy: a.vy,
        })
    }
    pub fn sample(self, point: [f64; 2], radius: f64) -> Result<Option<StandingProbe>, Error> {
        if !point.into_iter().chain([radius]).all(f64::is_finite) || radius <= 0. {
            return Err(Error::Invalid);
        }
        let along = ((point[0] - self.x) * self.fx + (point[1] - self.y) * self.fy)
            .clamp(-self.end, self.end);
        let dx = point[0] - self.x - self.fx * along;
        let dy = point[1] - self.y - self.fy * along;
        let rr = self.radius + radius;
        let d2 = dx * dx + dy * dy;
        if d2 >= rr * rr {
            return Ok(None);
        }
        let d = d2.sqrt();
        let d = if d == 0. { 1. } else { d };
        Ok(Some(StandingProbe {
            penetration: rr - d,
            closing: (self.vx * dx + self.vy * dy) / d,
        }))
    }
}
impl Car {
    pub fn collision_radius(&self) -> f64 {
        self.dimensions().width / 2. + 0.02
    }
    pub fn collision_offsets(&self) -> impl Iterator<Item = f64> + use<> {
        let radius = self.collision_radius();
        let length = self.dimensions().length;
        let n = 3_usize.max(((length - 2. * radius) / (2. * radius)).ceil() as usize + 1);
        let end = length / 2. - radius;
        (0..n).map(move |i| -end + 2. * end * i as f64 / (n - 1) as f64)
    }
    pub fn collision_circles(&self) -> Result<Circles, Error> {
        validate(self)?;
        let mut out = Circles {
            points: [[0.; 2]; MAX_CIRCLES],
            len: 0,
            radius: self.collision_radius(),
        };
        let (c, s) = (self.h.cos(), self.h.sin());
        for offset in self.collision_offsets() {
            if out.len == MAX_CIRCLES {
                return Err(Error::Unsupported);
            }
            out.points[out.len] = [self.x + c * offset, self.y + s * offset];
            out.len += 1;
        }
        Ok(out)
    }
    fn contact_jolted(&mut self, role: Role, dvx: f64, dvy: f64) -> Result<(), Error> {
        if self.two_wheel().is_some() || role == Role::Traffic || self.physical.is_some() {
            return Ok(());
        }
        let across = -dvx * self.h.sin() + dvy * self.h.cos();
        let need = Rollover::trip_speed_ordinary(self.dimensions()).map_err(|_| Error::Rollover)?;
        if across.abs() > 3. * need || (self.rollover().is_some() && across.abs() > 1.5 * need) {
            self.native_tip(if across > 0. { 1 } else { -1 }, across.abs() * 0.6)?;
        }
        Ok(())
    }
    pub(super) fn native_tip(&mut self, side: i8, speed: f64) -> Result<(), Error> {
        let next = match self.rollover().copied() {
            Some(mut old) => {
                old.push(side, speed).map_err(|_| Error::Rollover)?;
                old
            }
            None => {
                Rollover::ordinary(self.dimensions(), side, speed).map_err(|_| Error::Rollover)?
            }
        };
        if let Chassis::FourWheel(c) = &mut self.chassis {
            c.rollover = Some(next);
        }
        self.spin = 0.;
        Ok(())
    }
    fn contact_upset(&mut self, role: Role, rx: f64, ry: f64, dw: f64) {
        if self.two_wheel().is_some() || role != Role::Player || dw.abs() < 0.5 {
            return;
        }
        if rx * self.h.cos() + ry * self.h.sin() > -self.dimensions().length * 0.15 {
            return;
        }
        self.w = (self.w + dw * 2.).clamp(-4., 4.);
        self.spin = 1.5_f64.min(self.spin.max(dw.abs()));
    }
}
pub fn validate(c: &Car) -> Result<(), Error> {
    if c.external_motion.is_some_and(|m|!m.valid_wheels()||(m.wheel_count==2&&c.travel[2..].iter().any(|v|*v!=0.))||m.wheel_count!=if c.two_wheel().is_some(){2}else{4}) {return Err(Error::Invalid); }
    if c.two_wheel().is_some() && c.physical.is_some() {
        return Err(Error::Unsupported);
    }
    if c.two_wheel()
        .is_some_and(|s| !s.lean.is_finite() || s.tipped.is_some_and(|v| v != -1 && v != 1))
    {
        return Err(Error::Invalid);
    }
    if ![
        c.x,
        c.y,
        c.h,
        c.vx,
        c.vy,
        c.w,
        c.spin,
        c.damage,
        c.mass(),
        c.dimensions().length,
        c.dimensions().width,
    ]
    .into_iter()
    .all(f64::is_finite)
        || c.mass() <= 0.
        || c.dimensions().width <= 0.
        || c.dimensions().length <= 0.
    {
        return Err(Error::Invalid);
    }
    Ok(())
}
pub fn apart(a: Option<f64>, b: Option<f64>) -> bool {
    a.zip(b).is_some_and(|(a, b)| (a - b).abs() > 3.)
}
pub fn touching(a: &Circles, b: &Circles) -> bool {
    a.points().iter().any(|p| {
        b.points()
            .iter()
            .any(|q| distance(q[0] - p[0], q[1] - p[1]) < a.radius + b.radius)
    })
}
pub fn center_closing(a: &Car, b: &Car) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let d = distance(dx, dy);
    ((a.vx - b.vx) * dx + (a.vy - b.vy) * dy) / if d == 0. { 1. } else { d }
}
/// No Physics impulse injection here: the retained solver absorbs the changed
/// public pose/velocity once, through its existing source absorb() next step.
#[allow(clippy::too_many_arguments)]
pub fn resolve(
    a: &mut Car,
    ar: Role,
    ca: &Circles,
    ia: f64,
    b: &mut Car,
    br: Role,
    cb: &Circles,
    ib: f64,
) -> Result<Contact, Error> {
    validate(a)?;
    validate(b)?;
    if !ia.is_finite() || !ib.is_finite() || ia < 0. || ib < 0. {
        return Err(Error::Invalid);
    }
    let mut best = None;
    for p in ca.points() {
        for q in cb.points() {
            let dx = q[0] - p[0];
            let dy = q[1] - p[1];
            let d = distance(dx, dy);
            let pen = ca.radius + cb.radius - d;
            if pen > 0. && best.is_none_or(|(old, _, _, _, _)| pen > old) {
                let d = if d == 0. { 1. } else { d };
                best = Some((pen, dx / d, dy / d, (p[0] + q[0]) / 2., (p[1] + q[1]) / 2.));
            }
        }
    }
    let Some((pen, nx, ny, px, py)) = best else {
        return Ok(Contact::default());
    };
    if ia + ib == 0. {
        return Ok(Contact {
            hit: 0.001,
            ..Default::default()
        });
    }
    let mut out = Contact {
        hit: 0.001,
        point: [px, py],
        normal: [nx, ny],
        impulse: false,
    };
    let sa = ia / (ia + ib);
    let sb = ib / (ia + ib);
    a.x -= nx * pen * sa;
    a.y -= ny * pen * sa;
    b.x += nx * pen * sb;
    b.y += ny * pen * sb;
    let vrel = (b.vx - a.vx) * nx + (b.vy - a.vy) * ny;
    if vrel >= 0. {
        return Ok(out);
    }
    let j = -(1. + 0.25) * vrel / (ia + ib);
    a.vx -= j * ia * nx;
    a.vy -= j * ia * ny;
    b.vx += j * ib * nx;
    b.vy += j * ib * ny;
    a.contact_jolted(ar, -j * ia * nx, -j * ia * ny)?;
    b.contact_jolted(br, j * ib * nx, j * ib * ny)?;
    for (body, role, inv, sign) in [(a, ar, ia, -1.), (b, br, ib, 1.)] {
        if inv == 0. {
            continue;
        }
        let rx = px - body.x;
        let ry = py - body.y;
        let dw = (rx * ny - ry * nx) * sign * j * inv * 0.25;
        body.w += dw;
        body.contact_upset(role, rx, ry, dw);
    }
    out.hit = -vrel;
    out.impulse = true;
    Ok(out)
}
/// Source main.ts smash, followed by optional >8 closing-speed damage.
/// Called after the host has recorded the ordered crash notification.
pub fn smash(
    a: &mut Car,
    b: &mut Car,
    c: Contact,
    impact_damage: bool,
    touch_player: bool,
) -> Result<(), Error> {
    smash_inner(a, b, c, impact_damage, touch_player, None)
}
/// Source main smash knows actual actor modes. Unlike the legacy wrapper this
/// also tips loose cycles, after both knock calls and before impact damage.
#[allow(clippy::too_many_arguments)]
pub fn smash_for_roles(
    a: &mut Car,
    ar: Role,
    b: &mut Car,
    br: Role,
    c: Contact,
    impact_damage: bool,
    touch_player: bool,
) -> Result<(), Error> {
    smash_inner(a, b, c, impact_damage, touch_player, Some((ar, br)))
}
fn smash_inner(
    a: &mut Car,
    b: &mut Car,
    c: Contact,
    impact_damage: bool,
    touch_player: bool,
    roles: Option<(Role, Role)>,
) -> Result<(), Error> {
    if c.hit == 0. {
        return Ok(());
    }
    a.knock_dent(
        c.point[0],
        c.point[1],
        c.hit,
        Some([-c.normal[0], -c.normal[1]]),
    )
    .map_err(|_| Error::Damage)?;
    b.knock_dent(c.point[0], c.point[1], c.hit, Some(c.normal))
        .map_err(|_| Error::Damage)?;
    if c.hit >= 1.
        && let Some((ar, br)) = roles
    {
        if ar == Role::Loose {
            a.tip_cycle(a.x - c.point[0], a.y - c.point[1])?;
        }
        if br == Role::Loose {
            b.tip_cycle(b.x - c.point[0], b.y - c.point[1])?;
        }
    }
    if impact_damage && c.hit > 8. {
        a.damage += (c.hit - 8.)
            * if a.two_wheel().is_some() {
                1.
            } else if touch_player {
                0.7
            } else {
                0.85
            };
        b.damage += (c.hit - 8.) * if b.two_wheel().is_some() { 1. } else { 0.85 };
    }
    Ok(())
}
