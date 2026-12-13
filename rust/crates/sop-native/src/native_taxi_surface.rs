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
    let limit = preview(
        request.speed,
        v.car.dimensions().length,
        track,
        |distance| {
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
        },
    );
    if limit < request.speed {
        request.speed = limit;
        request.braking |= v.car.speed() > limit;
    }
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
