//! One admission check for an entire vehicle crossing or joining tram tracks.
//! Geometry is sampled along the existing route. The caller supplies the
//! frozen snapshot query and retains control of signals and physical motion.
use super::{entry::{self, APPROACH}, left_turn::{Course, SharedTurn}};
use crate::{
    network::NetworkError,
    play::Ground,
    routing::Route,
    traffic::{Agent, CarKey, Obstacle, SignalAhead},
};

#[derive(Clone, Copy)]
pub struct Lane {
    pub at: [f64; 2],
    pub tangent: [f64; 2],
}

impl Lane {
    fn over(self, world: &impl Ground, level: i32, width: f64, parallel: bool) -> bool {
        let [fx, fy] = self.tangent;
        let axis = if parallel { [-fy, fx] } else { self.tangent };
        [0., -width * 0.5, width * 0.5].into_iter().any(|side| {
            world.crossing_rail(self.at[0] - side * fy, self.at[1] + side * fx, level, axis)
        })
    }
}

/// Frozen bodies and their corresponding forward paths, seen from
/// the approaching vehicle's deck.
pub struct Trams<'a> {
    pub bodies: &'a [Obstacle],
    pub courses: &'a [Course],
    pub height: Option<f64>,
    pub shared: bool,
}

// Sample the driver's own planned junction connector as well as both
// road legs. Never grow the route or draw a choice for the driver.
pub fn sample(route: &Route, mut d: f64) -> Option<Lane> {
    for (i, leg) in route.legs().iter().enumerate() {
        let base = if i == 0 { route.station() } else { leg.start() };
        let left = (leg.end() - base).max(0.);
        if d <= left {
            let p = leg.path().at(base + d);
            let (s, c) = p.ang.sin_cos();
            return Some(Lane {
                at: [p.x, p.y],
                tangent: [c, s],
            });
        }
        d -= left;
    }
    None
}

#[derive(Clone, Copy, Debug)]
pub struct Crossing {
    // All distances along the lane from the current route cursor.
    pub first: f64,
    pub exit: f64,
    pub nose: f64,
    speed: f64,
    bend_limit: f64,
    length: f64,
    width: f64,
    left_turn: Option<[f64; 2]>,
}

const MAX_SPAN: f64 = 24.;
// The inside-corner check and the extra lookahead serve the same
// turn. On shallow approaches keep measuring along the lane.
const BEND_COS: f64 = 0.86;

pub(super) fn far_side(
    at: &impl Fn(f64) -> Option<Lane>, world: &impl Ground, level: i32,
    start: f64, length: f64, width: f64,
) -> f64 {
    // A refuge between bands must fit this vehicle plus 1.5 m.
    // Check the corners as well as the centre on skew crossings.
    // A short refuge can still be blocked by the back of a queue
    // just entering the next band. Check one vehicle into that
    // entrance, but leave its far exit to the next approach.
    let mut far = start;
    let mut probe = far + 0.5;
    while probe <= far + length + 3.5 && probe <= start + MAX_SPAN - 0.5 {
        let Some(p) = at(probe) else { break };
        if p.over(world, level, width, false) {
            if probe - 0.25 - far >= length + 1.5 {
                far = probe;
                break;
            }
            far = probe + 0.25;
        }
        probe += 0.5;
    }
    far
}

impl Crossing {
    pub fn locate(
        at: &impl Fn(f64) -> Option<Lane>,
        world: &impl Ground,
        level: i32,
        nose: f64,
        speed: f64,
        length: f64,
        width: f64,
    ) -> Option<Self> {
        // Braking distance at 2.5 m/s² plus reaction and steering room.
        let normal = nose + (speed * speed / 5. + speed * 0.5 + 5.).min(60.);
        let mut look = normal;
        let [u, v] = at(0.)?.tangent;
        let mut first = None;
        let mut last = 0.;
        // A turning lane can cross the same fan as the through
        // movement. Bound the search by path length, independent of
        // the change in heading through the switches.
        let mut d = 0.;
        while d <= look + MAX_SPAN + 4. {
            if first.is_none() && d > look || first.is_some() && d > last + 4. {
                break;
            }
            let Some(p) = at(d) else { break };
            // The inside front of the vehicle can swing across a rail
            // before the route reaches it. Check up to one more body.
            if first.is_none() && u * p.tangent[0] + v * p.tangent[1] < BEND_COS {
                look = normal + length;
            }
            if world.crossing_rail(p.at[0], p.at[1], level, p.tangent) {
                // Already committed? Do not stop a driver on the first
                // track just because there is a second one ahead.
                if d < nose - 0.35 {
                    return None;
                }
                if d - *first.get_or_insert(d) > MAX_SPAN {
                    return None;
                }
                last = d;
            }
            d += 1.;
        }
        let start = first?;
        // A connector turning OUT of a shared tram lane changes heading
        // while it is still on the same rail. Its first transverse sample
        // is not a new entry. Hold only if the previous lane actually
        // had a gap outside the rail envelope in which to queue. Every
        // sample before 'start' already failed the transverse test above.
        let mut outside = false;
        for i in 0..start as usize {
            let p = at(i as f64)?;
            let [fx, fy] = p.tangent;
            if !world.crossing_rail(p.at[0], p.at[1], level, [-fy, fx]) {
                outside = true;
                break;
            }
        }
        if !outside {
            return None;
        }
        let mut far = far_side(at, world, level, last + 0.5, length, width);
        // A queue can leave room to get the tail over the rail but
        // force the driver to stop half way around the corner. On a
        // sharp exit, require room for the whole body to line up with
        // the departure lane before the first stopped car.
        let space = length + 1.5;
        if let (Some(a), Some(b)) = (at(far), at(far + space)) {
            let aligned = |p: Lane| {
                p.tangent[0] * b.tangent[0] + p.tangent[1] * b.tangent[1]
            };
            if aligned(a) < std::f64::consts::FRAC_1_SQRT_2 {
                let end = far + space;
                while far < end && at(far).is_some_and(|p| aligned(p) < 0.96) {
                    far = (far + 0.5).min(end);
                }
            }
        }
        let exit = far + space;
        let [fx, fy] = at(0.)?.tangent;
        let left_turn = at(exit).and_then(|p| {
            (fx * p.tangent[1] - fy * p.tangent[0] > 0.5).then_some([fx, fy])
        });
        Some(Self {
            first: start - 0.5,
            exit,
            nose,
            speed,
            bend_limit: Route::TIGHT_TURN,
            length,
            width,
            left_turn,
        })
    }

    pub fn line(self) -> f64 {
        (self.first - self.nose).max(0.)
    }

    // At an oblique crossing the inner bumper corner can reach a rail
    // before the middle of the nose. Only adjust an existing hold. The
    // actual crossing, signal and commitment tests stay on the lane.
    pub fn stop_before(self, at: &impl Fn(f64) -> Option<Lane>, world: &impl Ground, level: i32) -> f64 {
        let line = self.line();
        if line == 0. {
            return 0.;
        }
        for setback in [1.5, 1., 0.5] {
            let Some(p) = at((self.first - setback).max(0.)) else { continue };
            let [fx, fy] = p.tangent;
            for side in [-self.width * 0.5, self.width * 0.5] {
                if world.crossing_rail(p.at[0] - side * fy, p.at[1] + side * fx, level, p.tangent) {
                    // This sample is already inside. Stop at the previous one.
                    return (line - setback - 0.5).max(0.);
                }
            }
        }
        line
    }

    // A long chassis can cut well inside a turn. In that case the
    // distance along its rear-axle path can considerably overstate
    // the space still ahead of the *actual* inner front corner.
    fn turning_room(
        self, at: &impl Fn(f64) -> Option<Lane>, world: &impl Ground,
        level: i32, car: &crate::driving::Car,
    ) -> Option<f64> {
        let p = at(self.first + 0.5)?;
        let (s, c) = car.h.sin_cos();
        if c * p.tangent[0] + s * p.tangent[1] >= BEND_COS { return None; }
        let [x, y] = p.at;
        let track = world.tram_track(x, y, level)?;
        let [u, v] = track.along;
        let across = p.tangent[0] * v - p.tangent[1] * u;
        if across.abs() < 0.5 { return None; }
        let side = track.side + (car.x - x) * v - (car.y - y) * u;
        let parallel = (c * u + s * v).abs();
        let reach = 0.5 * (self.length * (c * v - s * u).abs() + self.width * parallel);
        let room = side.abs() - reach - super::RAIL_MARGIN;
        // The middle of a long vehicle can cross the axis before its
        // rear reference enters the turn. Keep the same request while
        // either end still overhangs the track.
        (side * across < 0. || room <= 0.).then_some(room)
    }

    pub fn red_within(self, line: f64, light: Option<SignalAhead>) -> bool {
        light.is_some_and(|s| s.distance >= line && s.distance + self.nose < self.exit)
    }

    // A turn can join the rail almost parallel to the tram. The lane
    // centre may remain outside the track band while the inside corner
    // crosses it. Look only at an approaching bend, never along miles
    // of adjacent running lanes.
    fn joining(
        a: &Agent, at: &impl Fn(f64) -> Option<Lane>, world: &impl Ground,
        level: i32, nose: f64, length: f64, width: f64,
    ) -> Option<Self> {
        let speed = a.speed();
        let look = nose + (speed * speed / 5. + speed * 0.5 + 5.).min(60.);
        let route = a.route();
        let mut d = 0.;
        let mut turn = None;
        for (i, leg) in route.legs().iter().take(6).enumerate() {
            if d > look + length { break; }
            let start = if i == 0 { route.station() } else { leg.start() };
            let remaining = (leg.end() - start).max(0.);
            if leg.turn().is_some_and(|angle| (0.45..2.4).contains(&angle)) {
                turn = Some((d, d + remaining));
                break;
            }
            d += remaining;
        }
        let (bend, finish) = turn?;
        let over = |p: Lane, parallel| p.over(world, level, width, parallel);
        // Require an actual shared exit and a free approach. Ordinary
        // following on an existing track does not need a new request.
        // The middle of a bend can run closer to the rail than
        // either endpoint. Sample the swept width across the bend.
        if !(0..=4).any(|i| at(bend + (finish - bend) * f64::from(i) / 4.)
            .is_some_and(|p| over(p, true)))
            || over(at(0.)?, true) || over(at(0.)?, false)
        {
            return None;
        }
        let mut d = 0.5;
        while d <= look.min(finish + 0.5) {
            let p = at(d)?;
            if over(p, true) || over(p, false) {
                if d < nose - 0.35 || d + length + 2. < bend { return None; }
                let exit = finish.max(d) + length + 1.5;
                let [fx, fy] = at(0.)?.tangent;
                let out = at(exit)?;
                return Some(Self {
                    first: (d - 0.5).max(0.), exit, nose, speed, length, width,
                    bend_limit: Route::TIGHT_TURN,
                    left_turn: (fx * out.tangent[1] - fy * out.tangent[0] > 0.5).then_some([fx, fy]),
                });
            }
            d += 0.5;
        }
        None
    }

    // Most turns end on a straight lane. A car can already be
    // accelerating out of the bend when its rear reaches the final
    // track. Keep that distinction on long fans of points.
    fn final_straight(self, at: &impl Fn(f64) -> Option<Lane>, shared: bool) -> Option<f64> {
        let [fx, fy] = at(self.exit)?.tangent;
        let [u, v] = at(0.)?.tangent;
        if !shared && self.bend_limit >= Route::TIGHT_TURN && fx * u + fy * v >= BEND_COS { return None; }
        let mut end = self.exit;
        while end - 1. >= self.first {
            let Some(p) = at(end - 1.) else { break };
            if p.tangent[0] * fx + p.tangent[1] * fy < 0.99 { break; }
            end -= 1.;
        }
        Some(end)
    }

    fn clearance_time(self, d: f64, straight: Option<f64>) -> f64 {
        // The queue needs room beyond the last rail. For this tram
        // only the time until our tail clears its own swept path
        // matters. Other branches in the fan can lie well beyond it.
        // d already includes both half-widths. Include the queue's
        // margin up to its exit, never an extra margin past the exit.
        let tail = d + self.length;
        let travel = (self.exit.clamp(tail, tail + 1.5) - self.nose).max(0.);
        let accel = if self.length >= 8. { 0.8 } else { 1.5 };
        let duration = |s: f64, v: f64, cruise: f64| {
            let ramp = (cruise - v) / accel;
            let reach = (v + cruise) * 0.5 * ramp;
            if s < reach {
                ((v * v + 2. * accel * s).sqrt() - v) / accel
            } else {
                ramp + (s - reach) / cruise
            }
        };
        // Use the ordinary tight-turn and moderate-bend limits from
        // Route::lookahead. Allow time to pull away from a standstill.
        let time = if let Some(end) = straight {
            let v = self.speed.min(self.bend_limit);
            let bend = travel.min(end);
            let leaving = (v * v + 2. * accel * bend).sqrt().min(self.bend_limit);
            duration(bend, v, self.bend_limit) + duration(travel - bend, leaving, 7.)
        } else {
            duration(travel, self.speed, self.speed.max(2.4))
        };
        time + 0.45
    }

    // Test the three sections and the actual path of the cab. The rear
    // follows the front by a whole tram length. A stationary train only
    // occupies the sections, with no projected movement.
    pub fn meets_tram(
        self,
        at: &impl Fn(f64) -> Option<Lane>,
        world: &impl Ground,
        level: i32,
        centre: [f64; 2],
        view: Trams<'_>,
    ) -> bool {
        use crate::trams::{HALF, STEP};
        let span = (self.exit - self.first) * 0.5 + HALF + self.width;
        for (n, tram) in view.bodies.chunks_exact(21).enumerate() {
            let mid = tram[10];
            let course = view.courses.get(n);
            let reach = span + course.map_or(0., Course::reach);
            if (mid.x - centre[0]).abs() > reach || (mid.y - centre[1]).abs() > reach {
                continue;
            }
            if view.height.zip(course.and_then(|c| c.height).or(mid.z))
                .is_some_and(|(z, h)| (z - h).abs() > 1.7)
            {
                continue;
            }
            let speed = course.map_or_else(|| mid.vx.hypot(mid.vy), |c| c.speed);
            let dir = at(0.).map_or([0., 0.], |p| p.tangent);
            let straight = self.final_straight(at, view.shared);
            let r = mid.r + self.width * 0.5 + 0.25;
            let mut d = self.first;
            while let Some(p) = at(d) {
                let to_front = (d - self.nose - r).max(0.);
                // The fastest ordinary driver requests 3 m/s². Test
                // earliest entry against the slowest plausible clearance.
                let enters = ((self.speed.powi(2) + 6. * to_front).sqrt() - self.speed) / 3.;
                let clears = self.clearance_time(d, straight).max(enters);
                let meets = |a: [f64; 2], b: [f64; 2], start: f64| {
                    let (u, v) = (b[0] - a[0], b[1] - a[1]);
                    let len2 = u * u + v * v;
                    if len2 < 0.01 { return false; }
                    // Do not block a shared lane for a tram following
                    // the driver along that very lane.
                    if view.shared && u * dir[0] + v * dir[1] > 0.8 * len2.sqrt() { return false; }
                    let (dx, dy) = (p.at[0] - a[0], p.at[1] - a[1]);
                    // Solve for the whole interval inside the swept
                    // width. Clamping to a segment endpoint and then
                    // adding the radius overestimates the conflict.
                    let len = len2.sqrt();
                    let side = (dy * u - dx * v) / len;
                    if side.abs() > r { return false; }
                    let along = (dx * u + dy * v) / len;
                    let reach = (r * r - side * side).sqrt();
                    let lo = (along - reach).max(0.);
                    let hi = (along + reach).min(len);
                    lo <= hi && (speed < 0.45 || (start + lo <= speed * clears
                        && start + hi + 2. * HALF >= speed * enters))
                };
                let here = tram.chunks_exact(7).enumerate().any(|(i, section)| {
                    let (a, b) = (section[0], section[6]);
                    meets([a.x, a.y], [b.x, b.y], i as f64 * STEP - 2. * HALF + a.r)
                });
                let coming = || speed >= 0.45 && course.is_some_and(|c| {
                    c.points().windows(2).enumerate().any(|(i, q)| {
                        let s = i as f64 * Course::STEP;
                        s <= speed * clears + r && meets(q[0], q[1], s)
                    })
                });
                if (here || coming()) && (view.shared || p.over(world, level, self.width, false)
                    || p.over(world, level, self.width, true))
                {
                    return true;
                }
                if d >= self.exit { break; }
                d = (d + 0.75).min(self.exit);
            }
        }
        false
    }
    fn zone(self) -> entry::Exit {
        entry::Exit {
            first: self.first, exit: self.exit, width: self.width, left_turn: self.left_turn,
        }
    }

    fn approach(self, here: Lane) -> entry::Approach {
        entry::Approach { tangent: here.tangent, nose: self.nose, speed: self.speed }
    }

    pub fn contains(
        self,
        at: &impl Fn(f64) -> Option<Lane>,
        own: CarKey,
        world: &impl Ground,
        level: i32,
        o: Obstacle,
    ) -> bool {
        let Some(here) = at(0.) else { return false };
        self.zone().conflict(&|d| at(d).map(|p| p.at), own, world, level, self.approach(here), o).is_some()
    }
}

#[cfg(test)]
#[test]
fn a_tight_turn_needs_time_to_clear_the_last_rail() {
    let gate = Crossing {
        first: 5., exit: 18.5, nose: 2.5, speed: 5.4,
        bend_limit: Route::TIGHT_TURN, length: 5., width: 2., left_turn: None,
    };
    let tight = Crossing { bend_limit: 2.7, ..gate };
    // At 12 m the tail clears after 16 m of progress. The first
    // 10 m are on the bend and the last 6 m are under acceleration.
    let time = tight.clearance_time(12., Some(10.));
    assert!(time > gate.clearance_time(12., Some(10.)) + 1.4);
    assert!(time < 16. / 2.7 + 0.45);
    assert!((tight.clearance_time(12., Some(18.)) - (16. / 2.7 + 0.45)).abs() < 1e-8);
}

/// Test a proposed starting pose before it acquires a city identity.
/// A new driver cannot give way at a crossing already under the car,
/// or closer than the normal approach's braking distance. Along a shared
/// lane also check the current tram bodies and their forecast paths.
pub fn can_start(
    route: &Route,
    kind: &str,
    world: &impl Ground,
    bodies: &[Obstacle],
    courses: &[Course],
) -> Result<bool, NetworkError> {
    let edge = route.head();
    let level = crate::network::level_on_lane(edge, route.station()).unwrap_or(0);
    let [length, width] = crate::traffic::spawn_dimensions(kind)?;
    let speed = edge.speed() * 0.6;
    let half = length * 0.5;
    // Admission may place a heavy body ahead of the rear cursor and
    // already turned on its axle chord across a short connector.
    let (start, offset) = crate::traffic::controller::spawn_alignment(route, kind);
    let rear = offset - half;
    let nose = offset + half;
    let (s, c) = start.ang.sin_cos();
    let body = |d: f64| Lane {
        at: [start.x + c * d, start.y + s * d],
        tangent: [c, s],
    };
    let at = |d: f64| {
        if d <= 0. {
            return body(d);
        }
        let p = route.lookahead(d).p;
        let (s, c) = p.ang.sin_cos();
        Lane {
            at: [p.x, p.y],
            tangent: [c, s],
        }
    };
    let end = nose + (speed * speed / 5. + speed * 0.5 + 1.5).min(60.);
    let mut shared = false;
    let mut d = rear;
    loop {
        // At a bend check both the nose sticking out on the tangent
        // and the actual connector chosen by the road controller.
        let p = at(d);
        if p.over(world, level, width, false)
            || (d > 0. && d <= nose && body(d).over(world, level, width, false))
        {
            return Ok(false);
        }
        if !bodies.is_empty() && !shared {
            shared = p.over(world, level, width, true)
                || (d > 0. && d <= nose && body(d).over(world, level, width, true));
        }
        if d >= end {
            break;
        }
        let boundary = if d < 0. {
            0.
        } else if d < nose {
            nose
        } else {
            end
        };
        d = (d + 0.75).min(boundary);
    }
    if !shared {
        return Ok(true);
    }
    let gate = Crossing {
        first: rear,
        exit: end,
        left_turn: None,
        speed,
        length,
        width,
        nose,
        bend_limit: route
            .lookahead(end)
            .limit
            .clamp(Route::MIN_TURN, Route::TIGHT_TURN),
    };
    // A car already driving on the rails can rely on a following tram
    // to maintain separation. A new one must leave it room to brake.
    let view = Trams {
        bodies,
        courses,
        height: (level == 0 && world.ready(start.x, start.y)).then(|| world.height(start.x, start.y)),
        shared: false,
    };
    let centre = [start.x, start.y];
    // The front corner can extend beyond the start of the bend.
    // Test the initial rigid body as well as the planned movement.
    let initial = Crossing { exit: nose, ..gate };
    Ok(!initial.meets_tram(&|d| Some(body(d)), world, level, centre, Trams { ..view })
        && !gate.meets_tram(&|d| Some(at(d)), world, level, centre, view))
}

pub fn wait_at(
    agent: &Agent,
    light: Option<SignalAhead>,
    world: &impl Ground,
    trams: &[Obstacle],
    courses: &[Course],
    visit: impl FnOnce([f64; 2], f64, &mut dyn FnMut(Obstacle)) -> Result<(), NetworkError>,
) -> Result<Option<entry::Entry>, NetworkError> {
    let v = agent.vehicle();
    let c = &v.car;
    let shape = c.dimensions();
    let level = v.support.level.or(v.support.road_level).unwrap_or(0);
    let at = |d| sample(agent.route(), d);
    let Some(here) = at(0.) else { return Ok(None) };
    let along = (c.x - here.at[0]) * here.tangent[0] + (c.y - here.at[1]) * here.tangent[1];
    let nose = (shape.length * 0.5 + along).max(0.);
    if nose > shape.length + 2. {
        return Ok(None);
    }
    let point = |d| at(d).map(|p| p.at);
    let mut corner = None;
    let (mut gate, line, shared) = if let Some(gate) =
        Crossing::locate(&at, world, level, nose, agent.speed(), shape.length, shape.width)
    {
        let stop = gate.stop_before(&at, world, level);
        corner = gate.turning_room(&at, world, level, c);
        // Keep this projection local to the turn.
        let line = corner.unwrap_or(stop).clamp((stop - shape.length).max(0.), stop);
        (gate, line, false)
    } else if let Some(turn) = SharedTurn::approach(agent, world) {
        if turn.clearing {
            return Ok(turn.zone.request(&point, turn.line, level, true));
        }
        let gate = Crossing {
            first: turn.zone.first, exit: turn.zone.exit, left_turn: turn.zone.left_turn,
            speed: agent.speed(), length: shape.length, width: shape.width, nose,
            bend_limit: Route::TIGHT_TURN,
        };
        (gate, turn.line, true)
    } else if let Some(gate) = Crossing::joining(agent, &at, world, level, nose, shape.length, shape.width) {
        (gate, gate.line(), false)
    } else {
        return Ok(None);
    };
    let zone = gate.zone();
    if gate.red_within(line, light) {
        return Ok(Some(entry::Entry::Occupied(line)));
    }
    let Some(centre) = point((zone.first + zone.exit) * 0.5) else {
        return Ok(None);
    };
    let radius = (zone.exit - zone.first) * 0.5 + 3. + APPROACH;
    let mut stop = None::<f64>;
    visit(centre, radius, &mut |o| {
        if stop == Some(0.) || !zone.nearby(centre, o) { return; }
        if let Some(d) = zone.conflict(&point, CarKey(v.id().encoded()), world, level, gate.approach(here), o) {
            // A side road can meet the through lane a few metres
            // before the rail. Leave that lane clear too.
            let gap = (d - nose).max(0.).min(line);
            stop = Some(stop.map_or(gap, |s| s.min(gap)));
        }
    })?;
    let queued = stop.is_some();
    let line = stop.unwrap_or(line);
    if (!queued || shared) && !trams.is_empty() {
        // A tight connector can keep the rear in the tram's path
        // longer than a nominal 4.5 m/s crossing would suggest.
        // Include the driver's actual speed policy on that bend. In
        // particular a scheduled bus takes a 4.5 m/s turn at 4.05.
        let limit = agent.route().lookahead(gate.exit).limit;
        gate.bend_limit = (limit.max(Route::MIN_TURN) * agent.cruise().min(1.))
            .min(Route::TIGHT_TURN);
    }
    // Include the bend before the first track in an entry request.
    // Two left turns may need each other's approach as their exit.
    let mut request = zone;
    if corner.is_some() {
        request.first = (zone.first - entry::NEAR_LANE).max(0.);
    }
    // A driver already granted this crossing can pass the last safe
    // braking point with the front corner while the lane is still clear.
    // Avoid a new forecast stop on the rail itself. Keep all actual
    // bodies, occupied exits and red lights in force.
    let entered = gate.speed > 0.3
        && corner.is_some_and(|gap| gap < gate.speed * gate.speed / 9.)
        && point(request.first).is_some_and(|p| agent.committed_to_crossing(level, p));
    let courses = if entered { &[][..] } else { courses };
    let tram = (!queued || shared) && gate.meets_tram(&at, world, level, centre, Trams {
        bodies: trams, courses, height: v.support.height, shared,
    });
    if queued || tram {
        if shared {
            // An oncoming train needs room for the end of its first
            // section to swing across the shared approach.
            let line = if tram { (gate.line() - shape.length).max(0.) } else { line };
            return Ok(Some(entry::Entry::Occupied(line)));
        }
        return Ok(Some(entry::Entry::occupied(line, c, world, level, trams)));
    }
    Ok(request.request(&point, line, level, false))
}
