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

/// Only a left turn across opposing traffic needs the longer query.
pub const APPROACH: f64 = 18.;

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

    pub fn contains(
        self,
        at: &impl Fn(f64) -> Option<Point>,
        own: CarKey,
        world: &impl Ground,
        level: i32,
        o: Obstacle,
    ) -> bool {
        if !matches!(
            o.kind,
            ObstacleKind::Car | ObstacleKind::Player | ObstacleKind::Person
        ) || o.car_key == Some(own)
        {
            return false;
        }
        // A left-turning driver can enter an empty crossing and meet an
        // oncoming car nose to nose at the exit. Check its next two seconds
        // of travel before committing. Keep through traffic and pedestrians
        // on the ordinary slow-queue test.
        let speed2 = o.vx * o.vx + o.vy * o.vy;
        let approaching = o.kind != ObstacleKind::Person && speed2 > 1.
            && self.left_turn.is_some_and(|[x, y]| o.vx * x + o.vy * y < -0.85 * speed2.sqrt());
        let slow = speed2 <= 9.;
        if !slow && !approaching {
            return false;
        }
        // The snapshot already contains the full sequence of bumper
        // circles. A truck can block the lane even with its cab clear.
        // On a split crossing a pedestrian can also be waiting on the
        // road beyond the second rail. A bus cannot enter if yielding
        // there would leave its tail on the tracks. Test the same live
        // footprint and deck as for vehicles, excluding the pavement.
        let r = o.r + self.width * 0.5;
        let mut d = self.first.max(0.);
        loop {
            let Some(p) = at(d) else { return false };
            let dx = o.x - p[0];
            let dy = o.y - p[1];
            let arriving = approaching && {
                let t = -(dx * o.vx + dy * o.vy) / speed2;
                t > 0. && t <= 2. && speed2 * t * t <= APPROACH * APPROACH
                    && (dx + t * o.vx).powi(2) + (dy + t * o.vy).powi(2) <= r * r
            };
            if (slow && dx * dx + dy * dy <= r * r) || arriving {
                if o.kind == ObstacleKind::Person && world.road_at(o.x, o.y) == Some(false) {
                    return false;
                }
                // Compare against the lane there, not the height of the
                // driver's front axle some tens of metres up a slope.
                let Some(z) = o.z else { return true };
                let deck = world.level_height(p[0], p[1], level);
                return !deck.is_finite() || (z - deck).abs() <= 1.7;
            }
            if d >= self.exit {
                return false;
            }
            d = (d + 0.75).min(self.exit);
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
    since: u64,
    committed: bool,
    radius: f64,
    level: i32,
    path: Path,
}

impl Request {
    fn order(&self) -> (bool, u64, u64) {
        (!self.committed, self.since, self.key.0)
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

    /// A transverse crossing stops producing new requests when the front
    /// bumper crosses the first rail. Keep the granted path visible to
    /// competing approaches while that bumper is still travelling along it.
    /// Its endpoint already includes the full body length beyond the rails.
    pub(crate) fn clearing(&self, key: CarKey, car: &Car, level: i32) -> Option<Entry> {
        let q = self.previous.as_ref()?;
        if !q.committed || q.key != key || q.level != level {
            return None;
        }
        let (s, f) = car.h.sin_cos();
        let half = car.dimensions().length * 0.5;
        let nose = [car.x + f * half, car.y + s * half];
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
                inside = f * dx + s * dy > 0.
                    && (i > 0 || t >= 0.)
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
        let [x, y] = path[0];
        let since = self
            .previous
            .as_ref()
            .filter(|q| q.level == level && (x - q.path[0][0]).hypot(y - q.path[0][1]) < 3.)
            .map_or(tick, |q| q.since);
        let request = Request {
            key,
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
        assert!(s.clearing(key, &c, 0).is_none());
        enter(&mut s, 9.);
        c.x = -half - 0.01;
        assert!(s.clearing(key, &c, 0).is_none());
        for x in [-half + 0.01, 0., 16. - half - 0.01] {
            c.x = x;
            assert!(matches!(s.clearing(key, &c, 0), Some(Entry::Clearing { .. })));
        }
        c.x = 16. - half + 0.01;
        assert!(s.clearing(key, &c, 0).is_none());
        c.x = 7.;
        assert!(s.clearing(CarKey(12), &c, 0).is_none());
        assert!(s.clearing(key, &c, 1).is_none());
        c.y = 3.5;
        assert!(s.clearing(key, &c, 0).is_none());
        c.y = 0.;
        c.h = std::f64::consts::PI;
        assert!(s.clearing(key, &c, 0).is_none());
        c.h = 0.;
        s.begin(false);
        assert!(s.clearing(key, &c, 0).is_none());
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
