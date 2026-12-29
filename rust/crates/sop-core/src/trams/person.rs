//! Contact between a walking person and the three coupled bodies.
use super::{NetworkError, Part, Point, SECTION, STEP};
use crate::person_contact::Hit;

const RADIUS: f64 = 1.25;
const CAP: f64 = SECTION / 2. - RADIUS;
// The exposed front is broad, with a much smaller radius at either cheek.
// At 4.8 m from the leading R2 origin, the 15T body is still 2.37 m wide.
// A semicircle of radius 1.25 left a pedestrian inside the corner at Slánská.
const END_FLAT: f64 = RADIUS - 0.45;
const JOINT: f64 = STEP / 2.;

struct Axis {
    origin: Point,
    direction: Point,
    lo: f64,
    hi: f64,
}
impl Axis {
    fn new(index: usize, p: Part) -> Self {
        let (s, c) = p.angle.sin_cos();
        // Parts run tail to nose. Only the two exposed ends are rounded.
        // Two independent round ends at each bellows left a walking path
        // inside the flank at 4.8–5.1 m from each section centre.
        Self {
            origin: [p.x, p.y],
            direction: [c, s],
            lo: if index == 0 { -CAP } else { -JOINT },
            hi: if index == 2 { CAP } else { JOINT },
        }
    }

    fn contact(&self, point: Point, min: f64) -> Option<Hit> {
        let [c, s] = self.direction;
        let [x, y] = self.origin;
        let dx = point[0] - x;
        let dy = point[1] - y;
        let along = dx * c + dy * s;
        let mut axis = along.clamp(self.lo, self.hi);
        let mut lateral = 0.;
        let mut reach = min;
        if axis.abs() == CAP {
            // Closest point on the small rectangle inside the rounded end.
            // Inside that rectangle use the nearer face. This preserves a
            // perpendicular escape and avoids a leap alongside a flat side.
            let over = along - axis;
            let side = -dx * s + dy * c;
            if over.abs() > END_FLAT && side.abs() > END_FLAT {
                axis += END_FLAT.copysign(over);
                lateral = END_FLAT.copysign(side);
                reach -= END_FLAT;
            } else if over.abs() > side.abs() {
                lateral = side;
            } else {
                axis = along;
            }
        }
        let center = [x + c * axis - s * lateral, y + s * axis + c * lateral];
        let nx = point[0] - center[0];
        let ny = point[1] - center[1];
        let d = nx.hypot(ny);
        // A target rounded to street coordinates should not cause the
        // same contact to be published again on the next stationary tick.
        if d >= reach - 1e-10 {
            return None;
        }
        let normal = if d < 1e-6 {
            let side = if -dx * s + dy * c < 0. { -1. } else { 1. };
            [-s * side, c * side]
        } else {
            [nx / d, ny / d]
        };
        Some(Hit {
            distance: d,
            normal,
            center,
            target: [center[0] + normal[0] * reach, center[1] + normal[1] * reach],
        })
    }
}

/// The owner still checks free ground and commits one movement. Select the
/// nearest side, so an adjacent end cap cannot shove a walker along a straight
/// car or turn a passing flank into a head-on impact.
pub fn person_hit(
    parts: &[Part; 3],
    heights: &[Option<f64>; 3],
    point: Point,
    height: Option<f64>,
    radius: f64,
) -> Result<Option<Hit>, NetworkError> {
    if !point
        .into_iter()
        .chain(height)
        .chain([radius])
        .all(f64::is_finite)
        || radius < 0.
        || parts
            .iter()
            .any(|p| ![p.x, p.y, p.angle].into_iter().all(f64::is_finite))
        || heights.iter().flatten().any(|h| !h.is_finite())
    {
        return Err(NetworkError::Invalid("tram actual person probe"));
    }
    let min = RADIUS + radius;
    let mut axes = [const { None }; 3];
    let mut best: Option<(usize, Hit)> = None;
    for (i, &p) in parts.iter().enumerate() {
        // Keep both neighbours for the exit check at the inside of a bend.
        if (p.x - point[0]).abs() > JOINT + 2. * min
            || (p.y - point[1]).abs() > JOINT + 2. * min
            || height
                .zip(heights[i])
                .is_some_and(|(a, b)| (a - b).abs() > 3.)
        {
            continue;
        }
        let axis = Axis::new(i, p);
        if let Some(hit) = axis.contact(point, min)
            && best.is_none_or(|(_, old)| hit.distance < old.distance)
        {
            best = Some((i, hit));
        }
        axes[i] = Some(axis);
    }
    let Some((index, mut hit)) = best else {
        return Ok(None);
    };
    // Two connected sides can overlap on the inside of a curve. Check
    // the proposed exit against the adjoining side before the grid test.
    for (i, axis) in axes.iter().enumerate() {
        if i.abs_diff(index) == 1
            && let Some(other) = axis.as_ref().and_then(|a| a.contact(hit.target, min))
        {
            hit.target = other.target;
        }
    }
    Ok(Some(hit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trams::BOGIE;

    fn point(p: Part, along: f64, across: f64) -> Point {
        let (s, c) = p.angle.sin_cos();
        [p.x + c * along - s * across, p.y + s * along + c * across]
    }

    fn straight(angle: f64) -> [Part; 3] {
        let middle = Part {
            x: -11172.42,
            y: 549.24,
            angle,
        };
        [-STEP, 0., STEP].map(|d| {
            let [x, y] = point(middle, d, 0.);
            Part { x, y, angle }
        })
    }

    #[test]
    fn both_live_joints_keep_the_side_normal_for_walking_and_fleeing_people() {
        for angle in [-0.0332, 0., 0.928, -2.451, std::f64::consts::PI] {
            let parts = straight(angle);
            for (i, end) in [(0, 1.), (1, -1.), (1, 1.), (2, -1.)] {
                for sign in [1., -1.] {
                    // Local coordinates at the bellows on line 9. These
                    // points cleared the two old round ends simultaneously.
                    for (along, side) in [(4.927, 1.235), (4.811, 1.217), (JOINT, 1.13)] {
                        let p = parts[i];
                        let a = point(p, end * along, sign * side);
                        let hit = person_hit(&parts, &[Some(160.8); 3], a, Some(160.79), 0.3)
                            .unwrap()
                            .unwrap();
                        let target = point(p, end * along, sign * 1.55);
                        assert!(
                            (target[0] - hit.target[0]).hypot(target[1] - hit.target[1]) < 1e-8
                        );
                        let forward = hit.normal[0] * angle.cos() + hit.normal[1] * angle.sin();
                        assert!(forward.abs() < 1e-8, "false frontal impact {forward}");
                        assert!(
                            person_hit(&parts, &[None; 3], hit.target, None, 0.3)
                                .unwrap()
                                .is_none()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn one_exit_clears_the_other_body_on_both_sides_of_a_curve() {
        for r in [12., 16., 21., 32., 90., 870.] {
            // The part centre lies midway between its two bogies.
            let h = r * (BOGIE / r).cos();
            let parts = [-STEP, 0., STEP].map(|d| {
                let angle = d / r;
                Part {
                    x: h * angle.sin(),
                    y: r - h * angle.cos(),
                    angle,
                }
            });
            for (i, sign) in [(0, 1.), (1, -1.), (1, 1.), (2, -1.)] {
                for x in 41..=51 {
                    for side in [-1.25, -1.08, -0.5, 0.5, 1.08, 1.25] {
                        let at = point(parts[i], sign * x as f64 / 10., side);
                        let exit = person_hit(&parts, &[None; 3], at, None, 0.35)
                            .unwrap()
                            .unwrap();
                        assert!(
                            person_hit(&parts, &[None; 3], exit.target, None, 0.35)
                                .unwrap()
                                .is_none(),
                            "r={r}, part {i} from {at:?} to {exit:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn slanska_walker_clears_the_full_corner_in_one_push() {
        for angle in [0., -0.0332, 1.311, -2.451, std::f64::consts::PI] {
            let cars = straight(angle);
            for (i, end) in [(0, -1.), (2, 1.)] {
                for side in [-1., 1.] {
                    // Local coordinates at the same tick as the box test.
                    for (along, across) in [
                        (4.883093558, 1.224912913),
                        (4.46, 1.24),
                        (4.65, 0.8),
                        (4.650000001, 0.800000001),
                        (5.1, 1.25),
                    ] {
                        let p = cars[i];
                        let a = point(p, end * along, side * across);
                        let hit = person_hit(&cars, &[None; 3], a, None, 0.3)
                            .unwrap()
                            .unwrap();
                        let [x, y] = [hit.target[0] - p.x, hit.target[1] - p.y];
                        let (s, c) = p.angle.sin_cos();
                        assert!(
                            end * (x * c + y * s) > SECTION / 2.
                                || side * (-x * s + y * c) > RADIUS
                        );
                        if along < 4.65 {
                            assert!((hit.normal[0] * c + hit.normal[1] * s).abs() < 1e-9);
                        }
                        assert!(
                            person_hit(&cars, &[None; 3], hit.target, None, 0.3)
                                .unwrap()
                                .is_none()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn doors_different_decks_and_the_two_round_outer_corners_stay_clear() {
        let parts = straight(0.35);
        let hit = |i: usize, d, z, h| {
            person_hit(&parts, &[Some(8.); 3], point(parts[i], d, z), Some(h), 0.3).unwrap()
        };
        for (i, sign) in [(0, -1.), (2, 1.)] {
            // The broad face reaches a person centred 1.22 m from the
            // track. At 1.50 m the rounded corner already clears them.
            assert!(hit(i, sign * 5., 1.22, 8.).is_some());
            assert!(hit(i, sign * 5., 1.50, 8.).is_none());
            assert!(hit(i, sign * 5.36, 0., 8.).is_some());
            assert!(hit(i, sign * 5.42, 0., 8.).is_none());
            assert!(hit(i, -sign * 5., 1.22, 8.).is_some());
            assert!(hit(i, -sign * 5., 1.22, 4.).is_none());
            assert!(hit(i, -sign * 5., 1.60, 8.).is_none());
        }
    }
}
