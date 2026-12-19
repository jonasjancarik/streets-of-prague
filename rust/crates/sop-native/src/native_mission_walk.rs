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
pub const MAX_POINTS: usize = LIMITS.line_points;
pub const MAX_CANDIDATES: usize = 16384;
pub const MAX_REPLY_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_TEXT_BYTES: usize = 256 * 1024;
const MAX_SLICES: usize = 256;
const MAX_WORLD_CALLS: usize = 131072;
// Existing fixed callback/reply context, plus the actual typed search/loan
// headers. Nearby storage and returned reference payloads are charged below.
const QUERY_HEADER_BYTES: usize = 8192 + std::mem::size_of::<WalkingSearch>()
    + std::mem::size_of::<[Option<GraphMemory>;2]>();
const LIMITS: SearchLimits = SearchLimits::DIRECTIONS;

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
            if self.world.walker_fence(x,y,0.,Some(z)).map_err(|e|error(self.revision,e))?{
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
            if matches!(reply, Reply::Ready { .. }) && serde_json::to_writer(Count(0), &reply).is_err() {
                return error(nav.revision(), NetworkError::Limit("walking response bytes"));
            }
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

// main.ts switches to the visible walker when GetIn.left releases the
// driver. During ordinary entry it still uses that walker until seated.
// This only changes guidance. Standalone queries and movement stay gated.
#[derive(Clone, Copy)]
pub(crate) enum Origin<'a> {
    Query(&'a Game),
    Guidance(&'a Game),
}
impl<'a> Origin<'a> {
    fn game(self) -> &'a Game {
        match self { Self::Query(g) | Self::Guidance(g) => g }
    }

    pub(crate) fn eligible(self) -> bool {
        use sop_core::boarding::{OutPhase, Play};
        let g = self.game();
        !g.driving && g.walker.flight.is_none() && (!g.boarding.active()
            || matches!(self, Self::Guidance(_)) && !g.boarding.direct_driver()
                && matches!(g.boarding.play,
                    Some(Play::Out { phase: OutPhase::Rise, .. } | Play::In { .. })))
    }
}

#[allow(clippy::result_large_err, reason = "bounded query failure delivered to the same caller")]
fn start(nav: &Navigation, coverage: &Coverage, world: &impl Ground, origin: Origin<'_>, goal: WalkSpot)
    -> Result<Pending, Reply>
{
    let revision = nav.revision();
    let game = origin.game();
    let p = [game.walker.x, game.walker.y];
    if !valid(p) || !valid([goal.x, goal.y]) {
        return Err(error(revision, NetworkError::Invalid("walking directions input")));
    }
    if !origin.eligible() {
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
    advance_from(pending, nav, coverage, world, Origin::Query(game), goal, clock)
}

pub(crate) fn advance_from(
    pending: &mut Option<Pending>, nav: &Navigation, coverage: &Coverage,
    world: &impl Ground, origin: Origin<'_>, goal: WalkSpot, clock: &mut impl FnMut() -> f64,
) -> Option<Reply> {
    let revision = nav.revision();
    let mut cursor = match pending.take().filter(|c| {
        c.revision == revision && nav.walk.owns_identity(&c.graph)
            && (c.goal.x, c.goal.y, c.goal.level) == (goal.x, goal.y, goal.level)
            && origin.eligible()
    }) {
        Some(c) => c,
        None => match start(nav, coverage, world, origin, goal) {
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

#[cfg(test)]
mod connector_tests {
    use super::*;

    // R1195A footatomiccontrol, revision 41. The endpoints and start
    // level come from the receipts. Ground responses below are controlled.
    const EAST: (Point, Point) = ([-4483.196764467864, 1277.6469181134466],
        [-4476.066659576017, 1278.964362324792]);
    const WEST: (Point, Point) = ([-4475.224202684726, 1274.585539608232],
        [-4496.956601047202, 1270.4587135792167]);

    #[derive(Default)]
    struct Street {
        cells: RefCell<Vec<Point>>,
        fences: RefCell<Vec<Point>>,
        blocked: Option<Point>,
        doorstep: Option<sop_world::building_close::Step>,
        fence: Option<Point>,
        rise: f64,
        heights: &'static [f64],
        samples: Cell<usize>,
        level: i32,
        missing: Option<Point>,
        unloaded: bool,
    }

    impl Street {
        fn probe_height(&self) -> f64 {
            if self.heights.is_empty() { self.rise } else { self.heights[self.samples.get() - 1] }
        }
    }

    impl Ground for Street {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn unloaded_tile(&self, x: f64, y: f64) -> bool { self.unloaded && !self.ready(x, y) }
        fn ready(&self, x: f64, y: f64) -> bool { self.missing != Some([x, y]) }
        fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
            assert_eq!(level, self.level);
            if !self.heights.is_empty() {
                self.samples.set(self.samples.get() + 1);
                return self.probe_height();
            }
            if [x, y] == WEST.0 {
                if level == 0 { 0. } else { f64::NAN }
            } else { self.rise }
        }
        fn walker_cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
            assert_eq!((level, z), (self.level, self.probe_height()));
            self.cells.borrow_mut().push([x, y]);
            // Streaming has already applied the level-zero doorstep overlay.
            let step = level == 0 && self.doorstep.as_ref().is_some_and(|s| s.contains(x, y));
            if step || self.blocked == Some([x, y]) { 255 } else { 0 }
        }
        fn walker_fence(&self, x: f64, y: f64, up: f64, ground: Option<f64>)
            -> Result<bool, NetworkError>
        {
            assert_eq!((up, ground), (0., Some(self.probe_height())));
            self.fences.borrow_mut().push([x, y]);
            Ok(self.fence == Some([x, y]))
        }
    }

    #[expect(clippy::result_large_err, reason = "exercise the actual bounded connector reply")]
    fn access(world: &Street, (a, b): (Point, Point)) -> Result<bool, Reply> {
        let map = sop_world::MapIndex::decode(br#"{"format":2,"area":"fixture","built":"walk",
            "size":[2000,2000],"origin":[5000,0],"tile":2000,"cols":1,"rows":1,
            "tiles":[[0,0,0]],"terrain":{"n":2,"step":2000}}"#).unwrap();
        Foot { world, coverage: &Coverage::new(&map), revision: 41,
            queries: Cell::new(0), limit: MAX_WORLD_CALLS, dry: None }.access(a, b, world.level)
    }

    #[test]
    fn andel_connectors_sample_both_shoulders_and_fences() {
        // Project t164 onto the retained east segment. This third connector
        // is reconstructed, not a recorded successful access check.
        let projected = (WEST.0, [-4475.256473700625, 1274.5795768259538]);
        for (pair, steps) in [(EAST, 19), (WEST, 56), (projected, 1)] {
            let street = Street::default();
            assert!(access(&street, pair).unwrap());
            let (a, b) = pair;
            let cells = street.cells.borrow();
            let fences = street.fences.borrow();
            assert_eq!((cells.len(), fences.len()), (steps * 3, steps));
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy);
            for (i, row) in cells.chunks_exact(3).enumerate() {
                let t = (i + 1) as f64 / steps as f64;
                assert_eq!(row[0], fences[i]);
                for (p, side) in row.iter().zip([0., 0.25, -0.25]) {
                    assert!((p[0] - (a[0] + t * dx - side * dy / len)).abs() < 1e-9);
                    assert!((p[1] - (a[1] + t * dy + side * dx / len)).abs() < 1e-9);
                }
            }
            let last = &cells[cells.len() - 3..];
            for &p in last {
                assert!(!access(&Street { blocked: Some(p), ..Default::default() }, pair).unwrap());
            }
            assert!(!access(&Street { fence: Some(fences[steps - 1]), ..Default::default() }, pair).unwrap());
            assert!(matches!(access(&Street { missing: Some(last[2]), ..Default::default() }, pair),
                Err(Reply::Unready { point, .. }) if point == last[2]));
        }
    }

    fn edge(u: &str, v: &str, pts: &[Point]) -> sop_core::network::RawStreetEdge {
        serde_json::from_value(serde_json::json!({
            "id": u, "u": u, "v": v, "hw": "footway", "width": 2, "pts": pts
        })).unwrap()
    }

    fn wall_3939() -> Street {
        // Both R1195A junction-164-fresh receipts, tile (51,57), wall 3939,
        // ordinal 1. Match Flight::contains and Source's Float32Array.
        let footprint: [f64; 8] = [
            -4474.303205434071, -1272.4005248214207, -4474.668478327747, -1274.5745758393653,
            -0.5719829328150036, 0.09610163665800397, 16.53721800607738, 16.95206175607738,
        ];
        Street {
            doorstep: Some(sop_world::building_close::Step { authored: footprint.map(|v| v as f32) }),
            ..Default::default()
        }
    }

    #[test]
    fn andel_t164_east_shoulder_hits_recorded_doorstep() {
        // R1198A footgroundcontrol-1797649179902, revision 41. Initial
        // walk_ground[458..554] repeats at [640..736] in the final check.
        let initial = Street {
            heights: &[
                16.23184877441477, 16.247508996191613, 16.263169217968482, 16.278829439745294,
                16.294489661522107, 16.310149883299005, 16.325810105075846, 16.341470326852686,
                16.357130548629527, 16.372790770406368, 16.38845099218321, 16.40411121396005,
                16.41986951533869, 16.43842357015245, 16.456977624966243, 16.475531679780005,
                16.494085734593767, 16.51263978940753, 16.531193844221264, 16.549747899035026,
            ],
            ..wall_3939()
        };
        assert!(access(&initial, EAST).unwrap());
        assert_eq!(initial.samples.get(), initial.heights.len());
        assert_eq!(initial.fences.borrow().len(), 19);
        let cells = initial.cells.borrow();
        assert_eq!(cells.len(), 57);
        for (p, expected) in cells[54..].iter().zip([
            EAST.1, [-4476.112083694147, 1279.2102009903679], [-4476.021235457886, 1278.7185236592163],
        ]) {
            assert!(distance(p[0] - expected[0], p[1] - expected[1]) < 1e-9);
        }

        // decision-164-step probes 653..=656. Centre clear, positive
        // shoulder 255 with doorstep=true. No negative shoulder or fence.
        let street = Street {
            heights: &[16.60983857956586, 16.608243034208215],
            ..wall_3939()
        };
        let east = (WEST.0, [-4475.256473700625, 1274.5795768259538]);
        assert!(!access(&street, east).unwrap());
        let cells = street.cells.borrow();
        assert_eq!(cells.len(), 2);
        assert_eq!(cells[0], east.1);
        assert!((cells[1][0] + 4475.2110495824945).abs() < 1e-9);
        assert!((cells[1][1] - 1274.333738160378).abs() < 1e-9);
        assert_eq!(street.samples.get(), 2);
        assert!(street.fences.borrow().is_empty());
        // Only this one overlay on otherwise open ground.
        assert!(access(&wall_3939(), WEST).unwrap());
    }

    #[test]
    fn andel_initial_connector_clears_but_east_leg_crosses_step() {
        use sop_core::{network::WalkGraph, routing::WalkConnector};

        // Reconstruct R1198A's ordered start projections on the recorded
        // branches and their common tail. The first candidate's far end is
        // synthetic. Only its projected endpoint is in the trace.
        let street = wall_3939();
        let join = [-4468.57, 1186.66];
        let pin = [-4398.8, 1187.7];
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(vec![
            edge("tip", "west", &[[-4501.58, 1289.54], [-4500.58, 1289.54]]),
            edge("west", "join", &[[-4500.58, 1289.54], [-4491.9, 1243.83], [-4483.15, 1184.3],
                [-4480.85, 1184.66], [-4475.55, 1185.53], [-4470.47, 1186.37], join]),
            edge("east", "join", &[EAST.1, [-4470.07, 1246.51], [-4477.65, 1244.8], join]),
            edge("join", "end", &[join, [-4467.69, 1182.53], [-4466.78, 1181.93],
                [-4465.77, 1181.72], [-4465.55, 1180.37], [-4464.59, 1174.55],
                [-4463.89, 1170.36], [-4463.62, 1168.66], [-4397.580527153479, 1181.3575865157518]]),
        ]).unwrap();

        for ((origin, start), length) in [(EAST, 192.90679403335946), (WEST, 195.3319316198525)] {
            let from = WalkSpot { x: origin[0], y: origin[1], level: Some(0) };
            let goal = WalkSpot { x: pin[0], y: pin[1], level: None };
            let mut search = WalkingSearch::new(from, goal, LIMITS).unwrap();
            let mut checks = Vec::new();
            let result = search.resume_with_connectors(&graph,
                &mut |_, _| graph.edges().to_vec(),
                &mut |kind, a, b, level| {
                    assert_eq!(level, 0);
                    let clear = access(&street, (a, b)).unwrap();
                    checks.push((kind, b, clear));
                    clear
                }, &mut || 0.).unwrap();
            let WalkingStep::Complete(Some(way)) = result else { panic!("expected walking route") };
            assert!(way.reached() && !way.nearest_path());
            assert!((way.line().length() - length).abs() < 1e-8);
            assert_eq!(way.line().pts()[0], start);

            // nearest checks the start. follow checks the final pin gap,
            // never the interior of a network leg.
            let (west, east) = if origin == EAST.0 {
                ([-4497.795181013253, 1274.874783884307], EAST.1)
            } else {
                (WEST.1, [-4475.256473700625, 1274.5795768259538])
            };
            assert_eq!(checks.len(), 4);
            for ((kind, point, clear), (role, expected, accepted)) in checks.into_iter().zip([
                (WalkConnector::Start, [-4500.58, 1289.54], true),
                (WalkConnector::Start, west, true),
                (WalkConnector::Start, east, origin == EAST.0),
                (WalkConnector::Destination, pin, true),
            ]) {
                assert_eq!((kind, clear), (role, accepted));
                assert!(distance(point[0] - expected[0], point[1] - expected[1]) < 1e-9);
            }
            if origin == EAST.0 {
                let step = street.doorstep.as_ref().unwrap();
                for (s, inside) in [(4.459007179126977, false), (4.6, true), (6., true), (7., false)] {
                    let p = way.line().at(s);
                    assert_eq!(step.contains(p.x, p.y), inside);
                }
                // A diagnostic connector over the same first segment would fail.
                assert!(!access(&street, (start, way.line().pts()[1])).unwrap());
            }
        }
    }

    #[test]
    fn andel_t164_walker_axis_attempts_hit_different_doorstep_cells() {
        let street = wall_3939();
        let support = sop_core::support::Support::default();
        let view = support.view(&street);
        let [x, y] = WEST.0;
        // The centre is outside, so Walker's step-overlap escape does not apply.
        assert!(!view.walker_stencil(x, y));
        for (px, py, offset) in [
            (-4475.205448577132, y, [0., -0.3]),
            (x, 1274.4873150717488, [0.3, 0.]),
        ] {
            street.cells.borrow_mut().clear();
            assert!(view.walker_stencil(px, py));
            assert_eq!(street.cells.borrow().last().copied(), Some([px + offset[0], py + offset[1]]));
        }
    }

    fn recipient_street() -> Street {
        // Tile (51,57), wall 1565, ordinal 3 on otherwise open ground.
        let footprint: [f64; 8] = [
            -4489.074499841685, -1343.631407352461, -4490.9851190790505, -1343.4035181828363,
            0.06869261498000413, 0.5759178106702456, 16.08867925522643, 16.587116755226432,
        ];
        Street {
            doorstep: Some(sop_world::building_close::Step { authored: footprint.map(|v| v as f32) }),
            ..Default::default()
        }
    }

    #[test]
    fn recipient_walk_slides_along_step_before_both_axes_stop() {
        use sop_core::{driving::Controls, player::Walker, support::Support};

        // R1202A parcelaxis-1797655799388, settled-653 through settled-657.
        // Reproduce the post-tick probes on the isolated flight. They don't
        // identify an owner in the full world or exercise escape handling.
        let mut walker = Walker {
            x: -4490.41185937176, y: 1342.484671383941,
            h: 2.72735410202259, speed: 7.499999999999998,
            ..Default::default()
        };
        let mut street = recipient_street();
        let mut support = Support::default();
        support.level = Some(0);
        let y = 1342.534983008901;
        let next_y = 1342.585294633861;
        for (tick, height, attempted_x, attempted_y, stopped) in [
            (654, 16.121284455542366, -4490.526287254699, y, [false, false]),
            (655, 16.118735146478855, -4490.640715137638, next_y, [false, true]),
            (656, 16.1161858374154, -4490.755143020577, next_y, [false, true]),
            (657, 16.1161858374154, -4490.8695709035155, next_y, [true, true]),
        ] {
            street.rise = height;
            support.height = Some(height);
            let view = support.view(&street);
            let settled_x = if stopped[0] { walker.x } else { attempted_x };
            let attempts = [[attempted_x, walker.y], [settled_x, attempted_y]];
            let axis = Cell::new(0);
            walker.update(1. / 60., Controls { throttle: 1., run: true, ..Default::default() }, 1., |px, py| {
                let i = axis.get();
                axis.set(i + 1);
                assert_eq!([px, py], attempts[i], "tick {tick} axis {i}");
                street.cells.borrow_mut().clear();
                let blocked = view.walker_stencil(px, py);
                assert_eq!(blocked, stopped[i], "tick {tick} axis {i}");
                if blocked {
                    let cells = street.cells.borrow();
                    assert_eq!(cells.len(), 4);
                    assert_eq!(cells[3], [px, py + 0.3]);
                }
                blocked
            });
            assert_eq!(axis.get(), 2);
            assert_eq!([walker.x, walker.y], [settled_x, y], "tick {tick}");
        }
    }

    const RECIPIENT_LEG: [Point; 2] = [[-4487.53, 1341.71], [-4494.95, 1344.48]];

    #[test]
    fn recipient_centreline_blocks_both_axes_without_cutting_the_turn() {
        use sop_core::{driving::Controls, player::Walker, support::Support};

        // Counterfactual, not live ticks. Start exactly on path2 waypoint 2
        // at running speed facing 3. Unlike the recorded slide at t655,
        // the first obstructed update here already rejects both axes.
        let [[x, y], [tx, ty]] = RECIPIENT_LEG;
        let h = (ty - y).atan2(tx - x);
        let mut walker = Walker { x, y, h, speed: 7.5, ..Default::default() };
        let street = recipient_street();
        let support = Support::default();
        let view = support.view(&street);
        let dt = 1. / 60.;
        for step in 1..=22 {
            let axis = Cell::new(0);
            let controls = Controls { throttle: 1., run: true, ..Default::default() };
            walker.update(dt, controls, 1., |px, py| {
                let i = axis.get();
                axis.set(i + 1);
                street.cells.borrow_mut().clear();
                let blocked = view.walker_stencil(px, py);
                assert_eq!(blocked, step == 22, "step {step} axis {i}");
                if blocked {
                    let [cx, cy] = [
                        [-4490.10632933447, 1342.928065899203],
                        [-4489.98922345563, 1342.9717833229745],
                    ][i];
                    let cells = street.cells.borrow();
                    assert_eq!(cells.len(), 4);
                    assert_eq!(cells[3], [px, py + 0.3]);
                    assert!((px - cx).abs() < 1e-8 && (py + 0.3 - cy).abs() < 1e-8);
                }
                blocked
            });
            assert_eq!(axis.get(), 2);
            let distance = f64::from(step.min(21)) * 7.5 * dt;
            assert!((walker.x - x - distance * h.cos()).abs() < 1e-8);
            assert!((walker.y - y - distance * h.sin()).abs() < 1e-8);
        }
    }


    #[test]
    fn recipient_fresh_projection_rejects_four_starts_before_partial_slide() {
        use sop_core::{driving::Controls, network::WalkGraph, player::Walker, support::Support};

        // R1202A parcelaxis settled-664, revision 40. Five closest projections
        // in beta tile (51,57), ordered by distance for this isolated query.
        // The live path3 starts at pickup, not here. Neither fixture models
        // all support between the stalled walker and the projected start.
        let from = [-4490.755143020577, 1342.534983008901];
        let mut graph = WalkGraph::default();
        let footway = |u: &str, v: &str, pts: &[Point]| {
            let mut raw = edge(u, v, pts);
            raw.id = format!("{u}>{v}>0");
            raw.width = 3.;
            raw
        };
        let _batch = graph.add_batch(vec![
            footway("10348380300", "13100295710", &[
                [-4498.51, 1357.91], [-4497.87, 1355.94], RECIPIENT_LEG[1], RECIPIENT_LEG[0],
                [-4485.31, 1328.99], [-4470.07, 1246.51], [-4477.65, 1244.8], [-4468.57, 1186.66],
            ]),
            footway("10348380300", "10348380303", &[
                [-4498.51, 1357.91], [-4474.6, 1360.63], [-4445.3, 1363.67], [-4422.28, 1365.93],
            ]),
            footway("5204179842", "10348380300", &[[-4500.82, 1356.1], [-4498.51, 1357.91]]),
            footway("5204179842", "13089007923", &[
                [-4500.82, 1356.1], [-4505.27, 1355.46], [-4510.46, 1354.38],
            ]),
            footway("3974466850", "13089007922", &[[-4509.24, 1335.24], [-4512.84, 1353.94]]),
        ]).unwrap();

        // Wall 3939 belongs to the earlier obstruction and cannot explain
        // rejection here. Wall 1565 catches two centres, then two negative
        // shoulders at the same endpoint on distinct edges.
        let control = wall_3939();
        let (_, near) = graph.nearest(graph.edges(), from, Some(0), 30., |a, b, _| {
            access(&control, (a, b)).unwrap()
        }).unwrap().unwrap();
        assert!((near.d - 0.3550766709571189).abs() < 1e-8);
        let street = recipient_street();
        let mut probes = Vec::new();
        let (start, hit) = graph.nearest(graph.edges(), from, Some(0), 30., |a, b, level| {
            assert_eq!(level, 0);
            street.cells.borrow_mut().clear();
            let clear = access(&street, (a, b)).unwrap();
            probes.push((street.cells.borrow().len(), clear));
            clear
        }).unwrap().unwrap();
        assert_eq!(probes, [(1, false), (1, false), (3, false), (3, false), (147, true)]);
        assert_eq!(start.raw().id, "3974466850>13089007922>0");
        assert!((hit.d - 19.530615330709132).abs() < 1e-8);

        // A clear connector is not proof of an unobstructed first stride.
        // At this heading X still fails, but Y can move away from the step.
        let q = start.path().at(hit.s);
        let mut walker = Walker {
            x: from[0], y: from[1], h: (q.y - from[1]).atan2(q.x - from[0]),
            speed: 7.5, ..Default::default()
        };
        let support = Support::default();
        let view = support.view(&street);
        let controls = Controls { throttle: 1., run: true, ..Default::default() };
        walker.update(1. / 60., controls, 1., |x, y| view.walker_stencil(x, y));
        assert_eq!(walker.x, from[0]);
        assert!((walker.y - 1342.511352739502).abs() < 1e-8);
    }


    #[test]
    fn recipient_interior_step_blocks_both_axes_despite_clear_waypoint_probe() {
        use sop_core::network::{WalkGraph, project};

        // R1201A delivery-1797654013545 path2, revision 40.
        let street = recipient_street();
        let points = [
            [-4478.575741894992, 1292.5437002295878], [-4485.31, 1328.99],
            RECIPIENT_LEG[0], RECIPIENT_LEG[1], [-4497.87, 1355.94],
            [-4498.51, 1357.91], [-4474.6, 1360.63], [-4447.808037192185, 1363.4097804414935],
        ];
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(vec![
            edge("pickup", "turn", &points[..=5]), edge("turn", "end", &points[5..]),
        ]).unwrap();
        let from = WalkSpot { x: -4478.643170417698, y: 1292.5312413221432, level: Some(0) };
        let goal = WalkSpot { x: -4447.730636981949, y: 1362.6637849941512, level: None };
        let mut search = WalkingSearch::new(from, goal, LIMITS).unwrap();
        let WalkingStep::Complete(Some(way)) = search.resume(&graph,
            &mut |_, _| graph.edges().to_vec(),
            &mut |a, b, level| {
                assert_eq!(level, 0);
                access(&street, (a, b)).unwrap()
            }, &mut || 0.).unwrap() else { panic!("expected recipient route") };
        let line = way.line();
        assert!((line.length() - 123.54319571964348).abs() < 1e-8);
        assert_eq!(&line.pts()[2..=3], &points[2..=3]);
        assert!(!access(&street, (points[2], points[3])).unwrap());

        // The helper advanced within 0.55 m at t627. The stopped position
        // is on the interior approach, with the same remaining distance
        // on the shorter retained guidance line and the original query.
        let [x, y] = [-4490.755143020577, 1342.534983008901];
        let hit = project(line, x, y, 0., line.length());
        assert!(line.cum()[2] < hit.s && hit.s < line.cum()[3]);
        assert!((hit.d - 0.3550766709571189).abs() < 1e-8);
        assert!((line.length() - hit.s - (112.60918663712991 - 42.351488611355016)).abs() < 1e-8);
        let q = line.at(hit.s);
        assert!(street.doorstep.as_ref().unwrap().contains(q.x, q.y));

        // A 0.4 m connector stencil to the next waypoint cannot certify
        // the walker's separate 0.3 m cardinal probes at the very next step.
        assert!(access(&street, ([x, y], points[3])).unwrap());
        let support = sop_core::support::Support::default();
        let view = support.view(&street);
        assert!(!view.walker_stencil(x, y));
        for (px, py) in [(x - 6.804174183557355 / 60., y), (x, y + 3.1548714204879396 / 60.)] {
            street.cells.borrow_mut().clear();
            assert!(view.walker_stencil(px, py));
            assert_eq!(street.cells.borrow().last().copied(), Some([px, py + 0.3]));
        }
    }

    const PIN: WalkSpot = WalkSpot { x: 180., y: 54., level: None };
    const SHOULDER: Point = [50.25, 48.];

    fn install_fork(nav: &mut Navigation, index: Arc<sop_world::MapIndex>, epoch: u64, near_y: i32) {
        nav.reconcile_metadata(index, epoch, &[TileId(0, 0)]).unwrap();
        let work = nav.next_metadata_work().unwrap().unwrap();
        // Order matters: the farther approach is accepted before the closer
        // one's shoulder is sampled. Both join the same final edge.
        let raw = serde_json::to_vec(&serde_json::json!({
            "i":0,"j":0,"box":[0,0,250,250],"drive":[],"walk":[
                {"id":"far","u":"a","v":"j","hw":"footway","width":2,
                    "pts":[[20,55],[80,55],[140,50]]},
                {"id":"near","u":"b","v":"j","hw":"footway","width":2,
                    "pts":[[20,near_y],[80,near_y],[140,50]]},
                {"id":"end","u":"j","v":"c","hw":"footway","width":2,"pts":[[140,50],[220,50]]}
            ]
        })).unwrap();
        assert_eq!(nav.complete_metadata(work.prepare(raw)).unwrap(),
            crate::navigation::MetadataCompletion::Installed);
    }

    fn fork() -> (Arc<sop_world::MapIndex>, Navigation, Coverage, Game) {
        let map = Arc::new(sop_world::MapIndex::decode(br#"{"format":2,"area":"fixture","built":"fork",
            "size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,
            "tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
        let coverage = Coverage::new(&map);
        let mut nav = Navigation::default();
        install_fork(&mut nav, map.clone(), 1, 48);
        let mut game = Game::default();
        game.walker.x = 50.;
        game.walker.y = 50.;
        game.walker_support.level = Some(0);
        game.walker_support.height = Some(0.);
        (map, nav, coverage, game)
    }

    fn yield_after_start(nav: &Navigation, coverage: &Coverage, game: &Game) -> Option<Pending> {
        let mut pending = None;
        let mut time = 0.;
        let reply = advance(&mut pending, nav, coverage, &Street::default(), game, PIN, &mut || {
            time += 2.;
            time
        });
        assert!(reply.is_none());
        let cursor = pending.as_ref().unwrap();
        assert_eq!((cursor.calls, cursor.slices), (1, 1));
        assert!(cursor.loans[0].is_some() && cursor.loans[1].is_none());
        pending
    }

    fn check_fork(reply: Reply, revision: u64, start_y: f64, nearest: bool) {
        let Reply::Ready { revision: got, way, start_access, .. } = reply else {
            panic!("expected a walking route");
        };
        assert_eq!(got, revision);
        assert!(start_access && way.actual.reached());
        assert_eq!(way.actual.nearest_path(), nearest);
        assert_eq!(way.actual.line().pts()[0], [50., start_y]);
        let end = [PIN.x, if nearest { 50. } else { PIN.y }];
        assert_eq!(way.actual.line().pts().last(), Some(&end));
        assert_eq!(way.gap, PIN.y - end[1]);
    }

    #[test]
    fn guidance_resumes_during_exit_without_opening_diagnostic_queries() {
        use sop_core::boarding::{OutPhase, Play};
        for (n, side) in [(1, 1.), (2, -1.)] {
            let (_, nav, coverage, mut game) = fork();
            game.view = sop_core::play::View::Eye;
            let door = sop_core::interaction::Door { n, side, front: 0.85, back: -0.29, real: true };
            game.boarding.play = Some(Play::Out { door, phase: OutPhase::Rise, t: 0. });
            let world = Street::default();
            let mut pending = None;
            assert!(matches!(advance(&mut pending, &nav, &coverage, &world, &game, PIN,
                &mut || 0.), Some(Reply::Unready { .. })));
            assert!(pending.is_none());
            let mut time = 0.;
            assert!(advance_from(&mut pending, &nav, &coverage, &world, Origin::Guidance(&game),
                PIN, &mut || { time += 2.; time }).is_none());
            game.walker.x += side;
            let reply = advance_from(&mut pending, &nav, &coverage, &world,
                Origin::Guidance(&game), PIN, &mut || 0.).unwrap();
            check_fork(reply, nav.revision(), 48., false);
            assert!(pending.is_none());
        }
    }

    #[test]
    fn walking_refusals_release_both_candidate_loans_and_allow_fresh_queries() {
        // A 15 mm first leg is eligible for nearest, but omitted by follow.
        // Its successor starts just beyond the 30 m output window at x=50.
        // The chain is long enough to yield with both candidate loans held.
        let (map, _, coverage, mut game) = fork();
        let mut nav = Navigation::default();
        nav.reconcile_metadata(map, 1, &[TileId(0, 0)]).unwrap();
        let work = nav.next_metadata_work().unwrap().unwrap();
        let mut walk = vec![serde_json::json!({
            "id":"tip","u":"tip","v":"0","hw":"footway","width":2,
            "pts":[[79.99,50],[80.005,50]]
        })];
        for i in 0..34 {
            let x = 80.005 + 3. * f64::from(i);
            walk.push(serde_json::json!({
                "id":format!("leg-{i}"),"u":i.to_string(),"v":(i+1).to_string(),
                "hw":"footway","width":2,"pts":[[x,50],[x+3.,50]]
            }));
        }
        let raw = serde_json::to_vec(&serde_json::json!({
            "i":0,"j":0,"box":[0,0,250,250],"drive":[],"walk":walk
        })).unwrap();
        assert_eq!(nav.complete_metadata(work.prepare(raw)).unwrap(),
            crate::navigation::MetadataCompletion::Installed);
        let usage = || {
            let b = nav.walk.budget().usage();
            (b.bytes, b.references, b.edges, b.points,
                nav.walk.edges().iter().map(Arc::strong_count).collect::<Vec<_>>())
        };
        let base = usage();
        let street = Street::default();
        let retry = |game: &Game| {
            let reply = query(&nav, &coverage, &street, game, PIN);
            let Reply::Ready { from, way, world_queries, .. } = reply else {
                panic!("expected an independent complete route");
            };
            assert_eq!(from.x, 50.02);
            assert!(way.actual.reached() && !way.actual.nearest_path());
            assert_eq!(way.actual.line().pts()[0], [80.005, 50.]);
            assert_eq!(way.actual.line().pts().last(), Some(&[PIN.x, PIN.y]));
            world_queries
        };
        game.walker.x = 50.02;
        let calls = retry(&game);
        assert_eq!(usage(), base);

        for reason in ["cancel", "walking query slices", "walking world queries", "actual walking start window"] {
            if reason == "actual walking start window" { game.walker.x = 50.; }
            let mut pending = yield_after_start(&nav, &coverage, &game);
            assert!(usage().0 > base.0);
            // Seed only the accounting history. The heap yield and the last
            // world charge in finish() must cross the actual production caps.
            if reason == "walking query slices" {
                pending.as_mut().unwrap().slices = MAX_SLICES - 1;
            }
            let mut time = 0.;
            let mut result = advance(&mut pending, &nav, &coverage, &street, &game, PIN, &mut || {
                time += 2.;
                time
            });
            if reason != "walking query slices" {
                assert!(result.is_none());
                let cursor = pending.as_mut().unwrap();
                assert!(cursor.loans.iter().all(Option::is_some));
                if reason == "walking world queries" {
                    cursor.queries += MAX_WORLD_CALLS - calls + 1;
                }
                if reason == "cancel" {
                    drop(pending.take());
                } else {
                    result = advance(&mut pending, &nav, &coverage, &street, &game, PIN, &mut || 0.);
                }
            }
            if reason != "cancel" {
                assert!(matches!(result, Some(Reply::Error { kind: "limit", reason: got, revision })
                    if got == reason && revision == nav.revision()));
            }
            assert!(pending.is_none());
            assert_eq!(usage(), base);
            game.walker.x = 50.02;
            assert_eq!(retry(&game), calls);
            assert_eq!(usage(), base);
        }
    }


    #[test]
    fn pending_start_preempts_an_already_accessible_alternative() {
        let (_, nav, coverage, game) = fork();
        let bytes = || nav.walk.budget().usage().bytes;
        let base = bytes();
        let mut pending = None;
        for point in [[50., 50.], [50., 48.], SHOULDER] {
            for unloaded in [false, true] {
                let street = Street { missing: Some(point), unloaded, ..Default::default() };
                let reply = advance(&mut pending, &nav, &coverage, &street, &game, PIN, &mut || 0.);
                assert!(matches!(reply, Some(Reply::Unready { point: p, .. }) if p == point));
                if point == SHOULDER {
                    assert!(street.cells.borrow().contains(&[50., 55.]));
                }
                assert!(pending.is_none());
                assert_eq!(bytes(), base);
            }
        }
        // Only a known obstruction may select the farther start.
        for (blocked, start_y) in [(Some(SHOULDER), 55.), (None, 48.)] {
            let street = Street { blocked, ..Default::default() };
            let reply = advance(&mut pending, &nav, &coverage, &street, &game, PIN, &mut || 0.).unwrap();
            check_fork(reply, nav.revision(), start_y, false);
            assert!(pending.is_none());
            assert_eq!(bytes(), base);
        }
    }

    #[test]
    fn yielded_walk_rechecks_start_and_distinguishes_unloaded_destination() {
        let (_, nav, coverage, game) = fork();
        let bytes = || nav.walk.budget().usage().bytes;
        let base = bytes();
        let destination_shoulder = [179.75, 54.];
        for point in [SHOULDER, destination_shoulder] {
            for unloaded in [false, true] {
                let mut pending = yield_after_start(&nav, &coverage, &game);
                assert!(bytes() > base);
                let street = Street { missing: Some(point), unloaded, ..Default::default() };
                let reply = advance(&mut pending, &nav, &coverage, &street, &game, PIN, &mut || 0.).unwrap();
                if point == destination_shoulder && unloaded {
                    check_fork(reply, nav.revision(), 48., true);
                } else {
                    assert!(matches!(reply, Reply::Unready { point: p, .. } if p == point));
                }
                assert!(pending.is_none());
                assert_eq!(bytes(), base);
                let retry = advance(&mut pending, &nav, &coverage, &Street::default(), &game,
                    PIN, &mut || 0.).unwrap();
                check_fork(retry, nav.revision(), 48., false);
                assert_eq!(bytes(), base);
            }
        }
    }

    #[test]
    fn blocked_pin_at_own_projection_serializes_only_the_nearest_path() {
        use sop_core::satnav::{Arrival, Contact, Goal, Mode, State, Way as Guidance};

        let (_, nav, coverage, mut game) = fork();
        let base = nav.walk.budget().usage().bytes;
        // The pin lies four metres off the final edge, directly opposite
        // the walker. Only the destination connector hits this shoulder.
        let me = [PIN.x, 50.];
        game.walker.x = me[0];
        game.walker.y = me[1];
        let street = Street { blocked: Some([179.75, PIN.y]), ..Default::default() };
        let mut pending = yield_after_start(&nav, &coverage, &game);
        let reply = advance(&mut pending, &nav, &coverage, &street, &game, PIN, &mut || 0.).unwrap();
        assert!(pending.is_none());
        let json = serde_json::to_value(&reply).unwrap();
        assert_eq!(json["state"], "ready");
        assert_eq!(json["start_gap"], 0.);
        assert_eq!(json["gap"], 4.);
        assert_eq!(json["reached"], true);
        assert_eq!(json["nearest_path"], true);
        assert_eq!(json["length"], 0.);
        assert_eq!(json["stations"], serde_json::json!([0., 0.]));
        assert_eq!(json["points"], serde_json::json!([me, me]));
        assert_eq!(json["turns"], serde_json::json!([]));

        let Reply::Ready { from, way, .. } = reply else { panic!("expected nearest path") };
        let at = way.actual.line().at(0.);
        assert_eq!([at.x, at.y], me);
        assert!(at.ang.is_finite());
        let mut state = State::default();
        state.pick(Some(Goal::new([PIN.x, PIN.y], "Blocked pin".into()).unwrap()));
        let mut plan = Some(Guidance::Walk(way.into_actual()));
        for expected in [None, Some(Arrival::NearestFootpath), None] {
            let arrival = state.update(1. / 60., Mode::Walking(from), me, None, Contact::None, 3,
                &mut |_| Ok::<_, NetworkError>(Some(plan.take().expect("unexpected continuation"))))
                .unwrap();
            assert_eq!(arrival, expected);
            assert_eq!(state.station(), 0.);
        }
        assert!(plan.is_none() && state.way().is_none() && state.target().is_none());
        assert_eq!(nav.walk.budget().usage().bytes, base);

        // Identical projection with the shoulder clear must append the pin.
        let open = advance(&mut pending, &nav, &coverage, &Street::default(), &game, PIN,
            &mut || 0.).unwrap();
        let Reply::Ready { way, .. } = open else { panic!("expected direct connector") };
        assert!(way.actual.reached() && !way.actual.nearest_path());
        assert_eq!(way.actual.line().pts(), &[me, [PIN.x, PIN.y]]);
        assert_eq!(way.gap, 0.);
        drop(way);
        assert!(pending.is_none());
        assert_eq!(nav.walk.budget().usage().bytes, base);
    }

    #[test]
    fn yielded_walk_replaces_retired_candidate_on_same_graph() {
        let (map, mut nav, coverage, game) = fork();
        let revision = nav.revision();
        let base = nav.walk.budget().usage().bytes;
        let mut pending = yield_after_start(&nav, &coverage, &game);
        nav.reconcile_metadata(map.clone(), 2, &[]).unwrap();
        install_fork(&mut nav, map, 3, 47);
        assert!(nav.revision() > revision);
        let reply = advance(&mut pending, &nav, &coverage, &Street::default(), &game, PIN,
            &mut || 0.).unwrap();
        check_fork(reply, nav.revision(), 47., false);
        assert!(pending.is_none());
        // Equal-size replacement, no retired candidate or search loan left.
        assert_eq!(nav.walk.budget().usage().bytes, base);
    }

    #[test]
    fn connector_uses_terrain_only_at_missing_level_origin() {
        for level in [0, 1] {
            for rise in [0.75, -0.75, 0.750001, -0.750001, f64::NAN] {
                let street = Street { rise, level, ..Default::default() };
                assert_eq!(access(&street, WEST).unwrap(), rise.abs() <= 0.75);
            }
        }
    }
}
