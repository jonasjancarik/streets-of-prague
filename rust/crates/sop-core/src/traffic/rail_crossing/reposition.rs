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

// Signed gap and normal pointing from b to a, on both axes of
// both rectangles. Contact can leave a small negative gap.
fn gaps(a: Corridor, b: Corridor) -> [(f64, f64, f64); 4] {
    let axis = |x: f64, y: f64| {
        let reach = |p: Corridor| {
            p.half * (p.c * x + p.s * y).abs() + p.width * (p.c * y - p.s * x).abs()
        };
        let d = (a.x - b.x) * x + (a.y - b.y) * y;
        (d.abs() - reach(a) - reach(b), x * d.signum(), y * d.signum())
    };
    [axis(a.c, a.s), axis(-a.s, a.c), axis(b.c, b.s), axis(-b.s, b.c)]
}

fn separation(a: Corridor, b: Corridor) -> f64 {
    gaps(a, b).into_iter().map(|(gap, _, _)| gap).fold(f64::NEG_INFINITY, f64::max)
}

impl Corridor {
    /// The stationary body touching the nose may cover a large part
    /// of the reverse strip when projected on the driver's axes alone.
    /// Require a separating axis on which reversing opens the gap by
    /// at least half the distance travelled. Recheck the real pose on
    /// every step. This applies only to a straight reverse.
    pub fn backs_away_from(self, car: &Car, other: &Car) -> bool {
        if !self.reversing() || !still(other) || car.w.abs() > 0.05 {
            return false;
        }
        let now = Self::new(car);
        let peer = Self::new(other);
        now.c * self.c + now.s * self.s <= -0.98
            && gaps(now, peer).into_iter().any(|(gap, x, y)| {
                gap >= -0.025 && self.c * x + self.s * y >= 0.5
                    && now.c * x + now.s * y <= -0.5
            })
    }

    /// A second seated driver may back out of a side impact to free
    /// the first driver's exit. Use the same margin as the live obstacle
    /// check. Without room to separate both bodies, neither moves.
    pub fn opens_exit(self, car: &Car, blocked: &Car, exit: Self) -> bool {
        if self.end <= 0. || self.end > self.half || !self.backs_away_from(car, blocked)
            || exit.reversing() || !exit.car(0., car)
        {
            return false;
        }
        let d = car.dimensions();
        let size = exit.project(car.h.cos(), car.h.sin(), d.length * 0.5, d.width * 0.5);
        !exit.blocked(0., self.at(self.end, 0.), [0.; 2], size)
    }
}

/// Two stopped cars can be abreast after a glancing impact. Their
/// obstacle circles overlap even if the actual bodies are separate.
/// The leading driver may start turning away, provided both a straight
/// roll and the steering sweep keep the other body clear. Check again
/// on every tick, with the real pose and wheelbase.
pub(in crate::traffic) fn opening_side(car: &Car, other: &Car, target: [f64; 2]) -> bool {
    if !still(other) || (other.h - car.h).cos() < 0.94 {
        return false;
    }
    let Some(model) = car.four_wheel() else { return false };
    if !model.class.ordinary() || !other.four_wheel().is_some_and(|p| p.class.ordinary()) {
        return false;
    }
    let start = Corridor::new(car);
    let [u, v] = start.local(other.x, other.y);
    let [ahead, turn] = start.local(target[0], target[1]);
    if u > 0.5 || u < -start.half || v.abs() < start.width || v.abs() > 3.2
        || ahead < 0.5 || turn * v.signum() > -0.15 || car.w * v.signum() > 0.02
    {
        return false;
    }
    let peer = Corridor::new(other);
    let initial = separation(start, peer);
    if initial <= 0. || initial > 0.75 {
        return false;
    }
    let rear = -model.axles.rear;
    for fraction in [0., 0.5, 1.] {
        let bend = -v.signum() * fraction / model.physical_spec.radius;
        for i in 1..=8 {
            let d = f64::from(i) * 0.1;
            let (s, c) = (bend * d).sin_cos();
            let [x, y] = if bend == 0. {
                start.at(d, 0.)
            } else {
                start.at(s / bend + rear * (c - 1.), (1. - c) / bend + rear * s)
            };
            let next = Corridor {
                x, y,
                c: start.c * c - start.s * s,
                s: start.s * c + start.c * s,
                ..start
            };
            if separation(next, peer) + 1e-8 < initial {
                return false;
            }
        }
    }
    true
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

    /// Allow a gear change in addition to the time spent reversing.
    pub fn delay(&self) -> f64 {
        LENGTH / SPEED + 1.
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

    fn footprint(lane: Corridor, world: &impl Ground) -> bool {
        [-lane.half, 0., lane.half].into_iter().all(|u| {
            [-lane.width, 0., lane.width].into_iter().all(|v| {
                let [x, y] = lane.at(u, v);
                world.ready(x, y) && world.road_at(x, y) == Some(true) && !world.solid(x, y)
            })
        })
    }

    pub fn paved(&self, world: &impl Ground) -> bool {
        (0..=18).all(|n| Self::footprint(self.at(f64::from(n) * 0.15), world))
    }

    pub fn on_road(&self, car: &Car, world: &impl Ground) -> bool {
        Self::footprint(Corridor::new(car), world)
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

/// Back a short distance parallel to the track, away from a stopped
/// tram. The driver steers the rear axle towards the kerb, then straightens
/// the wheels. This is only for a car already almost clear of a straight.
#[derive(Clone, Copy)]
pub struct PullAside {
    axis: Corridor,
    rear: f64,
    initial: f64,
    shift: f64,
}

impl PullAside {
    const TRAVEL: f64 = 6.;

    /// The sample origin is the cab of the tram waiting for this driver.
    pub fn new(car: &Car, track: impl Fn(f64) -> [f64; 2]) -> Option<Self> {
        let model = car.four_wheel()?;
        let rear = -model.axles.rear;
        let mut axis = Corridor::backing(car);
        if !still(car) || !model.class.ordinary() || axis.half > 2.5
            || !(0.9..=1.75).contains(&rear) || model.physical_spec.radius > 7.
        {
            return None;
        }
        let [x, y] = track(0.);
        let [a, b] = track(1.);
        let norm = (a - x).hypot(b - y);
        if !(0.99..=1.01).contains(&norm) {
            return None;
        }
        let (c, s) = ((a - x) / norm, (b - y) / norm);
        let initial = (c * axis.s - s * axis.c).atan2(c * axis.c + s * axis.s);
        axis.c = c;
        axis.s = s;
        let [behind, side] = axis.local(x, y);
        let move_out = super::RAIL_MARGIN + 0.14 + axis.width - side.abs();
        if initial.abs() > 0.06 || !(4.5..=30.).contains(&-behind)
            || !(0.1..=0.5).contains(&move_out)
        {
            return None;
        }
        // Reject curves under either vehicle or immediately beyond the exit.
        let end = -behind + Self::TRAVEL + axis.half + 1.;
        for n in 2..=end.ceil() as u32 {
            let at = track(f64::from(n));
            let (dx, dy) = (at[0] - x, at[1] - y);
            if (dx * c + dy * s - f64::from(n)).abs() > 0.05 || (dy * c - dx * s).abs() > 0.05 {
                return None;
            }
        }
        Some(Self { axis, rear, initial, shift: -side.signum() * move_out })
    }

    /// Cubic through the measured axle position and heading, with the
    /// wheels parallel to the track at the end. Return offset, heading
    /// and curvature in the direction of reverse travel.
    fn path(self, d: f64) -> (f64, f64, f64) {
        let t = (d / Self::TRAVEL).clamp(0., 1.);
        let start = self.rear * self.initial.sin();
        let delta = self.shift - start;
        let slope = self.initial.tan();
        let y = start + slope * Self::TRAVEL * t * (1. - t).powi(2)
            + delta * t * t * (3. - 2. * t);
        let dy = slope * (1. - t) * (1. - 3. * t) + 6. * delta * t * (1. - t) / Self::TRAVEL;
        let ddy = (slope * (6. * t - 4.) + 6. * delta * (1. - 2. * t) / Self::TRAVEL) / Self::TRAVEL;
        (y, dy.atan(), ddy / (1. + dy * dy).powf(1.5))
    }

    fn at(self, d: f64) -> Corridor {
        let (offset, h, _) = self.path(d);
        let (s, c) = h.sin_cos();
        let a = self.axis;
        let [x, y] = a.at(d + self.rear * (self.initial.cos() - c), offset - self.rear * s);
        Corridor { x, y, c: a.c * c - a.s * s, s: a.s * c + a.c * s, ..a }
    }

    pub fn swept(self) -> Corridor {
        // Enclose the maximum half-metre shift and the front corner's
        // swing. The host checks other road users against the whole strip.
        let mut strip = self.axis;
        strip.end = Self::TRAVEL;
        strip.width += 0.75;
        strip.half += 0.25;
        strip
    }

    pub fn paved(self, world: &impl Ground) -> bool {
        (0..=42).all(|n| Reposition::footprint(self.at(f64::from(n) * 0.15), world))
    }

    // The host already accounts for reverse travel at 0.7 m/s.
    // Include the additional time spent steering at walking pace.
    pub fn delay(self) -> f64 {
        Self::TRAVEL * (SPEED.recip() - self.swept().crawl_speed().recip()) + 1.
    }

    pub fn clear_exit<'a>(self, lines: impl IntoIterator<Item = &'a [[f64; 2]]>) -> bool {
        let exit = self.at(Self::TRAVEL);
        let nose = exit.half + super::RAIL_MARGIN + 0.3;
        let side = exit.width + super::RAIL_MARGIN;
        lines.into_iter().all(|points| points.windows(2).all(|w| {
            let [u, v] = exit.local(w[0][0], w[0][1]);
            let [x, y] = exit.local(w[1][0], w[1][1]);
            u.min(x) > nose || u.max(x) < -nose - Self::TRAVEL
                || v.min(y) > side || v.max(y) < -side
        }))
    }

    pub fn pedal(self, car: &Car, world: &impl Ground) -> Option<MotionIntent> {
        let a = self.axis;
        let [u, v] = a.local(car.x, car.y);
        let (s, c) = car.h.sin_cos();
        let cos = -a.c * c - a.s * s;
        let sin = a.s * c - a.c * s;
        let d = u + self.rear * (cos - self.initial.cos());
        let (y, h, bend) = self.path(d);
        let error = y - v - self.rear * sin;
        let yaw = h - sin.atan2(cos);
        if !(-0.1..Self::TRAVEL).contains(&d) || error.abs() > 0.15 || yaw.abs() > 0.07
            || !Reposition::footprint(Corridor::new(car), world)
        {
            return None;
        }
        let curvature = (bend + 0.9 * yaw + 0.35 * error).clamp(-0.16, 0.16);
        let (s, c) = (car.h + curvature.asin()).sin_cos();
        let speed = SPEED.min((2. * (Self::TRAVEL - d)).sqrt());
        Some(MotionIntent {
            heading: car.h,
            target: [car.x - 2. * c, car.y - 2. * s],
            speed: -speed,
            braking: speed < SPEED,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::{FourWheelClass, profile};

    #[test]
    fn straight_reverse_checks_both_axes_of_the_stationary_body() {
        // Spojovací. The estate is touching the side of a bus.
        let mut estate = Car::from_profile(
            profile(FourWheelClass::Estate, None).unwrap(),
            2334.68789377, 3585.51111011, 1.26805395142,
        ).unwrap();
        let mut bus = Car::from_profile(
            profile(FourWheelClass::Bus, None).unwrap(),
            2335.91918979, 3589.62747944, 2.35721145179,
        ).unwrap();
        let lane = Corridor::backing(&estate);
        assert!(lane.car(0., &bus));
        assert!(lane.backs_away_from(&estate, &bus));
        assert!(!Corridor::new(&estate).backs_away_from(&estate, &bus));
        bus.vx = 0.2;
        assert!(!lane.backs_away_from(&estate, &bus));
        bus.vx = 0.;
        let (s, c) = estate.h.sin_cos();
        // Reject overlap and a stationary obstruction behind the driver.
        for d in [0.3, 8.6] {
            [estate.x, estate.y] = lane.at(-d, 0.);
            assert!(!lane.backs_away_from(&estate, &bus));
        }
        for i in 0..=30 {
            let d = f64::from(i) * 0.1;
            [estate.x, estate.y] = lane.at(d, 0.);
            assert!(lane.backs_away_from(&estate, &bus));
            let old = separation(Corridor::new(&estate), Corridor::new(&bus));
            estate.x -= 0.1 * c;
            estate.y -= 0.1 * s;
            assert!(separation(Corridor::new(&estate), Corridor::new(&bus)) > old + 0.05);
        }
    }

    #[test]
    fn reverse_away_from_a_stopped_tram_needs_a_straight_and_clear_exit() {
        let mut car = Car::from_profile(
            profile(FourWheelClass::Sedan, None).unwrap(), 6., -2.35, std::f64::consts::PI,
        ).unwrap();
        let track = |s| [s, 0.];
        let turn = PullAside::new(&car, track).unwrap();
        let own = [[0., 0.], [25., 0.]];
        let crossing = [[12., -6.], [12., 3.]];
        let other = [[0., -4.], [25., -4.]];
        assert!(turn.clear_exit([own.as_slice()]));
        assert!(!turn.clear_exit([own.as_slice(), crossing.as_slice()]));
        assert!(!turn.clear_exit([own.as_slice(), other.as_slice()]));
        let strip = turn.swept();
        assert!(strip.reversing());
        assert!(strip.blocked(0., [8., -5.], [0., 1.5], [0.55; 2]));
        assert!(!strip.blocked(0., [8., -5.], [0., 0.], [0.55; 2]));
        let mut queue = Car::from_profile(
            profile(FourWheelClass::Mini, None).unwrap(), 14., -2.4, 0.,
        ).unwrap();
        assert!(strip.car(0., &queue));
        queue.y = 3.5;
        assert!(!strip.car(0., &queue));
        assert!(PullAside::new(&car, |s| [s, (s - 7.).max(0.) * 0.2]).is_none());
        for (x, y, h) in [(6., -1.7, car.h), (6., -3., car.h), (2., -2.3, car.h),
            (6., -2.3, 0.), (6., -2.3, car.h - 0.18)] {
            (car.x, car.y, car.h) = (x, y, h);
            assert!(PullAside::new(&car, track).is_none());
        }
    }

    #[test]
    fn only_a_separating_vehicle_can_start_beside_the_other_driver() {
        let mut hatch = Car::from_profile(
            profile(FourWheelClass::Hatch, None).unwrap(),
            -3014.117307766, 2278.382515807, 1.0518362612,
        ).unwrap();
        let suv = Car::from_profile(
            profile(FourWheelClass::Suv, None).unwrap(),
            -3012.131463511, 2277.424870940, 1.2509895338,
        ).unwrap();
        let road = [-3008.2, 2281.0];
        assert!(opening_side(&suv, &hatch, road));
        assert!(!opening_side(&hatch, &suv, road));
        assert!(!opening_side(&suv, &hatch, [-3014., 2282.]));
        hatch.vy = 0.1;
        assert!(!opening_side(&suv, &hatch, road));
        hatch.vy = 0.;
        hatch.x += 0.05;
        assert!(!opening_side(&suv, &hatch, road));
    }

    fn contact(mirror: f64) -> (Car, Car) {
        let a = Car::from_profile(
            profile(FourWheelClass::Hatch, None).unwrap(),
            0.,
            0.,
            0.,
        )
        .unwrap();
        let b = Car::from_profile(
            profile(FourWheelClass::Sedan, None).unwrap(),
            3.3852875,
            -2.7819263 * mirror,
            1.942936111492128 * mirror,
        )
        .unwrap();
        (a, b)
    }

    struct Street {
        loaded: bool,
        blocked: bool,
        paved: bool,
    }

    impl Ground for Street {
        fn ready(&self, _: f64, _: f64) -> bool {
            self.loaded
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn road_at(&self, x: f64, _: f64) -> Option<bool> {
            Some(self.paved || x > -3.8)
        }
        fn solid(&self, x: f64, _: f64) -> bool {
            self.blocked && x < -3.8
        }
    }

    #[test]
    fn both_sides_open_the_contact_and_stop_before_rechecking_the_exit() {
        for mirror in [-1., 1.] {
            let (mut a, b) = contact(mirror);
            let plan = Reposition::new(&a, &b).unwrap();
            let start = separation(Corridor::new(&a), Corridor::new(&b));
            assert!(start.abs() < 0.01);
            let strip = plan.swept();
            assert!(strip.car(0., &b));
            assert!(strip.blocked(0., [-3., 1.5], [0.; 2], [0.55; 2]));
            for step in 0..=48 {
                let pose = plan.at(f64::from(step) / 20.);
                a.x = pose.x;
                a.y = pose.y;
                a.h = pose.s.atan2(pose.c);
                let gap = separation(pose, Corridor::new(&b));
                assert!(gap >= start);
                for i in [-pose.half, pose.half] {
                    for j in [-pose.width, pose.width] {
                        let [x, y] = pose.at(i, j);
                        let [u, v] = strip.local(x, y);
                        assert!(u >= -strip.half && u <= strip.reach() && v.abs() <= strip.width);
                    }
                }
                if step == 48 {
                    a.vx = -0.3;
                    assert!(matches!(plan.action(&a, &b), Some(Action::Brake)));
                    a.vx = 0.;
                    assert!(matches!(plan.action(&a, &b), Some(Action::Forward)));
                    assert!(gap > 0.4);
                } else {
                    let Some(Action::Reverse(i)) = plan.action(&a, &b) else { panic!("step {step}") };
                    assert!((-0.55..0.).contains(&i.speed));
                }
            }
        }
    }

    #[test]
    fn no_reposition_into_moving_contact_or_off_the_checked_surface() {
        let (mut a, mut b) = contact(1.);
        let plan = Reposition::new(&a, &b).unwrap();
        let mut road = Street { loaded: true, blocked: false, paved: true };
        assert!(plan.paved(&road));
        road.blocked = true;
        assert!(!plan.paved(&road));
        road.blocked = false;
        road.paved = false;
        assert!(!plan.paved(&road));
        road.paved = true;
        road.loaded = false;
        assert!(!plan.paved(&road));
        b.vx = 0.18;
        assert!(plan.action(&a, &b).is_none());
        assert!(Reposition::new(&a, &b).is_none());
        b.vx = 0.;
        a.y = 0.45;
        assert!(plan.action(&a, &b).is_none());
        a.y = 0.;
        b.x = 2.8;
        assert!(Reposition::new(&a, &b).is_none());
        b.x = -3.;
        assert!(Reposition::new(&a, &b).is_none());
    }
}
