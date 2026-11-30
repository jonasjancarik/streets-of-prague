//! Shared current Native/MVP map motion for foreground and loose ordinary cars.
//! Not source LiveMotionWorld admission: posts/fences/rims/full land are separate.
use super::Ground;
use crate::{
    driving::{Car, Controls, VehicleKind, body_contact, cycle_velocity, motion, native_coast},
    support::Support,
    two_wheel,
    vehicle::RoadConditions,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Unready,
    Invalid,
    Unsupported,
    Motion(body_contact::Error),
    Cycle(motion::MotionError),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Step {
    pub impact: f64,
    pub collisions: u64,
    pub distance: f64,
    pub fall: Option<two_wheel::Fall>,
}
fn blocked(view: &impl Ground, world: &impl Ground, x: f64, y: f64) -> bool {
    !world.ready(x, y) || view.solid(x, y)
}
/// NativeWorld readiness is tile-local, so these bounded probes include every
/// loaded-tile seam in this <=32m square. This is not a generic source lease.
pub fn ready(car: &Car, world: &impl Ground, dt: f64) -> bool {
    readiness(car, world, dt).is_ok()
}
/// Distinguish genuinely missing world data from invalid bodies/resource bounds.
/// Callers holding one parked actor must not turn every invalid state into a
/// streaming hold. The compatibility ready() predicate remains unchanged.
pub fn readiness(car: &Car, world: &impl Ground, dt: f64) -> Result<(), Error> {
    body_contact::validate(car).map_err(Error::Motion)?;
    if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
        return Err(Error::Invalid);
    }
    let radius =
        (car.dimensions().length / 2. + car.dimensions().width / 2. + car.speed() * dt + 2.5)
            .max(8.);
    if radius > 16. {
        return Err(Error::Invalid);
    }
    if [-radius, 0., radius].into_iter().all(|dx| {
        [-radius, 0., radius]
            .into_iter()
            .all(|dy| world.ready(car.x + dx, car.y + dy))
    }) {
        Ok(())
    } else {
        Err(Error::Unready)
    }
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
    // Keep the earlier deliberately loose-only cycle API unchanged. A host
    // admitting controlled cycles explicitly selects advance_on instead.
    if car.two_wheel().is_some() && controls.is_some() {
        body_contact::validate(car).map_err(Error::Motion)?;
        return Err(Error::Unsupported);
    }
    advance_on(
        car,
        support,
        ground,
        controls,
        dt,
        RoadConditions::default(),
        two_wheel::Tuning::default(),
    )
}
/// Same NativeKnown position/collision owner with actual source controller
/// conditions. Two-wheel handling is intrinsic to the tagged chassis; Physical
/// remains the only selectable handling and still owns ordinary four wheels.
#[allow(clippy::too_many_arguments)]
pub fn advance_on(
    car: &mut Car,
    support: &mut Support,
    ground: &impl Ground,
    controls: Option<Controls>,
    dt: f64,
    conditions: RoadConditions,
    tuning: two_wheel::Tuning,
) -> Result<Step, Error> {
    body_contact::validate(car).map_err(Error::Motion)?;
    if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
        return Err(Error::Invalid);
    }
    if !ready(car, ground, dt) {
        return Err(Error::Unready);
    }
    let mut out = Step::default();
    let was_roll = car.rollover().is_some();
    if let Some(ctl) = controls.filter(|_| !was_roll) {
        if let VehicleKind::TwoWheel(kind) = car.kind() {
            if ![
                ctl.throttle,
                ctl.steer,
                conditions.wet,
                conditions.snow,
                conditions.street_snow,
            ]
            .into_iter()
            .all(f64::is_finite)
                || ctl.cap.is_some_and(|v| !v.is_finite())
                || !conditions.driven
            {
                return Err(Error::Invalid);
            }
            let view = support.view(ground);
            let length = car.dimensions().length;
            let (fx, fy) = (car.h.cos(), car.h.sin());
            // Source computes slope and cap before selecting TwoWheel.
            let slope = (view.height(car.x + fx * length / 2., car.y + fy * length / 2.)
                - view.height(car.x - fx * length / 2., car.y - fy * length / 2.))
                / length;
            if !slope.is_finite() {
                return Err(Error::Invalid);
            }
            let mut thrust = ctl.throttle;
            if let Some(cap) = ctl.cap.filter(|_| ctl.throttle > 0.) {
                thrust = thrust.min(((cap - car.forward()) / 2.).clamp(0., 1.));
            }
            let road = 1.
                - two_wheel::profile(kind).spec().weather
                    * (0.25 * conditions.wet)
                        .max(0.45 * conditions.snow * conditions.street_snow)
                        .max(0.25 * conditions.snow);
            let mut height = |_: &Car, x, y| {
                if !ground.ready(x, y) {
                    return Err(motion::MotionError::Unready);
                }
                let z = view.height(x, y);
                if z.is_finite() {
                    Ok(z)
                } else {
                    Err(motion::MotionError::Invalid)
                }
            };
            out.fall = cycle_velocity::advance(
                car,
                cycle_velocity::Input {
                    controls: ctl,
                    thrust,
                    road,
                    slope,
                    dt,
                    tuning,
                    limits: motion::Limits::default(),
                },
                Some(&mut height),
            )
            .map_err(Error::Cycle)?;
        } else {
            let landing = car
                .velocity_on(ctl, &support.view(ground), dt, conditions)
                .map_err(|_| Error::Unsupported)?;
            if landing > 0.8 {
                out.impact = landing * 2.2;
                car.damage += landing * 2. * 0.85;
            }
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
