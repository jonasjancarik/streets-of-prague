//! Physical passenger driver. Keep Source's lane, steering, signals, stop,
//! and reverse decisions. Preview the actual surface under the two tyre
//! tracks before asking Rapier for positive longitudinal acceleration.
use sop_core::{
    play::Ground,
    traffic::{Agent, MotionIntent},
};

pub(super) fn approach(agent: &Agent, ground: &impl Ground, request: &mut MotionIntent) {
    let v = agent.vehicle();
    let Some(body) = v.car.four_wheel() else {
        return;
    };
    let level = v.support.level.or(v.support.road_level).unwrap_or(0);
    let offset = agent.source_state().off;
    let track = body.axles.track;
    let length = v.car.dimensions().length;
    let bend = corner_speed(request.speed, length, |d| agent.route().lookahead(d).p.ang);
    let limit = preview(bend, length, track, |distance| {
        let p = agent.route().lookahead(distance).p;
        let (sin, cos) = p.ang.sin_cos();
        let height = |side: f64| {
            let x = p.x + side * sin;
            let y = p.y - side * cos;
            ground
                .ready(x, y)
                .then(|| ground.level_height(x, y, level))
                .filter(|h| h.is_finite())
        };
        Some(height(offset + track / 2.)? - height(offset - track / 2.)?)
    });
    if limit < request.speed {
        request.speed = limit;
        request.braking |= v.car.speed() > limit;
    }
}

// Traffic writes a position along its connector. The physical driver also
// needs sufficient tyre force to turn while slowing down. Sample the built
// route (including adjacent turns) without extending it or drawing a route.
// A 3 m chord smooths short polygon pieces. Reserve lateral acceleration
// for steering correction and 3.5 m/s^2 for longitudinal braking.
fn corner_speed(speed: f64, length: f64, heading: impl Fn(f64) -> f64) -> f64 {
    const CHORD: f64 = 3.;
    const LATERAL: f64 = 4.5;
    const MIN: f64 = 3.;
    if speed <= MIN {
        return speed;
    }
    let mut limit2 = speed * speed;
    let mut start = heading(0.);
    for i in 0..=16 {
        let d = f64::from(i) * CHORD;
        let brake = 7. * (d - length * 0.5 - 1.).max(0.);
        if MIN * MIN + brake >= limit2 {
            break;
        }
        let end = heading(d + CHORD);
        let turn = sop_core::network::turn_of(start, end).abs();
        if turn > 0. {
            limit2 = limit2.min((LATERAL * CHORD / turn).max(MIN * MIN) + brake);
        }
        start = end;
    }
    limit2.sqrt().min(speed)
}

fn preview(speed: f64, length: f64, track: f64, crossfall: impl Fn(f64) -> Option<f64>) -> f64 {
    // At severe crossfall a wheel can unload before the opposite tyre
    // leaves a dip. Allow 3.5 m/s² for the approach and clear it at walking
    // pace. Include both axles and one sampling interval in the margin.
    const CRAWL: f64 = 3.;
    if speed <= CRAWL {
        return speed;
    }
    let margin = length * 0.5 + 1.;
    for metre in 0..=48 {
        let distance = f64::from(metre);
        let allowed = (CRAWL * CRAWL + 7. * (distance - margin).max(0.)).sqrt();
        if allowed >= speed {
            break;
        }
        if crossfall(distance).is_some_and(|rise| rise.abs() > 0.14 * track) {
            return allowed;
        }
    }
    speed
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn successive_turns_use_the_tighter_physical_limit_without_changing_stops() {
        for speed in [-1.2, 0., 2., 3.] {
            assert_eq!(corner_speed(speed, 4.6, |_| panic!()), speed);
        }
        for side in [-1., 1.] {
            let at = |distance: f64| {
                corner_speed(14., 4.6, |d| {
                    let h = side * (3.1 + ((d - distance) / 4.).clamp(0., 1.5));
                    h.sin().atan2(h.cos())
                })
            };
            assert!((at(0.) - 18_f64.sqrt()).abs() < 1e-8);
            assert!(at(3.) < at(9.) && at(9.) < at(21.));
            assert_eq!(at(33.), 14.);
            let s = corner_speed(12., 4.6, |d| {
                side * match d as u8 {
                    0 => 0.,
                    3 => 0.14,
                    6 => 0.14,
                    _ => -0.75,
                }
            });
            assert!(s > 5. && s < 6.);
        }
        assert_eq!(corner_speed(19., 4.6, |_| 0.), 19.);
    }

    #[test]
    fn both_tracks_control_approach_without_replacing_stops_or_reverse() {
        for speed in [-1.2, 0., 2.] {
            assert_eq!(preview(speed, 4.6, 1.6, |_| panic!()), speed);
        }
        for sign in [-1., 1.] {
            let dip =
                |metres: f64| preview(18., 4.6, 1.6, |d| (d >= metres).then_some(sign * 0.59));
            assert_eq!(dip(49.), 18.);
            assert!((dip(48.) - 17.941571837495175).abs() < 1e-10);
            assert!(dip(30.) < 15. && dip(30.) > dip(10.));
            assert_eq!(dip(2.), 3.);
        }
        assert_eq!(preview(18., 4.6, 1.6, |_| Some(0.08)), 18.);
        assert_eq!(preview(18., 4.6, 1.6, |_| None), 18.);
    }
}
