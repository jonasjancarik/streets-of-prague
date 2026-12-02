//! Source trams.ts/ride.ts for one explicitly selected real service. No rigid solver.
use crate::{
    clock::Clock,
    network::{GraphBudget, GraphMemory, NetworkError, Point},
    timetables::{TramScheduleClock, TramTimetable},
    traffic::{CarKey, CarMode, Obstacle, ObstacleKind},
};
pub mod board;
use std::{mem::size_of, sync::Arc};
pub const SECTION: f64 = 10.2;
pub const STEP: f64 = SECTION + 0.25;
pub const HALF: f64 = STEP + SECTION / 2.;
const BOGIE: f64 = SECTION / 2. - 1.6;
pub const MAX_TRAMS: usize = 12;
pub const MAX_SHOVE: usize = 64;
const CELLS: usize = MAX_TRAMS * 3;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    T15,
    T3,
    T14,
    Kt8,
    T52,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::T15 => "15T",
            Self::T3 => "T3",
            Self::T14 => "14T",
            Self::Kt8 => "KT8",
            Self::T52 => "52T",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct TramId(pub u64);
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Part {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
}
#[derive(Debug)]
pub struct Halt {
    pub station: f64,
    pub name: String,
    pub platform: Option<String>,
    pub dwell: f64,
    pub to: Option<f64>,
}
pub struct Line {
    pub reference: String,
    pub colour: Option<String>,
    pub from: String,
    pub to: String,
    pub points: Vec<Point>,
    pub stations: Vec<f64>,
    pub angles: Vec<f64>,
    pub length: f64,
    pub halts: Vec<Halt>,
    pub limits: Vec<(f64, f64)>,
    pub ends: [f64; 2],
    pub timetable: TramTimetable,
    _memory: GraphMemory,
}
impl Line {
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        budget: &GraphBudget,
        reference: String,
        colour: Option<String>,
        from: String,
        to: String,
        points: Vec<Point>,
        stops: Vec<(f64, String, Option<String>)>,
        turns: Vec<(f64, f64, String)>,
        limits: Vec<(f64, f64)>,
        ends: [f64; 2],
        timetable: TramTimetable,
    ) -> Result<Self, NetworkError> {
        if points.len() < 2
            || points.len() > 16384
            || stops.len() + turns.len() > 2048
            || limits.is_empty()
            || limits.len() > 16384
            || points
                .iter()
                .flatten()
                .chain(ends.iter())
                .any(|x| !x.is_finite() || x.abs() > 1e7)
            || [&reference, &from, &to]
                .into_iter()
                .chain(colour.iter())
                .any(|s| s.len() > 4096)
        {
            return Err(NetworkError::Invalid("tram source line"));
        }
        let bytes = size_of::<Self>()
            + points.capacity() * 16
            + points.len() * 16
            + (stops.capacity() + turns.capacity()) * 256
            + limits.capacity() * 16
            + reference.capacity()
            + from.capacity()
            + to.capacity()
            + colour.as_ref().map_or(0, String::capacity)
            + stops
                .iter()
                .map(|(_, n, p)| n.capacity() + p.as_ref().map_or(0, String::capacity))
                .sum::<usize>()
            + turns.iter().map(|(_, _, n)| n.capacity()).sum::<usize>();
        let memory = budget.reserve_memory(bytes)?;
        let mut stations = Vec::with_capacity(points.len());
        let mut angles = Vec::with_capacity(points.len());
        stations.push(0.);
        angles.push(0.);
        for p in points.windows(2) {
            stations.push(stations.last().unwrap() + (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]));
            angles.push((p[1][1] - p[0][1]).atan2(p[1][0] - p[0][0]));
        }
        let length = *stations.last().unwrap();
        if !length.is_finite() || length <= 0. {
            return Err(NetworkError::Invalid("tram source path length"));
        }
        let wrap = |s: f64| ((s % length) + length) % length;
        if stops.iter().any(|(s, n, p)| {
            !s.is_finite() || n.len() > 4096 || p.as_ref().is_some_and(|p| p.len() > 4096)
        }) || turns
            .iter()
            .any(|(s, t, n)| !s.is_finite() || !t.is_finite() || n.len() > 4096)
            || limits.iter().enumerate().any(|(i, (s, v))| {
                !s.is_finite() || !v.is_finite() || *v < 0. || i > 0 && *s < limits[i - 1].0
            })
        {
            return Err(NetworkError::Invalid("tram source halts/limits"));
        }
        let mut halts: Vec<Halt> = Vec::with_capacity(stops.len() + turns.len());
        for (s, name, platform) in stops {
            if turns.iter().any(|(at, _, _)| wrap(at - s) < 40.)
                || halts.last().is_some_and(|h| s - h.station < 20.)
            {
                continue;
            }
            halts.push(Halt {
                station: s,
                name,
                platform,
                dwell: 18.,
                to: None,
            });
        }
        halts.extend(turns.into_iter().map(|(station, to, name)| Halt {
            station,
            to: Some(to),
            name,
            platform: None,
            dwell: 40.,
        }));
        halts.sort_by(|a, b| a.station.total_cmp(&b.station));
        if halts.is_empty() {
            return Err(NetworkError::Invalid("tram service has no real halts"));
        }
        let line = Self {
            reference,
            colour,
            from,
            to,
            points,
            stations,
            angles,
            length,
            halts,
            limits: limits.into_iter().map(|(s, v)| (s, v / 3.6)).collect(),
            ends,
            timetable,
            _memory: memory,
        };
        for kind in [
            crate::clock::TimetableKind::Weekday,
            crate::clock::TimetableKind::Saturday,
            crate::clock::TimetableKind::Sunday,
        ] {
            if let Some(row) = &line.timetable.per_hour {
                for &n in row.row(kind) {
                    if n > 0.
                        && (line.length * n / (5.5 * 3600.)).round().max(1.) > MAX_TRAMS as f64
                    {
                        return Err(NetworkError::Limit("tram complete timetable population"));
                    }
                }
            }
        }
        Ok(line)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.points.capacity() * size_of::<Point>()
            + (self.stations.capacity() + self.angles.capacity()) * 8
            + self.limits.capacity() * 16
            + self.halts.capacity() * size_of::<Halt>()
            + self.reference.capacity()
            + self.from.capacity()
            + self.to.capacity()
            + self.colour.as_ref().map_or(0, String::capacity)
            + self
                .halts
                .iter()
                .map(|h| h.name.capacity() + h.platform.as_ref().map_or(0, String::capacity))
                .sum::<usize>()
    }
    pub fn wrap(&self, s: f64) -> f64 {
        ((s % self.length) + self.length) % self.length
    }
    pub fn ahead(&self, a: f64, b: f64) -> f64 {
        self.wrap(b - a)
    }
    pub fn at(&self, s: f64) -> Part {
        let s = self.wrap(s);
        let i = (self.stations[1..].partition_point(|p| *p < s) + 1).min(self.points.len() - 1);
        let a = self.points[i - 1];
        let b = self.points[i];
        let d = self.stations[i] - self.stations[i - 1];
        let t = (s - self.stations[i - 1]) / if d == 0. { 1. } else { d };
        Part {
            x: a[0] + (b[0] - a[0]) * t,
            y: a[1] + (b[1] - a[1]) * t,
            angle: self.angles[i],
        }
    }
    pub fn headsign(&self, s: f64) -> &str {
        if s < self.ends[0] || s >= self.ends[1] {
            &self.to
        } else {
            &self.from
        }
    }
    fn before(&self, s: f64, halts: bool) -> usize {
        if halts {
            let n = self.halts.partition_point(|h| h.station <= s);
            if n == 0 { self.halts.len() - 1 } else { n - 1 }
        } else {
            let n = self.limits.partition_point(|h| h.0 <= s);
            if n == 0 { self.limits.len() - 1 } else { n - 1 }
        }
    }
    fn target(&self, clock: &Clock) -> Result<usize, NetworkError> {
        let n = self.timetable.target(self.length, clock);
        if !n.is_finite() || !(0. ..=MAX_TRAMS as f64).contains(&n) || n.fract() != 0. {
            return Err(NetworkError::Limit("tram exact timetable target"));
        }
        Ok(n as usize)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct CarInfo {
    pub point: Point,
    pub player: bool,
    pub mode: CarMode,
    pub for_tram: Option<Point>,
}
pub trait Scene {
    fn seen(&self, p: Point) -> bool;
    fn near(
        &self,
        p: Point,
        r: f64,
        visit: &mut dyn FnMut(Obstacle) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError>;
    fn car(&self, key: CarKey) -> Result<CarInfo, NetworkError>;
}
#[derive(serde::Serialize)]
pub struct Actor {
    pub id: TramId,
    pub kind: Kind,
    pub station: f64,
    pub speed: f64,
    pub dwell: f64,
    pub halt: usize,
    pub stuck: f64,
    pub ghost: f64,
    pub wait_for: Option<TramId>,
    pub blocker: Option<CarKey>,
    pub late: f64,
    pub spotted: f64,
    pub for_player: bool,
    pub held: f64,
    pub rider: bool,
    pub hold: bool,
    pub pictured: bool,
    pub pending: f64,
    pub parts: [Part; 3],
    #[serde(serialize_with = "serialize_shove")]
    pub shove: [Option<CarKey>; MAX_SHOVE],
    pub shove_count: usize,
    moved: bool,
}
fn serialize_shove<S: serde::Serializer>(
    values: &[Option<CarKey>; MAX_SHOVE],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(values.as_slice(), serializer)
}
#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    actor: TramId,
    part: u8,
    x: f64,
    y: f64,
    c: f64,
    s: f64,
}
struct Bucket {
    key: i64,
    len: usize,
    cells: [Cell; CELLS],
}
pub struct Service {
    pub line: Arc<Line>,
    actors: Vec<Actor>,
    buckets: Vec<Bucket>,
    next_id: u64,
    schedule: TramScheduleClock,
    fault: Option<NetworkError>,
    _memory: GraphMemory,
}
fn draw(random: &mut impl FnMut() -> f64) -> Result<f64, NetworkError> {
    let v = random();
    if (0. ..1.).contains(&v) {
        Ok(v)
    } else {
        Err(NetworkError::Invalid("tram shared RNG"))
    }
}
fn cell_key(p: Part) -> i64 {
    (p.x / 20.).floor() as i64 * 131072 + (p.y / 20.).floor() as i64
}
impl Service {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.actors.capacity() * size_of::<Actor>()
            + self.buckets.capacity() * size_of::<Bucket>()
    }
    pub fn new(
        line: Arc<Line>,
        budget: &GraphBudget,
        clock: &Clock,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Self, NetworkError> {
        let memory = budget.reserve_memory(
            size_of::<Self>() + MAX_TRAMS * size_of::<Actor>() + CELLS * size_of::<Bucket>() + 4096,
        )?;
        let mut s = Self {
            line,
            actors: Vec::with_capacity(MAX_TRAMS),
            buckets: Vec::with_capacity(CELLS),
            next_id: 0,
            schedule: TramScheduleClock::new(clock),
            fault: None,
            _memory: memory,
        };
        s.lay(clock, random)?;
        Ok(s)
    }
    pub fn fault(&self) -> Option<NetworkError> {
        self.fault
    }
    pub fn actors(&self) -> &[Actor] {
        &self.actors
    }
    pub fn actor(&self, id: TramId) -> Option<&Actor> {
        self.actors.iter().find(|a| a.id == id)
    }
    pub fn actor_mut(&mut self, id: TramId) -> Option<&mut Actor> {
        self.actors.iter_mut().find(|a| a.id == id)
    }
    pub fn front(&self, v: &Actor) -> f64 {
        self.line.wrap(v.station + HALF)
    }
    fn next_halt(&self, v: &mut Actor) {
        v.halt = (self.line.before(self.front(v), true) + 1) % self.line.halts.len();
    }
    fn place(&self, v: &mut Actor) {
        for (n, p) in v.parts.iter_mut().enumerate() {
            let o = (n as f64 - 1.) * STEP;
            let a = self.line.at(v.station + o - BOGIE);
            let b = self.line.at(v.station + o + BOGIE);
            *p = Part {
                x: (a.x + b.x) / 2.,
                y: (a.y + b.y) / 2.,
                angle: (b.y - a.y).atan2(b.x - a.x),
            };
        }
        v.moved = true;
    }
    fn add(&mut self, station: f64, random: &mut impl FnMut() -> f64) -> Result<(), NetworkError> {
        if self.actors.len() == MAX_TRAMS || self.next_id == u64::MAX {
            return Err(NetworkError::Limit("tram actual population/identity"));
        }
        let x = draw(random)? * 100.;
        let kind = if x < 45. {
            Kind::T15
        } else if x < 70. {
            Kind::T3
        } else if x < 82. {
            Kind::T14
        } else if x < 92. {
            Kind::Kt8
        } else {
            Kind::T52
        };
        let pending = draw(random)? * 0.25;
        let mut v = Actor {
            id: TramId(self.next_id),
            kind,
            station,
            speed: 0.,
            dwell: 0.,
            halt: 0,
            stuck: 0.,
            ghost: 0.,
            wait_for: None,
            blocker: None,
            late: 0.,
            spotted: 0.,
            for_player: false,
            held: 0.,
            rider: false,
            hold: false,
            pictured: false,
            pending,
            parts: [Part::default(); 3],
            shove: [None; MAX_SHOVE],
            shove_count: 0,
            moved: true,
        };
        for h in &self.line.halts {
            if let Some(to) = h.to
                && to != h.station
                && self.line.ahead(h.station - HALF, v.station)
                    < self.line.ahead(h.station, to) + 2. * HALF
            {
                v.station = to + HALF;
            }
        }
        v.station = self.line.wrap(v.station);
        self.next_halt(&mut v);
        self.place(&mut v);
        self.next_id += 1;
        self.actors.push(v);
        Ok(())
    }
    fn remove(&mut self, i: usize) {
        let id = self.actors[i].id;
        for b in &mut self.buckets {
            let mut n = 0;
            while n < b.len {
                if b.cells[n].actor == id {
                    b.len -= 1;
                    b.cells[n] = b.cells[b.len];
                } else {
                    n += 1
                }
            }
        }
        self.buckets.retain(|b| b.len > 0);
        self.actors.remove(i);
    }
    fn lay(&mut self, clock: &Clock, random: &mut impl FnMut() -> f64) -> Result<(), NetworkError> {
        let want = self.line.target(clock)?;
        let mut i = 0;
        while i < self.actors.len() {
            if !self.actors[i].rider && !self.actors[i].for_player {
                self.remove(i)
            } else {
                i += 1
            }
        }
        let n = want.saturating_sub(self.actors.len());
        let offset = draw(random)? * (self.line.length / n.max(1) as f64);
        for k in 0..n {
            self.add(offset + k as f64 * self.line.length / n as f64, random)?
        }
        Ok(())
    }
    fn manage(
        &mut self,
        clock: &Clock,
        scene: &impl Scene,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let want = self.line.target(clock)?;
        let have = self.actors.len();
        if want == have {
            return Ok(());
        }
        let mut order = [0usize; MAX_TRAMS];
        for (i, o) in order.iter_mut().take(have).enumerate() {
            *o = i;
        }
        for i in 1..have {
            let mut j = i;
            while j > 0 && self.actors[order[j]].station < self.actors[order[j - 1]].station {
                order.swap(j, j - 1);
                j -= 1;
            }
        }
        let mut gaps = [0.; MAX_TRAMS];
        for i in 0..have {
            let d = self.line.ahead(
                self.actors[order[i]].station,
                self.actors[order[(i + 1) % have]].station,
            );
            gaps[i] = if d == 0. { self.line.length } else { d };
        }
        if want > have {
            let mut s = draw(random)? * self.line.length;
            if have > 0 {
                let mut i = 0;
                for k in 1..have {
                    if gaps[k] > gaps[i] {
                        i = k
                    }
                }
                s = self.actors[order[i]].station + gaps[i] / 2.;
            }
            let p = self.line.at(s);
            if !scene.seen([p.x, p.y]) {
                self.add(s, random)?
            }
        } else {
            let mut best = None;
            let mut gap = f64::INFINITY;
            for i in 0..have {
                let v = &self.actors[order[i]];
                let p = v.parts[1];
                let g = gaps[i] + gaps[(i + have - 1) % have];
                if !v.rider && !v.pictured && !scene.seen([p.x, p.y]) && g < gap {
                    best = Some(order[i]);
                    gap = g;
                }
            }
            if let Some(i) = best {
                self.remove(i)
            }
        }
        Ok(())
    }
    fn file(&mut self, i: usize) -> Result<(), NetworkError> {
        let id = self.actors[i].id;
        for n in 0..3 {
            let p = self.actors[i].parts[n];
            let key = cell_key(p);
            let old = self.buckets.iter().enumerate().find_map(|(bi, b)| {
                b.cells[..b.len]
                    .iter()
                    .position(|c| c.actor == id && usize::from(c.part) == n)
                    .map(|ci| (bi, ci))
            });
            let cell = Cell {
                actor: id,
                part: n as u8,
                x: p.x,
                y: p.y,
                c: p.angle.cos(),
                s: p.angle.sin(),
            };
            if let Some((bi, ci)) = old {
                if self.buckets[bi].key == key {
                    self.buckets[bi].cells[ci] = cell;
                    continue;
                }
                let b = &mut self.buckets[bi];
                b.len -= 1;
                b.cells[ci] = b.cells[b.len];
            }
            self.buckets.retain(|b| b.len > 0);
            let bi = if let Some(i) = self.buckets.iter().position(|b| b.key == key) {
                i
            } else {
                if self.buckets.len() == CELLS {
                    return Err(NetworkError::Limit("tram spatial bucket count"));
                }
                self.buckets.push(Bucket {
                    key,
                    len: 0,
                    cells: [Cell::default(); CELLS],
                });
                self.buckets.len() - 1
            };
            let b = &mut self.buckets[bi];
            if b.len == CELLS {
                return Err(NetworkError::Limit("tram actual bucket entries"));
            }
            b.cells[b.len] = cell;
            b.len += 1;
        }
        self.actors[i].moved = false;
        Ok(())
    }
    fn push(v: &mut Actor, key: CarKey) -> Result<(), NetworkError> {
        if !v.shove[..v.shove_count].contains(&Some(key)) {
            if v.shove_count == MAX_SHOVE {
                return Err(NetworkError::Limit("tram source shoves"));
            }
            v.shove[v.shove_count] = Some(key);
            v.shove_count += 1;
        }
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Source step/clearAhead fields and genuine host providers"
    )]
    fn clear(
        &self,
        v: &mut Actor,
        dt: f64,
        front: f64,
        look: f64,
        scene: &impl Scene,
        near: bool,
        waiting: bool,
    ) -> Result<f64, NetworkError> {
        v.wait_for = None;
        v.blocker = None;
        v.for_player = false;
        let mut saw = false;
        let old = v.shove;
        let count = v.shove_count;
        v.shove_count = 0;
        v.shove.fill(None);
        if v.ghost > 0. {
            v.ghost -= dt;
        }
        let mut d = 1.;
        while d <= look {
            let p = self.line.at(front + d);
            if v.ghost <= 0. {
                for i in ((p.x - 8.) / 20.).floor() as i64..=((p.x + 8.) / 20.).floor() as i64 {
                    for j in ((p.y - 8.) / 20.).floor() as i64..=((p.y + 8.) / 20.).floor() as i64 {
                        if let Some(b) = self.buckets.iter().find(|b| b.key == i * 131072 + j) {
                            for o in &b.cells[..b.len] {
                                if o.actor == v.id {
                                    continue;
                                }
                                let dx = p.x - o.x;
                                let dy = p.y - o.y;
                                let along = dx * o.c + dy * o.s;
                                if (along - along.clamp(-SECTION / 2., SECTION / 2.))
                                    .hypot(dx * o.s - dy * o.c)
                                    > 1.5
                                {
                                    continue;
                                }
                                let other = self
                                    .actor(o.actor)
                                    .ok_or(NetworkError::Invalid("tram spatial owner"))?;
                                if other.wait_for == Some(v.id) && v.id.0 > other.id.0 {
                                    continue;
                                }
                                v.wait_for = Some(other.id);
                                if v.speed < 0.1 {
                                    v.stuck += dt;
                                } else {
                                    v.stuck = 0.;
                                }
                                let head_on = o.c * p.angle.cos() + o.s * p.angle.sin() < -0.5;
                                if head_on && v.stuck > 25.
                                    || v.stuck > if waiting { 30. } else { 90. }
                                        && !scene.seen([p.x, p.y])
                                        && !scene.seen([v.parts[1].x, v.parts[1].y])
                                {
                                    v.ghost = 6.;
                                    v.stuck = 0.;
                                }
                                return Ok(d);
                            }
                        }
                    }
                }
            }
            if near {
                let mut blocked = false;
                scene.near([p.x, p.y], 3., &mut |o| {
                    if blocked
                        || matches!(o.kind, ObstacleKind::Tram | ObstacleKind::Piece)
                        || (o.x - p.x).hypot(o.y - p.y) >= 1.3 + o.r
                    {
                        return Ok(());
                    }
                    if let Some(k) = o.car_key
                        && old[..count].contains(&Some(k))
                    {
                        Self::push(v, k)?;
                        return Ok(());
                    }
                    if o.kind == ObstacleKind::Player {
                        saw = true;
                        if v.spotted < 0.8 {
                            return Ok(());
                        }
                        v.for_player = true;
                    }
                    v.blocker = o.car_key;
                    v.spotted = if saw { v.spotted + dt } else { 0. };
                    blocked = true;
                    Ok(())
                })?;
                if blocked {
                    return Ok(d);
                }
            }
            d += 3.5;
        }
        v.spotted = if saw { v.spotted + dt } else { 0. };
        v.stuck = 0.;
        Ok(f64::INFINITY)
    }
    fn step_actor(
        &self,
        v: &mut Actor,
        dt: f64,
        scene: &impl Scene,
        near: bool,
        waiting: bool,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let h = &self.line.halts[v.halt];
        if v.dwell > 0. {
            v.speed = 0.;
            if v.hold {
                return Ok(());
            }
            v.dwell -= dt;
            if v.dwell <= 0. && h.to.is_some_and(|to| to != h.station) && v.dwell > -60. && !v.rider
            {
                let b = self.line.at(h.to.unwrap());
                let a = v.parts[1];
                if scene.seen([a.x, a.y]) || scene.seen([b.x, b.y]) {
                    return Ok(());
                }
            }
            if v.dwell <= 0. {
                v.dwell = 0.;
                if let Some(to) = h.to {
                    v.station = self.line.wrap(to + HALF);
                    self.next_halt(v);
                } else {
                    v.halt = (v.halt + 1) % self.line.halts.len();
                }
            }
            return Ok(());
        }
        let front = self.front(v);
        let to = self.line.ahead(front, h.station);
        if to > self.line.length - 30. {
            self.next_halt(v);
            return Ok(());
        }
        if to < 0.6 && v.speed < 0.5 {
            v.dwell = h.dwell * (0.7 + 0.6 * draw(random)?);
            let cut = v.late.min((v.dwell - 8.).max(0.)).max(0.);
            v.dwell -= cut;
            v.late -= cut;
            v.speed = 0.;
            return Ok(());
        }
        let look = v.speed * v.speed / (2. * 1.2) + 12.;
        let i = self.line.before(front, false);
        let mut target = self.line.limits[i].1;
        for k in 1..self.line.limits.len() {
            let j = (i + k) % self.line.limits.len();
            let d = self.line.ahead(front, self.line.limits[j].0);
            if d > look {
                break;
            }
            target = target.min((self.line.limits[j].1.powi(2) + 2. * 1.2 * d).sqrt());
        }
        target = target.min(if to < 0.6 {
            0.
        } else {
            0.8f64.max((2. * 1.2 * (to - 0.5)).sqrt())
        });
        let was = v.blocker;
        let gap = self.clear(v, dt, front, look, scene, near, waiting)?;
        if gap.is_finite() {
            target = target.min((2. * 1.2 * (gap - 4.).max(0.)).sqrt());
        }
        v.held = if v.blocker.is_some() && v.blocker == was && v.speed < 0.1 {
            v.held + dt
        } else {
            0.
        };
        if let Some(k) = v.blocker {
            let info = scene.car(k)?;
            let for_me = info.for_tram.is_some_and(|p| {
                v.parts
                    .iter()
                    .any(|q| (q.x - p[0]).hypot(q.y - p[1]) < SECTION)
            });
            let hidden =
                waiting && !scene.seen(info.point) && !scene.seen([v.parts[1].x, v.parts[1].y]);
            let patience = if v.shove_count > 0 {
                1.
            } else if hidden {
                2.
            } else if info.mode == CarMode::Traffic {
                if for_me {
                    2.
                } else if scene.seen(info.point) {
                    30.
                } else {
                    12.
                }
            } else {
                15.
            };
            if v.held > patience && !info.player {
                Self::push(v, k)?;
                v.held = 0.;
            }
        }
        if v.shove_count > 0 {
            target = target.min(1.5);
        }
        v.speed = if v.speed < target {
            target.min(v.speed + 1.1 * dt)
        } else {
            target.max(v.speed - if v.for_player { 2.8 } else { 4.5 } * dt)
        };
        v.station = self.line.wrap(v.station + (v.speed * dt).min(to));
        if gap.is_finite() && v.speed < 0.3 {
            v.late += dt;
        }
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Source step/clearAhead fields and genuine host providers"
    )]
    pub fn update(
        &mut self,
        clock: &Clock,
        dt: f64,
        at: Point,
        radius: f64,
        scene: &impl Scene,
        waiting: bool,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let result = self.update_inner(clock, dt, at, radius, scene, waiting, random);
        if let Err(e) = result {
            self.fault = Some(e);
        }
        result
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Source step/clearAhead fields and genuine host providers"
    )]
    fn update_inner(
        &mut self,
        clock: &Clock,
        dt: f64,
        at: Point,
        radius: f64,
        scene: &impl Scene,
        waiting: bool,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        if !dt.is_finite()
            || !(0. ..=0.25).contains(&dt)
            || !at.into_iter().chain([radius]).all(f64::is_finite)
            || radius < 0.
        {
            return Err(NetworkError::Invalid("tram frame"));
        }
        let schedule = self.schedule.update(clock, dt);
        if schedule.relayout {
            self.lay(clock, random)?
        }
        if schedule.manage {
            self.manage(clock, scene, random)?
        }
        for i in 0..self.actors.len() {
            if self.actors[i].moved {
                self.file(i)?
            }
        }
        for i in 0..self.actors.len() {
            let mut v = self.actors.remove(i);
            let p = v.parts[1];
            let d = (p.x - at[0]).hypot(p.y - at[1]);
            let mut step = dt;
            if d > 800. {
                v.pending += dt;
                if v.pending < 0.25 {
                    self.actors.insert(i, v);
                    continue;
                }
                step = v.pending;
            }
            v.pending = 0.;
            let result = self.step_actor(&mut v, step, scene, d < radius, waiting, random);
            if result.is_ok() {
                self.place(&mut v);
            }
            self.actors.insert(i, v);
            result?;
        }
        Ok(())
    }
}
/// Source passenger ride. The real service remains the only tram movement owner.
/// PID/Wallet and actual walker support belong to the application, not this cursor.
#[derive(Clone, Copy, Debug)]
pub struct Ride {
    pub vehicle: Option<TramId>,
    pub destination: Option<usize>,
    pub scale: f64,
    pub held: f64,
    pub waiting: bool,
}
impl Default for Ride {
    fn default() -> Self {
        Self {
            vehicle: None,
            destination: None,
            scale: 1.,
            held: 0.,
            waiting: false,
        }
    }
}
impl Ride {
    pub fn boardable(service: &Service, point: Point) -> Option<TramId> {
        service
            .actors()
            .iter()
            .find(|v| {
                v.dwell > 0.
                    && v.pictured
                    && v.parts.iter().any(|p| {
                        let dx = point[0] - p.x;
                        let dy = point[1] - p.y;
                        let (c, s) = (p.angle.cos(), p.angle.sin());
                        (dx * c + dy * s).abs() < 5.4 && (dx * s - dy * c).abs() < 3.6
                    })
            })
            .map(|v| v.id)
    }
    pub fn board(&mut self, service: &mut Service, id: TramId) -> Result<(), NetworkError> {
        if self.vehicle.is_some() {
            return Err(NetworkError::Invalid("tram passenger already owns a ride"));
        }
        let v = service
            .actor_mut(id)
            .filter(|v| v.dwell > 0. && v.pictured && !v.rider)
            .ok_or(NetworkError::Invalid("tram actual dwelling/visible body"))?;
        v.rider = true;
        self.vehicle = Some(id);
        self.destination = None;
        self.held = 0.;
        self.scale = 1.;
        self.waiting = false;
        Ok(())
    }
    pub fn actual<'a>(&self, service: &'a Service) -> Result<&'a Actor, NetworkError> {
        service
            .actor(
                self.vehicle
                    .ok_or(NetworkError::Invalid("tram passenger absent"))?,
            )
            .filter(|v| v.rider)
            .ok_or(NetworkError::Invalid("tram passenger actual body retired"))
    }
    pub fn upcoming(&self, service: &Service) -> Result<([usize; 6], usize), NetworkError> {
        let v = self.actual(service)?;
        let mut result = [0; 6];
        let count = 6usize.min(service.line.halts.len().saturating_sub(1));
        let skip = usize::from(v.dwell > 0.);
        for (i, n) in result.iter_mut().take(count).enumerate() {
            *n = (v.halt + skip + i) % service.line.halts.len();
        }
        Ok((result, count))
    }
    pub fn pick(&mut self, service: &Service, step: i32) -> Result<(), NetworkError> {
        let (list, len) = self.upcoming(service)?;
        let current = self
            .destination
            .and_then(|n| list[..len].iter().position(|v| *v == n))
            .map_or(-1, |i| i as i32);
        let next = (current + step).clamp(-1, len as i32 - 1);
        self.destination = (next >= 0).then(|| list[next as usize]);
        Ok(())
    }
    pub fn request_stop(&mut self, service: &Service) -> Result<(), NetworkError> {
        let (list, len) = self.upcoming(service)?;
        self.destination = (len > 0).then_some(list[0]);
        Ok(())
    }
    pub fn arrived(&self, service: &Service) -> Result<bool, NetworkError> {
        let v = self.actual(service)?;
        Ok(v.dwell > 0. && self.destination == Some(v.halt))
    }
    pub fn can_leave(&self, service: &Service) -> Result<bool, NetworkError> {
        Ok(self.actual(service)?.dwell > 0. || self.held > 10.)
    }
    /// Call once per REAL frame, after all scaled world substeps (Source ride.watch).
    pub fn watch(&mut self, service: &Service, real_dt: f64) -> Result<(), NetworkError> {
        if !real_dt.is_finite() || !(0. ..=0.25).contains(&real_dt) {
            return Err(NetworkError::Invalid("tram ride real frame"));
        }
        let v = self.actual(service)?;
        self.held = if v.speed < 0.2 && v.dwell <= 0. {
            self.held + real_dt
        } else {
            0.
        };
        Ok(())
    }
    pub fn to_destination(&self, service: &Service) -> Result<f64, NetworkError> {
        let v = self.actual(service)?;
        Ok(self.destination.map_or(f64::INFINITY, |i| {
            service
                .line
                .ahead(service.front(v), service.line.halts[i].station)
        }))
    }
    /// Native host certifies actual available/loaded track probes, never an empty map.
    /// Output scales ALL ordinary world substeps. No clock or actor changes here.
    pub fn speed_up(
        &mut self,
        service: &Service,
        real_dt: f64,
        hold: bool,
        loaded: &mut impl FnMut(Point) -> Result<bool, NetworkError>,
    ) -> Result<f64, NetworkError> {
        if !real_dt.is_finite() || !(0. ..=0.25).contains(&real_dt) {
            return Err(NetworkError::Invalid("tram ride real frame"));
        }
        let v = self.actual(service)?;
        let want = hold
            || self.destination.is_some()
                && !self.arrived(service)?
                && self.to_destination(service)? > 250.;
        let mut ready = true;
        if want {
            let reach = 150f64.max(v.speed * 6. * 4.);
            let mut d = 0.;
            while d <= reach {
                let p = service.line.at(v.station + d);
                if !loaded([p.x, p.y])? {
                    ready = false;
                    break;
                }
                d += 60.;
            }
        }
        self.waiting = want && !ready;
        let target = if want && !self.waiting { 6. } else { 1. };
        self.scale +=
            (target - self.scale) * (real_dt * if target > self.scale { 1.5 } else { 4. }).min(1.);
        if (self.scale - target).abs() < 0.02 {
            self.scale = target;
        }
        Ok(self.scale)
    }
    pub fn seat(&self, service: &Service) -> Result<(Part, Point), NetworkError> {
        let v = self.actual(service)?;
        let p = v.parts[1];
        let speed = v.speed * self.scale;
        Ok((p, [p.angle.cos() * speed, p.angle.sin() * speed]))
    }
    /// Pure real landing point: host preflights support/nearestWalkable before
    /// consuming the ride. No fake boarding animation or free-location fallback.
    pub fn exit_point(&self, service: &Service) -> Result<Part, NetworkError> {
        let p = self.actual(service)?.parts[1];
        Ok(Part {
            x: p.x + p.angle.sin() * 3.,
            y: p.y - p.angle.cos() * 3.,
            angle: p.angle,
        })
    }
    pub fn leave(&mut self, service: &mut Service) -> Result<(), NetworkError> {
        if !self.can_leave(service)? {
            return Err(NetworkError::Invalid("tram cannot leave between stops yet"));
        }
        let v = service
            .actor_mut(self.vehicle.unwrap())
            .ok_or(NetworkError::Invalid("tram actual alight owner"))?;
        v.rider = false;
        v.hold = false;
        *self = Default::default();
        Ok(())
    }
}
/// Source Main frame-scale result. Input edges are consumed once; continuous
/// controls are applied to each actual substep. No large-dt integration.
#[derive(Clone, Copy, Debug)]
pub struct WorldSteps {
    pub count: usize,
    pub dt: f64,
    pub real_dt: f64,
    pub scale: f64,
}
impl WorldSteps {
    pub fn new(real_dt: f64, scale: f64, held: bool) -> Result<Self, NetworkError> {
        if !real_dt.is_finite()
            || !(0. ..=0.25).contains(&real_dt)
            || !scale.is_finite()
            || !(1. ..=12.).contains(&scale)
        {
            return Err(NetworkError::Invalid("tram full-world frame scale"));
        }
        let total = if held { 0. } else { real_dt * scale };
        let count = if total > 0. {
            (total / (1. / 60.)).ceil() as usize
        } else {
            0
        };
        if count > 180 {
            return Err(NetworkError::Limit("tram world substeps"));
        }
        Ok(Self {
            count,
            dt: if count > 0 { total / count as f64 } else { 0. },
            real_dt: if held { 0. } else { real_dt },
            scale,
        })
    }
}
/// Source trams.ts pushOutOfTram, factored as a pure first-section probe. The
/// existing person owner applies `target` only after its actual free-grid check.
pub fn person_hit(
    parts: &[Part; 3],
    heights: &[Option<f64>; 3],
    point: Point,
    height: Option<f64>,
    radius: f64,
) -> Result<Option<crate::person_contact::Hit>, NetworkError> {
    if !point
        .into_iter()
        .chain(height)
        .chain([radius])
        .all(f64::is_finite)
        || radius < 0.
        || parts
            .iter()
            .any(|p| ![p.x, p.y, p.angle].into_iter().all(f64::is_finite))
        || heights.iter().flatten().any(|h| !h.is_finite())
    {
        return Err(NetworkError::Invalid("tram actual person probe"));
    }
    let end = SECTION / 2. - 1.25;
    let min = 1.25 + radius;
    for (i, p) in parts.iter().enumerate() {
        if height
            .zip(heights[i])
            .is_some_and(|(a, b)| (a - b).abs() > 3.)
        {
            continue;
        }
        let (c, s) = (p.angle.cos(), p.angle.sin());
        let dx = point[0] - p.x;
        let dy = point[1] - p.y;
        let along = (dx * c + dy * s).clamp(-end, end);
        let center = [p.x + c * along, p.y + s * along];
        let nx = point[0] - center[0];
        let ny = point[1] - center[1];
        let d = nx.hypot(ny);
        if d >= min {
            continue;
        }
        let normal = if d < 1e-6 {
            let side = if -dx * s + dy * c < 0. { -1. } else { 1. };
            [-s * side, c * side]
        } else {
            [nx / d, ny / d]
        };
        return Ok(Some(crate::person_contact::Hit {
            distance: d,
            normal,
            center,
            target: [center[0] + normal[0] * min, center[1] + normal[1] * min],
        }));
    }
    Ok(None)
}
