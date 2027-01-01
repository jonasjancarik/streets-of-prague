//! Arbitration before two road users commit to intersecting movements
//! over a tram track. Occupancy, signals and actual braking take precedence.
use crate::{
    driving::Car,
    network::{Point, seg_dist},
    play::Ground,
    traffic::{CarKey, Obstacle, ObstacleKind},
};
use super::Corridor;

const MAX_OVERHANG: f64 = 1.6;

/// Include the adjacent traffic lane before the first track.
pub(super) const NEAR_LANE: f64 = 4.5;
const PREDICTION: f64 = 24.;
const HORIZON: f64 = 2.5;
pub(super) const APPROACH: f64 = PREDICTION + NEAR_LANE;

/// Kinematics at the current route reference. Use the fastest ordinary
/// acceleration for all vehicle types when checking a gap in traffic.
#[derive(Clone, Copy)]
pub(super) struct Approach {
    pub tangent: Point,
    pub nose: f64,
    pub speed: f64,
}

impl Approach {
    fn reaches(self, station: f64, seconds: f64) -> bool {
        self.nose + self.speed.max(0.) * seconds + 0.5 * 3. * seconds * seconds >= station
    }
}

/// From a driver's first possible conflict to the place where the whole
/// vehicle can wait clear. The same test applies to a crossing and to a
/// turn from a shared lane into an intersecting street.
#[derive(Clone, Copy)]
pub struct Exit {
    pub first: f64,
    pub exit: f64,
    pub width: f64,
    pub left_turn: Option<Point>,
}

impl Exit {
    pub fn request(
        self,
        at: &impl Fn(f64) -> Option<Point>,
        line: f64,
        level: i32,
        clearing: bool,
    ) -> Option<Entry> {
        let mut path = Path::default();
        let step = (self.exit - self.first) / (path.len() - 1) as f64;
        for (i, point) in path.iter_mut().enumerate() {
            // An incomplete route is not a request for priority.
            *point = at(self.first + i as f64 * step)?;
        }
        Some(if clearing {
            Entry::Clearing { level, path }
        } else {
            Entry::Open { line, level, path }
        })
    }

    // The grid returns entire cells, including parked rows. Discard
    // bodies that cannot reach the arc even at their current velocity
    // before sampling the turn at sub-metre intervals.
    pub(super) fn nearby(self, centre: Point, o: Obstacle) -> bool {
        let span = (self.exit - self.first) * 0.5 + o.r + self.width * 0.5;
        let (x, y) = (o.x - centre[0], o.y - centre[1]);
        if x*x + y*y <= span*span { return true; }
        let speed2 = o.vx * o.vx + o.vy * o.vy;
        if speed2 <= 1. || o.kind == ObstacleKind::Person { return false; }
        let t = (-(x * o.vx + y * o.vy) / speed2).clamp(0., HORIZON);
        (x + t * o.vx).powi(2) + (y + t * o.vy).powi(2) <= (span + NEAR_LANE).powi(2)
    }

    /// First place along this approach where an observed body is in
    /// the way, or will cross the path from the side. A through driver
    /// on the running lane has no new rail entry to arbitrate against.
    pub(super) fn conflict(
        self,
        at: &impl Fn(f64) -> Option<Point>,
        own: CarKey,
        world: &impl Ground,
        level: i32,
        approach: Approach,
        o: Obstacle,
    ) -> Option<f64> {
        if !matches!(
            o.kind,
            ObstacleKind::Car | ObstacleKind::Player | ObstacleKind::Person
        ) || o.car_key == Some(own)
        {
            return None;
        }
        let speed2 = o.vx * o.vx + o.vy * o.vy;
        let slow = speed2 <= 9.;
        let moving = o.kind != ObstacleKind::Person && speed2 > 1.;
        let along = o.vx * approach.tangent[0] + o.vy * approach.tangent[1];
        // Do not turn normal following or a parallel lane into an
        // obstacle. An opposing lane matters on a left turn.
        let across = moving && along * along < 0.85 * 0.85 * speed2;
        let opposing = moving && self.left_turn.is_some_and(|[x, y]| {
            o.vx * x + o.vy * y < -0.85 * speed2.sqrt()
        });
        // A rolling queue may accelerate briefly and stop again. While
        // there is room to recheck, keep following a moving leader. At
        // the last safe braking point require its tail to be past the
        // exit, even if it is still accelerating. Include the same
        // reaction and service braking as the crossing search, plus
        // the stop margin and half a metre of sampling uncertainty.
        let braking = approach.speed * approach.speed / 5. + approach.speed * 0.5;
        let following = along > 0. && !across
            && self.first - approach.nose <= braking + 0.8 + 0.5;
        if !slow && !across && !opposing && !following {
            return None;
        }
        // Keep the full set of frozen bumper circles, so the tail of
        // a lorry is visible even after the cab has cleared the turn.
        let r = o.r + self.width * 0.5;
        let mut d = if across { (self.first - NEAR_LANE).max(0.) } else { self.first.max(0.) };
        loop {
            let p = at(d)?;
            let dx = o.x - p[0];
            let dy = o.y - p[1];
            let arriving = (across || opposing) && {
                let t = -(dx * o.vx + dy * o.vy) / speed2;
                t > 0. && t <= HORIZON && speed2 * t * t <= PREDICTION * PREDICTION
                    && (dx + t * o.vx).powi(2) + (dy + t * o.vy).powi(2) <= r * r
                    // A moving circle can be clear long before we
                    // reach even the first rail. Allow for its radius,
                    // the vehicle width and the same 0.45 s as for a
                    // tram. Every tail circle must clear separately.
                    && (slow || !across || approach.reaches(
                        d.min(self.first), t + r / speed2.sqrt() + 0.45,
                    ))
            };
            if ((slow || following) && d >= self.first && dx * dx + dy * dy <= r * r) || arriving {
                if o.kind == ObstacleKind::Person && world.road_at(o.x, o.y) == Some(false) {
                    return None;
                }
                // Compare at the actual crossing on a sloping approach.
                if let Some(z) = o.z {
                    let deck = world.level_height(p[0], p[1], level);
                    if deck.is_finite() && (z - deck).abs() > 1.7 { return None; }
                }
                return Some(d);
            }
            if d >= self.exit {
                return None;
            }
            d = (d + 0.75).min(if d < self.first { self.first } else { self.exit });
        }
    }
}

/// Samples of a driver's own connector from the first rail to the place
/// at which the whole vehicle could wait clear on the far side.
pub type Path = [Point; 9];

pub enum Entry {
    Occupied(f64),
    /// Already yielding at the entry, but a front corner fouls a waiting tram.
    NoseAcross,
    Open { line: f64, level: i32, path: Path },
    /// The front has already entered the shared turn. Warn conflicting
    /// drivers until the rear axle reaches the outbound road.
    Clearing { level: i32, path: Path },
}

/// A blocked exit, a driver returning to a lane and an oncoming tram
/// can require different stop lines. Respect the closest and preserve
/// a request to withdraw a nose from an occupied crossing.
pub fn with_hold(gate: Option<Entry>, gap: Option<f64>) -> Option<Entry> {
    use Entry::{NoseAcross, Occupied, Open};
    let Some(distance) = gap else { return gate };
    Some(match gate {
        Some(NoseAcross) => NoseAcross,
        Some(Open { line, .. } | Occupied(line)) => Occupied(line.min(distance)),
        Some(Entry::Clearing { .. }) | None => Occupied(distance),
    })
}

impl Entry {
    /// A queue can form after this driver has begun braking. Check the
    /// actual body, since the centre of its lane may still be clear.
    pub fn occupied(
        line: f64, car: &Car, world: &impl Ground, level: i32, trams: &[Obstacle],
    ) -> Self {
        let hold = Self::Occupied(line);
        if !(0. ..=0.8).contains(&line) || car.speed() > 0.8
            || !car.four_wheel().is_some_and(|v| v.class.ordinary())
        {
            return hold;
        }
        let body = Corridor::new(car);
        let over = |d| [-body.width, 0., body.width].into_iter().any(|side| {
            let [x, y] = body.at(d, side);
            world.crossing_rail(x, y, level, [body.c, body.s])
        });
        if !over(body.half) || over(0.) || over(body.half - MAX_OVERHANG) || over(-body.half - 0.35) {
            return hold;
        }
        // Only a stopped tram facing the obstruction. The rear section of
        // a passing tram or an adjacent parallel queue is not a request.
        let waiting = trams.chunks_exact(21).any(|t| {
            let (tail, nose) = (t[14], t[20]);
            let (dx, dy) = (car.x - nose.x, car.y - nose.y);
            if dx.hypot(dy) > 16. || nose.vx.hypot(nose.vy) > 0.15 {
                return false;
            }
            let (u, v) = (nose.x - tail.x, nose.y - tail.y);
            let length = u.hypot(v);
            if length < 0.1 { return false; }
            let (x, y) = (u / length, v / length);
            let side = x * dy - y * dx;
            let across = x * body.s - y * body.c;
            let extent = body.half * across.abs() + body.width * (x * body.c + y * body.s).abs();
            dx * x + dy * y > 0. && across.abs() >= 0.5 && side * across < 0.
                && side.abs() < extent + nose.r + 0.8
        });
        if waiting && Corridor::backing(car).paved(world, 0.) {
            Self::NoseAcross
        } else {
            hold
        }
    }
}

/// A straight road sometimes continues across a junction on a connector.
/// Only back on it if the whole withdrawal, including the rear bumper,
/// stays on this same straight stretch. Never reverse around a turn.
pub(crate) fn can_withdraw(car: &Car, route: &crate::routing::Route) -> bool {
    let leg = &route.legs()[0];
    if leg.edge().is_some() {
        return true;
    }
    let body = Corridor::new(car);
    let reach = body.half + MAX_OVERHANG + 0.35;
    if route.station() - leg.start() < reach || !leg.turn().is_some_and(|t| t.abs() < 0.2) {
        return false;
    }
    [0., MAX_OVERHANG, reach].into_iter().all(|d| {
        let p = leg.path().at(route.station() - d);
        let [along, side] = body.local(p.x, p.y);
        (p.ang - car.h).cos() > 0.98 && (along + d).abs() < 0.35 && side.abs() < 0.35
    })
}

/// Check the rear bumper and both corners against the frozen bodies and
/// their approach over the next second, including walkers and two-wheelers.
pub(crate) fn rear_blocked(car: &Car, step: f64, o: &Obstacle) -> bool {
    let mut path = Corridor::backing(car);
    path.end = step;
    path.blocked(2. * path.half, [o.x, o.y], [o.vx, o.vy], [o.r + 0.2; 2])
}

#[derive(Clone, Copy, Debug)]
struct Request {
    key: CarKey,
    stopped_for: Option<CarKey>,
    since: u64,
    committed: bool,
    radius: f64,
    level: i32,
    path: Path,
}

impl Request {
    fn starts_at(&self, level: i32, [x, y]: Point) -> bool {
        self.level == level && (x - self.path[0][0]).hypot(y - self.path[0][1]) < 3.
    }

    fn order(&self) -> (bool, u64, u64) {
        (!self.committed, self.since, self.key.0)
    }

    // On a bend, two cars following the same lane can have different
    // headings a few metres apart. The one in front must be able to
    // finish clearing the crossing even if their exits diverge.
    fn follows(&self, position: Point, lane: super::passage::Lane, half: f64) -> bool {
        let [x, y] = lane.at;
        let [fx, fy] = lane.tangent;
        if (position[0] - x) * fx + (position[1] - y) * fy >= -half {
            return false;
        }
        self.path.windows(2).any(|w| {
            let (u, v) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let cross = fx * v - fy * u;
            fx * u + fy * v > 0. && cross * cross <= 0.16 * (u*u + v*v)
                && seg_dist(x, y, w[0], w[1]) < self.radius
        })
    }

    fn conflicts(&self, b: &Self) -> bool {
        if self.level != b.level {
            return false;
        }
        let clearance = self.radius + b.radius;
        let [x, y] = self.path[0];
        let [u, v] = b.path[0];
        if (x - u).abs() > 64. || (y - v).abs() > 64. {
            return false;
        }
        // Keep ordinary following in one lane. A faster driver arriving
        // from behind must never win the right to go through the leader.
        if (x - u).hypot(y - v) < clearance
            && (self.path[1][0] - x) * (b.path[1][0] - u)
                + (self.path[1][1] - y) * (b.path[1][1] - v)
                > 0.
        {
            return false;
        }
        self.path.windows(2).any(|p| {
            b.path
                .windows(2)
                .any(|q| overlap(p[0], p[1], q[0], q[1], clearance))
        })
    }
}

fn overlap(a: Point, b: Point, c: Point, d: Point, r: f64) -> bool {
    for k in 0..2 {
        if a[k].min(b[k]) > c[k].max(d[k]) + r || c[k].min(d[k]) > a[k].max(b[k]) + r {
            return false;
        }
    }
    // Long samples across a turnout can cross between both pairs of
    // endpoints, even if neither endpoint is close to the other segment.
    let side = |a: Point, b: Point, c: Point| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    (side(a, b, c) * side(a, b, d) < 0. && side(c, d, a) * side(c, d, b) < 0.)
        || seg_dist(a[0], a[1], c, d) < r
        || seg_dist(b[0], b[1], c, d) < r
        || seg_dist(c[0], c[1], a, b) < r
        || seg_dist(d[0], d[1], a, b) < r
}

// All drivers see the same previous frame. No iteration order, draw or
// timeout can override who was ready first. A blocked or skipped driver
// stops bidding immediately, so no stale claim needs a release timer.
#[derive(Debug, Default)]
pub(crate) struct State {
    previous: Option<Request>,
    current: Option<Request>,
    yielding_s: f64,
}

impl State {
    pub(crate) fn begin(&mut self, allowed: bool) {
        self.previous = self.current.take().filter(|_| allowed);
        if !allowed { self.yielding_s = 0.; }
    }

    pub(crate) fn committed_at(&self, level: i32, start: Point) -> bool {
        self.previous.as_ref().is_some_and(|q| q.committed && q.starts_at(level, start))
    }

    pub(crate) fn committed(&self) -> bool {
        self.previous.as_ref().is_some_and(|q| q.committed)
    }

    // Only the driver actually holding a committed claimant in
    // place may proceed without the courtesy stop. Keep the claim
    // visible to the rest of the queue, including that driver's
    // followers. Like the claim, this decision lasts one tick.
    pub(crate) fn stopped_for(&mut self, blocker: Option<CarKey>) {
        if let Some(q) = &mut self.current {
            q.stopped_for = blocker;
        }
    }

    /// The through lane can be outside the tracks and therefore has
    /// no entry of its own. Yield to a driver already committed to the
    /// crossing. Compare both routes, including the curved exit.
    pub(crate) fn yield_line(&self, a: &crate::traffic::Agent, position: Point) -> Option<f64> {
        use super::passage::sample;
        let q = self.previous.as_ref().filter(|q| q.committed)?;
        let v = a.vehicle();
        if q.stopped_for == Some(CarKey(v.id().encoded())) {
            return None;
        }
        let c = &v.car;
        if v.support.level.or(v.support.road_level).unwrap_or(0) != q.level {
            return None;
        }
        let shape = c.dimensions();
        let speed = a.speed();
        let look = (speed * speed / 5. + 0.5 * speed + 5.).min(60.);
        let range = look + shape.length + 6.;
        if !q.path.iter().any(|[x, y]| (x-c.x).abs() <= range && (y-c.y).abs() <= range) {
            return None;
        }
        let start = sample(a.route(), 0.)?;
        if q.follows(position, start, shape.length * 0.5) {
            return None;
        }
        let [fx, fy] = start.tangent;
        let nose = (shape.length * 0.5 + (c.x-start.at[0])*fx + (c.y-start.at[1])*fy).max(0.);
        if nose > shape.length + 2. { return None; }
        let clearance = q.radius + shape.width * 0.5;
        let mut d = 0.;
        let mut p = start;
        while d < nose + look {
            let end = (d + 2.).min(nose + look);
            let next = sample(a.route(), end)?;
            for w in q.path.windows(2) {
                let (u, v) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
                let cross = p.tangent[0] * v - p.tangent[1] * u;
                if cross * cross > 0.16 * (u*u + v*v)
                    && overlap(p.at, next.at, w[0], w[1], clearance)
                {
                    if d == 0. && overlap(p.at, p.at, w[0], w[1], clearance) {
                        return None;
                    }
                    return Some((d - nose).max(0.));
                }
            }
            p = next;
            d = end;
        }
        None
    }

    /// Keep a moving bumper visible to other drivers when a new
    /// obstruction makes its driver brake on the entry line. This must
    /// not displace the brake order or start a new claim while stopped.
    pub(crate) fn at_gate(
        &mut self, gate: Option<Entry>, key: CarKey, car: &Car, level: i32, dt: f64,
    ) -> Option<Entry> {
        if gate.is_none() {
            return self.clearing(key, car, level, 0.);
        }
        if matches!(gate, Some(Entry::Occupied(_))) && self.committed()
            && car.vx * car.h.cos() + car.vy * car.h.sin() > 0.3
            && self.clearing(key, car, level, dt).is_some()
        {
            self.current = self.previous;
        }
        gate
    }

    /// A transverse crossing stops producing new requests when the front
    /// bumper crosses the first rail. Keep the granted path visible to
    /// competing approaches while that bumper is still travelling along it.
    /// Its endpoint already includes the full body length beyond the rails.
    fn clearing(&self, key: CarKey, car: &Car, level: i32, dt: f64) -> Option<Entry> {
        let q = self.previous.as_ref()?;
        if !q.committed || q.key != key || q.level != level {
            return None;
        }
        let (s, f) = car.h.sin_cos();
        let half = car.dimensions().length * 0.5;
        let nose = [car.x + f * half + car.vx * dt, car.y + s * half + car.vy * dt];
        let mut nearest = f64::INFINITY;
        let mut inside = false;
        for (i, p) in q.path.windows(2).enumerate() {
            let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
            let (x, y) = (nose[0] - p[0][0], nose[1] - p[0][1]);
            let length2 = dx * dx + dy * dy;
            if length2 < 1e-8 { continue; }
            let t = (x * dx + y * dy) / length2;
            let u = t.clamp(0., 1.);
            let d2 = (x - dx * u).powi(2) + (y - dy * u).powi(2);
            if d2 < nearest {
                nearest = d2;
                // The rail test advances in one-metre steps along the
                // centre line. An angled bumper can reach its near edge
                // with one corner before the centre crosses the line.
                let corner = q.radius * (f * dy - s * dx).abs();
                inside = f * dx + s * dy > 0.
                    && (i > 0 || t * length2 + corner >= 0.)
                    && (i + 2 < q.path.len() || t < 1.);
            }
        }
        (inside && nearest <= (q.radius + 0.75).powi(2))
            .then_some(Entry::Clearing { level, path: q.path })
    }

    pub(crate) fn set_back(&mut self, yielding: bool, dt: f64) -> bool {
        self.yielding_s = if yielding { self.yielding_s + dt } else { 0. };
        self.yielding_s >= 2.5
    }

    pub(crate) fn wait<'a>(
        &mut self,
        entry: Entry,
        key: CarKey,
        tick: u64,
        speed: f64,
        width: f64,
        others: impl Iterator<Item = &'a Self>,
    ) -> Option<f64> {
        let (line, level, path, clearing) = match entry {
            Entry::Occupied(line) => return Some(line),
            Entry::NoseAcross => return Some(0.),
            Entry::Open { line, level, path } => (line, level, path, false),
            Entry::Clearing { level, path } => (0., level, path, true),
        };
        let since = self
            .previous
            .as_ref()
            .filter(|q| q.starts_at(level, path[0]))
            .map_or(tick, |q| q.since);
        let request = Request {
            key,
            stopped_for: None,
            since,
            // Never add a new courtesy stop if it would require emergency
            // braking. This exception cannot override an occupied exit.
            committed: clearing || speed > 0.3 && line < speed * speed / 9.,
            radius: width * 0.5,
            level,
            path,
        };
        self.current = Some(request);
        (!request.committed
            && others
                .filter_map(|s| s.previous.as_ref())
                .any(|q| q.order() < request.order() && q.conflicts(&request)))
        .then_some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_driver_behind_on_the_same_path_is_following() {
        use super::super::passage::Lane;
        let q = Request {
            key: CarKey(11), stopped_for: None, since: 0, committed: true, radius: 0.9, level: 0,
            path: std::array::from_fn(|i| [2. * i as f64, (i as f64 - 5.).max(0.)]),
        };
        let here = Lane { at: [8., 0.], tangent: [1., 0.] };
        assert!(q.follows([2., 0.], here, 2.4));
        assert!(!q.follows([11., 0.5], here, 2.4));
        assert!(!q.follows([2., 0.], Lane { at: [8., 2.], ..here }, 2.4));
        for tangent in [[-1., 0.], [0., 1.], [0.8, 0.6]] {
            let behind = [8. - 6. * tangent[0], -6. * tangent[1]];
            assert!(!q.follows(behind, Lane { tangent, ..here }, 2.4));
        }
    }

    #[test]
    fn a_rolling_queue_can_stop_again_after_the_first_rail() {
        struct Road;
        impl Ground for Road {
            fn height(&self, _: f64, _: f64) -> f64 {
                4.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
        }
        let zone = Exit {
            first: 13.5,
            exit: 36.,
            width: 2.55,
            left_turn: None,
        };
        let leader = Obstacle {
            x: 16.,
            y: 0.,
            z: Some(4.),
            vx: 4.5,
            vy: 0.,
            r: 1.275,
            kind: ObstacleKind::Car,
            car_key: Some(CarKey(2)),
            piece_key: None,
        };
        let blocked = |nose, speed, tail| {
            let approach = Approach {
                tangent: [1., 0.],
                nose,
                speed,
            };
            zone.conflict(&|d| Some([d, 0.]), CarKey(1), &Road, 0, approach, tail)
                .is_some()
        };
        // Rear reference of a second bus in the queue at Spojovaci.
        assert!(!blocked(8.52, 1., leader));
        for speed in [3.6, 5., 8.] {
            assert!(blocked(8.52, speed, leader));
            assert!(blocked(8.52, speed, Obstacle { x: 36.5, ..leader }));
            assert!(!blocked(8.52, speed, Obstacle { x: 39., ..leader }));
            assert!(!blocked(8.52, speed, Obstacle { y: 3.2, ..leader }));
            assert!(!blocked(
                8.52,
                speed,
                Obstacle {
                    z: Some(11.),
                    ..leader
                }
            ));
            assert!(!blocked(8.52, speed, Obstacle { vx: -4.5, ..leader }));
        }
        // A shorter vehicle follows the same rule with its own nose.
        assert!(!blocked(2.4, 3.6, leader));
        assert!(blocked(2.4, 7., leader));
    }
    #[test]
    fn through_traffic_at_either_edge_of_a_crossing_needs_room() {
        struct Road;
        impl Ground for Road {
            fn height(&self, _: f64, _: f64) -> f64 { 4. }
            fn solid(&self, _: f64, _: f64) -> bool { false }
        }
        let zone = Exit { first: 12., exit: 26., width: 1.8, left_turn: None };
        let car = Obstacle {
            x: 10., y: -15., z: Some(4.), vx: 0., vy: 9., r: 0.9,
            kind: ObstacleKind::Car, car_key: Some(CarKey(2)), piece_key: None,
        };
        let approach = Approach { tangent: [1., 0.], nose: 2.4, speed: 5. };
        let crossing = |o| zone.conflict(&|d| Some([d, 0.]), CarKey(1), &Road, 0, approach, o);
        // A fast front already leaving the exit is clear before
        // entry, but its tail or a nearer conflict can still matter.
        let front = Obstacle { x: 24., y: 2., vy: -9., ..car };
        assert_eq!(crossing(front), None);
        assert!(crossing(Obstacle { x: 8., ..front }).is_some());
        assert!(crossing(Obstacle { y: 8., ..front }).is_some());
        // Wait short of the near lane even when the rails themselves
        // are empty. The same applies to a merge on the far side.
        assert!(crossing(car).is_some_and(|s| s < 10.));
        assert!(crossing(Obstacle { x: 24., y: 12., vy: -9., ..car }).is_some());
        assert_eq!(crossing(Obstacle { vy: -9., ..car }), None);
        assert_eq!(crossing(Obstacle { z: Some(8.), ..car }), None);
        assert_eq!(crossing(Obstacle { y: -35., ..car }), None);
        assert_eq!(crossing(Obstacle { car_key: Some(CarKey(1)), ..car }), None);
        assert_eq!(crossing(Obstacle { x: 16., y: 0., vx: 9., vy: 0., ..car }), None);
        assert!(crossing(Obstacle { x: 16., y: 0., vx: 0., vy: 0., ..car }).is_some());
    }

    #[test]
    fn only_a_waiting_tram_facing_the_overhang_can_request_a_short_reverse() {
        use crate::{traffic::ObstacleKind, vehicle::{FourWheelClass, profile}};
        struct Road(bool);
        impl Ground for Road {
            fn height(&self, _: f64, _: f64) -> f64 { 0. }
            fn solid(&self, _: f64, _: f64) -> bool { false }
            fn road_at(&self, _: f64, _: f64) -> Option<bool> { Some(self.0) }
            fn crossing_rail(&self, x: f64, _: f64, level: i32, _: Point) -> bool {
                level == 0 && x.abs() <= 1.65
            }
        }
        let mut c = Car::from_profile(
            profile(FourWheelClass::Sedan, None).unwrap(), -3.4, 0., 0.,
        ).unwrap();
        let mut tram: [Obstacle; 21] = std::array::from_fn(|i| Obstacle {
            x: 0., y: i as f64 - 28., z: None, vx: 0., vy: 0., r: 1.25,
            kind: ObstacleKind::Tram, car_key: None, piece_key: None,
        });
        let ask = |line, c: &Car, paved, level, t: &[Obstacle]| {
            matches!(Entry::occupied(line, c, &Road(paved), level, t), Entry::NoseAcross)
        };
        assert!(ask(0., &c, true, 0, &tram));
        assert!(!ask(0., &c, false, 0, &tram));
        assert!(!ask(0., &c, true, 1, &tram));
        assert!(!ask(1., &c, true, 0, &tram));
        assert!(!ask(0., &c, true, 0, &[]));
        tram[20].vy = 0.8;
        assert!(!ask(0., &c, true, 0, &tram));
        tram[20].vy = 0.;
        tram.reverse();
        assert!(!ask(0., &c, true, 0, &tram));
        tram.reverse();
        c.x = -1.;
        assert!(!ask(0., &c, true, 0, &tram));
        c.x = -4.5;
        assert!(!ask(0., &c, true, 0, &tram));

        let mut o = Obstacle { x: -9., y: 0., r: 1., kind: ObstacleKind::Car, ..tram[0] };
        assert!(!rear_blocked(&c, 0.01, &o));
        o.vx = 2.;
        assert!(rear_blocked(&c, 0.01, &o));
        o.vx = 0.;
        o.x = -8.;
        assert!(rear_blocked(&c, 0.01, &o));
    }

    #[test]
    fn reverse_requires_a_continuous_wait_at_the_gate() {
        let mut s = State::default();
        for _ in 0..4 { assert!(!s.set_back(true, 0.5)); }
        assert!(!s.set_back(false, 0.5));
        for _ in 0..4 { assert!(!s.set_back(true, 0.5)); }
        assert!(s.set_back(true, 0.5));
        s.begin(false);
        assert!(!s.set_back(true, 0.5));
    }

    fn lane(y: f64, reverse: bool) -> Path {
        std::array::from_fn(|i| {
            [
                if reverse {
                    16. - i as f64 * 2.
                } else {
                    i as f64 * 2.
                },
                y,
            ]
        })
    }

    fn crossing() -> Path {
        std::array::from_fn(|i| [7., i as f64 * 2. - 7.])
    }

    fn clear(path: Path) -> Entry {
        Entry::Open {
            line: 5.,
            level: 0,
            path,
        }
    }

    #[test]
    fn only_a_committed_body_on_its_own_crossing_keeps_priority() {
        use crate::vehicle::{FourWheelClass, profile};
        let key = CarKey(11);
        let mut c = Car::from_profile(
            profile(FourWheelClass::Bus, None).unwrap(), 0., 0., 0.,
        ).unwrap();
        let half = c.dimensions().length * 0.5;
        let mut s = State::default();
        let enter = |s: &mut State, speed| {
            assert_eq!(s.wait(clear(lane(0., false)), key, 1, speed, 2.5, [].into_iter()), None);
            s.begin(true);
        };
        enter(&mut s, 0.);
        assert!(!s.committed_at(0, [0., 0.]));
        assert!(s.clearing(key, &c, 0, 0.).is_none());
        enter(&mut s, 9.);
        assert!(s.committed_at(0, [0.5, 0.]));
        assert!(!s.committed_at(1, [0., 0.]));
        assert!(!s.committed_at(0, [0., 3.]));
        c.x = -half - 0.01;
        assert!(s.clearing(key, &c, 0, 0.).is_none());
        // Project both corners. On a curve one can be over the
        // line while the bumper centre is still 10 cm short.
        for h in [-0.15_f64, 0.15] {
            c.x = -half * h.cos() - 0.10;
            c.y = -half * h.sin();
            c.h = h;
            assert!(s.clearing(key, &c, 0, 0.).is_some());
            c.x -= 0.30;
            assert!(s.clearing(key, &c, 0, 0.).is_none());
        }
        c.h = 0.;
        c.y = 0.;
        for x in [-half + 0.01, 0., 16. - half - 0.01] {
            c.x = x;
            assert!(matches!(s.clearing(key, &c, 0, 0.), Some(Entry::Clearing { .. })));
        }
        c.x = 16. - half + 0.01;
        assert!(s.clearing(key, &c, 0, 0.).is_none());
        c.x = 7.;
        assert!(s.clearing(CarKey(12), &c, 0, 0.).is_none());
        assert!(s.clearing(key, &c, 1, 0.).is_none());
        c.y = 3.5;
        assert!(s.clearing(key, &c, 0, 0.).is_none());
        c.y = 0.;
        c.h = std::f64::consts::PI;
        assert!(s.clearing(key, &c, 0, 0.).is_none());
        c.h = 0.;
        c.x = -half - 0.05;
        c.vx = 4.8;
        let brake = |s: &mut State, c: &Car| {
            assert!(matches!(s.at_gate(Some(Entry::Occupied(0.)), key, c, 0, 1./60.),
                Some(Entry::Occupied(0.))));
            s.begin(true);
        };
        brake(&mut s, &c);
        assert!(s.committed());
        c.vx = 0.;
        brake(&mut s, &c);
        assert!(!s.committed());
        enter(&mut s, 9.);
        c.x = 7.;
        s.begin(false);
        assert!(s.clearing(key, &c, 0, 0.).is_none());
    }

    #[test]
    fn a_turn_in_progress_keeps_priority_until_the_driver_is_clear() {
        let mut inside = State::default();
        let mut waiting = State::default();
        // Another driver was ready first and has the smaller key. Even
        // a stopped vehicle in the turn needs space to finish leaving.
        assert_eq!(waiting.wait(clear(crossing()), CarKey(11), 0, 0., 2., [].into_iter()), None);
        for tick in 1..=4 {
            waiting.begin(true);
            inside.begin(true);
            if tick < 3 {
                let clear = Entry::Clearing { level: 0, path: lane(0., false) };
                assert_eq!(inside.wait(clear, CarKey(13), tick, 0., 2., [&waiting].into_iter()), None);
            }
            let hold = waiting.wait(clear(crossing()), CarKey(11), tick, 1., 2., [&inside].into_iter());
            assert_eq!(hold, matches!(tick, 2 | 3).then_some(5.));
        }
        let clear = Entry::Clearing { level: 0, path: lane(0., false) };
        assert!(matches!(with_hold(Some(clear), Some(1.)), Some(Entry::Occupied(1.))));
    }

    #[test]
    fn earlier_ready_driver_then_stable_key_even_in_reverse_update_order() {
        for reverse in [false, true] {
            let mut a = State::default();
            let mut b = State::default();
            let mut c = State::default();
            for tick in 1..=4 {
                a.begin(true);
                b.begin(true);
                c.begin(true);
                let run = |a: &mut State, b: &mut State, key| {
                    let path = if key == 11 {
                        lane(0., false)
                    } else {
                        crossing()
                    };
                    a.wait(
                        clear(path),
                        CarKey(key),
                        tick,
                        2.,
                        1.8,
                        [&*b, &c].into_iter(),
                    )
                };
                let (x, y) = if reverse {
                    let y = run(&mut b, &mut a, 17);
                    (run(&mut a, &mut b, 11), y)
                } else {
                    (run(&mut a, &mut b, 11), run(&mut b, &mut a, 17))
                };
                assert_eq!(x, None);
                assert_eq!(y, (tick > 1).then_some(5.));
                if tick > 1 {
                    // A lower key arriving later has to wait as well.
                    assert_eq!(
                        c.wait(
                            clear(crossing()),
                            CarKey(3),
                            tick,
                            2.,
                            1.,
                            [&a, &b].into_iter()
                        ),
                        Some(5.)
                    );
                }
            }
        }
    }

    #[test]
    fn occupied_exit_and_skipped_driver_release_their_place_in_the_order() {
        let (mut a, mut b) = (State::default(), State::default());
        let next = |a: &mut State, b: &State, tick| {
            a.wait(
                clear(lane(0., false)),
                CarKey(9),
                tick,
                0.,
                1.8,
                [b].into_iter(),
            )
        };
        b.wait(clear(crossing()), CarKey(10), 1, 0., 1., [&a].into_iter());
        b.begin(true);
        assert_eq!(next(&mut a, &b, 2), Some(5.));
        assert_eq!(
            b.wait(
                Entry::Occupied(3.),
                CarKey(10),
                2,
                10.,
                1.,
                [&a].into_iter()
            ),
            Some(3.)
        );
        a.begin(true);
        b.begin(true);
        assert_eq!(next(&mut a, &b, 3), None);
        assert_eq!(
            b.wait(clear(crossing()), CarKey(10), 3, 10., 1., [&a].into_iter()),
            None
        );
        a.begin(true);
        b.begin(true);
        assert_eq!(next(&mut a, &b, 4), Some(5.));
        b.wait(clear(crossing()), CarKey(10), 4, 10., 1., [&a].into_iter());
        a.begin(true);
        b.begin(false);
        assert_eq!(next(&mut a, &b, 5), None);
    }

    #[test]
    fn same_deck_and_swept_width_without_bidding_against_a_leader() {
        let mut a = State::default();
        a.wait(
            clear(lane(0., false)),
            CarKey(1),
            1,
            3.,
            1.8,
            std::iter::empty(),
        );
        a.begin(true);
        let stops = |path, level, width| {
            State::default()
                .wait(
                    Entry::Open {
                        line: 4.,
                        level,
                        path,
                    },
                    CarKey(2),
                    2,
                    3.,
                    width,
                    [&a].into_iter(),
                )
                .is_some()
        };
        assert!(!stops(lane(0., false), 0, 1.8));
        assert!(!stops(crossing(), 1, 2.6));
        assert!(!stops(lane(2., true), 0, 0.9));
        assert!(stops(lane(2., true), 0, 2.6));
        assert!(stops(crossing(), 0, 0.9));
        assert!(overlap([-3., 0.], [3., 0.], [0., -3.], [0., 3.], 0.5));
        assert!(!overlap([0., 0.], [3., 0.], [4., 0.], [5., 0.], 0.5));
    }
}
