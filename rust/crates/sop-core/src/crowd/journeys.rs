//! Short resident-graph trips for ambient pedestrians. No route holds tile ownership.
mod kerb;
use super::*;
type Point = [f64; 2];
fn dist(a: Point, b: Point) -> f64 {
    distance(a[0] - b[0], a[1] - b[1])
}
fn mix(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
// The whole walk to a refuge has to fit beside the queue. Someone
// already inside the personal space of a neighbour can still move away.
fn encroaches(a: Point, end: Point, neighbour: Point) -> bool {
    let (x, y) = (end[0] - a[0], end[1] - a[1]);
    let along = (neighbour[0] - a[0]) * x + (neighbour[1] - a[1]) * y;
    along > 0. && dist(neighbour, mix(a, end, (along / (x * x + y * y)).min(1.))) < 0.6
}
fn ground(e: &WalkEdge) -> bool {
    !e.raw().bridge && !e.raw().tunnel && e.raw().level.unwrap_or(0) == 0
}
fn foot(e: &WalkEdge) -> bool {
    ground(e) && e.side() == 0. && matches!(e.raw().hw.as_str(), "footway" | "pedestrian" | "path")
}
#[derive(Clone, Debug, Default)]
pub(super) struct Journey {
    pub goal: Option<Point>,
    expires: f64,
    retry: f64,
    pub(super) gate: f64,
    pub(super) traffic: f64,
    pub(super) wait: kerb::Wait,
    leg: Option<Leg>,
    /// Remaining avoidance updates to keep a two-way footway lane.
    pub(super) passing: u8,
    /// Direction of an unfinished side step between two stationary trams.
    pub(super) rail_exit: [i8;2],
    /// Normal of the crossing already in progress, independent of
    /// the order in which the map recorded each track.
    pub(super) across: [i8; 2],
    /// Sideways travel past other walkers during this crossing.
    pub(super) sidestep_cm: u8,
}
impl Journey {
    pub(super) fn crossing(&self) -> bool { self.leg.is_some_and(|leg| leg.crossing) }
}
#[derive(Clone, Copy, Debug)]
struct Leg {
    via: Option<Point>,
    end: Point,
    edge: u64,
    station: f64,
    forward: bool,
    blocked: f64,
    crossing: bool,
}
pub(super) struct Destinations {
    points: [Point; 96],
    count: usize,
    pub(super) enabled: bool,
}
impl Default for Destinations {
    fn default() -> Self {
        Self {
            points: [[0.; 2]; 96],
            count: 0,
            enabled: false,
        }
    }
}

impl Crowd {
    pub fn set_destinations(&mut self, center: Point, points: impl Iterator<Item = Point>) {
        let d = &mut self.destinations;
        d.enabled = true;
        d.count = 0;
        for pt in points.filter(|&pt| dist(pt, center) < 450.) {
            if d.points[..d.count].iter().any(|&a| dist(a, pt) < 12.) {
                continue;
            }
            d.points[d.count] = pt;
            d.count += 1;
            if d.count == d.points.len() {
                break;
            }
        }
    }

    // A* over at most 48 junctions. Keep only the first turn and replan as
    // tiles stream in. An unreachable target can still bias a useful prefix.
    pub(super) fn route_choice(
        &self,
        graph: &WalkGraph,
        q: &Queries<'_>,
        start: &str,
        goal: Point,
    ) -> Option<usize> {
        #[derive(Clone, Copy)]
        struct Node<'a> {
            id: &'a str,
            g: f64,
            h: f64,
            first: usize,
            closed: bool,
        }
        let mut nodes = [Node {
            id: start,
            g: 0.,
            h: 0.,
            first: 0,
            closed: false,
        }; 48];
        let mut n = 1;
        let mut best = None;
        let mut closest = f64::INFINITY;
        while q.left.get() > 20000 {
            let Some(i) = (0..n)
                .filter(|&i| !nodes[i].closed)
                .min_by(|&a, &b| (nodes[a].g + nodes[a].h).total_cmp(&(nodes[b].g + nodes[b].h)))
            else {
                break;
            };
            let cur = nodes[i];
            nodes[i].closed = true;
            if i != 0 && cur.h < closest {
                best = Some(cur.first);
                closest = cur.h;
                if closest < 6. {
                    break;
                }
            }
            if n == nodes.len() {
                continue;
            }
            for (j, (e, f)) in graph.adjacent(cur.id).iter().enumerate() {
                if q.left.get() <= 20000 || !q.charge() {
                    return best;
                }
                let first = if i == 0 {
                    let Some(k) = self
                        .turn_opts
                        .iter()
                        .position(|&(idx, w)| idx as usize == j && w > 0.)
                    else {
                        continue;
                    };
                    k
                } else {
                    cur.first
                };
                if self
                    .sides
                    .get(&e.serial().0)
                    .is_some_and(|s| s.inside > 0.3)
                {
                    continue;
                }
                let id = if *f { &e.raw().v } else { &e.raw().u };
                let k = nodes[..n].iter().position(|a| a.id == id).unwrap_or(n);
                let g = cur.g + e.path().length();
                if k < n && nodes[k].g <= g {
                    continue;
                }
                let end = e.path().at(if *f { e.path().length() } else { 0. });
                nodes[k] = Node {
                    id,
                    g,
                    h: dist([end.x, end.y], goal),
                    first,
                    closed: false,
                };
                if k == n {
                    n += 1;
                    if n == nodes.len() {
                        break;
                    }
                }
            }
        }
        best
    }

    pub(super) fn single_file(&mut self, q: &Queries<'_>, p: &mut Person) -> bool {
        if !foot(&p.edge)
            || p.edge.raw().width >= 1.2
            || p.station
                != if p.forward {
                    0.
                } else {
                    p.edge.path().length()
                }
        {
            p.journey.gate = 0.;
            return false;
        }
        if p.journey.gate == 0. {
            p.journey.gate = self.clock
        }
        if p.journey.traffic > self.clock {
            return true;
        }
        for actor in &self.people {
            if !q.charge() {
                break;
            }
            let o = &actor.data;
            if o.state != State::Walk || o.forward == p.forward || !Arc::ptr_eq(&p.edge, &o.edge) {
                continue;
            }
            let inside = o.station
                != if o.forward {
                    0.
                } else {
                    o.edge.path().length()
                };
            if inside
                || (o.journey.gate > 0. && (o.journey.gate, o.serial) < (p.journey.gate, p.serial))
            {
                p.journey.traffic = self.clock + 0.35;
                self.walking.narrow_waits += 1;
                return true;
            }
        }
        false
    }

    // Leave the mouth of a single-file path free for the exiting walker.
    // Back up into the approach if neither shoulder has space.
    pub(super) fn make_room(&self, q: &Queries<'_>, p: &mut Person, dt: f64) {
        let at = p.edge.path().at(p.station);
        let dir = if p.forward { 1. } else { -1. };
        let (s, c) = at.ang.sin_cos();
        let a = [p.x, p.y];
        if dist(a, [at.x, at.y]) >= 1.1 {
            return;
        }
        for side in [1., -1., 0.] {
            let back = if side == 0. { 1.25 } else { 0.45 };
            let b = [
                at.x + dir * (s * side - c * back),
                at.y - dir * (c * side + s * back),
            ];
            if (1..=5).any(|i| {
                let [x, y] = mix(a, b, i as f64 / 5.);
                q.blocked(x, y, 0.) || q.road(x, y) == Some(true)
            }) || !gap(q, p, a, b, false)
            {
                continue;
            }
            let d = dist(a, b);
            if d > 0.01 {
                [p.x, p.y] = mix(a, b, (dt / d).min(1.));
                p.pace = 1.;
            }
            break;
        }
    }

    pub(super) fn yield_to_traffic(&mut self, q: &Queries<'_>, p: &mut Person) -> bool {
        if p.journey.traffic > self.clock {
            return true;
        }
        let e = &p.edge;
        let s = e.path().length().min(7.);
        let at = |d| {
            let a = e
                .path()
                .at(if p.forward { d } else { e.path().length() - d });
            [a.x, a.y]
        };
        if !(1..=5).any(|i| {
            let [x, y] = at(s * i as f64 / 5.);
            q.road(x, y) == Some(true)
        }) {
            return false;
        }
        if !gap(q, p, at(0.), at(s), true) {
            self.walking.traffic_waits += 1;
            p.journey.traffic = self.clock + 0.25;
            return true;
        }
        false
    }

    fn destination(&self, q: &Queries<'_>, p: &Person, seed: usize) -> Option<Point> {
        let here = [p.x, p.y];
        let d = &self.destinations;
        for i in 0..d.count {
            if !q.charge() {
                return None;
            }
            let pt = d.points[(seed + i) % d.count];
            if (24. ..160.).contains(&dist(pt, here)) {
                return Some(pt);
            }
        }
        // Public squares and access paths also work away from shops.
        for i in 0..24.min(self.indexed.len()) {
            if !q.charge() {
                break;
            }
            let e = &self.indexed[(seed + i * 17) % self.indexed.len()];
            if !foot(e) {
                continue;
            }
            let pt = e.path().at(e.path().length());
            if (24. ..150.).contains(&dist([pt.x, pt.y], here)) {
                return Some([pt.x, pt.y]);
            }
        }
        None
    }

    pub(super) fn local_step(&mut self, q: &Queries<'_>, p: &mut Person, dt: f64) -> bool {
        if !self.destinations.enabled {
            return false;
        }
        if let Some(leg) = p.journey.leg {
            return self.advance_leg(q, p, leg, dt);
        }
        if p.journey.goal.is_some_and(|g| dist([p.x, p.y], g) < 6.) {
            self.walking.arrivals += 1;
            p.journey.goal = None;
            p.journey.expires = self.clock + 6.;
            p.pause = 1.5 + (p.serial % 5) as f64;
            p.pace = 0.;
            return true;
        }
        let seed = (p.serial.wrapping_mul(2654435761) as usize) ^ (self.clock as usize * 7919);
        if p.journey.expires == 0. {
            p.journey.expires = self.clock + (seed % 500) as f64 * 0.01;
            p.journey.retry = p.journey.expires;
        }
        if q.left.get() < 20000 {
            return false;
        }
        if self.clock >= p.journey.expires {
            p.journey.goal = self.destination(q, p, seed);
            if p.journey.goal.is_some() {
                self.walking.goals += 1;
                p.journey.expires = self.clock + 125.
            } else {
                p.journey.expires = self.clock + 12.
            }
        }
        if !ground(&p.edge)
            || p.edge.raw().hw == "steps"
            || p.station <= 0.
            || p.station >= p.edge.path().length()
            || self.clock < p.journey.retry && p.stuck < 0.3
        {
            return false;
        }
        let mut leg = None;
        if p.stuck >= 0.3 && p.stuck < 0.3 + dt {
            let end = self.spot(q, &mut p.clone(), 3.5);
            let dest = [end.0, end.1];
            let station = clamp(
                p.station + if p.forward { 3.5 } else { -3.5 },
                0.,
                p.edge.path().length(),
            );
            for offset in [1.2, -1.2, 2., -2.] {
                let via = [
                    (p.x + end.0) * 0.5 - p.heading.sin() * offset,
                    (p.y + end.1) * 0.5 + p.heading.cos() * offset,
                ];
                if clear(q, [p.x, p.y], via) == Some(false)
                    && clear(q, via, dest) == Some(false)
                    && gap(q, p, [p.x, p.y], via, false)
                    && gap(q, p, via, dest, false)
                {
                    leg = Some(Leg {
                        via: Some(via),
                        end: dest,
                        edge: p.edge.serial().0,
                        station,
                        forward: p.forward,
                        blocked: 0.,
                        crossing: false,
                    });
                    self.walking.detours += 1;
                    break;
                }
            }
        } else if self.clock >= p.journey.retry && p.stuck == 0. {
            p.journey.retry = self.clock + 6. + (seed % 9) as f64;
            if let Some(goal) = p.journey.goal {
                leg = self.shortcut(q, p, goal, seed);
            }
        }
        leg.is_some_and(|l| self.advance_leg(q, p, l, dt))
    }

    fn shortcut(&mut self, q: &Queries<'_>, p: &Person, goal: Point, seed: usize) -> Option<Leg> {
        let a = [p.x, p.y];
        let length = dist(a, goal);
        let target = mix(a, goal, (10. / length).min(1.));
        let cx = (target[0] / 16.).floor() as i32;
        let cy = (target[1] / 16.).floor() as i32;
        let mut best = None;
        let mut score = 0.48;
        let mut remaining = 96;
        'search: for i in -1..=1 {
            for j in -1..=1 {
                for s in self.segments_in_cell([cx + i, cy + j]) {
                    if remaining == 0 || !q.charge() {
                        break 'search;
                    }
                    remaining -= 1;
                    if !foot(s.edge) || Arc::ptr_eq(s.edge, &p.edge) {
                        continue;
                    }
                    let u = s.b[0] - s.a[0];
                    let v = s.b[1] - s.a[1];
                    let t = clamp(
                        ((target[0] - s.a[0]) * u + (target[1] - s.a[1]) * v)
                            / (u * u + v * v).max(0.001),
                        0.,
                        1.,
                    );
                    let end = mix(s.a, s.b, t);
                    let d = dist(a, end);
                    if !(3. ..13.).contains(&d) {
                        continue;
                    }
                    let alignment =
                        ((end[0] - a[0]) * p.heading.cos() + (end[1] - a[1]) * p.heading.sin()) / d;
                    let gain = (length - dist(end, goal)) / d;
                    if alignment < -0.3 || alignment > 0.96 || gain < 0.6 {
                        continue;
                    }
                    let rank = gain - dist(end, target) * 0.035;
                    if rank > score {
                        score = rank;
                        best = Some(Leg {
                            via: None,
                            end,
                            edge: s.edge.serial().0,
                            station: s.start + t * distance(u, v),
                            forward: (goal[0] - end[0]) * u + (goal[1] - end[1]) * v >= 0.,
                            blocked: 0.,
                            crossing: false,
                        });
                    }
                }
            }
        }
        // A residential street often represents both pavements on one
        // centreline. Cross diagonally only when the goal is on the far side.
        if seed % 4 == 0
            && p.edge.side() > 0.
            && matches!(
                p.edge.raw().hw.as_str(),
                "residential" | "living_street" | "service" | "unclassified"
            )
            && p.station.min(p.edge.path().length() - p.station) > 10.
        {
            let station = p.station + if p.forward { 2. } else { -2. };
            let mut other = p.clone();
            other.side = -p.side;
            other.dodge = 0.;
            let (x, y, _) = self.spot(q, &mut other, 2.);
            let end = [x, y];
            let angle = p.edge.path().at(station).ang;
            let beyond = ((goal[0] - x) * angle.sin() - (goal[1] - y) * angle.cos()) * other.side;
            if other.side != p.side
                && beyond > 0.
                && dist(a, end) <= 13.
                && length - dist(end, goal) > 3.
                && clear(q, a, end) == Some(true)
            {
                best = Some(Leg {
                    via: None,
                    end,
                    edge: p.edge.serial().0,
                    station,
                    forward: p.forward,
                    blocked: 0.,
                    crossing: false,
                });
            }
        }
        let mut leg = best?;
        let road = clear(q, a, leg.end)?;
        if road
            && (seed % 4 != 0
                || q.env
                    .signals()
                    .is_none_or(|(s, _)| s.near_walk_head(mix(a, leg.end, 0.5), 20.)))
        {
            return None;
        }
        if !gap(q, p, a, leg.end, road) {
            return None;
        }
        if road {
            leg.crossing = true;
            self.walking.midblock += 1
        } else {
            self.walking.shortcuts += 1
        }
        Some(leg)
    }

    pub(super) fn local_crowding(&self, q: &Queries<'_>, p: &Person, a: Point, next: Point) -> Option<bool> {
        // One walking step or a kerb retreat of at most 4.5 m.
        // The middle cell and its neighbours cover 2.25 + 0.6 m.
        let mid = mix(a, next, 0.5);
        let mut busy = false;
        for i in -1..=1 {
            for j in -1..=1 {
                let mut n = self.heads[bucket_cell(
                    (mid[0] / 3.).floor() as i32 + i,
                    (mid[1] / 3.).floor() as i32 + j,
                )];
                while n >= 0 {
                    if !q.charge() {
                        return None;
                    }
                    let o = &self.people[n as usize].data;
                    n = self.links[n as usize];
                    let pos = [o.x, o.y];
                    if o.serial != p.serial && encroaches(a, next, pos) {
                        busy = true
                    }
                }
            }
        }
        Some(busy)
    }

    fn advance_leg(&mut self, q: &Queries<'_>, p: &mut Person, mut leg: Leg, dt: f64) -> bool {
        p.journey.leg = None;
        let Ok(idx) = self
            .indexed
            .binary_search_by_key(&leg.edge, |e| e.serial().0)
        else {
            return false;
        };
        let end = leg.via.unwrap_or(leg.end);
        let a = [p.x, p.y];
        let d = dist(a, end);
        let step = d.min(dt * p.speed);
        let next = mix(a, end, step / d.max(0.00001));
        if q.blocked(next[0], next[1], 0.) {
            return false;
        }
        let Some(busy) = self.local_crowding(q, p, a, next) else { return false };
        // A vehicle can arrive during the walk to the kerb. Recheck there,
        // before committing the first step onto the road.
        let entering = leg.crossing
            && q.road(a[0], a[1]) == Some(false)
            && q.road(next[0], next[1]) == Some(true);
        if busy || !gap(q, p, a, if entering { end } else { next }, entering) {
            leg.blocked += dt;
            if leg.blocked > 1.5 {
                return false;
            }
            p.pace = 0.;
        } else {
            leg.blocked = 0.;
            p.x = next[0];
            p.y = next[1];
            p.stuck = 0.;
            p.pace = step / dt.max(0.00001);
            let delta = (end[1] - a[1]).atan2(end[0] - a[0]) - p.heading;
            p.heading += clamp(delta.sin().atan2(delta.cos()), -5. * dt, 5. * dt);
            if d <= step {
                if leg.via.take().is_none() {
                    if leg.crossing {
                        self.walking.midblock_completed += 1;
                    }
                    if leg.edge == p.edge.serial().0 && p.edge.side() > 0. {
                        let at = p.edge.path().at(leg.station);
                        p.side =
                            ((p.x - at.x) * at.ang.sin() - (p.y - at.y) * at.ang.cos()).signum();
                    }
                    p.enter_edge(self.indexed[idx].clone(), leg.forward);
                    p.station = leg.station;
                    p.cap = f64::INFINITY;
                    return true;
                }
            }
        }
        p.journey.leg = Some(leg);
        true
    }
}

// Unknown road coverage cannot certify a shortcut. Both ends must be pavement.
fn clear(q: &Queries<'_>, a: Point, b: Point) -> Option<bool> {
    let d = dist(a, b);
    let n = (d / 0.25).ceil().max(1.) as usize;
    let mut road = 0;
    for i in 0..=n {
        let [x, y] = mix(a, b, i as f64 / n as f64);
        if q.blocked(x, y, 0.) {
            return None;
        }
        if q.road(x, y)? {
            if i == 0 || i == n || road >= 32 {
                return None;
            }
            road += 1;
        }
    }
    Some(road > 0)
}

// Closest approach of the walker and each vehicle over the crossing interval.
pub(super) fn gap(q: &Queries<'_>, p: &Person, a: Point, b: Point, traffic: bool) -> bool {
    let t = (dist(a, b) / p.speed.max(0.6)).max(0.05);
    let mid = mix(a, b, 0.5);
    let mut free = true;
    if !q.charge() {
        return false;
    }
    if let Err(e) = q.env.obstacles(
        mid[0],
        mid[1],
        if traffic { 32. } else { dist(a, b) * 0.5 + 4. },
        &mut |o| {
            if !q.charge()
                || o.height
                    .zip(p.support.height)
                    .is_some_and(|(z, h)| (z - h).abs() > 3.)
            {
                return;
            }
            let x = o.x - a[0];
            let y = o.y - a[1];
            let u = o.vx - (b[0] - a[0]) / t;
            let v = o.vy - (b[1] - a[1]) / t;
            let time = clamp(-(x * u + y * v) / (u * u + v * v).max(0.001), 0., t);
            let margin = if traffic && distance(o.vx, o.vy) > 0.5 {
                1.8
            } else {
                0.38
            };
            if distance(x + u * time, y + v * time) < o.radius + margin {
                free = false
            }
        },
    ) {
        q.fault.set(Some(e));
        return false;
    }
    free
}
