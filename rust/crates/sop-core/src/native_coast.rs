//! Exact ordinary source null-control/undriven velocity and rollover phases.
//! These internal loose-actor states are not a selectable handling option.
//! World position/collision remains in the single shared Native/MVP integrator.
use super::{
    Car, Chassis, Controls,
    body_contact::{self, Error},
};
use crate::{
    interaction::distance,
    play::Ground,
    rollover::{Face, Rollover},
};

pub fn moving(c: &Car) -> bool {
    c.physical.is_some() || c.vx * c.vx + c.vy * c.vy > 0.0025 || c.w.abs() > 0.01
}
pub fn coast_velocity(c: &mut Car, slope: f64, dt: f64) -> Result<(), Error> {
    body_contact::validate(c)?;
    if !slope.is_finite() || !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
        return Err(Error::Invalid);
    }
    let (vmax, grip, fade) = if let Some(s) = c.four_wheel() {
        (s.physical_spec.vmax, s.physical_spec.grip, 0.45)
    } else {
        match c.kind() {
            super::VehicleKind::TwoWheel(crate::two_wheel::Kind::Bike) => (c.vmax(), 12., 0.45),
            super::VehicleKind::TwoWheel(crate::two_wheel::Kind::Moto) => (c.vmax(), 9.5, 0.35),
            _ => return Err(Error::Unsupported),
        }
    };
    let (fx, fy) = (c.h.cos(), c.h.sin());
    let mut vf = c.vx * fx + c.vy * fy;
    let mut vl = c.vx * fy - c.vy * fx;
    let fast = (vf.abs() / vmax).clamp(0., 1.);
    c.braking = false;
    vf -= vf.signum() * vf.abs().min(5. * dt);
    vf -= 9.81 * slope * dt;
    let mut lost = 0.;
    if c.spin > 0. {
        c.spin -= dt;
        lost = (c.spin / 0.4).clamp(0., 1.);
    }
    let sliding = ((vl.abs() - 1.) / 5.).clamp(0., 1.);
    let grip = grip * (1. - fade * fast) * (1. - 0.6 * sliding);
    vl *= (-grip * (1. - 0.75 * lost) * dt).exp();
    let slide = ((vl.abs() - 1.5) / 4.).clamp(0., 1.);
    c.skid_back = slide;
    c.skid_front = slide * 0.7;
    c.w *= (-4. * dt).exp();
    c.h += c.w * dt;
    let travel = c.h - c.w * dt * (1. - (1. - lost));
    c.vx = travel.cos() * vf + travel.sin() * vl;
    c.vy = travel.sin() * vf - travel.cos() * vl;
    Ok(())
}
/// Source rolling phase before move(). No full-world callback is fabricated.
fn rolling_velocity(c: &mut Car, dt: f64) -> Result<f64, Error> {
    let mut next = c.rollover().copied().ok_or(Error::Rollover)?;
    let speed = distance(c.vx, c.vy);
    let scrape = if next.face() == Face::Wheels && !next.snapshot().moving {
        2.
    } else {
        6.
    };
    let keep = if speed > 0. {
        0_f64.max(speed - scrape * dt) / speed
    } else {
        0.
    };
    c.vx *= keep;
    c.vy *= keep;
    c.w *= (-3. * dt).exp();
    c.h += c.w * dt;
    c.braking = false;
    c.skid_back = 0.;
    c.skid_front = 0.;
    let rolled = next.step(dt, 4096).map_err(|_| Error::Rollover)?;
    if let Chassis::FourWheel(state) = &mut c.chassis {
        state.rollover = Some(next);
    }
    if let Some([across, up, angle]) = rolled.corner {
        c.landed_dent(across, up, angle, rolled.landing)
            .map_err(|_| Error::Damage)?;
    }
    c.x += -c.h.sin() * rolled.across;
    c.y += c.h.cos() * rolled.across;
    if let Chassis::FourWheel(state) = &mut c.chassis {
        state.lean = -next.snapshot().angle;
    }
    if rolled.landing > 0.5 {
        c.damage += rolled.landing * 2. * 0.85;
    }
    if !next.snapshot().moving
        && next.face() == Face::Wheels
        && let Chassis::FourWheel(state) = &mut c.chassis
    {
        state.rollover = None;
        state.lean = 0.;
    }
    Ok(rolled.landing * 2.2)
}
/// Same source planted/retained-Physics boundary as Car.update. Native world
/// data still has its documented coarse collision/height profile.
pub fn velocity(c: &mut Car, ground: &impl Ground, dt: f64) -> Result<f64, Error> {
    body_contact::validate(c)?;
    if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
        return Err(Error::Invalid);
    }
    if c.bridge().is_some_and(|b| !b.is_default()) {
        return Err(Error::Unsupported);
    }
    if c.rollover().is_some() {
        return rolling_velocity(c, dt);
    }
    let d = c.dimensions();
    let (fx, fy) = (c.h.cos(), c.h.sin());
    let half = d.length / 2.;
    let front = ground.height(c.x + fx * half, c.y + fy * half);
    let back = ground.height(c.x - fx * half, c.y - fy * half);
    if !front.is_finite() || !back.is_finite() {
        return Err(Error::Invalid);
    }
    let slope = (front - back) / d.length;
    if c.physical.as_ref().is_some_and(|p| p.planted()) {
        c.physical = None;
    }
    if c.physical.is_some() {
        let landing = c
            .velocity(Controls::default(), ground, dt)
            .map_err(|_| Error::Unsupported)?;
        if landing > 0.8 {
            c.damage += landing * 2. * 0.85;
        }
        if let Some(ph) = c
            .physical
            .as_ref()
            .filter(|p| p.tipped() && p.still() > 0.6)
        {
            let r = Rollover::lying_ordinary(d, ph.roll_angle()).map_err(|_| Error::Rollover)?;
            if let Chassis::FourWheel(state) = &mut c.chassis {
                state.rollover = Some(r);
                state.lean = -r.snapshot().angle;
            }
            c.physical = None;
            c.vx = 0.;
            c.vy = 0.;
            c.w = 0.;
        }
        return Ok(if landing > 0.8 { landing * 2.2 } else { 0. });
    }
    if c.two_wheel().is_some() {
        c.clear_cycle_controller();
        coast_velocity(c, slope, dt)?;
        return Ok(0.);
    }
    // Source trip-before-coast uses actual ready height queries.
    let across = -c.vx * fy + c.vy * fx;
    let need = Rollover::trip_speed_ordinary(d).map_err(|_| Error::Rollover)?;
    if across.abs() > 1.5 * need {
        let side = across.signum();
        let lx = -fy * side;
        let ly = fx * side;
        let out = d.width / 2. + 0.25;
        let here = ground.height(c.x, c.y);
        let mut rise = 0_f64;
        if !here.is_finite() {
            return Err(Error::Invalid);
        }
        for a in [-d.length / 3., 0., d.length / 3.] {
            let z = ground.height(c.x + fx * a + lx * out, c.y + fy * a + ly * out);
            if !z.is_finite() {
                return Err(Error::Invalid);
            }
            rise = rise.max(z - here);
        }
        if rise > 0.07 && rise < 0.8 {
            c.vx += fy * across;
            c.vy -= fx * across;
            c.native_tip(side as i8, across.abs())?;
            return rolling_velocity(c, dt);
        }
    }
    coast_velocity(c, slope, dt)?;
    Ok(0.)
}
pub fn stopped(c: &mut Car, before: f64) -> Result<(), Error> {
    if c.two_wheel().is_some() {
        return Ok(());
    }
    let stopped = -c.vx * c.h.sin() + c.vy * c.h.cos() - before;
    let need = Rollover::trip_speed_ordinary(c.dimensions()).map_err(|_| Error::Rollover)?;
    if before * stopped < 0. && stopped.abs() > 2.6 * need {
        c.native_tip(if before > 0. { 1 } else { -1 }, stopped.abs() * 0.7)?;
    }
    Ok(())
}
