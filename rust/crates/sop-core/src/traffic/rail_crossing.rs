//! Short straight exit for a road user stranded across the tracks.
//! Geometry and driver intent only. Occupancy, authority to drive and
//! the actual pedal and tyre response stay with the runtime.
use super::MotionIntent;
use crate::{driving::Car, play::Ground};

const MAX_TRAVEL: f64 = 18.;
pub const RAIL_MARGIN: f64 = 1.7;
pub const CRAWL: f64 = 0.9;

#[derive(Clone, Copy)]
pub struct Corridor {
    x: f64,
    y: f64,
    c: f64,
    s: f64,
    half: f64,
    width: f64,
    end: f64,
    reverse: bool,
}

impl Corridor {
    pub fn new(car: &Car) -> Self {
        let d = car.dimensions();
        let (s, c) = car.h.sin_cos();
        Self {
            x: car.x,
            y: car.y,
            c,
            s,
            half: d.length * 0.5,
            width: d.width * 0.5,
            end: 0.,
            reverse: false,
        }
    }

    /// Evaluate a straight reverse move with exactly the same footprint,
    /// swept margins, road coverage and rail-exit test as forward travel.
    pub fn backing(car: &Car) -> Self {
        let mut lane = Self::new(car);
        lane.reverse = true;
        lane.c = -lane.c;
        lane.s = -lane.s;
        lane
    }

    pub fn reversing(&self) -> bool {
        self.reverse
    }

    pub fn crawl_speed(&self) -> f64 {
        if self.reverse { 0.7 } else { CRAWL }
    }

    pub fn local(&self, x: f64, y: f64) -> [f64; 2] {
        let (dx, dy) = (x - self.x, y - self.y);
        [dx * self.c + dy * self.s, dy * self.c - dx * self.s]
    }

    fn at(&self, along: f64, side: f64) -> [f64; 2] {
        [
            self.x + self.c * along - self.s * side,
            self.y + self.s * along + self.c * side,
        ]
    }

    // Clip the actual rail segment in the car's crossing direction. A
    // second track or turnout can extend the exit beyond the first one.
    fn rail(&mut self, a: [f64; 2], b: [f64; 2]) {
        let [u, v] = self.local(a[0], a[1]);
        let [x, y] = self.local(b[0], b[1]);
        let side = self.width + RAIL_MARGIN;
        let nose = self.half + RAIL_MARGIN;
        if v.min(y) > side || v.max(y) < -side || u.max(x) < -nose || u.min(x) > MAX_TRAVEL + nose {
            return;
        }
        let (mut lo, mut hi) = (0., 1.);
        if (v - y).abs() > 1e-8 {
            let from = (-side - v) / (y - v);
            let to = (side - v) / (y - v);
            lo = from.min(to).max(0.);
            hi = from.max(to).min(1.);
        }
        let p = u + (x - u) * lo;
        let q = u + (x - u) * hi;
        if p.min(q) <= MAX_TRAVEL + nose && p.max(q) >= -nose {
            self.end = self.end.max(p.max(q) + nose);
        }
    }

    pub fn origin(&self) -> [f64; 2] {
        [self.x, self.y]
    }

    pub fn reach(&self) -> f64 {
        self.end + self.half
    }

    pub fn distance(&self) -> f64 {
        self.end
    }

    pub fn intersects_rail(&self, x: f64, y: f64) -> bool {
        let [u, v] = self.local(x, y);
        (u.abs() - self.half)
            .max(0.)
            .hypot((v.abs() - self.width).max(0.))
            < 1.4
    }

    pub fn crossing<'a>(mut self, paths: impl IntoIterator<Item = &'a [[f64; 2]]>) -> Option<Self> {
        for line in paths {
            for pair in line.windows(2) {
                self.rail(pair[0], pair[1]);
            }
        }
        (self.end > 0. && self.end <= MAX_TRAVEL).then_some(self)
    }

    // Only the strip the front end will enter. The original resting
    // footprint may already be partly on a kerb after the impact.
    pub fn paved(&self, world: &impl Ground, along: f64) -> bool {
        let mut d = along + self.half;
        let far = self.end + self.half + 0.35;
        loop {
            for side in [-self.width, 0., self.width] {
                let [x, y] = self.at(d, side);
                if !world.ready(x, y) || world.road_at(x, y) != Some(true) || world.solid(x, y) {
                    return false;
                }
            }
            if d >= far {
                return true;
            }
            d = (d + 0.45).min(far);
        }
    }

    // Project the occupant's swept rectangle over the next second on
    // both crossing axes. Check again on every physical step.
    pub fn blocked(
        &self,
        along: f64,
        point: [f64; 2],
        velocity: [f64; 2],
        extents: [f64; 2],
    ) -> bool {
        let [x, y] = point;
        let [u, v] = self.local(x, y);
        let [q, r] = self.local(x + velocity[0], y + velocity[1]);
        let [front, side] = extents;
        u.max(q) + front >= along - self.half
            && u.min(q) - front <= self.end + self.half + 0.35
            && v.min(r) <= self.width + side
            && v.max(r) >= -self.width - side
    }

    pub fn project(&self, c: f64, s: f64, half: f64, width: f64) -> [f64; 2] {
        let forward = (self.c * c + self.s * s).abs();
        let cross = (self.c * s - self.s * c).abs();
        [
            forward * half + cross * width + 0.25,
            forward * width + cross * half + 0.25,
        ]
    }

    pub fn car(&self, along: f64, car: &Car) -> bool {
        let reach = MAX_TRAVEL + self.half + 16. + car.vx.abs() + car.vy.abs();
        if (car.x - self.x).abs() > reach || (car.y - self.y).abs() > reach {
            return false;
        }
        let d = car.dimensions();
        let (s, c) = car.h.sin_cos();
        self.blocked(
            along,
            [car.x, car.y],
            [car.vx, car.vy],
            self.project(c, s, d.length * 0.5, d.width * 0.5),
        )
    }

    pub fn pedal(&self, x: f64, y: f64, h: f64) -> Option<MotionIntent> {
        let [along, side] = self.local(x, y);
        let left = self.end - along;
        let direction = if self.reverse { -1. } else { 1. };
        if left <= 0.
            || along < -0.3
            || side.abs() > 0.35
            || direction * (h.cos() * self.c + h.sin() * self.s) < 0.98
        {
            return None;
        }
        let crawl = self.crawl_speed();
        let speed = crawl.min((2. * left).sqrt());
        Some(MotionIntent {
            target: self.at(along + 3., 0.),
            heading: (self.s * direction).atan2(self.c * direction),
            speed: speed * direction,
            braking: speed < crawl,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn truck() -> Corridor {
        let (s, c) = 1.15_f64.sin_cos();
        Corridor {
            x: -3337.682,
            y: 2514.432,
            c,
            s,
            half: 4.8,
            width: 1.25,
            end: 0.,
            reverse: false,
        }
    }

    #[test]
    fn motol_checks_the_rear_path_separately_and_keeps_both_tracks_clear() {
        use crate::vehicle::{FourWheelClass, profile};
        let pickup = Car::from_profile(
            profile(FourWheelClass::Pickup, None).unwrap(),
            -10311.786681876361, 620.5947454829281, -2.2933266936676917,
        ).unwrap();
        let rails: [&[[f64; 2]]; 2] = [
            &[[-10363.81, 622.05], [-10248.1, 621.48]],
            &[[-10247.9, 624.53], [-10305.8, 624.97], [-10363.93, 625.09]],
        ];
        let front = Corridor::new(&pickup).crossing(rails).unwrap();
        let rear = Corridor::backing(&pickup).crossing(rails).unwrap();
        let queue = Car::from_profile(
            profile(FourWheelClass::Hatch, None).unwrap(), -10315.95, 614.15, 0.,
        ).unwrap();
        assert!(front.car(0., &queue));
        assert!(!rear.car(0., &queue));
        assert!(rear.distance() > 12. && rear.distance() < 14.);
        let mid = rear.at(6., 0.);
        assert!(rear.blocked(0., mid, [0.; 2], [0.55; 2]));
        assert!(rear.blocked(0., rear.at(7., 2.), [2. * rear.s, -2. * rear.c], [0.55; 2]));
        assert!(rear.car(0., &Car::new(mid[0], mid[1], 0.)));
        let wrong = pickup.h + std::f64::consts::PI;
        assert!(rear.pedal(pickup.x, pickup.y, wrong).is_none());
        let pedal = rear.pedal(pickup.x, pickup.y, pickup.h).unwrap();
        assert!(pedal.speed < 0. && pedal.speed.abs() < CRAWL);
        assert!(rear.local(pedal.target[0], pedal.target[1])[0] > 0.);
    }

    #[test]
    fn both_rails_and_parallel_tracks_define_the_exit() {
        let mut lane = truck();
        // Both directions of line 9 in front of Národní třída.
        for pair in [
            [-3342.08, 2518.32],
            [-3338.95, 2518.45],
            [-3335.87, 2518.12],
            [-3332.58, 2517.21],
            [-3329.75, 2515.91],
        ]
        .windows(2)
        {
            lane.rail(pair[0], pair[1]);
        }
        let first = lane.end;
        for pair in [
            [-3325.41, 2517.8],
            [-3328.97, 2519.96],
            [-3332.22, 2521.27],
            [-3335.63, 2522.09],
            [-3339.3, 2522.2],
        ]
        .windows(2)
        {
            lane.rail(pair[0], pair[1]);
        }
        assert!((10. ..13.).contains(&first), "{first}");
        assert!(
            lane.end > first + 2. && (14. ..16.).contains(&lane.end),
            "{}",
            lane.end
        );
        lane.rail(lane.at(-10., 0.), lane.at(50., 0.));
        assert!(lane.end > MAX_TRAVEL);
    }

    #[test]
    fn crossing_protects_the_whole_path_and_stops_at_exit() {
        let mut lane = truck();
        lane.end = 15.;
        let [x, y] = lane.at(1., 0.);
        let request = lane.pedal(x, y, 1.15).unwrap();
        assert_eq!(request.speed, CRAWL);
        assert!(lane.blocked(0., lane.at(18., 0.), [0.; 2], [0.55; 2]));
        assert!(!lane.blocked(0., lane.at(6., 3.), [0.; 2], [0.55; 2]));
        assert!(lane.blocked(0., lane.at(6., 3.), [2. * lane.s, -2. * lane.c], [0.55; 2]));
        assert!(!lane.blocked(10., lane.at(0., 0.), [0.; 2], [0.55; 2]));
        assert!(lane.pedal(x, y, 1.55).is_none());
        for (u, v) in [(0., 0.4), (-1., 0.), (15.1, 0.)] {
            let [x, y] = lane.at(u, v);
            assert!(lane.pedal(x, y, 1.15).is_none());
        }
    }

    #[test]
    fn no_driving_across_an_unloaded_kerb_or_a_wall() {
        struct Street(bool, Option<bool>, bool);
        impl Ground for Street {
            fn ready(&self, _: f64, _: f64) -> bool {
                self.0
            }
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn road_at(&self, x: f64, y: f64) -> Option<bool> {
                if truck().local(x, y)[1] > 1. {
                    self.1
                } else {
                    Some(true)
                }
            }
            fn solid(&self, x: f64, y: f64) -> bool {
                self.2 && truck().local(x, y)[0] > 19.
            }
        }
        let mut lane = truck();
        lane.end = 15.;
        assert!(lane.paved(&Street(true, Some(true), false), 0.));
        for street in [
            Street(false, Some(true), false),
            Street(true, None, false),
            Street(true, Some(false), false),
            Street(true, Some(true), true),
        ] {
            assert!(!lane.paved(&street, 0.));
        }
    }
}
