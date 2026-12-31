//! Source trams.ts/ride.ts for one explicitly selected real service. No rigid solver.
use crate::{
    clock::Clock,
    network::{GraphBudget, GraphMemory, NetworkError, Point},
    timetables::{TramScheduleClock, TramTimetable},
    traffic::{CarKey, CarMode, Obstacle, ObstacleKind},
};
pub mod board;
mod crossing;
mod person;
pub use person::person_hit;
pub mod line9;
pub mod manual;
pub mod t15;
mod spatial;
use std::{mem::size_of, sync::Arc};
pub const SECTION: f64 = 10.2;
pub const STEP: f64 = SECTION + 0.25;
pub const HALF: f64 = STEP + SECTION / 2.;
const BOGIE: f64 = SECTION / 2. - 1.6;
/// Complete actual Praha per-route maxima sum; no scheduled vehicle is truncated.
pub const MAX_TRAMS: usize = 442;
pub const MAX_SHOVE: usize = 64;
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
    storage: LineStorage,
}
enum LineStorage{Graph(GraphMemory),Source{credit:crate::cpu_lease::CpuLease,sha:[u8;32]}}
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
        Self::prepare_with(reference,colour,from,to,points,stops,turns,limits,ends,timetable,|bytes|Ok(LineStorage::Graph(budget.reserve_memory(bytes)?)))
    }
    /// Immutable Source definitions retain exclusive real Cache credit even
    /// when their last Arc escapes the prepared catalogue. No mutable Service
    /// clock, actor, identity or Graph owner is shared by this storage choice.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_source(reference:String,colour:Option<String>,from:String,to:String,points:Vec<Point>,stops:Vec<(f64,String,Option<String>)>,turns:Vec<(f64,f64,String)>,limits:Vec<(f64,f64)>,ends:[f64;2],timetable:TramTimetable,credit:crate::cpu_lease::CpuLease,sha:[u8;32])->Result<Arc<Self>,NetworkError>{
        let mut line=Self::prepare_with(reference,colour,from,to,points,stops,turns,limits,ends,timetable,|bytes|{
            if bytes.checked_add(2*size_of::<usize>()).is_none_or(|n|n>credit.bytes()){return Err(NetworkError::Limit("tram Source immutable construction credit"));}
            Ok(LineStorage::Source{credit,sha})
        })?;
        let retained=line.retained_bytes().checked_add(2*size_of::<usize>()).ok_or(NetworkError::Limit("tram Source retained invoice"))?;
        if let LineStorage::Source{credit,..}=&mut line.storage{credit.shrink_to(retained).map_err(|_|NetworkError::Limit("tram Source actual retained credit"))?;}
        Ok(Arc::new(line))
    }
    /// Existing construction overlap, quoted from actual typed capacities
    /// before the stations/angles/halts allocations. Source adds its Arc header.
    #[allow(clippy::too_many_arguments,clippy::ptr_arg,reason="Actual escaping Vec/String capacities are required by the ownership invoice")]
    pub fn storage_bytes(reference:&String,colour:&Option<String>,from:&String,to:&String,points:&Vec<Point>,stops:&Vec<(f64,String,Option<String>)>,turns:&Vec<(f64,f64,String)>,limits:&Vec<(f64,f64)>)->Result<usize,NetworkError>{
        let limit=||NetworkError::Limit("tram immutable construction invoice");
        let mut bytes=size_of::<Self>();
        for n in [points.capacity().checked_mul(size_of::<Point>()),points.len().checked_mul(16),stops.capacity().checked_add(turns.capacity()).and_then(|n|n.checked_mul(256)),limits.capacity().checked_mul(16),Some(reference.capacity()),Some(from.capacity()),Some(to.capacity()),Some(colour.as_ref().map_or(0,String::capacity))]{bytes=bytes.checked_add(n.ok_or_else(limit)?).ok_or_else(limit)?;}
        for(_,name,platform)in stops{bytes=bytes.checked_add(name.capacity()).and_then(|n|n.checked_add(platform.as_ref().map_or(0,String::capacity))).ok_or_else(limit)?;}
        for(_,_,name)in turns{bytes=bytes.checked_add(name.capacity()).ok_or_else(limit)?;}
        Ok(bytes)
    }
    pub fn storage_charge(&self)->usize{match &self.storage{LineStorage::Graph(memory)=>memory.bytes(),LineStorage::Source{credit,..}=>credit.bytes()}}
    pub fn source_credit_matches(&self,owner:&crate::cpu_lease::CpuLease,sha:[u8;32])->bool{matches!(&self.storage,LineStorage::Source{credit,sha:actual}if credit.same_ledger(owner)&&*actual==sha)}
    #[allow(clippy::too_many_arguments)]
    fn prepare_with(reference:String,colour:Option<String>,from:String,to:String,points:Vec<Point>,stops:Vec<(f64,String,Option<String>)>,turns:Vec<(f64,f64,String)>,limits:Vec<(f64,f64)>,ends:[f64;2],timetable:TramTimetable,fund:impl FnOnce(usize)->Result<LineStorage,NetworkError>)->Result<Self,NetworkError>{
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
        let storage=fund(Self::storage_bytes(&reference,&colour,&from,&to,&points,&stops,&turns,&limits)?)?;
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
            storage,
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
    pub fn speed_limit(&self, front: f64) -> f64 {
        self.limits[self.before(self.wrap(front), false)].1
    }
    /// Signed distance to the current stop. Negative values are overruns.
    pub fn stop_gap(&self, v: &Actor) -> f64 {
        self.platform_gap(v.station + HALF, v.halt)
    }
    fn platform_gap(&self, front: f64, halt: usize) -> f64 {
        let d = self.ahead(front, self.halts[halt].station);
        let gap = if d > self.length / 2. { d - self.length } else { d };
        // At stop zero the rear of the car lives on the previous lap.
        // Rounding two wraps of a full loop can put the inclusive 9 m
        // boundary a few ulps outside the door and handover zone.
        if (gap.abs() - 9.).abs() <= 8. * f64::EPSILON * self.length {
            9_f64.copysign(gap)
        } else {
            gap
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
    pub fn maximum_population(&self) -> Result<usize, NetworkError> {
        let mut maximum = 0;
        for day in [0., 5., 6.] {
            for hour in 0..24 {
                maximum = maximum.max(self.target(&Clock {
                    t: day * 86400. + hour as f64 * 3600.,
                    linked_time: false,
                })?);
            }
        }
        Ok(maximum)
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
    /// Actual raw-route index; duplicate public refs remain distinct.
    pub line: usize,
    #[serde(skip)]
    cell_nodes: [usize; 3],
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
    #[serde(skip)]
    pub manual: Option<manual::Drive>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ring: Option<u64>,
    #[serde(serialize_with = "serialize_shove")]
    pub shove: [Option<CarKey>; MAX_SHOVE],
    pub shove_count: usize,
    moved: bool,
}
impl Actor {
    pub fn on_duty(&self) -> bool {
        self.manual.as_ref().is_some_and(|d| d.duty.is_some())
    }
    pub fn scheduled(&self) -> bool {
        self.manual.is_none() || self.on_duty()
    }

    /// A duty keeps dwell set inside the platform zone until the first
    /// movement. A driver blocking that very movement can already react
    /// once the last passenger has cleared the doors.
    pub fn waiting_for_road(&self) -> bool {
        if self.speed > 0.1 || self.ghost > 0. {
            return false;
        }
        let Some(drive) = self.manual.as_ref() else {
            return self.dwell <= 0.;
        };
        !drive.locked
            && !drive.doors
            && drive.duty.as_ref().is_none_or(|run| {
                !run.terminus_hold && (self.dwell <= 0. || run.exchanged)
            })
    }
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
pub struct Service {
    pub line: Arc<Line>,
    actors: Vec<Actor>,
    spatial: spatial::Pool,
    lines: Vec<Arc<Line>>,
    capacity: usize,
    next_id: u64,
    schedule: TramScheduleClock,
    trip: Option<line9::Trip>,
    fault: Option<NetworkError>,
    budget: GraphBudget,
    rolling: Vec<TramId>,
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
            + self.spatial.retained_bytes()
            + self.lines.capacity() * size_of::<Arc<Line>>()
            + self.rolling.capacity() * size_of::<TramId>()
            + self
                .actors
                .iter()
                .filter_map(|v| v.manual.as_ref())
                .map(manual::Drive::retained_bytes)
                .sum::<usize>()
    }
    pub fn new(
        line: Arc<Line>,
        budget: &GraphBudget,
        clock: &Clock,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Self, NetworkError> {
        Self::new_all(vec![line], budget, clock, random)
    }
    /// Same Source Trams owner: one raw-route ordered population and spatial grid.
    pub fn new_all(
        lines: Vec<Arc<Line>>,
        budget: &GraphBudget,
        clock: &Clock,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Self, NetworkError> {
        if lines.is_empty() || lines.len() > 64 {
            return Err(NetworkError::Limit("tram complete route set"));
        }
        let capacity = lines.iter().try_fold(0usize, |n, l| {
            n.checked_add(l.maximum_population()?)
                .ok_or(NetworkError::Limit("tram scheduled population"))
        })?;
        if capacity == 0 || capacity > MAX_TRAMS {
            return Err(NetworkError::Limit("tram complete scheduled population"));
        }
        let memory = budget.reserve_memory(
            Self::reservation_bytes(&lines)?
                + (lines.capacity() - lines.len()) * size_of::<Arc<Line>>(),
        )?;
        let spatial = spatial::Pool::new(capacity * 3)?;
        let mut s = Self {
            line: lines[0].clone(),
            lines,
            capacity,
            actors: Vec::with_capacity(capacity),
            spatial,
            next_id: 0,
            schedule: TramScheduleClock::new(clock),
            trip: None,
            fault: None,
            budget: budget.clone(),
            rolling: Vec::new(),
            _memory: memory,
        };
        s.lay(clock, random)?;
        Ok(s)
    }
    /// Actual bounded constructor storage, before allocation or random draws.
    /// A caller retaining spare input-vector capacity charges that separately.
    pub fn reservation_bytes(lines: &[Arc<Line>]) -> Result<usize, NetworkError> {
        if lines.is_empty() || lines.len() > 64 {
            return Err(NetworkError::Limit("tram complete route set"));
        }
        let capacity = lines.iter().try_fold(0usize, |n, l| {
            n.checked_add(l.maximum_population()?)
                .ok_or(NetworkError::Limit("tram scheduled population"))
        })?;
        if capacity == 0 || capacity > MAX_TRAMS {
            return Err(NetworkError::Limit("tram complete scheduled population"));
        }
        Ok(size_of::<Self>()
            + capacity * size_of::<Actor>()
            + std::mem::size_of_val(lines)
            + spatial::Pool::bytes_for(capacity * 3)?
            + MAX_TRAMS * 16)
    }
    pub fn storage_capacity(&self) -> usize {
        self.capacity
    }
    pub fn lines(&self) -> &[Arc<Line>] {
        &self.lines
    }
    pub fn line_for(&self, v: &Actor) -> &Line {
        &self.lines[v.line]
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
        if !v.scheduled() {
            v.station + HALF
        } else {
            self.line_for(v).wrap(v.station + HALF)
        }
    }
    /// A working owns its destination through the final exchange. The nose
    /// can pass the marker before the doors open. Only a cyclic car should
    /// then advertise the return leg.
    pub fn headsign(&self, v: &Actor) -> &str {
        let line = self.line_for(v);
        if let Some(t) = v.manual.as_ref().and_then(|d| d.duty.as_ref()).and_then(|r| r.timing) {
            if t.outbound() { &line.to } else { &line.from }
        } else if v.scheduled() {
            line.headsign(self.front(v))
        } else {
            &line.to
        }
    }
    pub fn path_at(&self, v: &Actor, s: f64) -> Part {
        v.manual
            .as_ref()
            .filter(|d| d.duty.is_none())
            .map_or_else(|| self.line_for(v).at(s), |d| d.route.at(s))
    }
    /// Predict the actual leading section on the selected track. At a
    /// bend its centre and heading come from the chord between bogies.
    pub fn leading_section(&self, v: &Actor, distance: f64) -> Part {
        section_at(v.station + STEP + distance, |s| self.path_at(v, s))
    }

    pub fn driven(&self, id: TramId) -> bool {
        self.actor(id).is_some_and(|v| v.manual.is_some())
    }
    /// Reserve a future scheduled replacement BEFORE F. Detached vehicles are
    /// not a Source global maximum; every actual one stays Graph-backed.
    pub fn reserve_takeover(&mut self) -> Result<(), NetworkError> {
        let scheduled = self.lines.iter().try_fold(0usize, |n, l| {
            Ok::<_, NetworkError>(n + l.maximum_population()?)
        })?;
        let need = scheduled + self.actors.iter().filter(|v| v.manual.is_some()).count() + 1;
        if need <= self.capacity {
            return Ok(());
        }
        let memory = self.budget.reserve_memory(
            size_of::<Self>()
                + need * (size_of::<Actor>() + size_of::<TramId>())
                + spatial::Pool::bytes_for(need * 3)?
                + self.lines.capacity() * size_of::<Arc<Line>>()
                + MAX_TRAMS * 16,
        )?;
        let spatial = self.spatial.expanded(need * 3)?;
        let mut actors = Vec::new();
        actors
            .try_reserve_exact(need)
            .map_err(|_| NetworkError::Limit("tram detached actor storage"))?;
        let mut rolling = Vec::new();
        rolling
            .try_reserve_exact(need)
            .map_err(|_| NetworkError::Limit("tram rolling storage"))?;
        rolling.extend_from_slice(&self.rolling);
        actors.append(&mut self.actors);
        self.actors = actors;
        self.spatial = spatial;
        self.rolling = rolling;
        self.capacity = need;
        self._memory = memory;
        Ok(())
    }
    /// A platform may advertise relief before the rider has boarded.
    /// Starting it still requires the actual seat on this same vehicle.
    pub fn offers_duty(&self, v: &Actor) -> bool {
        v.manual.is_none() && v.kind == Kind::T15 && self.lines[v.line].reference == "9"
            && v.speed == 0. && v.dwell > 0.
    }
    pub fn can_start_duty(&self, id: TramId) -> bool {
        self.actor(id).is_some_and(|v| v.rider && self.offers_duty(v))
    }
    /// In-cab relief keeps the same train, scheduled slot, position and lateness.
    pub fn start_duty(&mut self, id: TramId, mut drive: manual::Drive) -> Result<(), NetworkError> {
        if !self.can_start_duty(id) {
            return Err(NetworkError::Invalid("line 9 relief requires a stopped 15T"));
        }
        let mut controller = t15::Controller::default();
        let car = self.actor(id).unwrap();
        controller.locate(self.line_for(car), self.front(car), 0.);
        drive.t15 = Some(controller);
        let mut run = manual::Duty::default();
        run.timing = manual::Timing::for_relief(&self.line_for(car).halts, car.halt,
            self.schedule.clock_t, car.dwell, car.late);
        drive.duty = Some(run);
        drive.options.clear();
        drive.junction = f64::INFINITY;
        let v = self.actor_mut(id).unwrap();
        v.manual = Some(drive);
        v.hold = false;
        v.pending = 0.;
        Ok(())
    }
    pub fn takeover(
        &mut self,
        id: TramId,
        drive: manual::Drive,
        start: f64,
    ) -> Result<(), NetworkError> {
        let line = self
            .actor(id)
            .filter(|v| v.rider && v.manual.is_none())
            .ok_or(NetworkError::Invalid("actual tram takeover rider"))?
            .line;
        if self.actors.iter().filter(|v| v.manual.is_some()).count()
            + self.lines.iter().try_fold(0usize, |n, l| {
                Ok::<_, NetworkError>(n + l.maximum_population()?)
            })?
            + 1
            > self.capacity
        {
            return Err(NetworkError::Limit("tram replacement not reserved"));
        }
        let origin = self.lines[line].clone();
        let v = self.actor_mut(id).unwrap();
        let mut drive = drive;
        if v.kind == Kind::T15 && origin.reference == "9" {
            drive.t15 = Some(t15::Controller::default());
        }
        v.manual = Some(drive);
        v.station = start;
        v.dwell = 0.;
        v.speed = v.speed.max(0.);
        v.hold = false;
        v.wait_for = None;
        v.blocker = None;
        v.shove.fill(None);
        v.shove_count = 0;
        v.held = 0.;
        v.stuck = 0.;
        v.ghost = 0.;
        v.late = 0.;
        v.ring = Some(v.ring.unwrap_or(0));
        place_on(&origin, v);
        Ok(())
    }
    pub fn reserve_manual_steps(&mut self) -> Result<(), NetworkError> {
        for v in &mut self.actors {
            if let Some(d) = v.manual.as_mut().filter(|d| v.rider || d.coasting) {
                d.reserve_step()?;
            }
        }
        Ok(())
    }
    pub fn drive_steps(
        &mut self,
        dt: f64,
        active: Option<TramId>,
        ctl: manual::Controls,
        net: &manual::TrackNet,
    ) -> Result<(), NetworkError> {
        if let Some(id) = active.filter(|id| self.driven(*id)) {
            self.drive_actor(id, dt, ctl, net)?;
        }
        let mut i = 0;
        while i < self.rolling.len() {
            let id = self.rolling[i];
            if self.actor(id).is_none() {
                self.rolling.remove(i);
                continue;
            }
            self.drive_actor(id, dt, Default::default(), net)?;
            if self
                .actor(id)
                .is_some_and(|v| v.speed > 0.01 && v.manual.is_some())
            {
                i += 1;
            } else {
                if let Some(d) = self.actor_mut(id).and_then(|v| v.manual.as_mut()) {
                    d.coasting = false;
                }
                self.rolling.remove(i);
            }
        }
        Ok(())
    }
    fn drive_actor(
        &mut self,
        id: TramId,
        dt: f64,
        ctl: manual::Controls,
        net: &manual::TrackNet,
    ) -> Result<(), NetworkError> {
        let spatial = &self.spatial;
        let lines = &self.lines;
        let v = self
            .actors
            .iter_mut()
            .find(|v| v.id == id)
            .ok_or(NetworkError::Invalid("actual driven tram"))?;
        let line = &lines[v.line];
        let duty = v.on_duty();
        let drive = v
            .manual
            .as_mut()
            .ok_or(NetworkError::Invalid("actual private tram track"))?;
        // Only a booked duty follows the line coordinate past junctions.
        // Free driving has its own rail path and cannot use this map.
        if duty && let Some(c) = &mut drive.t15 {
            c.locate(line, v.station + HALF, ctl.wet);
        }
        let mut trip = self.trip.as_mut().filter(|t|t.active_for(id) && t.halt==v.halt);
        if let Some(run) = &mut drive.duty {
            run.terminus_hold = trip.as_ref().is_some_and(|t|v.halt==t.last)
                && run.exchanged && v.speed==0.;
        }
        let gap_wait = drive.update(
            (&mut v.station, &mut v.speed),
            v.parts[0].angle,
            dt,
            ctl,
            net,
            |route, front, reach| {
                let mut d = 1.;
                while d <= reach {
                    let p = if duty { line.at(front + d) } else { route.at(front + d) };
                    for i in ((p.x - 8.) / 20.).floor() as i64..=((p.x + 8.) / 20.).floor() as i64 {
                        for j in
                            ((p.y - 8.) / 20.).floor() as i64..=((p.y + 8.) / 20.).floor() as i64
                        {
                            for o in spatial.cells(i * 131072 + j) {
                                if o.actor == id {
                                    continue;
                                }
                                let dx = p.x - o.x;
                                let dy = p.y - o.y;
                                let along = dx * o.c + dy * o.s;
                                let distance = (along - along.clamp(-SECTION / 2., SECTION / 2.))
                                    .hypot(dx * o.s - dy * o.c);
                                if crossing::clearance(duty, p.angle, o.c, o.s, distance) {
                                    return Some((o.actor, d));
                                }
                            }
                        }
                    }
                    d += 2.5;
                }
                None
            },
        )?;
        if let Some(c) = &mut drive.t15 {
            if let Some(t) = &mut trip {
                t.meters.step(c, dt, v.speed);
            }
            c.panel.trip_m += v.speed * dt;
            c.panel.mileage_m += v.speed * dt;
            c.panel.alarm.tick(self.schedule.clock_t, dt);
        }
        if let Some(run) = &mut drive.duty {
            v.station = line.wrap(v.station);
            let front = v.station + HALF;
            if v.speed > line.consist_limit(front) + 0.28 { run.overspeed_s += dt; }
            let gap = line.platform_gap(front, v.halt);
            if let Some(t) = &mut run.timing {
                t.motion(self.schedule.clock_t, v.speed, run.exchanged);
            }
            if let Some(t) = &mut trip {
                let stopped = v.speed == 0. && gap.abs() <= 9.;
                t.observe(run, self.schedule.clock_t, stopped, !drive.locked && !drive.doors);
            }
            // The first notch may only align a doorway or close a short
            // gap. Keep this platform and its single passenger exchange until
            // the front actually leaves the same zone used for handover.
            if gap < -9. {
                if !run.exchanged { run.missed += 1; }
                if let Some(t) = &mut run.timing { t.leave(); }
                if let Some(t) = trip { t.leave(run.timing.and_then(|m| m.last_delta_s)); }
                run.exchanged = false;
                v.halt = (v.halt + 1) % line.halts.len();
                v.dwell = 0.;
            } else if v.speed > 0. {
                v.dwell = 0.;
            } else if gap.abs() <= 9. {
                v.dwell = 1.;
            }
        }
        // TramDrive.update returns before gapToTram while the doors lock
        // motion. Only that query replaces the mutual junction wait.
        if !drive.locked {
            v.wait_for = gap_wait;
        }
        Ok(())
    }
    pub fn leave_manual(&mut self, id: TramId) -> Result<(), NetworkError> {
        self.finish_line9(id, false);
        if let Some(v) = self.actor(id).filter(|v| v.on_duty()) {
            let line = self.lines[v.line].clone();
            let v = self.actor_mut(id).unwrap();
            v.manual = None;
            if v.speed == 0. && line.stop_gap(v).abs() <= 9. {
                v.dwell = 3.;
            } else {
                v.dwell = 0.;
                next_halt_on(&line, v);
            }
            return Ok(());
        }
        let Some(v) = self.actor_mut(id) else {
            return Err(NetworkError::Invalid("actual leaving tram"));
        };
        if let Some(d) = v.manual.as_mut() {
            d.locked = false;
            // Unoccupied vehicles use the existing rolling model: the last
            // sampled cab grade must not accelerate them indefinitely.
            d.t15 = None;
            if v.speed > 0.2 {
                d.coasting = true;
                if self.rolling.len() == self.rolling.capacity() {
                    return Err(NetworkError::Limit("tram rolling capacity"));
                }
                self.rolling.push(id);
            }
        }
        Ok(())
    }
    fn next_halt(&self, v: &mut Actor) {
        next_halt_on(self.line_for(v), v)
    }
    fn place(&self, v: &mut Actor) {
        place_on(self.line_for(v), v)
    }
    fn add(
        &mut self,
        route: usize,
        station: f64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let line = self.lines[route].clone();
        if self.actors.len() == self.capacity || self.next_id == u64::MAX {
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
            line: route,
            cell_nodes: [usize::MAX; 3],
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
            manual: None,
            ring: None,
            shove: [None; MAX_SHOVE],
            shove_count: 0,
            moved: true,
        };
        for h in &line.halts {
            if let Some(to) = h.to
                && to != h.station
                && line.ahead(h.station - HALF, v.station) < line.ahead(h.station, to) + 2. * HALF
            {
                v.station = to + HALF;
            }
        }
        v.station = line.wrap(v.station);
        self.next_halt(&mut v);
        self.place(&mut v);
        self.next_id += 1;
        self.actors.push(v);
        Ok(())
    }
    fn relocated(&mut self, moved: Option<(Cell, usize)>) -> Result<(), NetworkError> {
        if let Some((cell, node)) = moved {
            let actor = self
                .actors
                .iter_mut()
                .find(|a| a.id == cell.actor)
                .ok_or(NetworkError::Invalid("tram relocated spatial owner"))?;
            actor.cell_nodes[usize::from(cell.part)] = node;
        }
        Ok(())
    }
    fn remove(&mut self, i: usize) -> Result<(), NetworkError> {
        let id = self.actors[i].id;
        for part in 0..3 {
            let n = self.actors[i].cell_nodes[part];
            if n != usize::MAX {
                let moved = self.spatial.remove(n, id, part as u8)?;
                self.actors[i].cell_nodes[part] = usize::MAX;
                self.relocated(moved)?;
            }
        }
        self.actors.remove(i);
        Ok(())
    }
    fn lay(&mut self, clock: &Clock, random: &mut impl FnMut() -> f64) -> Result<(), NetworkError> {
        for route in 0..self.lines.len() {
            let line = self.lines[route].clone();
            let want = line.target(clock)?;
            let mut i = 0;
            while i < self.actors.len() {
                let v = &self.actors[i];
                if v.line == route && v.manual.is_none() && !v.rider && !v.for_player {
                    self.remove(i)?;
                } else {
                    i += 1;
                }
            }
            let have = self
                .actors
                .iter()
                .filter(|v| v.line == route && v.scheduled())
                .count();
            let n = want.saturating_sub(have);
            let offset = draw(random)? * (line.length / n.max(1) as f64);
            for k in 0..n {
                self.add(route, offset + k as f64 * line.length / n as f64, random)?;
            }
        }
        Ok(())
    }
    fn manage(
        &mut self,
        clock: &Clock,
        scene: &impl Scene,
        at: Point,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let mut i = 0;
        while i < self.actors.len() {
            let v = &self.actors[i];
            let p = v.parts[1];
            if v.manual.is_some()
                && !v.rider
                && !scene.seen([p.x, p.y])
                && (p.x - at[0]).hypot(p.y - at[1]) > 2. * HALF
            {
                self.remove(i)?;
            } else {
                i += 1;
            }
        }
        for route in 0..self.lines.len() {
            let line = self.lines[route].clone();
            let want = line.target(clock)?;
            let mut order = [0usize; MAX_TRAMS];
            let mut have = 0;
            for (i, v) in self.actors.iter().enumerate() {
                if v.line == route && v.scheduled() {
                    order[have] = i;
                    have += 1;
                }
            }
            if want == have {
                continue;
            }
            // Stable Source station sort, including ties in actual population order.
            for i in 1..have {
                let mut j = i;
                while j > 0 && self.actors[order[j]].station < self.actors[order[j - 1]].station {
                    order.swap(j, j - 1);
                    j -= 1;
                }
            }
            let mut gaps = [0.; MAX_TRAMS];
            for i in 0..have {
                let d = line.ahead(
                    self.actors[order[i]].station,
                    self.actors[order[(i + 1) % have]].station,
                );
                gaps[i] = if d == 0. { line.length } else { d };
            }
            if want > have {
                let mut station = draw(random)? * line.length;
                if have > 0 {
                    let mut i = 0;
                    for k in 1..have {
                        if gaps[k] > gaps[i] {
                            i = k;
                        }
                    }
                    station = self.actors[order[i]].station + gaps[i] / 2.;
                }
                let p = line.at(station);
                if !scene.seen([p.x, p.y]) {
                    self.add(route, station, random)?;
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
                    self.remove(i)?;
                }
            }
        }
        Ok(())
    }
    fn file(&mut self, i: usize) -> Result<(), NetworkError> {
        let id = self.actors[i].id;
        for part in 0..3 {
            let p = self.actors[i].parts[part];
            let key = cell_key(p);
            let cell = Cell {
                actor: id,
                part: part as u8,
                x: p.x,
                y: p.y,
                c: p.angle.cos(),
                s: p.angle.sin(),
            };
            let old = self.actors[i].cell_nodes[part];
            if self.spatial.matches(old, key) {
                self.spatial.update(old, cell)?;
                continue;
            }
            if old != usize::MAX {
                let moved = self.spatial.remove(old, id, part as u8)?;
                self.actors[i].cell_nodes[part] = usize::MAX;
                self.relocated(moved)?;
            }
            let n = self.spatial.push(key, cell)?;
            self.actors[i].cell_nodes[part] = n;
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
            self.manage(clock, scene, at, random)?
        }
        for i in 0..self.actors.len() {
            if self.actors[i].moved {
                self.file(i)?
            }
        }
        // One immutable view of the current service. Detached free driving
        // does not claim crossings on the public line.
        let crossing = self.actors.iter().find(|v| v.on_duty())
            .map(|v| crossing::Crossing::new(v, &self.lines[v.line]));
        for i in 0..self.actors.len() {
            let (before, current) = self.actors.split_at_mut(i);
            let (v, after) = current.split_first_mut().unwrap();
            let line = &self.lines[v.line];
            if v.manual.is_some() {
                place_on(line, v);
                continue;
            }
            let rail = RailStep {
                line,
                before,
                after,
                crossing: crossing.as_ref(),
                spatial: &self.spatial,
            };
            let p = v.parts[1];
            let d = (p.x - at[0]).hypot(p.y - at[1]);
            let mut step = dt;
            if d > 800. {
                v.pending += dt;
                if v.pending < 0.25 {
                    continue;
                }
                step = v.pending;
            }
            v.pending = 0.;
            let result = rail.step_actor(v, step, scene, d < radius, waiting, random);
            if result.is_ok() {
                place_on(line, v);
            }
            result?;
        }
        Ok(())
    }
}

fn next_halt_on(line: &Line, v: &mut Actor) {
    v.halt = (line.before(line.wrap(v.station + HALF), true) + 1) % line.halts.len();
}
fn section_at(s: f64, path: impl Fn(f64) -> Part) -> Part {
    let a = path(s - BOGIE);
    let b = path(s + BOGIE);
    Part {
        x: (a.x + b.x) / 2.,
        y: (a.y + b.y) / 2.,
        angle: (b.y - a.y).atan2(b.x - a.x),
    }
}
fn place_on(line: &Line, v: &mut Actor) {
    let path = |s| {
        v.manual
            .as_ref()
            .filter(|d| d.duty.is_none())
            .map_or_else(|| line.at(s), |d| d.route.at(s))
    };
    let parts = std::array::from_fn(|n| section_at(v.station + (n as f64 - 1.) * STEP, path));
    v.parts = parts;
    v.moved = true;
}

/// A disjoint borrow of the same real ordered population. No Actor is cloned,
/// removed, replaced or moved into a speculative owner to step it.
struct RailStep<'a> {
    line: &'a Line,
    before: &'a [Actor],
    after: &'a [Actor],
    crossing: Option<&'a crossing::Crossing>,
    spatial: &'a spatial::Pool,
}
// Road vehicles have continuous extents between the 3.5 m look-ahead
// stations. A compact car angled across the track can sit between two
// probes with its bumper inside the swept body at both low and high speed.
fn road_in_gap(a: Point, b: Point, centre: Point, radius: f64) -> Option<f64> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (x, y) = (centre[0] - a[0], centre[1] - a[1]);
    let length2 = dx * dx + dy * dy;
    let dot = dx * x + dy * y;
    if dot <= 0. || dot >= length2 {
        return None;
    }
    let cross = dx * y - dy * x;
    (cross * cross < radius * radius * length2).then(|| dot / length2)
}

#[test]
fn road_clearance_between_probes_does_not_expand_into_the_parallel_lane() {
    let a = [1.0_f64, 0.];
    let b = [4.5, 0.];
    let p = [2.75, 1.98];
    let radius = 1.3 + 0.88;
    assert!((p[0] - a[0]).hypot(p[1] - a[1]) > radius);
    assert!((p[0] - b[0]).hypot(p[1] - b[1]) > radius);
    assert_eq!(road_in_gap(a, b, p, radius), Some(0.5));
    assert_eq!(road_in_gap(b, a, p, radius), Some(0.5));
    assert!(road_in_gap(a, b, [2.75, 2.19], radius).is_none());
    assert!(road_in_gap(a, b, [6., 0.], radius).is_none());
    assert!(road_in_gap(a, a, a, radius).is_none());
}

impl RailStep<'_> {
    fn actor(&self, id: TramId) -> Option<&Actor> {
        self.before.iter().chain(self.after).find(|a| a.id == id)
    }
    fn front(&self, v: &Actor) -> f64 {
        self.line.wrap(v.station + HALF)
    }
    fn next_halt(&self, v: &mut Actor) {
        next_halt_on(self.line, v)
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
        let line = self.line;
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
        let nearby = self.crossing.filter(|c| c.near(v.parts[1], look));
        let approach = nearby.and_then(|c| {
            let gap = c.approach(v.speed, look, |d| line.at(front + d))?;
            Some((c.driver, gap))
        });
        let mut previous = if near {
            let start = line.at(front);
            [start.x, start.y]
        } else {
            [0.; 2]
        };
        let mut d = 1.;
        while d <= look {
            if let Some((driver, gap)) = approach && d >= gap {
                v.wait_for = Some(driver);
                v.stuck = 0.;
                v.ghost = 0.;
                return Ok(gap);
            }
            let p = line.at(front + d);
            if v.ghost <= 0. || nearby.is_some() {
                for i in ((p.x - 8.) / 20.).floor() as i64..=((p.x + 8.) / 20.).floor() as i64 {
                    for j in ((p.y - 8.) / 20.).floor() as i64..=((p.y + 8.) / 20.).floor() as i64 {
                        {
                            for o in self.spatial.cells(i * 131072 + j) {
                                let duty = nearby.is_some_and(|c| c.driver == o.actor);
                                if o.actor == v.id || v.ghost > 0. && !duty {
                                    continue;
                                }
                                let dx = p.x - o.x;
                                let dy = p.y - o.y;
                                let along = dx * o.c + dy * o.s;
                                let distance = (along - along.clamp(-SECTION / 2., SECTION / 2.))
                                    .hypot(dx * o.s - dy * o.c);
                                if !crossing::clearance(duty, p.angle, o.c, o.s, distance) {
                                    continue;
                                }
                                let other = self
                                    .actor(o.actor)
                                    .ok_or(NetworkError::Invalid("tram spatial owner"))?;
                                // A timeout or ID tie must never allow an NPC to
                                // pass through the staffed tram.
                                if duty {
                                    v.wait_for = Some(other.id);
                                    v.stuck = 0.;
                                    return Ok(d);
                                }
                                if other.wait_for == Some(v.id)
                                    && (v.id.0 > other.id.0
                                        || other.manual.is_some() && other.rider)
                                {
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
                let mut blocked = None;
                // Query the preceding segment and the usual 3 m
                // endpoint neighbourhood in one ordered scan.
                scene.near([p.x, p.y], 6.5, &mut |o| {
                    if blocked.is_some() || matches!(o.kind, ObstacleKind::Tram | ObstacleKind::Piece) {
                        return Ok(());
                    }
                    let radius = 1.3 + o.r;
                    let mut gap = d;
                    if (o.x - p.x).hypot(o.y - p.y) >= radius {
                        if o.kind != ObstacleKind::Car {
                            return Ok(());
                        }
                        let Some(f) = road_in_gap(previous, [p.x, p.y], [o.x, o.y], radius) else {
                            return Ok(());
                        };
                        gap -= (1. - f) * d.min(3.5);
                    }
                    if let Some(k) = o.car_key
                        && old[..count].contains(&Some(k))
                    {
                        Service::push(v, k)?;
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
                    blocked = Some(gap);
                    Ok(())
                })?;
                if let Some(gap) = blocked {
                    return Ok(gap);
                }
                previous = [p.x, p.y];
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
        let line = self.line;
        let h = &line.halts[v.halt];
        if v.dwell > 0. {
            v.speed = 0.;
            if v.hold {
                return Ok(());
            }
            v.dwell -= dt;
            if v.dwell <= 0. && h.to.is_some_and(|to| to != h.station) && v.dwell > -60. && !v.rider
            {
                let b = line.at(h.to.unwrap());
                let a = v.parts[1];
                if scene.seen([a.x, a.y]) || scene.seen([b.x, b.y]) {
                    return Ok(());
                }
            }
            if v.dwell <= 0. {
                v.dwell = 0.;
                if let Some(to) = h.to {
                    v.station = line.wrap(to + HALF);
                    self.next_halt(v);
                } else {
                    v.halt = (v.halt + 1) % line.halts.len();
                }
            }
            return Ok(());
        }
        let front = self.front(v);
        let to = line.ahead(front, h.station);
        if to > line.length - 30. {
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
        let i = line.before(front, false);
        let mut target = line.limits[i].1;
        for k in 1..line.limits.len() {
            let j = (i + k) % line.limits.len();
            let d = line.ahead(front, line.limits[j].0);
            if d > look {
                break;
            }
            target = target.min((line.limits[j].1.powi(2) + 2. * 1.2 * d).sqrt());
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
                Service::push(v, k)?;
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
        v.station = line.wrap(v.station + (v.speed * dt).min(to));
        if gap.is_finite() && v.speed < 0.3 {
            v.late += dt;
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
        if !service.actor(id).is_some_and(|v| v.pictured) {
            return Err(NetworkError::Invalid("tram actual dwelling/visible body"));
        }
        self.take_seat(service,id)
    }
    fn take_seat(&mut self, service: &mut Service, id: TramId) -> Result<(), NetworkError> {
        if self.vehicle.is_some() {
            return Err(NetworkError::Invalid("tram passenger already owns a ride"));
        }
        let v = service
            .actor_mut(id)
            .filter(|v| v.dwell > 0. && !v.rider)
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
        if v.manual.is_some() {
            return Ok(([0; 6], 0));
        }
        let mut result = [0; 6];
        let line = service.line_for(v);
        let count = 6usize.min(line.halts.len().saturating_sub(1));
        let skip = usize::from(v.dwell > 0.);
        for (i, n) in result.iter_mut().take(count).enumerate() {
            *n = (v.halt + skip + i) % line.halts.len();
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
        let v = self.actual(service)?;
        if let Some(d) = v.manual.as_ref().filter(|d| d.duty.is_some()) {
            // Validate again at the actual handover. A pending surface
            // lookup can outlive the keypress that requested the landing.
            return Ok(v.speed == 0. && !d.locked && !d.doors
                && service.line_for(v).stop_gap(v).abs() <= 9.);
        }
        Ok(v.manual.is_some() || v.dwell > 0. || self.held > 10.)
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
                .line_for(v)
                .ahead(service.front(v), service.line_for(v).halts[i].station)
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
        if v.manual.is_some() {
            self.waiting = false;
            self.scale = 1.;
            return Ok(self.scale);
        }
        let want = hold
            || self.destination.is_some()
                && !self.arrived(service)?
                && self.to_destination(service)? > 250.;
        let mut ready = true;
        if want {
            let reach = 150f64.max(v.speed * 6. * 4.);
            let mut d = 0.;
            while d <= reach {
                let p = service.line_for(v).at(v.station + d);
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
        let id=self.vehicle.unwrap();
        // Manual state is destroyed by leave_manual. Only a genuine alighting
        // can finish a roster. Forced interruptions count as early relief.
        service.finish_line9(id,true);
        service.leave_manual(id)?;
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