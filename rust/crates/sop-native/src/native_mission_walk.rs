//! Read-only Source WalkingSearch over actual graph receipts and NativeKnown
//! support/cells. No movement, stream demand, actor, RNG or game clock mutation.
use crate::navigation::Navigation;
use serde::{Serialize, Serializer, ser::SerializeStruct};
use sop_core::{
    interaction::distance,
    network::{GraphMemory, NetworkError, Point, WalkEdge},
    play::{Game, Ground},
    routing::{SearchLimits, WalkSpot, WalkingSearch, WalkingStep, WalkingWay},
};
use sop_world::streaming::{Coverage, NearbyTiles, TileId};
use std::{
    cell::{Cell, RefCell},
    io,
    sync::Arc,
    time::Instant,
};
pub const MAX_POINTS: usize = 8192;
pub const MAX_CANDIDATES: usize = 16384;
pub const MAX_REPLY_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_TEXT_BYTES: usize = 256 * 1024;
const MAX_SLICES: usize = 256;
const MAX_WORLD_CALLS: usize = 131072;
// Existing fixed callback/reply context, plus the actual typed search/loan
// headers. Nearby storage and returned reference payloads are charged below.
const QUERY_HEADER_BYTES: usize = 8192 + std::mem::size_of::<WalkingSearch>()
    + std::mem::size_of::<[Option<GraphMemory>;2]>();
const LIMITS: SearchLimits = SearchLimits {
    nodes: 8192,
    heap_entries: 16384,
    bytes: 4 * 1024 * 1024,
    line_points: MAX_POINTS,
    route_plan: 1024,
    route_transitions: 4096,
};

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
// WalkingWay's Vec fields are pointer-sized: the variant gap only crosses
// clippy's threshold on 64-bit Native layouts, not on wasm32 (shared via #[path]).
#[cfg_attr(
    target_pointer_width = "64",
    expect(
        clippy::large_enum_variant,
        reason = "one bounded synchronous reply retains WalkingWay inline without another heap owner"
    )
)]
pub enum Reply {
    Ready {
        revision: u64,
        profile: &'static str,
        from: WalkSpot,
        goal: WalkSpot,
        start_access: bool,
        start_gap: f64,
        world_queries: usize,
        #[serde(flatten)]
        way: Way,
    },
    Missing {
        revision: u64,
        point: Point,
        tile: TileId,
    },
    Unready {
        revision: u64,
        point: Point,
        reason: &'static str,
    },
    Outside {
        revision: u64,
        point: Point,
    },
    NoRoute {
        revision: u64,
    },
    Error {
        revision: u64,
        kind: &'static str,
        reason: &'static str,
    },
}
#[derive(Debug)]
pub struct Way {
    actual: WalkingWay,
    gap: f64,
}
impl Way {
    /// Moves the same access-qualified, budget-owned output into live Satnav.
    #[allow(dead_code,reason="Consumed by live Satnav; legacy read-only query carriers retain their existing API")]
    pub(crate) fn into_actual(self) -> WalkingWay { self.actual }
}
impl Serialize for Way {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut out = s.serialize_struct("WalkingWay", 8)?;
        out.serialize_field("reached", &self.actual.reached())?;
        out.serialize_field("nearest_path", &self.actual.nearest_path())?;
        out.serialize_field("streets", &self.actual.streets())?;
        out.serialize_field("gap", &self.gap)?;
        out.serialize_field("length", &self.actual.line().length())?;
        out.serialize_field("points", self.actual.line().pts())?;
        out.serialize_field("stations", self.actual.line().cum())?;
        out.serialize_field("turns", self.actual.turns())?;
        out.end()
    }
}
fn error(revision: u64, e: NetworkError) -> Reply {
    let (kind, reason) = match e {
        NetworkError::Invalid(s) => ("invalid", s),
        NetworkError::Limit(s) => ("limit", s),
    };
    Reply::Error {
        revision,
        kind,
        reason,
    }
}
/// WalkingSearch's Source time-slice clock in milliseconds. The browser host
/// shares this query; wasm32 has no std monotonic clock, so it reads the page
/// clock. Search results and limits are unchanged.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn slice_clock() -> impl Fn() -> f64 {
    let began = Instant::now();
    move || began.elapsed().as_secs_f64() * 1000.
}
#[cfg(target_arch = "wasm32")]
pub(crate) fn slice_clock() -> impl Fn() -> f64 {
    let began = js_sys::Date::now();
    move || js_sys::Date::now() - began
}
fn valid(p: Point) -> bool {
    p.into_iter()
        .all(|n| n.is_finite() && n.abs() <= 10_000_000.)
}
#[expect(clippy::result_large_err, reason = "bounded synchronous command reply")]
fn candidates(
    nav: &Navigation,
    coverage: &Coverage,
    p: Point,
    r: f64,
    nearby: &mut NearbyTiles,
    revision: u64,
    loan: &mut Option<GraphMemory>,
) -> Result<Vec<Arc<WalkEdge>>, Reply> {
    if r != 30. && r != 20. {
        return Err(error(
            revision,
            NetworkError::Invalid("walking source window"),
        ));
    }
    coverage
        .around(p, r, nearby)
        .map_err(|_| error(revision, NetworkError::Limit("walking nearby tiles")))?;
    let near = nav.near(nearby).map_err(|tile| Reply::Missing {
        revision,
        point: p,
        tile,
    })?;
    let count = near.walk_shared().take(MAX_CANDIDATES + 1).count();
    if count > MAX_CANDIDATES || count > nav.walk.budget().limits().candidates {
        return Err(error(
            revision,
            NetworkError::Limit("walking candidate references"),
        ));
    }
    let bytes=count.checked_mul(std::mem::size_of::<Arc<WalkEdge>>())
        .and_then(|b|b.checked_add(std::mem::size_of::<Vec<Arc<WalkEdge>>>()))
        .ok_or_else(||error(revision,NetworkError::Limit("walking candidate invoice")))?;
    let memory=nav.walk.budget().reserve_memory(bytes).map_err(|e|error(revision,e))?;
    let mut edges = Vec::new();
    edges.try_reserve_exact(count).map_err(|_| {
        error(
            revision,
            NetworkError::Limit("walking candidate allocation"),
        )
    })?;
    if edges.capacity()!=count{return Err(error(revision,NetworkError::Limit("walking candidate capacity")));}
    edges.extend(near.walk_shared().cloned());
    *loan=Some(memory);
    Ok(edges)
}
struct Foot<'a, G> {
    world: &'a G,
    coverage: &'a Coverage,
    revision: u64,
    queries: Cell<usize>,
    limit:usize,
    dry:Option<&'a dyn Fn(Point)->Option<bool>>,
}
impl<G: Ground> Foot<'_, G> {
    #[expect(clippy::result_large_err, reason = "bounded synchronous command reply")]
    fn charge(&self, n: usize) -> Result<(), Reply> {
        let used = self
            .queries
            .get()
            .checked_add(n)
            .filter(|n| *n <= self.limit)
            .ok_or_else(|| error(self.revision, NetworkError::Limit("walking world queries")))?;
        self.queries.set(used);
        Ok(())
    }
    #[expect(clippy::result_large_err, reason = "bounded synchronous command reply")]
    fn ready(&self, p: Point) -> Result<(), Reply> {
        if !valid(p) {
            return Err(error(
                self.revision,
                NetworkError::Invalid("walking access position"),
            ));
        }
        if self.coverage.at(p).is_none() {
            return Err(Reply::Outside {
                revision: self.revision,
                point: p,
            });
        }
        self.charge(1)?;
        if !self.world.ready(p[0], p[1]) {
            return Err(Reply::Unready {
                revision: self.revision,
                point: p,
                reason: "native walking world support",
            });
        }
        Ok(())
    }
    #[expect(clippy::result_large_err, reason = "bounded synchronous command reply")]
    fn level(&self, p: Point, level: i32) -> Result<f64, Reply> {
        self.ready(p)?;
        self.charge(1)?;
        Ok(self.world.level_height(p[0], p[1], level))
    }
    // tiles.ts surfaceAt(a, level) may start just outside the level mask.
    // Only the origin gets terrain. Every forward sample is a strict levelAt.
    #[expect(clippy::result_large_err, reason = "bounded synchronous command reply")]
    fn surface(&self, p: Point, level: i32) -> Result<f64, Reply> {
        let z = self.level(p, level)?;
        if z.is_finite() || level == 0 {
            return Ok(z);
        }
        self.charge(1)?;
        Ok(self.world.terrain_height(p[0], p[1]))
    }
    /// Source walkAccess probes centre, both shoulders and standing sections.
    /// Boat landing search additionally requires the entire dry foot stencil.
    #[expect(clippy::result_large_err, reason = "bounded synchronous command reply")]
    fn access(&self, a: Point, b: Point, level: i32) -> Result<bool, Reply> {
        if !valid(a) || !valid(b) {
            return Err(error(
                self.revision,
                NetworkError::Invalid("walking connector"),
            ));
        }
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let d = distance(dx, dy);
        if d > 64. {
            return Err(error(
                self.revision,
                NetworkError::Limit("walking short connector"),
            ));
        }
        let steps = ((d / 0.4).ceil() as usize).max(1);
        let nx = -0.25 * dy / if d == 0. { 1. } else { d };
        let ny = 0.25 * dx / if d == 0. { 1. } else { d };
        let mut previous = self.surface(a, level)?;
        if !previous.is_finite() {
            return Ok(false);
        }
        for i in 1..=steps {
            let x = a[0] + dx * i as f64 / steps as f64;
            let y = a[1] + dy * i as f64 / steps as f64;
            let z = self.level([x, y], level)?;
            if !z.is_finite() || (z - previous).abs() > 0.75 {
                return Ok(false);
            }
            let shoulders=[[0.,0.],[nx,ny],[-nx,-ny]];
            let dry=[[0.,0.],[0.3,0.],[-0.3,0.],[0.,0.3],[0.,-0.3],[nx,ny],[-nx,-ny]];
            let probes=if self.dry.is_some(){&dry[..]}else{&shoulders[..]};
            for &[ox,oy] in probes {
                let p = [x + ox, y + oy];
                self.ready(p)?;
                self.charge(1)?;
                if let Some(water)=self.dry{
                    self.charge(1)?;
                    match water(p){Some(false)=>{},Some(true)=>return Ok(false),None=>return Err(Reply::Unready{revision:self.revision,point:p,reason:"boat approach water readiness"})}
                }
                if self.world.walker_cell_at(p[0], p[1], level, z) != 0 {
                    return Ok(false);
                }
            }
            self.charge(1)?;
            if self.world.crowd_fence(x,y,0.15,0.,&|_,_|true).map_err(|e|error(self.revision,e))?{
                return Ok(false);
            }
            previous = z;
        }
        Ok(true)
    }
}
struct Count(usize);
impl io::Write for Count {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_add(bytes.len())
            .filter(|n| *n <= MAX_REPLY_BYTES)
            .ok_or_else(|| io::Error::other("walking reply bytes"))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
/// Ground must be the same raw NativeKnown GroundView used by live gameplay,
/// not a guessed-level wrapper. Goal.level None preserves source omission.
pub fn query(
    nav: &Navigation,
    coverage: &Coverage,
    world: &impl Ground,
    game: &Game,
    goal: WalkSpot,
) -> Reply {
    let mut pending = None;
    loop {
        if let Some(reply) = advance(&mut pending, nav, coverage, world, game, goal, &mut slice_clock()) {
            return reply;
        }
    }
}

/// No borrowed tile, Game or Ground survives an update. The graph and both
/// candidate loans remain charged until completion, cancellation or error.
pub(crate) struct Pending {
    revision: u64,
    graph: sop_core::network::WalkGraphIdentity,
    from: WalkSpot,
    goal: WalkSpot,
    search: WalkingSearch,
    nearby: NearbyTiles,
    calls: usize,
    queries: usize,
    slices: usize,
    loans: [Option<GraphMemory>; 2],
    _query_memory: GraphMemory,
}

#[allow(clippy::result_large_err, reason = "bounded query failure delivered to the same caller")]
fn start(nav: &Navigation, coverage: &Coverage, world: &impl Ground, game: &Game, goal: WalkSpot)
    -> Result<Pending, Reply>
{
    let revision = nav.revision();
    let p = [game.walker.x, game.walker.y];
    if !valid(p) || !valid([goal.x, goal.y]) {
        return Err(error(revision, NetworkError::Invalid("walking directions input")));
    }
    if game.driving || game.boarding.active() || game.walker.flight.is_some() {
        return Err(Reply::Unready {
            revision,
            point: p,
            reason: "actual on-foot walker required",
        });
    }
    let Some(level) = game.walker_support.level else {
        return Err(Reply::Unready {
            revision,
            point: p,
            reason: "actual walker support level",
        });
    };
    let Some(gz) = game.walker_support.height else {
        return Err(Reply::Unready {
            revision,
            point: p,
            reason: "actual walker support height",
        });
    };
    if !gz.is_finite() {
        return Err(error(
            revision,
            NetworkError::Invalid("stored walker support height"),
        ));
    }
    for point in [p, [goal.x, goal.y]] {
        if coverage.at(point).is_none() {
            return Err(Reply::Outside { revision, point });
        }
    }
    let foot = Foot {
        world,
        coverage,
        revision,
        queries: Cell::new(0),
        limit:MAX_WORLD_CALLS,dry:None,
    };
    let height = foot.surface(p, level)?;
    if !height.is_finite() {
        return Err(Reply::Unready {
            revision,
            point: p,
            reason: "actual walker surface unavailable",
        });
    }
    let from = WalkSpot {
        x: p[0],
        y: p[1],
        level: Some(level),
    };
    let bytes=NearbyTiles::retained_bytes_bound(4096).expect("fixed walking tile capacity")+QUERY_HEADER_BYTES;
    let _query_memory = match nav.walk.budget().reserve_memory(bytes) {
        Ok(m) => m,
        Err(e) => return Err(error(revision, e)),
    };
    let nearby = match NearbyTiles::new(4096) {
        Ok(n) => n,
        Err(_) => return Err(error(revision, NetworkError::Limit("walking tile storage"))),
    };
    let search = match WalkingSearch::new_actual(nav.walk.budget(),from, goal, LIMITS) {
        Ok(s) => s,
        Err(e) => return Err(error(revision, e)),
    };
    Ok(Pending {
        revision, graph: nav.walk.identity(), from, goal, search, nearby,
        calls: 0, queries: foot.queries.get(), slices: 0, loans: [None, None], _query_memory,
    })
}

/// One call to the Source generator. None means yield, not a failed route.
pub(crate) fn advance(
    pending: &mut Option<Pending>, nav: &Navigation, coverage: &Coverage,
    world: &impl Ground, game: &Game, goal: WalkSpot, clock: &mut impl FnMut() -> f64,
) -> Option<Reply> {
    let revision = nav.revision();
    let mut cursor = match pending.take().filter(|c| {
        c.revision == revision && nav.walk.owns_identity(&c.graph)
            && (c.goal.x, c.goal.y, c.goal.level) == (goal.x, goal.y, goal.level)
            && !game.driving && !game.boarding.active() && game.walker.flight.is_none()
    }) {
        Some(c) => c,
        None => match start(nav, coverage, world, game, goal) {
            Ok(c) => c,
            Err(e) => return Some(e),
        },
    };
    let foot = Foot {
        world, coverage, revision, queries: Cell::new(cursor.queries), limit: MAX_WORLD_CALLS, dry: None,
    };
    let failed = RefCell::new(None);
    let step = cursor.search.resume_with_connectors(
        &nav.walk,
        &mut |point, radius| {
            if failed.borrow().is_some() {
                return Vec::new();
            }
            let Some(loan)=cursor.loans.get_mut(cursor.calls)else{
                *failed.borrow_mut()=Some(error(revision,NetworkError::Invalid("walking provider call order")));
                return Vec::new();
            };
            cursor.calls+=1;
            match candidates(nav, coverage, point, radius, &mut cursor.nearby, revision,loan) {
                Ok(edges) => edges,
                Err(e) => {
                    *failed.borrow_mut() = Some(e);
                    Vec::new()
                }
            }
        },
        &mut |connector, a, b, l| {
            if failed.borrow().is_some() {
                return false;
            }
            match foot.access(a, b, l) {
                Ok(clear) => clear,
                // Source cellAt is solid outside loaded World tiles. Never
                // draw a connector there, and never discard a pending load.
                Err(Reply::Unready { point, .. })
                    if connector == sop_core::routing::WalkConnector::Destination
                        && world.unloaded_tile(point[0], point[1]) => false,
                Err(e) => {
                    *failed.borrow_mut() = Some(e);
                    false
                }
            }
        },
        clock,
    );
    if let Some(e) = failed.into_inner() { return Some(e); }
    match step {
        Ok(WalkingStep::Yield) => {
            cursor.slices += 1;
            if cursor.slices >= MAX_SLICES {
                return Some(error(revision, NetworkError::Limit("walking query slices")));
            }
            cursor.queries = foot.queries.get();
            *pending = Some(cursor);
            None
        }
        Ok(WalkingStep::Complete(None)) => Some(Reply::NoRoute { revision }),
        Ok(WalkingStep::Complete(Some(way))) => Some(finish(nav, &foot, cursor.from, goal, way)),
        Err(e) => Some(error(revision, e)),
    }
}

fn finish(nav: &Navigation, foot: &Foot<'_, impl Ground>, from: WalkSpot, goal: WalkSpot, actual: WalkingWay) -> Reply {
    let revision = foot.revision;
    let coverage = foot.coverage;
    let p = [from.x, from.y];
    let level = from.level.expect("validated walker level");
    let line = actual.line();
    if line.pts().len() < 2
        || line.pts().len() > MAX_POINTS
        || line.pts().len() != line.cum().len()
        || actual.streets() > LIMITS.route_plan
        || actual.turns().len() > LIMITS.route_transitions
    {
        return error(revision, NetworkError::Limit("walking output geometry"));
    }
    let mut text = 0usize;
    for turn in actual.turns() {
        text = match text.checked_add(turn.onto.as_ref().map_or(0, String::len)) {
            Some(n) if n <= MAX_TEXT_BYTES => n,
            _ => return error(revision, NetworkError::Limit("walking turn text")),
        };
    }
    if !line.length().is_finite()
        || line.pts().iter().any(|p| !valid(*p))
        || line.cum().iter().any(|n| !n.is_finite())
    {
        return error(revision, NetworkError::Invalid("walking output numbers"));
    }
    for &point in line.pts() {
        if coverage.at(point).is_none() {
            return Reply::Outside { revision, point };
        }
    }
    // Source follow can omit a zero-length first leg. Certify the connector to
    // the ACTUAL emitted first point as well, never ask the script to invent it.
    let start_gap = distance(p[0] - line.pts()[0][0], p[1] - line.pts()[0][1]);
    if start_gap > 30. {
        return error(revision, NetworkError::Limit("actual walking start window"));
    }
    match foot.access(p, line.pts()[0], level) {
        Ok(true) => {}
        Ok(false) => return Reply::NoRoute { revision },
        Err(e) => return e,
    }
    let end = line.pts().last().unwrap();
    let gap = distance(goal.x - end[0], goal.y - end[1]);
    let reply = Reply::Ready {
        revision,
        profile: "native_known_foot",
        from,
        goal,
        start_access: true,
        start_gap,
        world_queries: foot.queries.get(),
        way: Way { actual, gap },
    };
    if serde_json::to_writer(Count(0), &reply).is_err() {
        return error(revision, NetworkError::Limit("walking response bytes"));
    }
    if nav.revision() != revision {
        return Reply::Error {
            revision,
            kind: "stale",
            reason: "walking graph changed during query",
        };
    }
    reply
}
#[path="native_mission_walk/boat.rs"]
pub mod boat;
