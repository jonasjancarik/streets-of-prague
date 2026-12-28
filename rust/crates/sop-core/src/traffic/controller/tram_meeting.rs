//! Give a parallel oncoming tram its full half-width. A car can steer,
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
        }
    }

    pub(super) fn observe(&mut self, o: Obstacle, tangent: Point) {
        let [fx, fy] = self.lane;
        let [tx, ty] = tangent;
        // The chord has arbitrary length. Exclude crossings, same-direction
        // tracks and any degenerate pair before projecting onto our lane.
        let projection = tx * fx + ty * fy;
        if projection >= 0. || projection * projection < 0.96 * (tx * tx + ty * ty) {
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
