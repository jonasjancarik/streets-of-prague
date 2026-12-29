//! A short reverse arc to open a nose-to-nose contact. A clear, paved
//! forward exit is required before starting and again after stopping.
//! The arc is a clearance estimate. Only R2 can move or steer the car.
use super::{Car, Corridor, Ground, MotionIntent};

const LENGTH: f64 = 2.4;
const BEND: f64 = 0.13;
const SPEED: f64 = 0.55;

#[derive(Clone, Copy)]
pub struct Reposition {
    start: Corridor,
    rear: f64,
    bend: f64,
}

pub enum Action {
    Reverse(MotionIntent),
    Brake,
    Forward,
}

// Largest signed separating distance on the four rectangle axes.
// A small negative result is possible for bodies already in contact.
fn separation(a: Corridor, b: Corridor) -> f64 {
    let axes = |p: Corridor, q: Corridor| {
        let [u, v] = p.local(q.x, q.y);
        let c = (p.c * q.c + p.s * q.s).abs();
        let s = (p.c * q.s - p.s * q.c).abs();
        (u.abs() - p.half - q.half * c - q.width * s)
            .max(v.abs() - p.width - q.width * c - q.half * s)
    };
    axes(a, b).max(axes(b, a))
}

fn still(c: &Car) -> bool {
    c.speed() < 0.04 && c.w.abs() < 0.02
}

impl Reposition {
    pub fn new(car: &Car, other: &Car) -> Option<Self> {
        let model = car.four_wheel()?;
        let rear = -model.axles.rear;
        let start = Corridor::new(car);
        let [ahead, side] = start.local(other.x, other.y);
        if !still(car)
            || !still(other)
            || start.half > 2.5
            || !(0.9..=1.75).contains(&rear)
            || model.physical_spec.radius > 1. / BEND
            || ahead < start.half
            || side.abs() < 0.5
        {
            return None;
        }
        let turn = Self { start, rear, bend: -side.signum() * BEND };
        let obstacle = Corridor::new(other);
        let initial = separation(start, obstacle);
        if !(-0.025..=0.5).contains(&initial) {
            return None;
        }
        // The contacted body is tested with both of its own axes as
        // well as ours. Reject squeezing past it or swinging back into
        // it, including an extra 30 cm of braking travel.
        for n in 1..=27 {
            let d = f64::from(n) * 0.1;
            if separation(turn.at(d), obstacle) < initial + 0.1 * d {
                return None;
            }
        }
        Some(turn)
    }

    fn at(&self, distance: f64) -> Corridor {
        let (s, c) = (self.bend * distance).sin_cos();
        // Follow the rear axle, then return to the body centre.
        let [x, y] = self.start.at(
            -s / self.bend + self.rear * (c - 1.),
            (c - 1.) / self.bend + self.rear * s,
        );
        Corridor {
            x,
            y,
            c: self.start.c * c - self.start.s * s,
            s: self.start.s * c + self.start.c * s,
            ..self.start
        }
    }

    pub fn exit(&self) -> Corridor {
        self.at(LENGTH)
    }

    pub fn swept(&self) -> Corridor {
        // Enclose the entire reverse move. Include body drift from
        // the rear axle path, overhang swing and tracking tolerance.
        let mut lane = self.start;
        lane.reverse = true;
        lane.c = -lane.c;
        lane.s = -lane.s;
        lane.end = LENGTH;
        lane.width += 0.55 + lane.half * 0.45;
        lane.half += 0.55;
        lane
    }

    pub fn paved(&self, world: &impl Ground) -> bool {
        (0..=18).all(|n| {
            let lane = self.at(f64::from(n) * 0.15);
            [-lane.half, 0., lane.half].into_iter().all(|u| {
                [-lane.width, 0., lane.width].into_iter().all(|v| {
                    let [x, y] = lane.at(u, v);
                    world.ready(x, y) && world.road_at(x, y) == Some(true) && !world.solid(x, y)
                })
            })
        })
    }

    pub fn action(&self, car: &Car, other: &Car) -> Option<Action> {
        if !still(other) {
            return None;
        }
        let body = Corridor::new(car);
        let [u, _] = self.start.local(car.x, car.y);
        let cos = self.start.c * body.c + self.start.s * body.s;
        let rear_travel = -u - self.rear * (1. - cos);
        let distance = (rear_travel * self.bend).asin() / self.bend;
        let expected = self.at(distance);
        let lateral = expected.local(car.x, car.y)[1];
        let error = expected.s * body.c - expected.c * body.s;
        if !(-0.1..=2.7).contains(&distance)
            || lateral.abs() > 0.25
            || cos < 0.88
            || error.abs() > 0.085
        {
            return None;
        }
        let obstacle = Corridor::new(other);
        let gap = separation(body, obstacle);
        if gap < -0.025 || gap < separation(self.start, obstacle) + 0.06 * distance - 0.02 {
            return None;
        }
        let remaining = LENGTH - distance;
        if remaining <= 0.04 {
            return Some(if still(car) { Action::Forward } else { Action::Brake });
        }
        // R2 uses the target's signed lookahead angle for steering.
        // Look two metres behind and feed back the measured yaw error.
        let curvature = (self.bend + 0.8 * error).clamp(-0.18, 0.18);
        let (s, c) = (car.h + curvature.asin()).sin_cos();
        let speed = SPEED.min((2. * remaining).sqrt());
        Some(Action::Reverse(MotionIntent {
            target: [car.x - 2. * c, car.y - 2. * s],
            heading: car.h,
            speed: -speed,
            braking: speed < SPEED,
        }))
    }
}
