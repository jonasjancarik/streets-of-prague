//! Shared current Native/MVP map motion for foreground and loose ordinary cars.
//! Not source LiveMotionWorld admission: posts/fences/rims/full land are separate.
use super::Ground;
use crate::{
    driving::{Car, Controls, body_contact, native_coast},
    support::Support,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Unready,
    Invalid,
    Unsupported,
    Motion(body_contact::Error),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Step {
    pub impact: f64,
    pub collisions: u64,
    pub distance: f64,
}
fn blocked(view: &impl Ground, world: &impl Ground, x: f64, y: f64) -> bool {
    !world.ready(x, y) || view.solid(x, y)
}
/// NativeWorld readiness is tile-local, so these bounded probes include every
/// loaded-tile seam in this <=32m square. This is not a generic source lease.
pub fn ready(car: &Car, world: &impl Ground, dt: f64) -> bool {
    if body_contact::validate(car).is_err() || !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
        return false;
    }
    let radius =
        (car.dimensions().length / 2. + car.dimensions().width / 2. + car.speed() * dt + 2.5)
            .max(8.);
    if radius > 16. {
        return false;
    }
    [-radius, 0., radius].into_iter().all(|dx| {
        [-radius, 0., radius]
            .into_iter()
            .all(|dy| world.ready(car.x + dx, car.y + dy))
    })
}
/// None is source null-control, non-driven coast. Existing Physics persists
/// until planted, then clears; new AI loose cars never receive new Physics.
pub fn advance(
    car: &mut Car,
    support: &mut Support,
    ground: &impl Ground,
    controls: Option<Controls>,
    dt: f64,
) -> Result<Step, Error> {
    body_contact::validate(car).map_err(Error::Motion)?;
    // This additive path is genuine null-control source loose motion. Player
    // bicycle riding/entry is a different admission and is not installed here.
    if car.two_wheel().is_some() && controls.is_some() {
        return Err(Error::Unsupported);
    }
    if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
        return Err(Error::Invalid);
    }
    if !ready(car, ground, dt) {
        return Err(Error::Unready);
    }
    let mut out = Step::default();
    let was_roll = car.rollover().is_some();
    if let Some(ctl) = controls.filter(|_| !was_roll) {
        let landing = car
            .velocity(ctl, &support.view(ground), dt)
            .map_err(|_| Error::Unsupported)?;
        if landing > 0.8 {
            out.impact = landing * 2.2;
            car.damage += landing * 2. * 0.85;
        }
    } else {
        out.impact =
            native_coast::velocity(car, &support.view(ground), dt).map_err(Error::Motion)?;
    }
    let across = -car.vx * car.h.sin() + car.vy * car.h.cos();
    let before = [car.x, car.y];
    let steps = (car.speed() * dt / 0.25).ceil().max(1.) as usize;
    for _ in 0..steps {
        car.x += car.vx * dt / steps as f64;
        car.y += car.vy * dt / steps as f64;
        if ground.ready(car.x, car.y) {
            support.track(ground, car.x, car.y);
        }
        let car_ground = support.view(ground);
        let mut normal = [0., 0.];
        let mut count = 0.;
        let mut centre = [0., 0.];
        for [x, y] in car.outline() {
            if blocked(&car_ground, ground, x, y) {
                normal[0] += (blocked(&car_ground, ground, x - 0.7, y) as u8 as f64)
                    - (blocked(&car_ground, ground, x + 0.7, y) as u8 as f64);
                normal[1] += (blocked(&car_ground, ground, x, y - 0.7) as u8 as f64)
                    - (blocked(&car_ground, ground, x, y + 0.7) as u8 as f64);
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
            normal = [-car.vx, -car.vy];
            length = normal[0].hypot(normal[1]).max(1.);
        }
        normal[0] /= length;
        normal[1] /= length;
        for _ in 0..30 {
            car.x += normal[0] * 0.06;
            car.y += normal[1] * 0.06;
            if !car
                .outline()
                .any(|[x, y]| blocked(&car_ground, ground, x, y))
            {
                break;
            }
        }
        let vn = car.vx * normal[0] + car.vy * normal[1];
        if vn < 0. {
            car.vx = (car.vx - 1.3 * vn * normal[0]) * 0.92;
            car.vy = (car.vy - 1.3 * vn * normal[1]) * 0.92;
            car.w += ((centre[0] / count - car.x) * normal[1]
                - (centre[1] / count - car.y) * normal[0])
                * vn
                * 0.09;
            let (tough, scale) = if car.two_wheel().is_some() {
                (1.5, 1.)
            } else {
                (3., 0.85)
            };
            car.damage += (-vn - tough).max(0.) * scale;
            out.impact = out.impact.max(-vn);
            out.collisions += 1;
        }
    }
    out.distance += (car.x - before[0]).hypot(car.y - before[1]);
    if ground.ready(car.x, car.y) {
        support.track(ground, car.x, car.y);
    }

    if controls.is_none() && !was_roll && car.rollover().is_none() && car.physical.is_none() {
        native_coast::stopped(car, across).map_err(Error::Motion)?;
    }
    body_contact::validate(car).map_err(Error::Motion)?;
    Ok(out)
}
