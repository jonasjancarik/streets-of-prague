//! Owned source street graph preparation and queries. No traffic/movement policy.
use crate::interaction::distance;
use serde::{Deserialize, Serialize};
mod graph;
mod lanes;
pub use lanes::{SurveyLane,Stretch,kerb_middle,each_way};
pub(crate) use graph::Lease as OwnedAllocation;
pub use graph::no_strolling;
pub use graph::{
    BudgetUsage, DriveBatch, DriveEdge, DriveGraph, DriveGraphIdentity, EdgeSerial, GraphBudget,
    GraphLimits, GraphMemory, ReleaseError, WalkBatch, WalkEdge, WalkGraph, WalkGraphIdentity,
    admit_batch,
};
pub type Point = [f64; 2];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParkingOrientation {
    Parallel,
    Diagonal,
    Perpendicular,
    No,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawStreetEdge {
    pub id: String,
    pub u: String,
    pub v: String,
    pub hw: String,
    pub pts: Vec<Point>,
    pub width: f64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub lanes: Option<f64>,
    #[serde(default)]
    pub oneway: bool,
    #[serde(default)]
    pub maxspeed: Option<f64>,
    #[serde(default)]
    pub bridge: bool,
    #[serde(default)]
    pub tunnel: bool,
    #[serde(default)]
    pub level: Option<i32>,
    #[serde(default)]
    pub levels: Option<Vec<(f64, i32)>>,
    #[serde(default)]
    pub surface: Option<String>,
    #[serde(default)]
    pub park: Option<[Option<ParkingOrientation>; 2]>,
    #[serde(default)]
    pub kerb: Option<[Option<f64>; 2]>,
    #[serde(default)]
    pub deck: Option<Vec<[f64; 4]>>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    #[serde(alias="sourceSplit")]
    pub split:Option<[f64;2]>,
    #[serde(default,rename="sourceLane",skip_serializing_if="Option::is_none")]
    pub source_lane:Option<Box<SurveyLane>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkError {
    Invalid(&'static str),
    Limit(&'static str),
}
impl std::fmt::Display for NetworkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for NetworkError {}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PathPoint {
    pub x: f64,
    pub y: f64,
    pub ang: f64,
}
#[derive(Clone, Debug, Serialize)]
pub struct Polyline {
    pts: Vec<Point>,
    cum: Vec<f64>,
    angs: Vec<f64>,
    length: f64,
}
impl crate::walk_geometry::Key<'_> {
    /// Local, trusted offline experiment. A miss or invalid record uses
    /// Polyline::new at the caller. Never creates a graph or support receipt.
    pub fn decode_path(&self, bytes: &[u8]) -> Option<Polyline> {
        let samples = self.decode(bytes)?;
        Some(Polyline {
            pts: self.pts.to_vec(),
            cum: samples.cum,
            angs: samples.angs,
            length: samples.length,
        })
    }
}

impl Polyline {
    pub fn new(pts: Vec<Point>) -> Result<Self, NetworkError> {
        if pts.len() < 2 || pts.iter().flatten().any(|x| !x.is_finite()) {
            return Err(NetworkError::Invalid("polyline"));
        }
        if pts.len() > 65_536 {
            return Err(NetworkError::Limit("polyline points"));
        }
        let mut cum = Vec::with_capacity(pts.len());
        let mut angs = Vec::with_capacity(pts.len());
        cum.push(0.);
        angs.push(0.);
        for p in pts.windows(2) {
            let dx = p[1][0] - p[0][0];
            let dy = p[1][1] - p[0][1];
            if !(dx * dx + dy * dy).is_finite() {
                return Err(NetworkError::Invalid("polyline segment"));
            }
            cum.push(cum[cum.len() - 1] + distance(dx, dy));
            angs.push(dy.atan2(dx));
        }
        let length = cum[cum.len() - 1];
        if !length.is_finite() {
            return Err(NetworkError::Invalid("polyline length"));
        }
        Ok(Self {
            pts,
            cum,
            angs,
            length,
        })
    }
    pub fn pts(&self) -> &[Point] {
        &self.pts
    }
    /// Actual retained point/cumulative/angle capacities for an owned metadata
    /// consumer. This does not allocate, mutate geometry or mint graph ownership.
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.pts.capacity()*std::mem::size_of::<Point>()
            +(self.cum.capacity()+self.angs.capacity())*std::mem::size_of::<f64>()
    }
    pub fn cum(&self) -> &[f64] {
        &self.cum
    }
    pub fn angs(&self) -> &[f64] {
        &self.angs
    }
    pub fn length(&self) -> f64 {
        self.length
    }
    pub fn at(&self, s: f64) -> PathPoint {
        let s = clamp(s, 0., self.length);
        let mut lo = 1;
        let mut hi = self.cum.len() - 1;
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if self.cum[mid] < s {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        let a = self.pts[lo - 1];
        let b = self.pts[lo];
        let den = self.cum[lo] - self.cum[lo - 1];
        let t = (s - self.cum[lo - 1]) / if den == 0. { 1. } else { den };
        PathPoint {
            x: a[0] + (b[0] - a[0]) * t,
            y: a[1] + (b[1] - a[1]) * t,
            ang: self.angs[lo],
        }
    }
}
pub fn clamp(v: f64, a: f64, b: f64) -> f64 {
    a.max(b.min(v))
}
pub fn offset_line(pts: &[Point], d: f64) -> Vec<Point> {
    (0..pts.len()).map(|i| offset_point(pts, i, d)).collect()
}
/// Point `i` of `offset_line(pts, d)`, for readers that must not allocate the
/// whole offset path (same arithmetic, so the same bits).
pub fn offset_point(pts: &[Point], i: usize, d: f64) -> Point {
    let p = pts[i];
    if d == 0. {
        return p;
    }
    let a = pts[i.saturating_sub(1)];
    let b = pts[(i + 1).min(pts.len() - 1)];
    let length = distance(b[0] - a[0], b[1] - a[1]);
    let length = if length == 0. { 1. } else { length };
    [
        p[0] + (b[1] - a[1]) / length * d,
        p[1] - (b[0] - a[0]) / length * d,
    ]
}
pub fn lane_offset(e: &RawStreetEdge) -> f64 {
    offset_with_middle(e,kerb_middle(e))
}
pub fn offset_with_middle(e:&RawStreetEdge,middle:f64)->f64{
    if let Some(l)=&e.source_lane{return l.offset;}
    let n = e.lanes.unwrap_or(0.);
    let w = carriageway(e);
    let off = if narrow(e) {
        (w / 2. - 0.95).max(0.5)
    } else if e.oneway {
        let lanes = (if n == 0. { 1. } else { n }).max(1.);
        let lw = w / lanes;
        w / 2. - lw * (((lanes - 1.) / 2.).floor() + 0.5)
    } else {
        let [mine,other]=each_way(e.lanes,e.split);
        let lw = w / (mine+other);
        clamp(w/2.-lw/2., 1.6, w / 2. - 1.)
    };
    let off=off+middle;
    e.kerb
        .and_then(|k| k[0])
        .map_or(off, |right| off.min((right - 1.).max(0.5)))
}
fn carriageway(e: &RawStreetEdge) -> f64 {
    if let Some(w)=e.source_lane.as_ref().and_then(|l|l.width){return w;}
    e.kerb
        .and_then(|k| k[0].zip(k[1]))
        .map_or(e.width, |(a, b)| e.width.min(a + b))
}
fn narrow(e: &RawStreetEdge) -> bool {
    !e.oneway && carriageway(e) < 4.6
}
pub fn drive_speed(e: &RawStreetEdge) -> f64 {
    let class = match e.hw.as_str() {
        "motorway" => 22.,
        "trunk" => 17.,
        "primary" => 14.,
        "secondary" => 13.,
        "tertiary" | "motorway_link" => 12.,
        "trunk_link" => 11.,
        "primary_link" => 10.,
        "secondary_link" | "tertiary_link" | "residential" | "unclassified" => 9.,
        "living_street" | "service" => 5.,
        _ => 9.,
    };
    let speed = e
        .maxspeed
        .filter(|v| *v != 0.)
        .map_or(class, |v| (v / 3.6).min(class));
    if let Some(l)=&e.source_lane{return l.speed;}
    if narrow(e) { speed.min((5.+(carriageway(e)-3.)*2.1).clamp(5.,8.33)) } else { speed }
}
pub fn lane_levels(e: &RawStreetEdge, lane: &Polyline) -> Option<Vec<(f64, i32)>> {
    if let Some(l)=&e.source_lane{return l.levels.clone();}
    let spans = e.levels.as_ref()?;
    if spans.is_empty() || lane.pts==e.pts {
        return Some(spans.clone());
    }
    let mut i = 1;
    let mut start = 0.;
    let mut end = distance(e.pts[1][0] - e.pts[0][0], e.pts[1][1] - e.pts[0][1]);
    Some(
        spans
            .iter()
            .map(|&(s, level)| {
                while s > end && i < e.pts.len() - 1 {
                    start = end;
                    end += distance(e.pts[i + 1][0] - e.pts[i][0], e.pts[i + 1][1] - e.pts[i][1]);
                    i += 1;
                }
                let den = end - start;
                let f = clamp((s - start) / if den == 0. { 1. } else { den }, 0., 1.);
                (lane.cum[i - 1] + f * (lane.cum[i] - lane.cum[i - 1]), level)
            })
            .collect(),
    )
}
pub fn level_on_lane(e: &DriveEdge, s: f64) -> Option<i32> {
    if let Some(spans) = e.lane_levels().or(e.raw().levels.as_deref()) {
        for &(start, level) in spans.iter().rev() {
            if start <= s {
                return Some(level);
            }
        }
    }
    e.raw().level
}
pub fn road_hint(e: &DriveEdge, s: f64) -> crate::support::Hint {
    use crate::support::{Hint, Kind};
    level_on_lane(e, s)
        .map(Hint::Number)
        .unwrap_or(Hint::Kind(if e.raw().bridge {
            Kind::Bridge
        } else if e.raw().tunnel {
            Kind::Tunnel
        } else {
            Kind::Ground
        }))
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Projection {
    pub s: f64,
    pub d: f64,
    pub ang: f64,
}
pub fn project(path: &Polyline, x: f64, y: f64, s0: f64, s1: f64) -> Projection {
    path.window(s0, s1).project(x, y)
}

/// Both assist.ts and buses.ts keep whole segments touching either end,
/// including repeated stations. They differ in distance arithmetic.
pub(crate) struct Window<'a> {
    pub(crate) path: &'a Polyline,
    pub(crate) from: f64,
    pub(crate) segments: std::ops::Range<usize>,
}
impl Polyline {
    pub(crate) fn window(&self, from: f64, to: f64) -> Window<'_> {
        let n = self.cum.len() - 1;
        let start = if from <= 0. { 0 } else { self.cum[1..].partition_point(|s| *s < from) };
        let end = if to >= self.length || to.is_nan() { n }
            else { self.cum[..n].partition_point(|s| *s <= to) };
        Window { path: self, from, segments: start..end }
    }
}
impl Window<'_> {
    pub(crate) fn cost(&self) -> usize {
        if self.segments.start == 0 && self.segments.end == self.path.pts.len()-1 {
            self.path.pts.len()
        } else {
            self.segments.len() + 2 * (1 + self.path.pts.len().ilog2() as usize)
        }
    }
    pub(crate) fn project(self, x: f64, y: f64) -> Projection {
        let path = self.path;
        let mut best = Projection {
            s: 0.,
            d: f64::INFINITY,
            ang: 0.,
        };
        for i in self.segments {
            let p = &path.pts[i..=i+1];
            let dx = p[1][0] - p[0][0];
            let dy = p[1][1] - p[0][1];
            let len2 = dx * dx + dy * dy;
            let len2 = if len2 == 0. { 1. } else { len2 };
            let t = clamp(((x - p[0][0]) * dx + (y - p[0][1]) * dy) / len2, 0., 1.);
            let d = distance(x - p[0][0] - dx * t, y - p[0][1] - dy * t);
            if d < best.d {
                best = Projection {
                    s: path.cum[i] + t * len2.sqrt(),
                    d,
                    ang: dy.atan2(dx),
                };
            }
        }
        best
    }
}
pub fn seg_dist(x: f64, y: f64, a: Point, b: Point) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let den = dx * dx + dy * dy;
    let t = clamp(
        ((x - a[0]) * dx + (y - a[1]) * dy) / if den == 0. { 1. } else { den },
        0.,
        1.,
    );
    distance(x - a[0] - dx * t, y - a[1] - dy * t)
}
pub fn slice_path(poly: &Polyline, s0: f64, s1: f64) -> Vec<Point> {
    let a = poly.at(s0);
    let b = poly.at(s1);
    let mut out = vec![[a.x, a.y]];
    if s1 >= s0 {
        for (i, p) in poly.pts.iter().enumerate() {
            if poly.cum[i] > s0 && poly.cum[i] < s1 {
                out.push(*p);
            }
        }
    } else {
        for (i, p) in poly.pts.iter().enumerate().rev() {
            if poly.cum[i] < s0 && poly.cum[i] > s1 {
                out.push(*p);
            }
        }
    }
    out.push([b.x, b.y]);
    out
}
pub fn turn_of(a: f64, b: f64) -> f64 {
    (b - a).sin().atan2((b - a).cos())
}
pub fn road_weight(hw: &str) -> f64 {
    match hw {
        "motorway" | "trunk" | "primary" => 3.,
        "secondary" => 2.5,
        "tertiary" | "motorway_link" | "trunk_link" | "primary_link" | "secondary_link" => 2.,
        "tertiary_link" => 1.5,
        "living_street" | "service" => 0.3,
        _ => 1.,
    }
}
fn main_road(hw: &str) -> bool {
    matches!(
        hw,
        "trunk"
            | "primary"
            | "secondary"
            | "tertiary"
            | "trunk_link"
            | "primary_link"
            | "secondary_link"
            | "tertiary_link"
            | "busway"
    )
}
pub fn junction_trim(e: &DriveEdge, f: &DriveEdge, main: bool) -> f64 {
    (if main { 11_f64 } else { 7. })
        .min(e.path().length / 3.)
        .min(f.path().length / 3.)
}
/// A divided street can be surveyed as two one-way roads sharing a
/// junction. Join their through lanes where opposing bodies already
/// fit side by side, on both entry and exit. On the divided approach
/// the signal stop is clamped to the last usable point of the lane.
pub fn junction_stations(
    from: &DriveEdge, to: &DriveEdge, main: bool, start: f64,
) -> (f64, f64) {
    let trim = junction_trim(from, to, main);
    let (end, next) = junction_extent(from.path(), to.path(), trim, start);
    if from.raw().oneway == to.raw().oneway || from.raw().level != to.raw().level {
        return through_lane_shift(from, to, start, end, next).unwrap_or((end, next));
    }
    if to.raw().oneway {
        let a = from.path().at(end);
        let Some(split) = split_station(to, a, next, false) else { return (end, next) };
        let b = to.path().at(split);
        // Where a survey included the whole junction the last metres
        // of the approach can follow the outside kerb around the corner.
        // If the through lane resumes a full lane to the left, begin the
        // merge upstream as well. Keep space for the previous junction.
        let across = (b.y - a.y) * a.ang.cos() - (b.x - a.x) * a.ang.sin();
        if wide_approach(from) && across > to.raw().width {
            let at = (end - (split - next)).max(start.max(from.path().length() / 3.) + 0.25);
            let p = from.path().at(at.min(end));
            let ahead = |h: f64| (b.x - p.x) * h.cos() + (b.y - p.y) * h.sin() > 0.;
            if at < end && turn_of(p.ang, b.ang).abs() < 0.6 && ahead(p.ang) && ahead(b.ang) {
                return (at, split);
            }
        }
        (end, split)
    } else {
        let split = divided_approach_end(from, to, trim);
        (split.filter(|&s| s >= start && s < end).unwrap_or(end), next)
    }
}

// When a divided road widens, its fitted through lane can move by
// more than one and a half lanes. Let that move take up to three
// seconds at road speed within the adjacent thirds of both links.
fn through_lane_shift(
    from: &DriveEdge, to: &DriveEdge, start: f64, end: f64, next: f64,
) -> Option<(f64, f64)> {
    let (a, b) = (from.raw(), to.raw());
    let (incoming, outgoing) = (a.lanes?, b.lanes?);
    if !a.oneway || !b.oneway || a.level != b.level || a.bridge != b.bridge || a.tunnel != b.tunnel
        || incoming < 2. || outgoing <= incoming || b.width <= a.width
    {
        return None;
    }
    let p = from.path().at(end);
    let q = to.path().at(next);
    if turn_of(p.ang, q.ang).abs() >= 0.2 { return None; }
    let (x, y) = (q.x - p.x, q.y - p.y);
    let side = |h: f64| y * h.cos() - x * h.sin();
    let (left, right) = (side(p.ang), side(q.ang));
    let lane = b.width / outgoing;
    if left * right <= 0. || left.abs().min(right.abs()) <= 1.5 * lane { return None; }

    let reach = (1.5 * from.speed().min(to.speed())).min(24.);
    let i = (from.path().length() - reach.min(from.path().length() / 3.))
        .max(start + 0.25).min(end);
    let j = reach.min(to.path().length() / 3.).max(next);
    if i == end && j == next { return None; }
    let a = from.path().at(i);
    let b = to.path().at(j);
    // A bend farther down either arm can defeat the longer merge.
    // Accept a forward chord only when it reduces the sharper kink.
    let deflection = |u: PathPoint, v: PathPoint| {
        let chord = (v.y - u.y).atan2(v.x - u.x);
        turn_of(u.ang, chord).abs().max(turn_of(chord, v.ang).abs())
    };
    (turn_of(a.ang, b.ang).abs() < 0.2 && deflection(a, b) < deflection(p, q).min(0.3))
        .then_some((i, j))
}

pub(crate) fn wide_approach(edge: &DriveEdge) -> bool {
    let r = edge.raw();
    !r.oneway && !r.bridge && !r.tunnel && r.deck.is_none() && r.levels.is_none()
        && r.source_lane.as_ref().is_some_and(|s| s.levels.is_none()
            && s.width.is_some_and(|w| w > SurveyLane::width_limit(r.width)))
}

/// Last lane point before the two halves of a divided road converge.
/// New vehicles also need enough room to stop before this point.
pub(crate) fn divided_approach_end(
    from: &DriveEdge, to: &DriveEdge, trim: f64,
) -> Option<f64> {
    if !from.raw().oneway || to.raw().oneway || from.raw().level != to.raw().level {
        return None;
    }
    split_station(from, to.path().at(trim), trim, true)
}

fn split_station(edge: &DriveEdge, other: PathPoint, trim: f64, incoming: bool) -> Option<f64> {
    let single = |e: &DriveEdge| {
        let r = e.raw();
        r.oneway && r.lanes == Some(1.) && r.source_lane.as_ref().is_some_and(|s| s.levels.is_none())
            && !r.bridge && !r.tunnel && r.deck.is_none() && r.levels.is_none()
    };
    if !single(edge) || edge.twin().is_none() {
        return None;
    }
    let twin = edge.twin_edge()?;
    if !single(&twin) || twin.raw().level != edge.raw().level {
        return None;
    }
    let station = |s: f64| if incoming { edge.path().length() - s } else { s };
    // Compare opposing tangents at equal distances from the split.
    // A bend, a staggered junction or a change of level is ambiguous.
    let room = |s: f64| {
        let b = edge.path().at(station(s));
        let c = twin.path().at(if incoming { s } else { twin.path().length() - s });
        let (sy, sx) = b.ang.sin_cos();
        if turn_of(other.ang, b.ang).abs() >= 0.6 || (b.ang - c.ang).cos() > -0.8 {
            return None;
        }
        let (u, v) = (c.x - b.x, c.y - b.y);
        if (u * sx + v * sy).abs() > 3. { return None; }
        Some(v * sx - u * sy)
    };
    // Start only if even a single wide vehicle (2.55 m) would have
    // almost no clearance. Leave a full running lane before joining.
    let limit = 18_f64.min(edge.path().length().min(twin.path().length()) / 3.);
    if trim >= limit || room(trim)? >= 2.7 { return None; }
    for i in 1..=18 {
        let s = trim + f64::from(i);
        if s > limit { break; }
        if room(s)? >= 3.2 {
            let at = station(s);
            let p = edge.path().at(at);
            let (a, b) = if incoming { (p, other) } else { (other, p) };
            let forward = |h: f64| (b.x - a.x) * h.cos() + (b.y - a.y) * h.sin() > 0.;
            return (forward(a.ang) && forward(b.ang)).then_some(at);
        }
    }
    None
}
/// Trim a turn far enough to avoid starting behind the approach or
/// finishing past the intended exit. The ordinary third of each edge
/// stays available for the adjacent junction. Do not straighten U-turns.
pub fn junction_extent(from: &Polyline, to: &Polyline, trim: f64, start: f64) -> (f64, f64) {
    let end = (from.length() - trim).max(start);
    let a = from.at(end);
    let b = to.at(trim);
    if !(0.6..SHARP).contains(&turn_of(a.ang, b.ang).abs()) {
        return (end, trim);
    }
    let progress = |a: PathPoint, b: PathPoint, h: f64|
        (b.x - a.x) * h.cos() + (b.y - a.y) * h.sin();
    let enter = progress(a, b, a.ang);
    let leave = progress(a, b, b.ang);
    if enter >= 0. && leave >= 0. {
        return (end, trim);
    }
    // Try moving just the reversing end. Leave at least a quarter
    // metre of real lane between neighbouring connectors.
    let room = 3.;
    let first = start.max(from.length() / 3.) + 0.25;
    let last = to.length() * (2. / 3.) - 0.25;
    let usable = |i, j| {
        let (p, q) = (from.at(i), to.at(j));
        progress(p, q, p.ang) > 0. && progress(p, q, q.ang) > 0.
            && turn_of(p.ang, q.ang).abs() <= SHARP
    };
    let both = enter < 0. && leave < 0.;
    if !both {
        let earlier = if enter < 0. { (end - (room - enter)).max(first).min(end) } else { end };
        let later = if leave < 0. { (trim + (room - leave)).min(last).max(trim) } else { trim };
        if usable(earlier, later) {
            return (earlier, later);
        }
    }
    // Past a right angle, extending one side takes room away from the
    // other. First equalise the two projections along the tangents.
    // Each extra metre on both sides then adds 1 + cos(turn) to each
    // projection. Check the actual headings again on curved lanes.
    let cos = (a.ang - b.ang).cos();
    if both || cos < 0. {
        let balance = (enter - leave) / (1. - cos);
        let back = (-balance).max(0.);
        let ahead = balance.max(0.);
        let common = enter.min(leave) + balance.abs();
        let extra = ((room - common) / (1. + cos)).max(0.)
            .min(end - first - back).min(last - trim - ahead);
        if extra >= 0. {
            let pair = (end - back - extra, trim + ahead + extra);
            if usable(pair.0, pair.1) { return pair; }
        }
    }
    (end, trim)
}
// network.ts SHARP. Two eight-step S bends and at most twelve
// circular intervals (the longer sweep is below 2π - 2.4).
pub(crate) const JUNCTION_POINTS: usize = 29;
pub(crate) const SHARP: f64 = 2.4;
const TURNING: f64 = 4.5;

/// Radius between the lane tangents, allowing either the connector
/// alone or all the space available to swing into a sharp turn.
pub(crate) enum TurnRoom {
    Connector,
    WithApproaches,
}

pub(crate) fn turn_radius(from: &DriveEdge, to: &DriveEdge, room: TurnRoom) -> Option<f64> {
    let (end, trim) = junction_stations(from, to, false, 0.);
    let a = from.path().at(end);
    let b = to.path().at(trim);
    let turn = turn_of(a.ang, b.ang);
    // A car leaving a tram street for one narrow, two-way lane
    // cannot borrow a whole lane to swing out on either side. Use
    // the actual connector for the free choice between exits.
    let room = if matches!(room, TurnRoom::WithApproaches)
        && (1.1..=SHARP).contains(&turn.abs())
        && to.raw().lanes == Some(1.)
        && narrow(to.raw())
        && from.opposing_track_at_exit()
    {
        TurnRoom::Connector
    } else {
        room
    };
    match room {
        TurnRoom::Connector if turn.abs() < 1.1 => return None,
        // A genuine hairpin uses a separate turning loop.
        TurnRoom::WithApproaches if !(std::f64::consts::FRAC_PI_2..=SHARP).contains(&turn.abs()) =>
            return None,
        _ => {}
    }
    // On a circular bend each end is R*(1-cos(turn)) from the
    // other end's tangent. The tighter end limits the radius.
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let side = turn.signum();
    let mut approach = (dx * b.ang.sin() - dy * b.ang.cos()) * side;
    let mut exit = (dy * a.ang.cos() - dx * a.ang.sin()) * side;
    if matches!(room, TurnRoom::WithApproaches) {
        // A lane end on the wrong side of a tangent consumes some
        // of the available space. Keep that distance signed. Treating
        // the turn as unconstrained here can send a driver back into
        // the intersection on a very short exit.
        // Give the driver the benefit of a whole lane of lateral
        // movement and the available straight on each side. Leave
        // the adjacent junction its third, as in junction_extent.
        let lane = |e: &DriveEdge| {
            let r = e.raw();
            r.width / r.lanes.unwrap_or(if r.oneway { 1. } else { 2. }).max(1.)
        };
        let sin = turn.sin().abs();
        approach += lane(to) + sin * (end - from.path().length() / 3. - 0.25).max(0.);
        exit += lane(from) + sin * (to.path().length() * (2. / 3.) - 0.25 - trim).max(0.);
    }
    Some(approach.min(exit).max(0.) / (1. - turn.cos()))
}

/// On offset streets a very short link can end beyond the far lane.
/// If both tangents point back through their own lanes by more than
/// a metre, following the connector would require two reversals.
pub(crate) fn folds_back(from: &DriveEdge, to: &DriveEdge) -> bool {
    let trim = junction_trim(from, to, false);
    let a = from.path().at(from.path().length() - trim);
    let b = to.path().at(trim);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let behind = |angle: f64| dx * angle.cos() + dy * angle.sin() < -1.;
    behind(a.ang) && behind(b.ang)
}

// Use the headings of the actual junction connector. The untrimmed
// ends of a divided road can make a turning loop look like a bend.
pub(crate) fn turning_loop(from: &DriveEdge, to: &DriveEdge) -> bool {
    let trim = junction_trim(from, to, false);
    let incoming = from.path().at(from.path().length() - trim).ang;
    turn_of(incoming, to.path().at(trim).ang).abs() > SHARP
}

fn s_bend(out: &mut [Point], p: Point, d: Point, q: Point) {
    let k = distance(q[0] - p[0], q[1] - p[1]) / 2.;
    cubic(out, p, q, [p[0] + d[0] * k, p[1] + d[1] * k], [q[0] - d[0] * k, q[1] - d[1] * k]);
}

fn cubic(out: &mut [Point], p: Point, q: Point, c1: Point, c2: Point) {
    for (i, point) in out.iter_mut().enumerate() {
        let t = i as f64 / 8.;
        let u = 1. - t;
        *point = std::array::from_fn(|j| u*u*u*p[j] + 3.*u*u*t*c1[j]
            + 3.*u*t*t*c2[j] + t*t*t*q[j]);
    }
}

fn hairpin(a: PathPoint, b: PathPoint, sweep: f64, out: &mut [Point; JUNCTION_POINTS]) -> &[Point] {
    let da = [a.ang.cos(), a.ang.sin()];
    let db = [b.ang.cos(), b.ang.sin()];
    let side = if da[0]*(b.y-a.y)-da[1]*(b.x-a.x) >= 0. { 1. } else { -1. };
    let gap = distance(b.x-a.x, b.y-a.y);
    let (fx, fy) = (da[0]-db[0], da[1]-db[1]);
    let length = distance(fx, fy); // nonzero for a sharp turn
    let reach = 5_f64.max(2.5 * (TURNING-gap/2.).max(0.));
    let centre = [(a.x+b.x)/2.+fx/length*reach, (a.y+b.y)/2.+fy/length*reach];
    let tangent = |d: Point| [centre[0]+side*TURNING*d[1], centre[1]-side*TURNING*d[0]];
    s_bend(&mut out[..9], [a.x,a.y], da, tangent(da));
    let turn = if side*sweep < 0. { sweep + side*std::f64::consts::TAU } else { sweep };
    let steps = 4.max((turn.abs()*TURNING/1.5).ceil() as usize);
    for i in 1..steps {
        let h = a.ang + turn*i as f64/steps as f64;
        out[8+i] = tangent([h.cos(), h.sin()]);
    }
    s_bend(&mut out[8+steps..17+steps], tangent(db), db, [b.x,b.y]);
    &out[..17+steps]
}

pub fn junction_curve(a: PathPoint, b: PathPoint) -> Result<Polyline, NetworkError> {
    let mut buffer = [[0.;2]; JUNCTION_POINTS];
    Polyline::new(junction_samples(a, b, &mut buffer).to_vec())
}
/// Turn geometry shared by live route legs, parking clearance and directions.
pub(crate) fn junction_samples(a: PathPoint, b: PathPoint, buffer: &mut [Point; JUNCTION_POINTS]) -> &[Point] {
    let sweep = turn_of(a.ang, b.ang);
    if sweep.abs() > SHARP {
        return hairpin(a, b, sweep, buffer);
    }
    buffer[..9].copy_from_slice(&rounded_corner(a, b));
    &buffer[..9]
}
fn rounded_corner(a: PathPoint, b: PathPoint) -> [Point; 9] {
    let da = [a.ang.cos(), a.ang.sin()];
    let db = [b.ang.cos(), b.ang.sin()];
    let den = da[0] * db[1] - da[1] * db[0];
    let mid = [(a.x + b.x) / 2., (a.y + b.y) / 2.];
    let corner = if den.abs() < 0.2 {
        mid
    } else {
        let t = ((b.x - a.x) * db[1] - (b.y - a.y) * db[0]) / den;
        // The intersection must also lie behind the exit along its
        // tangent. Otherwise the last part of the curve doubles back
        // and a vehicle can pass the exit while still aimed at the bend.
        let u = (da[0] * (b.y - a.y) - da[1] * (b.x - a.x)) / den;
        let gap = distance(b.x - a.x, b.y - a.y);
        if t < 0. || u < 0. || t.max(u) > gap * 1.5 {
            // On a through movement keep both tangents with short
            // cubic handles. The middle control edge must also move
            // forward along both tangents. For an offset turn the
            // lane trims already account for the available space.
            // Stick to the chord there to avoid swinging out of it.
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let room = |dir: Point| dx * dir[0] + dy * dir[1];
            let k = (gap / 3.).min(room(da).min(room(db)) * 0.5);
            if k > 0. && turn_of(a.ang, b.ang).abs() < 0.6 {
                let mut out = [[0.; 2]; 9];
                cubic(&mut out, [a.x, a.y], [b.x, b.y],
                    [a.x + k * da[0], a.y + k * da[1]],
                    [b.x - k * db[0], b.y - k * db[1]]);
                return out;
            }
            mid
        } else {
            [a.x + da[0] * t, a.y + da[1] * t]
        }
    };
    std::array::from_fn(|i| {
        let t = i as f64 / 8.;
        let u = 1. - t;
        [
            u * u * a.x + 2. * u * t * corner[0] + t * t * b.x,
            u * u * a.y + 2. * u * t * corner[1] + t * t * b.y,
        ]
    })
}
