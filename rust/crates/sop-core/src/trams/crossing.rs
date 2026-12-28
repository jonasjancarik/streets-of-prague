//! Protect the swept path of the staffed tram at a crossing.
//!
//! At Anděl a left turn crosses the two straight movements only seven
//! metres apart. Waiting for the first overlap can leave three trains
//! waiting for one another. Keep a tram with room to brake outside the
//! crossing while the booked car passes, including its rear section.
//! This is local game behaviour, independent of the street signal system.
use super::{Actor, HALF, Line, Part, TramId};

const SPACING: f64 = 2.;
const REAR: usize = 16;
const SAMPLES: usize = REAR + 1 + 18;
const AHEAD: f64 = (SAMPLES - REAR - 1) as f64 * SPACING;
const CLEAR: f64 = 2.85;

pub(super) struct Crossing {
    pub driver: TramId,
    swept: [Part; SAMPLES],
    count: usize,
}

impl Crossing {
    pub fn new(car: &Actor, line: &Line) -> Self {
        let front = car.station + HALF;
        // A platform stop may last indefinitely. Do not book a crossing
        // beyond it until departure. Keep a shorter claim if the driver
        // has to pause partway through a junction.
        let ahead = if car.dwell > 0. {
            0.
        } else if car.speed <= 0.1 {
            12.
        } else {
            AHEAD
        };
        let gap = line.stop_gap(car);
        let reach = if gap >= 0.
            && gap < AHEAD
            && car
                .manual
                .as_ref()
                .and_then(|d| d.duty.as_ref())
                .is_some_and(|run| !run.exchanged)
        {
            gap.min(ahead)
        } else {
            ahead
        };
        Self::sample(car.id, reach, |s| line.at(front + s))
    }

    fn sample(driver: TramId, reach: f64, at: impl Fn(f64) -> Part) -> Self {
        let mut swept = [Part::default(); SAMPLES];
        let count = REAR + 1 + (reach.min(AHEAD) / SPACING).ceil() as usize;
        for (k, p) in swept[..count].iter_mut().enumerate() {
            *p = at(((k as f64 - REAR as f64) * SPACING).min(reach));
        }
        Self {
            driver,
            swept,
            count,
        }
    }

    /// Reject the rest of the city before comparing individual samples.
    pub fn near(&self, centre: Part, look: f64) -> bool {
        let p = self.swept[REAR];
        let reach = look + HALF + AHEAD + CLEAR + 2.;
        (p.x - centre.x).powi(2) + (p.y - centre.y).powi(2) <= reach * reach
    }

    fn crosses(&self, p: Part) -> bool {
        self.swept[..self.count].iter().any(|q| {
            let dx = p.x - q.x;
            let dy = p.y - q.y;
            // Keep normal following, parallel tracks and platform queues
            // under the regular distance check. This test is symmetric
            // between a shallow crossing and its reciprocal.
            dx * dx + dy * dy < CLEAR * CLEAR && (p.angle - q.angle).sin().abs() > 0.27
        })
    }

    /// Resolve the first fouling point to one metre. The usual 3.5 m
    /// spacing can put the nose in the adjacent crossing on short curves.
    /// Return the gap consumed by the ordinary braking law (which leaves
    /// another 4 m). Never strand a train that has already committed.
    pub fn approach(&self, speed: f64, look: f64, at: impl Fn(f64) -> Part) -> Option<f64> {
        if self.crosses(at(0.)) {
            return None;
        }
        let mut d = 1.;
        while d <= look + 2. {
            if self.crosses(at(d)) {
                let gap = (d - 2.).max(0.);
                // The AI brakes by at most 4.5 m/s². When the claim
                // arrives too late let it exit, still testing real bodies.
                return (speed == 0. || speed * speed / 9. + 0.75 <= d - 1.).then_some(gap);
            }
            d += 1.;
        }
        None
    }
}

/// Centreline against the other section. A crossing needs clearance for
/// both half widths, even when the point happens to be between samples.
pub(super) fn clearance(duty: bool, angle: f64, c: f64, s: f64, distance: f64) -> bool {
    distance <= 1.5
        || (duty && distance <= 2.62 && (angle.sin() * c - angle.cos() * s).abs() > 0.27)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    fn point(x: f64, y: f64, angle: f64) -> Part {
        Part { x, y, angle }
    }
    fn test_path(moving: bool) -> Crossing {
        Crossing::sample(TramId(410), if moving { AHEAD } else { 0. }, |x| {
            point(x, 0., 0.)
        })
    }

    #[test]
    fn only_a_crossing_movement_reserves_track_in_front_of_the_train() {
        let c = test_path(true);
        assert!(c.near(point(0., 25., 0.), 12.));
        assert!(!c.near(point(300., 0., 0.), 84.));
        assert!(c.crosses(point(33., 0., FRAC_PI_2)));
        assert!(!test_path(false).crosses(point(9., 0., FRAC_PI_2)));
        assert!(!c.crosses(point(20., 1., 0.)));
        assert!(!c.crosses(point(20., -2., 2. * FRAC_PI_2)));
        assert!(!c.crosses(point(18., 3.2, FRAC_PI_2)));
        assert_eq!(c.approach(0., 12., |d| point(18., d, FRAC_PI_2)), None);
        let at = |d: f64| point(18., d - 10., FRAC_PI_2);
        assert_eq!(c.approach(4., 12., at), Some(6.));
        assert_eq!(c.approach(10., 50., at), None);
        assert!(c.crosses(point(-31., 0., FRAC_PI_2)));
        assert!(!c.crosses(point(-36., 0., FRAC_PI_2)));
        assert!(!clearance(false, 1., 1., 0., 2.52));
        assert!(clearance(true, 1., 1., 0., 2.52));
        assert!(!clearance(true, 0., 1., 0., 2.52));
    }

    #[test]
    fn andel_left_turn_holds_both_straight_trains_before_the_shared_diamond() {
        // Local coordinates on the Anděl A curve. Use the actual line
        // segments up to and beyond both crossings with 10 and 15.
        fn along(nodes: &[[f64; 2]], distance: f64) -> Part {
            let mut d = distance;
            for (i, pair) in nodes.windows(2).enumerate() {
                let [x, y] = pair[0];
                let dx = pair[1][0] - x;
                let dy = pair[1][1] - y;
                let len = dx.hypot(dy);
                if d < len || i + 2 == nodes.len() {
                    return point(x + dx * d / len, y + dy * d / len, dy.atan2(dx));
                }
                d -= len;
            }
            unreachable!()
        }
        let turn = [
            [-4430.21, 1371.2],
            [-4425.38, 1372.08],
            [-4422.68, 1372.94],
            [-4420.24, 1374.05],
            [-4414.79, 1377.83],
            [-4411.9, 1381.5],
            [-4409.73, 1385.54],
            [-4408.73, 1388.46],
            [-4407.75, 1393.88],
        ];
        let east = [
            [-4391.43, 1388.03],
            [-4394.94, 1386.89],
            [-4398., 1385.61],
            [-4410.36, 1379.54],
            [-4414.79, 1377.83],
            [-4422.85, 1375.69],
        ];
        let north = [
            [-4411.84, 1402.15],
            [-4410.36, 1379.54],
            [-4409.71, 1373.21],
            [-4408.61, 1367.41],
        ];
        let crossing = |front| Crossing::sample(TramId(410), AHEAD, |s| along(&turn, s + front));
        let c = crossing(-7.);
        for route in [east.as_slice(), north.as_slice()] {
            let at = |d| along(route, d);
            let gap = c.approach(5., 30., at).expect("protected crossing");
            let before = at(gap - 4.);
            assert!((before.x + 4410.36).hypot(before.y - 1379.54) > 4.);
            // Hold the other movement until our rear clears the same point.
            for k in -7..=39 {
                let g = crossing(k as f64).approach(0., 12., |d| at(gap - 4. + d));
                assert!(g.is_some_and(|v| v <= 5.), "front {k} gap {g:?}");
            }
            assert!(crossing(65.).approach(0., 30., at).is_none());
        }
    }
}
