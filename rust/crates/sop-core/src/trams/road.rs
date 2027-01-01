//! Road clearance for an AI tram between two successive look-ahead stations.
use super::Point;

pub(super) const HALF_WIDTH: f64 = 1.3;

/// Keep the usual centre-line clearance where it catches the car. At a
/// skew crossing the bumper can already reach into the tram without a
/// circle entering the corridor. Each car circle covers one square of the
/// oriented chassis (the end circles stop one radius short of each end).
pub(super) fn between(a: Point, b: Point, centre: Point, axis: Point, r: f64) -> Option<f64> {
    road_in_gap(a, b, centre, HALF_WIDTH + r).or_else(|| corner(a, b, centre, axis, r))
}

fn corner(a: Point, b: Point, centre: Point, axis: Point, r: f64) -> Option<f64> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (x, y) = (centre[0] - a[0], centre[1] - a[1]);
    let length2 = dx * dx + dy * dy;
    let cross = dx * y - dy * x;
    let outer = HALF_WIDTH + std::f64::consts::SQRT_2 * r;
    if cross * cross >= outer * outer * length2 || axis == [0.; 2] {
        return None;
    }

    // Sweep the 2.6 m tram face along a..b. The side projection is
    // constant. Clip the interval of travel on the forward axis, then
    // on the two car axes. All projections must overlap at the same time.
    let [c, s] = axis;
    let length = length2.sqrt();
    let along = c * dx + s * dy;
    let across = c * dy - s * dx;
    let support = r * (along.abs() + across.abs());
    if cross.abs() >= HALF_WIDTH * length + support {
        return None;
    }
    let dot = dx * x + dy * y;
    let mut enter = ((dot - support) / length2).max(0.);
    let mut leave = ((dot + support) / length2).min(1.);
    if enter >= leave {
        return None;
    }
    for (offset, step, lateral) in [
        (c * x + s * y, along, across),
        (c * y - s * x, across, along),
    ] {
        let reach = r + HALF_WIDTH * lateral.abs() / length;
        if step.abs() < 1e-10 {
            if offset.abs() >= reach {
                return None;
            }
            continue;
        }
        let first = (offset - reach) / step;
        let last = (offset + reach) / step;
        enter = enter.max(first.min(last));
        leave = leave.min(first.max(last));
        if enter >= leave {
            return None;
        }
    }
    Some(enter)
}

// Road vehicles have continuous extents between the 3.5 m look-ahead
// stations. A compact car angled across the track can sit between two
// probes with its bumper inside the swept body at both low and high speed.
fn road_in_gap(a: Point, b: Point, centre: Point, radius: f64) -> Option<f64> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (x, y) = (centre[0] - a[0], centre[1] - a[1]);
    let length2 = dx * dx + dy * dy;
    let dot = dx * x + dy * y;
    if dot <= 0. || dot >= length2 {
        return None;
    }
    let cross = dx * y - dy * x;
    (cross * cross < radius * radius * length2).then(|| dot / length2)
}

#[test]
fn road_clearance_between_probes_does_not_expand_into_the_parallel_lane() {
    let a = [1.0_f64, 0.];
    let b = [4.5, 0.];
    let p = [2.75, 1.98];
    let radius = 1.3 + 0.88;
    assert!((p[0] - a[0]).hypot(p[1] - a[1]) > radius);
    assert!((p[0] - b[0]).hypot(p[1] - b[1]) > radius);
    assert_eq!(road_in_gap(a, b, p, radius), Some(0.5));
    assert_eq!(road_in_gap(b, a, p, radius), Some(0.5));
    assert!(road_in_gap(a, b, [2.75, 2.19], radius).is_none());
    assert!(road_in_gap(a, b, [6., 0.], radius).is_none());
    assert!(road_in_gap(a, a, a, radius).is_none());
}

#[test]
fn vozovna_zizkov_oblique_rear_corner_crosses_the_tram_path() {
    // Eastbound 9 at Na Vápence. The sedan was moving across both tracks.
    let a = [675.68, 3552.53];
    let (sn, cs) = f64::atan2(3.24, 18.9).sin_cos();
    let at = |s: f64| [a[0] + cs * s, a[1] + sn * s];
    let (sin, cos) = 1.4001856739571954_f64.sin_cos();
    let axis = [cos, sin];
    let car = |s: f64, shift: f64| {
        [
            680.0666173065964 + cos * s - sn * shift,
            3557.0393204090346 + sin * s + cs * shift,
        ]
    };
    let radius = 0.93;
    // The circles alone miss the rear right corner (1.23 m from the rail axis).
    for s in [-1.37, 0., 1.37] {
        assert!(road_in_gap(a, at(9.), car(s, 0.), HALF_WIDTH + radius).is_none());
        assert!(between(at(2.), at(5.5), car(s, 0.16), axis, radius).is_none());
    }
    let p = car(-1.37, 0.);
    for (start, end) in [(2., 5.5), (5.5, 2.), (4.6, 5.6), (5.5, 4.5)] {
        let f = between(at(start), at(end), p, axis, radius).expect("sedan corner in swept path");
        assert!((0. ..=1.).contains(&f));
        let distance = start + (end - start) * f;
        assert!((4.55..5.25).contains(&distance), "{distance}");
    }
}

#[test]
fn no_extra_width_beside_parallel_cars_or_past_the_end_of_a_sweep() {
    let a = [0., 0.];
    let b = [3.5, 0.];
    for axis in [[1., 0.], [0., -1.], [-1., 0.], [0., 1.]] {
        for side in [-1., 1.] {
            assert_eq!(between(a, b, [1.75, side * 2.19], axis, 0.88), None);
            assert_eq!(between(a, b, [1.75, side * 2.17], axis, 0.88), Some(0.5));
        }
    }
    let t = std::f64::consts::FRAC_1_SQRT_2;
    for side in [-1., 1.] {
        let axis = [t, side * t];
        assert_eq!(between(a, b, [5.7, 0.], axis, 0.88), None);
        assert_eq!(between(a, b, [-2.2, 0.], axis, 0.88), None);
        assert_eq!(between(a, b, [3.95, side * 2.3], axis, 0.88), None);
        assert!(between(a, b, [3.7, side * 2.3], axis, 0.88).is_some());
        assert_eq!(between(a, a, [0., side * 2.3], axis, 0.88), None);
        assert_eq!(between(a, b, [1., side * 2.3], [0.; 2], 0.88), None);
    }
}
