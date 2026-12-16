//! Scheduled bus fallback and source pavement-sign queries. No live buses/ETAs.
//! Generated UTF-8/finite JSON is admitted separately from the TS shallow parser.
pub mod pilot;
use super::{DecodeError, Limits};
use serde::{
    Deserialize,
    de::{MapAccess, Visitor},
};
use serde_json::Value;
use sop_core::{
    clock::{Clock, WEEK},
    interaction::distance,
    network::{DriveEdge, Polyline},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

// Current genuine Praha feed: 602 raw directions / 7,205 stops. These are local
// DTO bounds; host GraphBudget and scene CPU allowances remain unchanged.
pub const MAX_STOPS: usize = 8192;
pub const MAX_LINES: usize = 1024;
pub const MAX_REFS: usize = 256;
// One shard is parsed at a time. Its work limit and the retained payload
// cap are independent of total encoded traffic through all 64 files.
const MAX_SHARD_CALLS: usize = 200_000;
const MAX_CALLS: usize = 1_200_000;
const MAX_ENCODED: usize = 64 * 1024 * 1024;
const MAX_POINTS: usize = 100_000;
const MAX_TEXT: usize = 4096;
const MAX_BOOK_BYTES: usize = 32 * 1024 * 1024;
const DAY: f64 = 86400.;
fn invalid(s: &'static str) -> DecodeError {
    DecodeError::SourceShape(s)
}
fn text(v: &Value) -> Result<String, DecodeError> {
    let s = v.as_str().ok_or_else(|| invalid("bus text"))?;
    if s.len() > MAX_TEXT {
        return Err(DecodeError::Resource("bus text"));
    }
    Ok(s.into())
}
fn number(v: &Value) -> Result<f64, DecodeError> {
    v.as_f64()
        .filter(|v| v.is_finite())
        .ok_or_else(|| invalid("bus number"))
}
pub struct Line {
    pub reference: String,
    pub destination: String,
    pub path: Polyline,
    pub stops: Vec<Halt>,
}
pub struct Halt {
    pub along: f64,
    pub name: String,
    pub platform: Option<String>,
}
pub struct Routes {
    pub lines: Vec<Line>,
    pub shards: [bool; 64],
    pub pilot: Option<Arc<pilot::Catalogue>>,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct SignDescriptor {
    pub name: String,
    pub routes: Vec<SignRoute>,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct SignRoute {
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(rename = "to")]
    pub destination: String,
    pub preceding: Vec<String>,
    pub following: Vec<String>,
}
impl Routes {
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.pilot.as_ref().map_or(0, |p| {
                p.retained_bytes() + size_of::<pilot::Catalogue>() + 2 * size_of::<usize>()
            })
            + self.lines.capacity() * std::mem::size_of::<Line>()
            + self
                .lines
                .iter()
                .map(|l| {
                    l.reference.capacity() + l.destination.capacity() + l.path.retained_bytes()
                        - std::mem::size_of::<Polyline>()
                        + l.stops.capacity() * std::mem::size_of::<Halt>()
                        + l.stops
                            .iter()
                            .map(|h| {
                                h.name.capacity() + h.platform.as_ref().map_or(0, String::capacity)
                            })
                            .sum::<usize>()
                })
                .sum::<usize>()
    }
    /// Actual BusStops.build input, before StopSign's own locale sorting/paint.
    /// Cold worker only; bus platform IDs are not printed as platform letters.
    pub fn sign_descriptor(&self, stop: &Stop) -> Result<SignDescriptor, DecodeError> {
        if stop.lines.len() > MAX_STOPS {
            return Err(DecodeError::Resource("bus sign contributors"));
        }
        let mut routes: Vec<SignRoute> = Vec::new();
        for member in &stop.lines {
            let l = self
                .lines
                .get(member.line)
                .ok_or_else(|| invalid("bus sign line"))?;
            let i = member.halt;
            if i >= l.stops.len() {
                return Err(invalid("bus sign stop"));
            }
            if routes
                .iter()
                .any(|r| r.reference == l.reference && r.destination == l.destination)
            {
                continue;
            }
            if routes.len() == MAX_REFS {
                return Err(DecodeError::Resource("bus sign routes"));
            }
            routes.push(SignRoute {
                reference: l.reference.clone(),
                destination: l.destination.clone(),
                preceding: l.stops[i.saturating_sub(4)..i]
                    .iter()
                    .map(|s| s.name.clone())
                    .collect(),
                following: l.stops[i + 1..(i + 6).min(l.stops.len())]
                    .iter()
                    .map(|s| s.name.clone())
                    .collect(),
            });
        }
        Ok(SignDescriptor {
            name: stop.name.clone(),
            routes,
        })
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let value = super::parse(
            bytes,
            Limits {
                bytes: 8 * 1024 * 1024,
                lines: MAX_LINES,
                ..Limits::default()
            },
        )?;
        let lines = value["lines"]
            .as_array()
            .ok_or_else(|| invalid("bus lines"))?;
        if lines.len() > MAX_LINES {
            return Err(DecodeError::Resource("bus lines"));
        }
        let mut points = 0;
        let mut stops = 0;
        let mut out = Vec::new();
        for l in lines {
            // Actual parseBusLines skips these shallow invalid lines.
            let Some(pts) = l["pts"].as_array().filter(|p| p.len() >= 2) else {
                continue;
            };
            if !l["ref"].is_string() {
                continue;
            }
            points += pts.len();
            if points > MAX_POINTS {
                return Err(DecodeError::Resource("bus points"));
            }
            let mut path = Vec::with_capacity(pts.len());
            for p in pts {
                let p = p
                    .as_array()
                    .filter(|p| p.len() == 2)
                    .ok_or_else(|| invalid("bus point"))?;
                path.push([number(&p[0])?, number(&p[1])?]);
            }
            let mut halts = Vec::new();
            if let Some(raw) = l["stops"].as_array() {
                for s in raw {
                    let Some(s) = s
                        .as_array()
                        .filter(|s| s.first().is_some_and(Value::is_number))
                    else {
                        continue;
                    };
                    stops += 1;
                    if stops > MAX_STOPS {
                        return Err(DecodeError::Resource("bus stops"));
                    }
                    halts.push(Halt {
                        along: number(&s[0])?,
                        name: text(s.get(1).ok_or_else(|| invalid("bus stop name"))?)?,
                        platform: s.get(2).map(text).transpose()?,
                    });
                }
            }
            out.push(Line {
                reference: text(&l["ref"])?,
                destination: l
                    .get("to")
                    .filter(|v| v.is_string())
                    .map(text)
                    .transpose()?
                    .unwrap_or_default(),
                path: Polyline::new(path).map_err(|_| invalid("bus path"))?,
                stops: halts,
            });
        }
        let mut shards = [false; 64];
        if let Some(list) = value["timetables"].as_array() {
            for s in list {
                let i = s
                    .as_u64()
                    .filter(|i| *i < 64)
                    .ok_or_else(|| invalid("bus shard"))?;
                shards[i as usize] = true;
            }
        }
        let pilot = pilot::Catalogue::decode(&value["pilot227"])?;
        let pilot = (!pilot.trips().is_empty()).then(|| Arc::new(pilot));
        Ok(Self {
            lines: out,
            shards,
            pilot,
        })
    }
}

/// JS for-of visits Unicode scalar characters; charCodeAt(0) uses the leading
/// surrogate for a non-BMP character, rather than both UTF-16 code units.
pub fn shard(platform: &str) -> usize {
    platform.chars().fold(0, |h, c| {
        let n = c as u32;
        let first = if n > 0xffff {
            0xd800 + ((n - 0x10000) >> 10)
        } else {
            n
        };
        (31 * h + first as usize) % 64
    })
}
struct Ordered(Vec<(String, Value)>);
impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Ordered;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("bus object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Ordered, A::Error> {
                let mut out: Vec<(String, Value)> = Vec::new();
                while let Some((k, v)) = a.next_entry::<String, Value>()? {
                    if let Some(old) = out.iter_mut().find(|p| p.0 == k) {
                        old.1 = v
                    } else {
                        // Keep one overflow entry so the outer validator reports a resource error.
                        if out.len() > MAX_REFS {
                            continue;
                        }
                        out.push((k, v))
                    }
                }
                // Object.entries: canonical uint32 index keys precede other keys.
                out.sort_by_key(|(k, _)| {
                    k.parse::<u32>()
                        .ok()
                        .filter(|n| *n < u32::MAX && n.to_string() == *k)
                });
                // Option's None sorts first; rotate numeric entries to the front.
                let first = out
                    .iter()
                    .position(|(k, _)| {
                        k.parse::<u32>()
                            .ok()
                            .is_some_and(|n| n < u32::MAX && n.to_string() == *k)
                    })
                    .unwrap_or(out.len());
                out.rotate_left(first);
                Ok(Ordered(out))
            }
        }
        d.deserialize_map(Object)
    }
}
#[derive(Deserialize)]
struct RawCall(f64, String, String);
// A trip can carry more than one headsign. Share only exact pairs.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Label {
    trip: String,
    headsign: String,
}
struct Call(f64, Arc<Label>);
struct Schedule {
    reference: String,
    number: f64,
    days: [Vec<Call>; 3],
}
pub struct Book {
    platforms: BTreeMap<String, Vec<Schedule>>,
    labels: BTreeSet<Arc<Label>>,
    loaded: [bool; 64],
    bytes: usize,
    calls: usize,
    payload: usize,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct BookStats {
    pub platforms: usize,
    pub calls: usize,
    pub encoded_bytes: usize,
    pub retained_payload: usize,
    pub loaded_shards: usize,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            platforms: BTreeMap::new(),
            labels: BTreeSet::new(),
            loaded: [false; 64],
            bytes: 0,
            calls: 0,
            payload: 0,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Departure<'a> {
    pub reference: &'a str,
    pub headsign: &'a str,
    pub trip: &'a str,
    pub eta: f64,
    pub departure: f64,
    pub hour: u8,
    pub minute: u8,
    pub day: Option<u8>,
    number: f64,
}
impl Book {
    pub fn stats(&self) -> BookStats {
        BookStats {
            platforms: self.platforms.len(),
            calls: self.calls,
            encoded_bytes: self.bytes,
            retained_payload: self.payload,
            loaded_shards: self.loaded.iter().filter(|v| **v).count(),
        }
    }
    pub fn loaded(&self, n: usize) -> bool {
        self.loaded.get(n).copied().unwrap_or(false)
    }
    pub fn insert(&mut self, n: usize, bytes: &[u8]) -> Result<(), DecodeError> {
        if n >= 64 || self.loaded[n] {
            return Err(invalid("duplicate bus shard"));
        }
        if self.bytes.saturating_add(bytes.len()) > MAX_ENCODED {
            return Err(DecodeError::Resource("bus book bytes"));
        }
        let all: RawPlatforms = super::parse_as(
            bytes,
            Limits {
                bytes: 4 * 1024 * 1024,
                nodes: 1_000_000,
                ..Limits::default()
            },
        )?;
        let object = &all.0;
        if self.platforms.len() + object.len() > MAX_STOPS {
            return Err(DecodeError::Resource("bus platforms"));
        }
        let mut calls = 0;
        for (p, lines) in object {
            if p.len() > MAX_TEXT || shard(p) != n {
                return Err(invalid("bus platform shard"));
            }
            let lines = &lines.0;
            if lines.len() > MAX_REFS {
                return Err(DecodeError::Resource("bus platform lines"));
            }
            for (r, days) in lines {
                if r.len() > MAX_TEXT {
                    return Err(DecodeError::Resource("bus ref"));
                }
                for d in ["weekday", "saturday", "sunday"] {
                    if let Some(a) = days.get(d) {
                        let a = a.as_array().ok_or_else(|| invalid("bus calls"))?;
                        calls += a.len();
                    }
                }
            }
        }
        if calls > MAX_SHARD_CALLS || self.calls.saturating_add(calls) > MAX_CALLS {
            return Err(DecodeError::Resource("bus calls"));
        }
        // Keep a shard private until every tuple, platform and invoice passes.
        let mut additions = BTreeSet::<Arc<Label>>::new();
        let mut charge = 0usize;
        let mut pending = Vec::with_capacity(all.0.len());
        for (platform, lines) in all.0 {
            let mut schedules = Vec::with_capacity(lines.0.len());
            for (reference, mut byday) in lines.0 {
                let mut days: [Vec<Call>; 3] = std::array::from_fn(|_| Vec::new());
                for (i, key) in ["weekday", "saturday", "sunday"].iter().enumerate() {
                    if let Some(v) = byday.as_object_mut().and_then(|o| o.remove(*key)) {
                        let Value::Array(values) = v else {
                            return Err(invalid("bus calls"));
                        };
                        days[i]
                            .try_reserve_exact(values.len())
                            .map_err(|_| DecodeError::Resource("bus call slots"))?;
                        for value in values {
                            let RawCall(at, headsign, trip) = serde_json::from_value(value)
                                .map_err(|_| invalid("bus call tuple"))?;
                            if !at.is_finite()
                                || !(0. ..=WEEK).contains(&at)
                                || headsign.len() > MAX_TEXT
                                || trip.len() > MAX_TEXT
                            {
                                return Err(invalid("bus call profile"));
                            }
                            let label = Label { trip, headsign };
                            let label = if let Some(existing) =
                                self.labels.get(&label).or_else(|| additions.get(&label))
                            {
                                Arc::clone(existing)
                            } else {
                                // Account for Arc counters, tree slots and allocation overhead.
                                charge += label.trip.capacity()
                                    + label.headsign.capacity()
                                    + size_of::<Label>()
                                    + 96;
                                if self.payload + charge > MAX_BOOK_BYTES {
                                    return Err(DecodeError::Resource("bus retained labels"));
                                }
                                let value = Arc::new(label);
                                additions.insert(Arc::clone(&value));
                                value
                            };
                            days[i].push(Call(at, label));
                        }
                    }
                }
                schedules.push(Schedule {
                    number: sop_core::money::number_from_string(&reference),
                    reference,
                    days,
                });
            }
            pending.push((platform, schedules));
        }
        let payload = pending
            .iter()
            .map(|(p, s)| {
                p.capacity()
                    + 128
                    + s.capacity() * std::mem::size_of::<Schedule>()
                    + s.iter()
                        .map(|l| {
                            l.reference.capacity()
                                + l.days
                                    .iter()
                                    .map(|d| d.capacity() * std::mem::size_of::<Call>())
                                    .sum::<usize>()
                        })
                        .sum::<usize>()
            })
            .sum::<usize>();
        let payload = payload + charge;
        if self.payload.saturating_add(payload) > MAX_BOOK_BYTES {
            return Err(DecodeError::Resource("bus retained payload"));
        }
        self.labels.extend(additions);
        for (p, s) in pending {
            self.platforms.insert(p, s);
        }
        self.loaded[n] = true;
        self.bytes += bytes.len();
        self.calls += calls;
        self.payload += payload;
        Ok(())
    }
    /// Full source scheduled fallback; fixed caller scratch, no per-query heap.
    pub fn departures<'a>(
        &'a self,
        platform: &str,
        clock: &Clock,
        out: &mut [Option<Departure<'a>>; MAX_REFS],
    ) -> Result<usize, DecodeError> {
        out.fill(None);
        if !clock.t.is_finite() || !(0.0..WEEK).contains(&clock.t) {
            return Err(invalid("bus clock"));
        }
        let Some(lines) = self.platforms.get(platform) else {
            return Ok(0);
        };
        let day = (clock.t / DAY).floor() as i32;
        let mut count = 0;
        for l in lines {
            let mut next: Option<(&Call, f64)> = None;
            for offset in -1..=7 {
                let service = day + offset;
                let start = f64::from(service) * DAY;
                let kind = match (service + 7) % 7 {
                    5 => 1,
                    6 => 2,
                    _ => 0,
                };
                if let Some(c) = l.days[kind].iter().find(|c| start + c.0 >= clock.t) {
                    let at = start + c.0;
                    if next.is_none_or(|(_, old)| at - clock.t < old - clock.t) {
                        next = Some((c, at));
                    }
                }
                if next.is_some_and(|(_, at)| at < start + DAY) {
                    break;
                }
            }
            if let Some((c, at)) = next {
                let minute = ((at % DAY) / 60.).floor() as u32;
                let due = (at / DAY).floor() as i32;
                let row = Departure {
                    reference: &l.reference,
                    headsign: &c.1.headsign,
                    trip: &c.1.trip,
                    eta: at - clock.t,
                    departure: at,
                    hour: (minute / 60) as u8,
                    minute: (minute % 60) as u8,
                    day: (due != day).then_some((due % 7) as u8),
                    number: l.number,
                };
                let mut i = count;
                while i > 0 {
                    let old = out[i - 1].unwrap();
                    let difference = row.eta - old.eta;
                    let before =
                        difference < 0. || (difference == 0. && row.number - old.number < 0.);
                    if !before {
                        break;
                    }
                    out[i] = out[i - 1];
                    i -= 1;
                }
                out[i] = Some(row);
                count += 1;
            }
        }
        Ok(count)
    }
}
struct RawPlatforms(Vec<(String, Ordered)>);
impl<'de> Deserialize<'de> for RawPlatforms {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = RawPlatforms;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("bus platforms")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<RawPlatforms, A::Error> {
                let mut out: Vec<(String, Ordered)> = Vec::new();
                while let Some((k, v)) = a.next_entry::<String, Ordered>()? {
                    if let Some(old) = out.iter_mut().find(|p| p.0 == k) {
                        old.1 = v
                    } else {
                        if out.len() > MAX_STOPS {
                            continue;
                        }
                        out.push((k, v))
                    }
                }
                Ok(RawPlatforms(out))
            }
        }
        d.deserialize_map(Object)
    }
}

pub struct Stop {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub name: String,
    pub platform: Option<String>,
    pub placed: bool,
    /// Ordered source BusStop.lines contributors; render workers use these to
    /// build source ref/to and four preceding/five following stop names.
    pub lines: Vec<StopLine>,
}
#[derive(Clone, Copy, Debug)]
pub struct StopLine {
    pub line: usize,
    pub halt: usize,
}
pub struct Stops {
    pub stops: Vec<Stop>,
    cells: BTreeMap<(i32, i32), Vec<usize>>,
    // BusStops.retryAt is indexed by the immutable merged platform order.
    // Only unplaced stops consult it. Charge the exact catalogue length.
    retry_at: Box<[f64]>,
}
/// Source BusStops.sync, TramStops.sync and nearStops use the same open
/// square around camPos. A chase eye and a radial proximity query disagree
/// at the edges, including whether passengers should keep their holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StopView {
    pub centre: [f64; 2],
    pub reach: f64,
}
impl StopView {
    pub fn from_city((centre, radius): ([f64; 2], f64)) -> Self {
        Self { centre, reach: radius + 60. }
    }
    pub fn shows(self, x: f64, y: f64) -> bool {
        (x - self.centre[0]).abs() < self.reach && (y - self.centre[1]).abs() < self.reach
    }
    pub fn expanded(self, metres: f64) -> Self {
        Self { reach: self.reach + metres, ..self }
    }
}
#[cfg(test)]
mod placement_tests {
    use super::*;
    #[test]
    fn missing_streets_never_hold_new_signs_or_the_next_batch() {
        let stops = (0..35).map(|id| Stop {
            x: id as f64, y: 0., angle: 0., name: id.to_string(),
            platform: None, placed: false, lines: vec![],
        }).collect();
        let mut s = Stops { stops, cells: BTreeMap::new(), retry_at: vec![0.;35].into_boxed_slice() };
        let narrow = StopView { centre: [0.,0.], reach: 1. };
        let all = narrow.expanded(40.);
        let mut cursor = 0;
        let mut ids = [0;16];
        assert_eq!(s.placement_batch(narrow,0.,&mut cursor,&mut ids),(1,0.25));
        assert_eq!(ids[0],0);
        for first in [1,17] {
            assert_eq!(s.placement_batch(all,0.01,&mut cursor,&mut ids),(16,0.01));
            assert_eq!(ids,std::array::from_fn(|i|first+i));
        }
        let bytes = s.retained_bytes();
        assert_eq!(s.placement_batch(all,0.02,&mut cursor,&mut ids),(2,0.25));
        assert_eq!(ids[..2],[33,34]);
        s.stops[1].placed = true;
        assert_eq!(s.placement_batch(all,0.249,&mut cursor,&mut ids),(0,0.25));
        assert_eq!(s.placement_batch(all,0.25,&mut cursor,&mut ids),(1,0.26));
        assert_eq!(ids[0],0);
        s.reset_retries();
        assert_eq!(s.placement_batch(all,0.,&mut cursor,&mut ids).0,16);
        assert!(!ids.contains(&1));
        assert_eq!(s.retained_bytes(),bytes);
    }
}
impl Stops {
    /// Preserve catalogue order for the shared passenger RNG. Grid cell
    /// order is suitable for proximity queries but not for opening queues.
    pub fn in_view(&self, view: StopView) -> impl Iterator<Item = (usize, &Stop)> {
        self.stops.iter().enumerate().filter(move |(_, s)| view.shows(s.x, s.y))
    }

    /// Real capacities plus a conservative typed maximum node per BTree key
    /// (the pinned std B-tree has11 key/value entries and12 child pointers).
    /// Allocator/backend RSS is separate from this logical retained owner.
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.stops.capacity() * std::mem::size_of::<Stop>()
            + std::mem::size_of_val(&*self.retry_at)
            + self
                .stops
                .iter()
                .map(|s| {
                    s.name.capacity()
                        + s.platform.as_ref().map_or(0, String::capacity)
                        + s.lines.capacity() * std::mem::size_of::<StopLine>()
                })
                .sum::<usize>()
            + self.cells.len()
                * std::mem::size_of::<([((i32, i32), Vec<usize>); 11], [usize; 12], [usize; 4])>()
            + self
                .cells
                .values()
                .map(|v| v.capacity() * std::mem::size_of::<usize>())
                .sum::<usize>()
    }
    pub fn prepare(routes: &Routes) -> Self {
        let mut out = Self {
            stops: Vec::new(),
            cells: BTreeMap::new(),
            retry_at: Box::default(),
        };
        for (line, l) in routes.lines.iter().enumerate() {
            for (halt, h) in l.stops.iter().enumerate() {
                let p = l.path.at(h.along);
                let mut same = None;
                out.near(p.x, p.y, 25., |id, s| {
                    if same.is_none()
                        && h.platform
                            .as_ref()
                            .filter(|p| !p.is_empty())
                            .zip(s.platform.as_ref().filter(|p| !p.is_empty()))
                            .map_or_else(
                                || s.name == h.name && (s.angle - p.ang).cos() > 0.5,
                                |(a, b)| a == b,
                            )
                    {
                        same = Some(id)
                    }
                });
                if let Some(id) = same {
                    out.stops[id].lines.push(StopLine { line, halt });
                    continue;
                }
                let i = out.stops.len();
                out.stops.push(Stop {
                    x: p.x,
                    y: p.y,
                    angle: p.ang,
                    name: h.name.clone(),
                    platform: h.platform.clone(),
                    placed: false,
                    lines: vec![StopLine { line, halt }],
                });
                out.cells.entry(cell(p.x, p.y)).or_default().push(i);
            }
        }
        out.retry_at = vec![0.; out.stops.len()].into_boxed_slice();
        out
    }

    pub fn reset_retries(&mut self) {
        self.retry_at.fill(0.);
    }

    /// The caller sets placed on success, so only failures will observe
    /// the deadline. The cursor limits work without delaying a fresh view.
    pub fn placement_batch(&mut self, view: StopView, now: f64, cursor: &mut usize, out: &mut [usize; 16]) -> (usize, f64) {
        let mut next = f64::INFINITY;
        let mut n = 0;
        let count = self.stops.len();
        for _ in 0..count {
            let id = *cursor % count;
            *cursor = (id + 1) % count;
            let stop = &self.stops[id];
            if stop.placed || !view.shows(stop.x, stop.y) {
                continue;
            }
            let at = &mut self.retry_at[id];
            if *at <= now {
                *at = now + 0.25;
                out[n] = id;
                n += 1;
                if n == out.len() {
                    return (n, now);
                }
            }
            next = next.min(*at);
        }
        (n, next)
    }
    pub fn near(&self, x: f64, y: f64, r: f64, mut visit: impl FnMut(usize, &Stop)) {
        let a = cell(x - r - 15., y - r - 15.);
        let b = cell(x + r + 15., y + r + 15.);
        for i in a.0..=b.0 {
            for j in a.1..=b.1 {
                if let Some(ids) = self.cells.get(&(i, j)) {
                    for id in ids {
                        let s = &self.stops[*id];
                        if distance(s.x - x, s.y - y) < r {
                            visit(*id, s)
                        }
                    }
                }
            }
        }
    }
    pub fn at(&self, x: f64, y: f64, keep: Option<usize>) -> Option<usize> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        if let Some(i) = keep.filter(|i| {
            self.stops
                .get(*i)
                .is_some_and(|s| s.placed && distance(s.x - x, s.y - y) < 15.)
        }) {
            return Some(i);
        }
        let mut best = None;
        let mut d = 9.;
        self.near(x, y, 9., |i, s| {
            let n = distance(s.x - x, s.y - y);
            if s.placed && n < d {
                d = n;
                best = Some(i)
            }
        });
        best
    }
}
fn cell(x: f64, y: f64) -> (i32, i32) {
    ((x / 50.).floor() as i32, (y / 50.).floor() as i32)
}
pub trait Ground {
    fn loaded(&mut self, x: f64, y: f64) -> bool;
    fn on_road(&mut self, x: f64, y: f64) -> Option<bool>;
    fn solid(&mut self, x: f64, y: f64) -> bool;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Placed,
    MissingGraph,
    MissingGround,
    MissingRoad,
    NoPavement,
}
/// Caller supplies complete source-ordered edgesNear(stop.x,stop.y,30).
pub fn place(
    stop: &mut Stop,
    edges: &[Arc<DriveEdge>],
    ground: &mut impl Ground,
) -> Result<Placement, DecodeError> {
    place_near(stop, edges.iter(), ground)
}

/// Preserve TileWorld.around receipt order, including repeated lane owners.
/// No intermediate road array or additional ownership survives the query.
pub fn place_near<'a>(
    stop: &mut Stop,
    edges: impl Iterator<Item=&'a Arc<DriveEdge>>,
    ground: &mut impl Ground,
) -> Result<Placement, DecodeError> {
    if stop.placed {
        return Ok(Placement::Placed);
    }
    // Budget the actual projection work across all nearby receipts. The
    // native host admits at most sixteen independent platform queries.
    let mut remaining = 262_144usize;
    let mut best = None;
    let mut best_d = f64::INFINITY;
    for e in edges {
        remaining = remaining.checked_sub(e.path().pts().len())
            .ok_or(DecodeError::Resource("stop projection points"))?;
        let sop_core::buses::Projection { s: at, d } =
            sop_core::buses::project(e.path(), stop.x, stop.y, 0., e.path().length());
        if d > 8. || d >= best_d || (e.path().at(at).ang - stop.angle).cos() < 0.7 {
            continue;
        }
        best_d = d;
        best = Some((e, at));
    }
    let Some((e, at)) = best else {
        return Ok(Placement::MissingGraph);
    };
    let q = e.path().at(at);
    let rx = q.ang.sin();
    let ry = -q.ang.cos();
    let xy = |d: f64| (q.x + rx * d, q.y + ry * d);
    let mut off = 1.8f64.max(
        e.raw()
            .kerb
            .and_then(|k| k[0])
            .unwrap_or(e.raw().width / 2.)
            - e.lane_offset()
            + 0.8,
    );
    let (x, y) = xy(off + 2.);
    if !ground.loaded(q.x, q.y) || !ground.loaded(x, y) {
        return Ok(Placement::MissingGround);
    }
    while off < 16. {
        let (x, y) = xy(off);
        match ground.on_road(x, y) {
            Some(true) => off += 0.25,
            Some(false) => break,
            None => return Ok(Placement::MissingRoad),
        }
    }
    let (x, y) = xy(off);
    match ground.on_road(x, y) {
        Some(true) => return Ok(Placement::NoPavement),
        Some(false) => {}
        None => return Ok(Placement::MissingRoad),
    }
    let kerb = off;
    off += 0.4;
    while off > kerb + 0.1 {
        let (x, y) = xy(off);
        if !ground.solid(x, y) {
            match ground.on_road(x, y) {
                Some(true) => {}
                Some(false) => break,
                None => return Ok(Placement::MissingRoad),
            }
        }
        off -= 0.1;
    }
    (stop.x, stop.y) = xy(off);
    stop.angle = q.ang;
    stop.placed = true;
    Ok(Placement::Placed)
}

#[cfg(test)]
mod book_tests {
    use super::*;
    #[test]
    fn exact_pairs_are_shared_and_rejected_shards_do_not_publish_any_labels() {
        let mut book = Book::default();
        book.insert(
            shard("A"),
            br#"{"A":{"227":{"weekday":[[1,"East","T"],[2,"East","T"],[3,"West","T"]]}}}"#,
        )
        .unwrap();
        let data = &book.platforms["A"][0].days[0];
        assert!(Arc::ptr_eq(&data[0].1, &data[1].1));
        assert!(!Arc::ptr_eq(&data[0].1, &data[2].1));
        let before = book.stats();
        assert!(
            book.insert(
                shard("B"),
                br#"{"B":{"227":{"weekday":[[4,"Unknown","X"],[-1,"East","T"]]}}}"#
            )
            .is_err()
        );
        assert_eq!(book.labels.len(), 2);
        assert_eq!(book.stats().retained_payload, before.retained_payload);
        assert!(!book.loaded(shard("B")));
        book.insert(shard("B"), br#"{"B":{"227":{"weekday":[[4,"East","T"]]}}}"#)
            .unwrap();
        assert!(Arc::ptr_eq(
            &book.platforms["A"][0].days[0][0].1,
            &book.platforms["B"][0].days[0][0].1
        ));
    }

    #[test]
    #[ignore = "Prague PID feed dated 25 November 2026, prepared by pipeline/build_buses.py"]
    fn prague_all_calls_and_both_227_directions() {
        let base = std::path::PathBuf::from(std::env::var_os("SOP_TEST_PID").unwrap());
        let routes = Routes::decode(&std::fs::read(base.join("buses.json")).unwrap()).unwrap();
        let mut book = Book::default();
        for (i, present) in routes.shards.iter().enumerate() {
            assert!(*present);
            book.insert(
                i,
                &std::fs::read(base.join(format!("bus-timetable-{i}.json"))).unwrap(),
            )
            .unwrap();
        }
        let pilot = routes.pilot.as_ref().unwrap();
        assert_eq!(pilot.trips().len(), 101);
        let mut service = pilot::Pilot::<u32>::new(pilot);
        let mut found = false;
        service
            .update(
                18180.,
                |_| panic!(),
                |_, _| true,
                Some("U132Z2P"),
                |r| {
                    let trip = &pilot.trips()[r.schedule.key.trip];
                    if trip.id == "227_111_260615" {
                        assert_eq!((r.along, r.max), (336.4, 348.4));
                        found = true;
                    }
                    Some((r.schedule.key.trip as u32, r.along))
                },
            )
            .unwrap();
        assert!(found);
        // TS BusPilot.update sampled at every minute of the service week,
        // waiting at Hájová. Reject every offer to include upstream retries.
        let mut service = pilot::Pilot::<u32>::new(pilot);
        let mut trace = String::new();
        for now in (0..604800).step_by(60) {
            service
                .update(
                    f64::from(now),
                    |_| panic!(),
                    |_, _| true,
                    Some("U132Z2P"),
                    |r| {
                        use std::fmt::Write;
                        let key = r.schedule.key;
                        writeln!(
                            trace,
                            "{now},{}:{},{},{}",
                            key.day,
                            pilot.trips()[key.trip].id,
                            (r.along * 1000.).round() as i64,
                            (r.max * 1000.).round() as i64
                        )
                        .unwrap();
                        None
                    },
                )
                .unwrap();
        }
        assert_eq!(trace.lines().count(), 14050);
        let hash = crate::asset_hash::sha256(trace.as_bytes())
            .map(|b| format!("{b:02x}"))
            .join("");
        assert_eq!(
            hash,
            "b8bbd9c55f76c8ccb4d910c76a6ab4c5f0855c231af4edabc917330e1aa88fe5"
        );
        let stats = book.stats();
        eprintln!("{stats:?}, {} shared labels", book.labels.len());
        assert_eq!(
            (stats.loaded_shards, stats.calls, stats.platforms),
            (64, 856174, 3095)
        );
        assert_eq!(book.labels.len(), 38221);
        assert!(stats.retained_payload <= MAX_BOOK_BYTES);
        for (platform, time, dest, id) in [
            ("U132Z2P", 18180., "Háje", "227_111_260615"),
            ("U286Z5", 18240., "Nedvězí", "227_45_260615"),
        ] {
            let mut rows = [None; MAX_REFS];
            let n = book
                .departures(
                    platform,
                    &Clock {
                        t: time,
                        linked_time: false,
                    },
                    &mut rows,
                )
                .unwrap();
            let row = rows[..n]
                .iter()
                .flatten()
                .find(|r| r.reference == "227")
                .unwrap();
            assert_eq!(
                (row.departure, row.eta, row.headsign, row.trip),
                (time, 0., dest, id)
            );
        }
    }
}
