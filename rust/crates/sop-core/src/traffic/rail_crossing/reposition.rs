//! Short clearance manoeuvres for seated drivers. Check the paved
//! footprint and room for the whole body before starting. The paths
//! estimate clearance. Only R2 can move or steer a vehicle.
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
    /// Physical overlap with a full-width tram section, without the
    /// safety margin used to stop a driver before entering the tracks.
    pub fn fouls_section(self, part: crate::trams::Part) -> bool {
        let (s, c) = part.angle.sin_cos();
        separation(self, Self {
            x: part.x, y: part.y, c, s, half: crate::trams::SECTION * 0.5,
            width: 1.25, ..self
        }) < 0.
    }

    // Separating axes of the vehicle and a finite rail segment. The
    // normal to the rail matters when it passes an oblique corner.
    fn rail_gap(self, a: [f64; 2], b: [f64; 2]) -> f64 {
        let [u, v] = self.local(a[0], a[1]);
        let [x, y] = self.local(b[0], b[1]);
        let (dx, dy) = (x - u, y - v);
        let along = u.min(x).max(-u.max(x)) - self.half;
        let side = v.min(y).max(-v.max(y)) - self.width;
        let mut gap = along.max(side);
        let length = dx.hypot(dy);
        if length > 1e-8 {
            let normal = ((u * dy - v * dx).abs()
                - self.half * dy.abs() - self.width * dx.abs()) / length;
            gap = gap.max(normal);
        }
        gap
    }

    /// Room to stop before the far end of an active reverse manoeuvre.
    /// The other driver approaches along the running lane. A car already
    /// inside the strip must be able to leave it.
    pub fn incoming_gap(&self, car: &Car) -> Option<f64> {
        let [u, v] = self.local(car.x, car.y);
        if u < self.end || u > self.end + 65. || v.abs() > self.width + 12. {
            return None;
        }
        let (s, c) = car.h.sin_cos();
        let approach = -c * self.c - s * self.s;
        if approach < 0.92 { return None; }
        let d = car.dimensions();
        let [length, width] = self.project(c, s, d.length / 2., d.width / 2.);
        let gap = ((u - self.end - self.half - length - 0.35) / approach).max(0.);
        let side = v + gap * (s * self.c - c * self.s);
        (side.abs() < self.width + width).then_some(gap)
    }

    fn longitudinal(self, v: Corridor) -> (f64, f64) {
        let half = v.half * (v.c * self.c + v.s * self.s).abs()
            + v.width * (v.s * self.c - v.c * self.s).abs();
        let [u, _] = self.local(v.x, v.y);
        (u - half, u + half)
    }

    /// The bumper of a waiting follower can be inside the margin of
    /// the swept strip. Allow only an opening longitudinal gap. The
    /// real cars still collide normally and every step rechecks both.
    pub fn leaving_follower(self, car: &Car, other: &Car) -> bool {
        if self.reverse || !still(other) || car.w.abs() > 0.1
            || !car.four_wheel().is_some_and(|p| p.class.ordinary())
            || !other.four_wheel().is_some_and(|p| p.class.ordinary())
        {
            return false;
        }
        let (s, c) = car.h.sin_cos();
        if self.c * c + self.s * s < 0.9 || self.c * car.vx + self.s * car.vy < -0.04
            || self.c * other.h.cos() + self.s * other.h.sin() < 0.5
        {
            return false;
        }
        let rear = self.longitudinal(Self::new(car)).0;
        let front = self.longitudinal(Self::new(other)).1;
        rear - front >= -0.025 && front <= -self.half + 0.025
    }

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
        Self::footprint_from(lane, world, None)
    }

    fn footprint_from(lane: Corridor, world: &impl Ground, from: Option<Corridor>) -> bool {
        [-lane.half, 0., lane.half].into_iter().all(|u| {
            [-lane.width, 0., lane.width].into_iter().all(|v| {
                let [x, y] = lane.at(u, v);
                if !world.ready(x, y) || world.solid(x, y) { return false; }
                match world.road_at(x, y) {
                    Some(true) => true,
                    // A car hit on the side can already have its front
                    // corner over the kerb. It can withdraw that corner
                    // within the original footprint, never extend it.
                    Some(false) if u < 0. && v < 0. => from.is_some_and(|start| {
                        let [a, b] = start.local(x, y);
                        let [fx, fy] = start.at(-start.half, -start.width);
                        a >= -start.half - 0.01 && a <= 0. && b.abs() <= start.width + 0.01
                            && world.road_at(fx, fy) == Some(false)
                    }),
                    _ => false,
                }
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

/// A short withdrawal from the tracks. A return to a parallel lane
/// must also let the driver take the same body back into traffic.
#[derive(Clone, Copy)]
pub struct PullAside {
    axis: Corridor,
    rear: f64,
    initial: f64,
    shift: f64,
    travel: f64,
    rejoin: bool,
}

impl PullAside {
    pub fn new(car: &Car, track: impl Fn(f64) -> [f64; 2]) -> Option<Self> {
        Self::plan(car, track, false)
    }

    /// A kerb can cut off the straight exit of a driver stranded
    /// diagonally across the rails. Try steering slightly onto the
    /// road. Both axles and the braking overrun must fit, and the
    /// final rectangle must be beyond every rail with room to spare.
    pub fn across<'a>(
        car: &Car,
        lines: impl Iterator<Item = &'a [[f64; 2]]> + Clone,
        world: &impl Ground,
    ) -> Option<Self> {
        let p = car.four_wheel()?;
        if !p.class.ordinary() || !still(car) || p.axles.rear >= 0. {
            return None;
        }
        let axis = Corridor::new(car);
        let straight = axis.crossing(lines.clone())?;
        let travel = straight.perpendicular_exit + 1.15;
        if !(4. ..=12.).contains(&travel) || straight.paved_exit(world).is_some() {
            return None;
        }
        for f in [0.08, -0.08, 0.16, -0.16, 0.20, -0.20] {
            if 2. * f64::abs(f) * p.physical_spec.radius > travel { continue; }
            let turn = Self {
                axis, rear: p.axles.rear, initial: 0., shift: f * travel, travel, rejoin: false,
            };
            if !turn.paved(world) { continue; }
            let end = turn.at(travel);
            let stop = turn.at(travel + 0.35);
            let clear = lines.clone().flat_map(|l| l.windows(2)).all(|pair| {
                let (a, b) = (pair[0], pair[1]);
                end.rail_gap(a, b) > super::RAIL_MARGIN + 0.2
                    && stop.rail_gap(a, b) > super::RAIL_MARGIN + 0.2
            });
            if clear { return Some(turn); }
        }
        None
    }

    /// Drop only road already left behind. The swept strip includes
    /// the corner overhang and the steering tolerance along both axes.
    pub fn cleared(self, car: &Car) -> f64 {
        if self.axis.reverse || self.travel < 4. { return 0.; }
        (self.axis.local(car.x, car.y)[0] - 0.25).max(0.)
    }

    pub fn leaving_follower(self, car: &Car, other: &Car) -> bool {
        self.travel >= 4. && self.axis.leaving_follower(car, other)
            && self.axis.longitudinal(self.at(0.25)).0 > -self.axis.half + 0.2
    }

    /// A straight exit can put the nose onto an adjoining track before
    /// the rear clears the first one. Try a shallow arc in either direction
    /// only when both conflicts are real. No change of gear or route.
    pub fn between_tracks<'a>(
        car: &Car,
        lines: impl Iterator<Item = &'a [[f64; 2]]> + Clone,
        world: &impl Ground,
    ) -> Option<Self> {
        let model = car.four_wheel()?;
        let axis = Corridor::new(car);
        let travel = axis.half * 0.5;
        if !still(car) || !(2.0..=3.0).contains(&travel)
            || model.axles.rear >= 0. || model.physical_spec.radius * 0.12 > travel
            || axis.crossing(lines.clone()).is_some()
        {
            return None;
        }
        // The signed axle offset follows the direction of travel.
        // Change heading by at most seven degrees over a quarter of
        // the body length. Both exits use the same tyre controller.
        for shift in [0.06 * travel, -0.06 * travel] {
            let turn = Self {
                axis, rear: model.axles.rear, initial: 0., shift, travel, rejoin: false,
            };
            if turn.opening_arc(lines.clone()) && turn.paved(world) {
                return Some(turn);
            }
        }
        None
    }

    fn opening_arc<'a>(self, lines: impl Iterator<Item = &'a [[f64; 2]]>) -> bool {
        use super::RAIL_MARGIN;
        let axis = self.axis;
        let [x, y] = axis.at(self.travel, 0.);
        let straight = Corridor { x, y, ..axis };
        let reach = axis.half + self.travel + axis.width + RAIL_MARGIN + 1.;
        let mut occupied = false;
        let mut entering = false;
        // Bound each gap along the arc, including the braking distance.
        // An existing encroachment must open. The final pose must leave
        // an extra allowance for steering error on all tracks.
        for pair in lines.flat_map(|p| p.windows(2)) {
            let (a, b) = (pair[0], pair[1]);
            if a[0].min(b[0]) > axis.x + reach || a[0].max(b[0]) < axis.x - reach
                || a[1].min(b[1]) > axis.y + reach || a[1].max(b[1]) < axis.y - reach
            {
                continue;
            }
            let start = axis.rail_gap(a, b);
            let ahead = straight.rail_gap(a, b);
            occupied |= start < RAIL_MARGIN;
            entering |= ahead < RAIL_MARGIN && ahead < start - 0.15;
            let mut last = start;
            for step in 1..=22 {
                let d = self.travel * f64::from(step.min(20)) / 20.
                    + 0.175 * f64::from((step - 20).max(0));
                let gap = self.at(d).rail_gap(a, b);
                if gap < last.min(RAIL_MARGIN) || (step >= 20 && gap < RAIL_MARGIN + 0.3) {
                    return false;
                }
                last = gap;
            }
        }
        occupied && entering
    }

    /// The sample origin is the cab of the tram waiting for this driver.
    fn plan(car: &Car, track: impl Fn(f64) -> [f64; 2], rejoin: bool) -> Option<Self> {
        let model = car.four_wheel()?;
        let rear = -model.axles.rear;
        let mut axis = Corridor::backing(car);
        let compact = model.class.ordinary() && axis.half <= 2.5
            && (0.9..=1.75).contains(&rear) && model.physical_spec.radius <= 7.;
        // A rigid lorry can make the small parallel offset. A return
        // across another lane or a trailer needs a different envelope.
        let rigid = !rejoin && model.class.heavy_road() && axis.half <= 5.
            && (1.75..=2.5).contains(&rear);
        if !still(car) || !(compact || rigid)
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
        if !(4.5..=30.).contains(&-behind) {
            return None;
        }
        let (shift, travel) = if rejoin {
            // Only reverse to the right of the car's own heading. The
            // rear wheels must already point into the return lane.
            if initial <= 0. || initial > 0.55 || !(-0.5..=1.).contains(&side)
                || model.class == crate::vehicle::FourWheelClass::Taxi
            {
                return None;
            }
            // The paired rail centres are about 3.3 m apart. Spread
            // the merge over two car lengths plus steering room.
            (side + 3.3, 11.5)
        } else {
            let move_out = super::RAIL_MARGIN + 0.14 + axis.width - side.abs();
            if initial.abs() > 0.06 || !(0.1..=0.5).contains(&move_out) {
                return None;
            }
            let shift = -side.signum() * move_out;
            let travel = 6_f64.max(2. * axis.half);
            if rigid {
                // The second derivative of the cubic rear-axle path
                // is linear. Bound its magnitude over the entire move.
                let delta = shift - rear * initial.sin();
                let curvature = 4. * initial.tan().abs() / travel
                    + 6. * delta.abs() / (travel * travel);
                if curvature > model.physical_spec.radius.recip() { return None; }
            }
            (shift, travel)
        };
        // Reject curves under either vehicle or immediately beyond the exit.
        let end = -behind + travel + axis.half + 1.;
        for n in 2..=end.ceil() as u32 {
            let at = track(f64::from(n));
            let (dx, dy) = (at[0] - x, at[1] - y);
            if (dx * c + dy * s - f64::from(n)).abs() > 0.05 || (dy * c - dx * s).abs() > 0.05 {
                return None;
            }
        }
        Some(Self { axis, rear, initial, shift, travel, rejoin })
    }

    // Some streets have two separately surveyed lanes, each with a
    // tram track. Check both lane centres along the whole reverse move,
    // including the overhang, so that a nearby parallel road cannot
    // stand in for the return lane.
    fn paired_lanes(self, edge: &crate::network::DriveEdge) -> bool {
        use crate::network::{level_on_lane, project};
        let Some(twin) = edge.twin_edge() else {
            return false;
        };
        let fits = |e: &crate::network::DriveEdge, side: f64, sign: f64| {
            let raw = e.raw();
            if raw.oneway
                || raw.bridge
                || raw.tunnel
                || raw.lanes != Some(2.)
                || !e.allows_ordinary(false)
                || e.refs() == 0
            {
                return false;
            }
            let Some([right, left]) = raw.source_lane.as_ref().and_then(|l| l.kerbs) else {
                return false;
            };
            let a = self.axis;
            let path = e.path();
            let [x, y] = a.at(0., side);
            let start = project(path, x, y, 0., path.length()).s;
            (-3..=self.travel.ceil() as i32 + 3).all(|i| {
                let d = f64::from(i);
                let s = start + sign * d;
                if !(0. ..=path.length()).contains(&s) || level_on_lane(e, s).unwrap_or(0) != 0 {
                    return false;
                }
                let p = path.at(s);
                let [x, y] = a.at(d, side);
                let error = (x - p.x).hypot(y - p.y);
                let offset = e.relative_at(s);
                let lane = e.middle() + offset;
                let room = offset
                    .min(e.stretch_at(s).width * 0.5 - offset)
                    .min(right - lane)
                    .min(left + lane);
                error < 0.6
                    && error + a.width + 0.15 < room
                    && sign * (a.c * p.ang.cos() + a.s * p.ang.sin()) > 0.98
            })
        };
        fits(edge, self.shift, -1.) && fits(&twin, self.shift - 3.3, 1.)
    }

    /// Back onto the parallel track only on a surveyed street that
    /// allows driving along it. No turnout, crossing or parking strip.
    pub fn return_to_lane(
        car: &Car,
        track: impl Fn(f64) -> [f64; 2],
        graph: &crate::network::DriveGraph,
        world: &impl Ground,
    ) -> Option<Self> {
        use crate::network::{level_on_lane, project};
        let turn = Self::plan(car, track, true)?;
        let exit = turn.at(turn.travel);
        let a = turn.axis;
        // Curvature is bounded by the second derivative of the lateral
        // offset. For the cubic reverse path this derivative is linear,
        // so its magnitude is largest at one of the endpoints.
        let limit = 0.16_f64.min(car.four_wheel()?.physical_spec.radius.recip());
        let steerable = [0., turn.travel].into_iter().all(|d| {
            let (_, angle, curvature) = turn.path(d);
            curvature.abs() <= limit * angle.cos().powi(3)
        });
        let lane = graph.edges().iter().any(|e| {
            let raw = e.raw();
            if e.refs() == 0 || raw.bridge || raw.tunnel {
                return false;
            }
            let paired = super::paired_kerb(raw).is_some() && turn.initial >= 0.3;
            if !paired && (raw.oneway || raw.lanes != Some(2.) || raw.source_lane.is_none()) {
                return false;
            }
            let path = e.path();
            let p = project(path, exit.x, exit.y, 0., path.length());
            if !paired {
                return steerable && p.d <= 0.6 && turn.paired_lanes(e);
            }
            let centre = path.at(p.s);
            let right = (exit.x - centre.x) * p.ang.sin() - (exit.y - centre.y) * p.ang.cos();
            right > 0.
                && p.d <= 1.8
                && p.s >= 2. * a.half
                && p.s + turn.travel + a.half <= path.length()
                && level_on_lane(e, p.s).unwrap_or(0) == 0
                && a.c * p.ang.cos() + a.s * p.ang.sin() < -0.98
        });
        if !lane {
            return None;
        }
        for i in -3..=(turn.travel.ceil() as i32 + 3) {
            for side in [turn.shift, turn.shift - 3.3] {
                let [x, y] = a.at(f64::from(i), side);
                if !world.crossing_rail(x, y, 0, [a.s, -a.c])
                    || world.crossing_rail(x, y, 0, [a.c, a.s])
                {
                    return None;
                }
            }
        }
        turn.paved(world).then_some(turn)
    }

    pub fn rejoining(self) -> bool {
        self.rejoin
    }

    pub fn arrived(self, car: &Car) -> bool {
        let exit = self.at(self.travel);
        let [u, v] = exit.local(car.x, car.y);
        self.rejoin && u.abs() < 0.35 && v.abs() < 0.16
            && exit.c * car.h.cos() + exit.s * car.h.sin() < -0.998
    }

    /// Rear axle offset, heading and curvature in the direction of travel.
    fn path(self, d: f64) -> (f64, f64, f64) {
        if !self.axis.reverse {
            // A shallow forward bend, starting tangent to the chassis.
            let k = 2. * self.shift / self.travel.powi(2);
            let slope = k * d;
            return (0.5 * slope * d, slope.atan(), k / (1. + slope * slope).powf(1.5));
        }
        // Reverse along a cubic ending parallel to the track.
        let t = (d / self.travel).clamp(0., 1.);
        let start = self.rear * self.initial.sin();
        let delta = self.shift - start;
        let slope = self.initial.tan();
        let y = start + slope * self.travel * t * (1. - t).powi(2)
            + delta * t * t * (3. - 2. * t);
        let dy = slope * (1. - t) * (1. - 3. * t) + 6. * delta * t * (1. - t) / self.travel;
        let ddy = (slope * (6. * t - 4.) + 6. * delta * (1. - 2. * t) / self.travel) / self.travel;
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
        if self.rejoin || !self.axis.reverse || self.axis.half > 2.5 {
            // Bound every corner through the turn on the original axes.
            // Include tracking and between-sample error.
            let mut strip = self.axis;
            let (mut lo, mut hi) = (0_f64, 0_f64);
            for n in 0..=50 {
                let body = self.at(self.travel * f64::from(n) / 50.);
                let [u, v] = self.axis.local(body.x, body.y);
                let [l, w] = self.axis.project(body.c, body.s, body.half, body.width);
                lo = lo.min(v - w);
                hi = hi.max(v + w);
                strip.half = strip.half.max(l - u).max(l + u - self.travel);
            }
            [strip.x, strip.y] = self.axis.at(0., 0.5 * (hi + lo));
            strip.width = 0.5 * (hi - lo) + 0.15;
            strip.half += 0.15;
            strip.end = self.travel;
            return strip;
        }
        // Enclose the maximum half-metre shift and the front corner's
        // swing. The host checks other road users against the whole strip.
        let mut strip = self.axis;
        strip.end = self.travel;
        strip.width += 0.75;
        strip.half += 0.25;
        strip
    }

    pub fn paved(self, world: &impl Ground) -> bool {
        let from = self.rejoin.then(|| self.at(0.));
        (0..=((self.travel + 0.3) / 0.15).ceil() as u32)
            .all(|n| Reposition::footprint_from(self.at(f64::from(n) * 0.15), world, from))
    }

    // The host already accounts for travel at the nominal crawl speed.
    // Include the additional time spent steering at walking pace.
    pub fn delay(self) -> f64 {
        if self.rejoin { 2. } else { self.travel * (SPEED.recip() - self.axis.crawl_speed().recip()) + 1. }
    }

    pub fn clear_exit<'a>(self, lines: impl IntoIterator<Item = &'a [[f64; 2]]>) -> bool {
        if self.rejoin || !self.axis.reverse { return false; }
        let exit = self.at(self.travel);
        let nose = exit.half + super::RAIL_MARGIN + 0.3;
        let side = exit.width + super::RAIL_MARGIN;
        lines.into_iter().all(|points| points.windows(2).all(|w| {
            let [u, v] = exit.local(w[0][0], w[0][1]);
            let [x, y] = exit.local(w[1][0], w[1][1]);
            u.min(x) > nose || u.max(x) < -nose - self.travel
                || v.min(y) > side || v.max(y) < -side
        }))
    }

    pub fn pedal(self, car: &Car, world: &impl Ground) -> Option<MotionIntent> {
        let a = self.axis;
        let [u, v] = a.local(car.x, car.y);
        let (s, c) = car.h.sin_cos();
        let direction = if a.reverse { -1. } else { 1. };
        let cos = direction * (a.c * c + a.s * s);
        let sin = direction * (a.c * s - a.s * c);
        let d = u + self.rear * (cos - self.initial.cos());
        let (y, h, bend) = self.path(d);
        let error = y - v - self.rear * sin;
        let yaw = h - sin.atan2(cos);
        let body = if a.reverse { Corridor::backing(car) } else { Corridor::new(car) };
        if !(-0.1..self.travel).contains(&d) || error.abs() > 0.15 || yaw.abs() > 0.07
            || !Reposition::footprint_from(body, world, self.rejoin.then(|| self.at(0.)))
        {
            return None;
        }
        let curvature = (bend + 0.9 * yaw + 0.35 * error).clamp(-0.16, 0.16);
        let (s, c) = (car.h + curvature.asin()).sin_cos();
        let crawl = if self.rejoin { a.crawl_speed() } else { SPEED };
        let speed = crawl.min((2. * (self.travel - d)).sqrt());
        Some(MotionIntent {
            heading: car.h,
            target: [car.x + direction * 2. * c, car.y + direction * 2. * s],
            speed: direction * speed,
            braking: speed < crawl,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::{FourWheelClass, profile};

    #[test]
    fn short_forward_arc_requires_both_the_blocked_track_and_space_at_the_nose() {
        let open = Street { loaded: true, blocked: false, paved: true };
        let mut bus = Car::from_profile(
            profile(FourWheelClass::Bus, None).unwrap(), 0., 0., 0.,
        ).unwrap();
        for sign in [1., -1.] {
            // In the vehicle axes, with both possible turnout directions.
            let crossing = [[-15.77, -10.79 * sign], [18., 32.16 * sign]];
            let branch = [
                [4.46, -3.21 * sign], [10.38, -2.41 * sign],
                [15.26, -2.19 * sign], [20.64, -2.39 * sign],
            ];
            let opposing = [[4., 3.2 * sign], [16., 3.2 * sign]];
            let lines = [crossing.as_slice(), branch.as_slice()];
            let plan = |c: &Car, paths: &[&[[f64; 2]]], world: &Street| {
                PullAside::between_tracks(c, paths.iter().copied(), world)
            };
            let turn = plan(&bus, &lines, &open).unwrap();
            assert!(turn.shift * sign > 0. && !turn.swept().reversing());
            assert!(turn.pedal(&bus, &open).unwrap().speed > 0.);
            let strip = turn.swept();
            for step in 0..=60 {
                let body = turn.at(turn.travel * f64::from(step) / 60.);
                for along in [-body.half, body.half] {
                    for side in [-body.width, body.width] {
                        assert!(strip.blocked(0., body.at(along, side), [0.; 2], [0.; 2]));
                    }
                }
            }
            assert!(plan(&bus, &lines[..1], &open).is_none());
            assert!(plan(&bus, &lines[1..], &open).is_none());
            assert!(plan(&bus, &[lines[0], lines[1], &opposing], &open).is_none());
            for unsafe_road in [
                Street { loaded: false, ..open },
                Street { blocked: true, ..open },
                Street { paved: false, ..open },
            ] {
                assert!(plan(&bus, &lines, &unsafe_road).is_none());
            }
            bus.vx = 0.2;
            assert!(plan(&bus, &lines, &open).is_none());
            bus.vx = 0.;
        }
    }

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
    fn reverse_return_contains_the_swing_and_only_withdraws_an_existing_overhang() {
        struct Kerb { loaded: bool, wall: bool }
        impl Ground for Kerb {
            fn ready(&self, _: f64, _: f64) -> bool { self.loaded }
            fn height(&self, _: f64, _: f64) -> f64 { 0. }
            fn road_at(&self, _: f64, y: f64) -> Option<bool> { Some(y >= -2.25) }
            fn solid(&self, _: f64, y: f64) -> bool { self.wall && y < -2.25 }
        }
        let mut car = Car::from_profile(profile(FourWheelClass::Estate, None).unwrap(),
            5.25, -0.78, std::f64::consts::PI + 0.44).unwrap();
        let track = |s| [s, 0.];
        let turn = PullAside::plan(&car, track, true).unwrap();
        let road = Kerb { loaded: true, wall: false };
        let start = turn.at(0.);
        assert!(!Reposition::footprint(start, &road));
        assert!(turn.paved(&road));
        assert!(!turn.paved(&Kerb { wall: true, ..road }));
        assert!(!turn.paved(&Kerb { loaded: false, ..road }));
        let intruding = Corridor { y: start.y - 0.1, ..start };
        assert!(!Reposition::footprint_from(intruding, &road, Some(start)));
        assert!(!turn.arrived(&car));
        let strip = turn.swept();
        for n in 0..=200 {
            let at = turn.at(turn.travel * f64::from(n) / 200.);
            for u in [-at.half, at.half] {
                for v in [-at.width, at.width] {
                    let [x, y] = at.at(u, v);
                    let [f, l] = strip.local(x, y);
                    assert!(f >= -strip.half && f <= strip.end + strip.half);
                    assert!(l.abs() < strip.width);
                }
            }
        }
        assert!(strip.blocked(0., [14., 3.3], [0., 0.], [0.55; 2]));
        assert!(strip.blocked(0., [25., 3.3], [-9., 0.], [2.4, 1.]));
        assert!(!strip.blocked(0., [25., 3.3], [2., 0.], [2.4, 1.]));
        assert!(PullAside::plan(&car, |s| [s, (s - 12.).max(0.) * 0.25], true).is_none());
        let mut arriving = Car::from_profile(profile(FourWheelClass::Sedan, None).unwrap(),
            35., 3.3, std::f64::consts::PI).unwrap();
        let gap = strip.incoming_gap(&arriving).unwrap();
        assert!((11. ..=14.).contains(&gap));
        arriving.y = -7.;
        assert!(strip.incoming_gap(&arriving).is_none());
        arriving.y = 3.3;
        arriving.h = 0.;
        assert!(strip.incoming_gap(&arriving).is_none());
        arriving.h = std::f64::consts::PI;
        arriving.x = 12.;
        assert!(strip.incoming_gap(&arriving).is_none());
        car.h -= 0.88;
        assert!(PullAside::plan(&car, track, true).is_none());
    }

    #[test]
    fn rigid_lorry_pull_aside_checks_swing_and_occupied_exit() {
        let open = Street {
            loaded: true,
            blocked: false,
            paved: true,
        };
        // The rear crosses the edge of the test street at x = -3.8.
        // The entire starting footprint is on the loaded side.
        let track = |s| [13. - s, 0.];
        let parked =
            Car::from_profile(profile(FourWheelClass::Hatch, None).unwrap(), -7., 3.2, 0.)
                .unwrap();
        for class in [
            FourWheelClass::Garbage,
            FourWheelClass::Truck,
            FourWheelClass::Artic,
        ] {
            let mut car = Car::from_profile(
                profile(class, None).unwrap(),
                4.2,
                2.62,
                0.024,
            )
            .unwrap();
            assert!(PullAside::plan(&car, track, true).is_none());
            if class == FourWheelClass::Artic {
                assert!(PullAside::new(&car, track).is_none());
                continue;
            }
            let turn = PullAside::new(&car, track).unwrap();
            let strip = turn.swept();
            assert!(strip.reversing() && strip.car(0., &parked));
            assert!(strip.blocked(0., [-3., 5.], [0., -1.], [0.55; 2]));
            assert!(!strip.blocked(0., [-3., 7.], [0., 0.], [0.55; 2]));
            assert!(turn.paved(&open));
            assert!(!turn.paved(&Street {
                blocked: true,
                ..open
            }));
            assert!(!turn.paved(&Street {
                paved: false,
                ..open
            }));
            for n in 0..=100 {
                let d = turn.travel * f64::from(n) / 100.;
                let body = turn.at(d);
                let radius = car.four_wheel().unwrap().physical_spec.radius;
                assert!(turn.path(d).2.abs() * radius <= 1.);
                for along in [-body.half, body.half] {
                    for side in [-body.width, body.width] {
                        assert!(strip.blocked(0., body.at(along, side), [0.; 2], [0.; 2]));
                    }
                }
            }
            car.vx = 0.1;
            assert!(PullAside::new(&car, track).is_none());
            car.vx = 0.;
            car.h += 0.15;
            assert!(PullAside::new(&car, track).is_none());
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
