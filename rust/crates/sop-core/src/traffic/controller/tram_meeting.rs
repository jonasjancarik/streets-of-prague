//! Leave room alongside oncoming trams and yield before turning left
//! across either track. The car can steer away from the rail,
//! the train cannot. Never infer the rail heading from a stopped vehicle's
//! velocity, the order of spatial cells or a different articulation.
use super::{Obstacle, Point};

#[derive(Debug)]
pub(super) struct Approach {
    origin: Point,
    lane: Point,
    half_length: f64,
    half_width: f64,
    reach: f64,
    aim: f64,
    left_turn: Option<LeftTurn>,
    wait: bool,
}

impl Approach {
    pub(super) fn new(origin: Point, lane: Point, length: f64, width: f64, reach: f64) -> Self {
        Self {
            origin,
            lane,
            half_length: length * 0.5,
            half_width: width * 0.5,
            reach,
            aim: f64::NEG_INFINITY,
            left_turn: None,
            wait: false,
        }
    }

    // Look past the junction before steering into it. Otherwise a car and
    // tram side by side in different lanes see each other only after the
    // car's nose has already started turning across the rails.
    pub(super) fn preview(&mut self, car: Point, speed: f64, point: Point, angle: f64) {
        let (s, c) = angle.sin_cos();
        if self.lane[0] * s - self.lane[1] * c > 0.21 {
            self.left_turn = Some(LeftTurn {
                car,
                nose: [
                    point[0] + self.half_length * c,
                    point[1] + self.half_length * s,
                ],
                speed,
            });
        }
    }

    pub(super) fn yield_to_tram(&self) -> bool {
        self.wait
    }

    pub(super) fn observe(&mut self, o: Obstacle, tangent: Point) {
        let [fx, fy] = self.lane;
        let [tx, ty] = tangent;
        // A left turn can cut off an oncoming car or the tram overtaking
        // the car from behind. Ignore crossing or degenerate track chords.
        let projection = tx * fx + ty * fy;
        let norm = tx * tx + ty * ty;
        if norm < 1e-8 || projection * projection < 0.82 * norm {
            return;
        }
        if !self.wait
            && let Some(turn) = &self.left_turn
        {
            // Orient the chord against the car, on either track. Only
            // oncoming trams need the additional lateral steering below.
            let d = if projection > 0. {
                -norm.sqrt()
            } else {
                norm.sqrt()
            };
            self.wait = turn.conflict(o, [tx / d, ty / d], self.half_length, self.half_width);
        }
        if projection >= 0. || projection * projection < 0.96 * norm {
            return;
        }
        let dx = o.x - self.origin[0];
        let dy = o.y - self.origin[1];
        let along = dx * fx + dy * fy;
        if along < -self.half_length - o.r || along > self.reach {
            return;
        }
        let left = dy * fx - dx * fy;
        let clearance = self.half_width + o.r + 0.46;
        // Do not try to drive across a track to the right of our lane.
        if left > -0.15 && left < clearance {
            self.aim = self.aim.max(clearance - left);
        }
    }

    pub(super) fn offset(&self) -> f64 {
        self.aim
    }
}

#[derive(Debug)]
struct LeftTurn {
    car: Point,
    nose: Point,
    speed: f64,
}

impl LeftTurn {
    fn conflict(&self, rail: Obstacle, [tx, ty]: Point, half_length: f64, half_width: f64) -> bool {
        // Positive side means that the rail is to the left of the car.
        // A parallel lane or a car already committed to the crossing
        // must not be held across the tracks by this preview.
        let across = |[x, y]: Point| (y - rail.y) * tx - (x - rail.x) * ty;
        let clearance = rail.r + half_width;
        let side = across(self.car);
        let end = across(self.nose);
        if side < clearance - 0.08 || end > clearance + 0.28 || end > side - 0.64 {
            return false;
        }
        let along = |[x, y]: Point| (x - rail.x) * tx + (y - rail.y) * ty;
        let gap = along(self.car);
        let advance = (gap - along(self.nose)).max(0.);
        // How long until the rear of the car has left the conflict? Bound
        // creeping speed so a stationary driver can use a real gap.
        let duration = ((advance + half_length) / self.speed.max(2.5) + 0.4).min(4.5);
        let train = rail.vx * tx + rail.vy * ty;
        if train >= 0. {
            return gap >= -half_length - rail.r && gap <= advance + rail.r + train * duration;
        }
        // In the same direction the nose can catch us from behind. Test
        // overlap throughout a turn at the anticipated crossing speed,
        // including the tail of a tram already overtaking. A stopped car
        // must not start a turn just as the first section passes.
        let margin = rail.r + half_length;
        let after = gap - train * duration - advance;
        gap.max(after) >= -margin && gap.min(after) <= margin
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traffic::ObstacleKind;
    fn circle(x: f64, y: f64) -> Obstacle {
        Obstacle {
            x,
            y,
            z: None,
            r: 1.25,
            vx: 0.,
            vy: 0.,
            kind: ObstacleKind::Tram,
            car_key: None,
            piece_key: None,
        }
    }

    #[test]
    fn car_on_approach_to_stopped_ujezd_tram_needs_the_entire_missing_width() {
        // Line 9 northbound front section and the southbound hatch on
        // approach to Újezd B, before braking. The tram has zero velocity.
        let angle = 1.6852689240973262_f64;
        let tangent = [angle.cos(), angle.sin()];
        let h = -1.47_f64;
        let mut p = Approach::new([-4367.06, 2334.97], [h.cos(), h.sin()], 4.1, 1.82, 31.);
        for d in [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85] {
            p.observe(
                circle(-4363.4033 + d * tangent[0], 2314.457 + d * tangent[1]),
                tangent,
            );
        }
        assert!((1.09..1.11).contains(&p.offset()), "{}", p.offset());
        // Parking and available width clamp this request in controller::step.
    }

    #[test]
    fn left_turn_waits_before_cutting_across_the_arbesovo_tracks() {
        // Estate approaching Švandovo divadlo in the opposing lane.
        // The driver had 3.10 m separation, closing at over 10 m/s.
        let mut p = Approach::new([0., 0.], [1., 0.], 4.6, 1.8, 23.);
        p.preview([0., 0.], 4.58, [9.8, 1.2], 0.64);
        let mut tram = circle(16.12, 3.10);
        tram.vx = -6.29;
        p.observe(tram, [-7.7, 0.]);
        assert!(p.yield_to_tram());
        assert!(!p.offset().is_finite(), "both lanes already have room");
        // A stopped train on the far side leaves a usable gap. The rear
        // of a moving tram still holds the turn until it passes.
        let mut clear = Approach::new([0., 0.], [1., 0.], 4.6, 1.8, 23.);
        clear.preview([0., 0.], 0., [5.5, 0.7], 0.41);
        for x in [-4.1, 16.12] {
            clear.observe(circle(x, 3.1), [-7.7, 0.]);
        }
        assert!(!clear.yield_to_tram());
        clear.observe(circle(-2.2, 3.1), [-7.7, 0.]);
        assert!(clear.yield_to_tram());
    }

    #[test]
    fn car_parallel_to_line_9_waits_for_the_last_section_before_turning_left() {
        // SUV on the right, 45 m before Arbesovo náměstí. The train
        // catches up as the driver slows for the connector.
        let check = |x, y, speed, car_speed, heading| {
            let mut p = Approach::new([0., 0.], [1., 0.], 4.7, 1.9, 28.);
            p.preview([0., 0.], car_speed, [9.4, 1.1], 0.54);
            let mut tram = circle(x, y);
            tram.vx = speed;
            p.observe(tram, heading);
            assert!(!p.offset().is_finite());
            p.yield_to_tram()
        };
        let same = [7.7, 0.];
        assert!(check(-1.5, 3.07, 7.97, 6.66, same));
        assert!(check(-9., 3.07, 7.97, 4., same));
        assert!(check(3., 3.07, 7.97, 0., same));
        assert!(!check(5.5, 3.07, 7.97, 0., same));
        assert!(!check(-12., 3.07, 2., 6., same));
        assert!(!check(-1., -3.1, 7.97, 6., same));
        assert!(!check(-1., 3.07, 7.97, 6., [0., 7.7]));
    }

    #[test]
    fn straight_right_turn_and_crossing_rails_do_not_stop_the_driver() {
        for (next, angle, dir) in [
            ([8., 0.], 0., [-1., 0.]),
            ([6., -4.], -0.8, [-1., 0.]),
            ([9., -0.5], -0.2, [1., 0.]),
            ([6., 2.], 0.6, [0., -1.]),
            ([6., 2.], 0.6, [0., 0.]),
        ] {
            let mut p = Approach::new([0., 0.], [1., 0.], 4.6, 1.8, 23.);
            p.preview([0., 0.], 4., next, angle);
            p.observe(circle(6., 3.1), dir);
            assert!(!p.yield_to_tram());
        }
    }

    #[test]
    fn preserve_following_crossing_and_clear_lanes() {
        let mut p = Approach::new([0., 0.], [1., 0.], 4., 1.8, 24.);
        for axis in [[1., 0.], [0., 0.], [0., 1.], [-0.8, 0.6]] {
            p.observe(circle(6., 1.), axis);
        }
        for (x, y) in [(25., 1.), (-3.3, 1.), (2., 2.7), (1., -0.8)] {
            p.observe(circle(x, y), [-7.7, 0.]);
        }
        assert!(!p.offset().is_finite());
        p.observe(circle(-3.2, 1.3), [-7.7, 0.]);
        assert!((p.offset() - 1.31).abs() < 1e-8);
    }
}
