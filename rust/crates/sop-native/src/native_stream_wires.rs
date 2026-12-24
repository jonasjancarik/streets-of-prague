//! Bounded optional NativeKnown standing-wire jobs. Root owns the scheduler,
//! shared Cache reservations/publication and renderer. Call reconcile only on
//! residency/completion changes; this module has no frame clock or IO loop.
use sop_world::{
    MapIndex,
    bounded::World,
    native_wires::{Coverage, Error as WireError, Provenance, Receipt},
    streaming::{Cache, Demand, Ticket, TileId},
    tile_job::{PreparedTile, WireInputs},
    tile_sources::TileSources,
};
use std::{
    fmt,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
pub const MAX_HOMES: usize = sop_world::streaming::NATIVE_CPU_WORLDS;
pub const MAX_FETCHES: usize = 5;
const MAX_NEIGHBORS: usize = 8;
// In Cache, required implies a GPU request even with gpu_requested=false.
// Parking consumes CPU heights on both sides of the boundary. A real view
// or actor demand is merged independently, including any tram receivers.
fn parking_ground(tile: TileId) -> Demand {
    Demand { tile, priority: 0, required: false, cpu_required: true, gpu_requested: false }
}
static NEXT_SCOPE: AtomicU64 = AtomicU64::new(1);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Limit,
    Allocation,
    Sequence,
    Stale,
    Foreign,
    Reservation,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Limit => "fine-wire coordinator resource limit",
            Self::Allocation => "fine-wire coordinator allocation failed",
            Self::Sequence => "fine-wire coordinator job/publication sequence",
            Self::Stale => "stale fine-wire owner",
            Self::Foreign => "foreign fine-wire owner",
            Self::Reservation => "fine-wire CPU reservation must be released before publication",
        })
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Failure {
    pub kind: &'static str,
    pub message: String,
}
fn message(e: impl fmt::Display) -> String {
    struct Bounded(String);
    impl fmt::Write for Bounded {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let mut n = (1024 - self.0.len()).min(s.len());
            while !s.is_char_boundary(n) {
                n -= 1;
            }
            self.0.push_str(&s[..n]);
            Ok(())
        }
    }
    let mut b = Bounded(String::with_capacity(1024));
    let _ = fmt::write(&mut b, format_args!("{e}"));
    b.0
}
#[derive(Clone)]
struct Seen {
    value: Provenance,
    world: Weak<World>,
}
impl Seen {
    fn new(ticket: Ticket, p: &PreparedTile) -> Self {
        Self {
            value: Provenance {
                ticket,
                source_digest: p.source_digest,
            },
            world: Arc::downgrade(&p.world),
        }
    }
    fn current(&self, cache: &Cache<PreparedTile>) -> bool {
        cache
            .resident(self.value.ticket.tile)
            .filter(|r| r.ticket == self.value.ticket)
            .and_then(|r| r.payload.as_ref())
            .is_some_and(|p| {
                p.source_digest == self.value.source_digest
                    && self
                        .world
                        .upgrade()
                        .is_some_and(|w| Arc::ptr_eq(&w, &p.world))
            })
    }
    fn same(&self, b: &Self) -> bool {
        self.value == b.value && Weak::ptr_eq(&self.world, &b.world)
    }
}
#[derive(Clone)]
struct Signature {
    home: Seen,
    neighbors: Vec<Seen>,
}
impl Signature {
    fn same(&self, b: &Self) -> bool {
        self.home.same(&b.home)
            && self.neighbors.len() == b.neighbors.len()
            && self
                .neighbors
                .iter()
                .zip(&b.neighbors)
                .all(|(a, b)| a.same(b))
    }
    fn current(&self, c: &Cache<PreparedTile>) -> bool {
        self.home.current(c) && self.neighbors.iter().all(|n| n.current(c))
    }
    fn contains(&self, t: Ticket) -> bool {
        self.home.value.ticket == t || self.neighbors.iter().any(|n| n.value.ticket == t)
    }
}
struct Picture {
    wires: usize,
    poles: usize,
    standing: usize,
    work: u64,
}
impl Picture {
    fn from(w: &Receipt) -> Self {
        Self {
            wires: w.geometry.wires.len(),
            poles: w.geometry.poles.len(),
            standing: w.geometry.standing.len(),
            work: w.work,
        }
    }
}
struct Row {
    base: Option<Picture>,
    home: Seen,
    needed: Vec<TileId>,
    attempt: Option<Signature>,
    permanent: bool,
    error: Option<Failure>,
    ready: Option<Arc<Receipt>>,
    uploaded: bool,
}
fn mapped_neighbor(p: &PreparedTile, point: [f64; 2]) -> Option<TileId> {
    let i = &p.world.index;
    let x = ((point[0] + i.origin[0]) / i.tile).floor();
    let y = ((point[1] + i.origin[1]) / i.tile).floor();
    if !x.is_finite()
        || !y.is_finite()
        || x < f64::from(i32::MIN)
        || y < f64::from(i32::MIN)
        || x > f64::from(i32::MAX)
        || y > f64::from(i32::MAX)
    {
        return None;
    }
    let tile = TileId(x as i32, y as i32);
    let m = &p.world.tiles.first()?.metadata;
    if tile == TileId(m.i, m.j) || tile.0.abs_diff(m.i) > 1 || tile.1.abs_diff(m.j) > 1 {
        return None;
    }
    i.contains_tile(tile).then_some(tile)
}
fn failed(row: &mut Row, p: &PreparedTile, e: WireError) {
    row.error = Some(Failure {
        kind: "source",
        message: message(e),
    });
    if let WireError::UnreadyCoverage(point) = e
        && let Some(tile) = mapped_neighbor(p, point)
        && !row.needed.contains(&tile)
        && row.needed.len() < MAX_NEIGHBORS
    {
        row.needed.push(tile);
        row.permanent = false;
        return;
    }
    row.permanent = true;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompletionKey {
    scope: u64,
    serial: u64,
    ticket: Ticket,
}
impl CompletionKey {
    pub fn ticket(self) -> Ticket {
        self.ticket
    }
}
#[derive(Clone)]
struct Token {
    scope: Arc<()>,
    serial: u64,
    key: CompletionKey,
}
struct Pending {
    token: Token,
    cancel: Arc<AtomicBool>,
    signature: Signature,
}
pub struct Plan {
    scope: Arc<()>,
    home: Coverage,
    neighbors: Vec<Coverage>,
    signature: Signature,
    index: Arc<MapIndex>,
    sources: Option<Arc<TileSources>>,
    encoded: usize,
    temporary: usize,
}
impl Plan {
    pub fn ticket(&self) -> Ticket {
        self.signature.home.value.ticket
    }
    pub fn temporary_bytes(&self) -> usize {
        self.temporary
    }
    pub fn expected_encoded_limit(&self) -> usize {
        self.encoded
    }
    /// Keep the existing separate country working phase on the SAME real loan;
    /// the guarded preparation must see all bytes that Root actually paid.
    pub fn with_country_working(mut self)->Result<Self,Error>{
        self.temporary=self.temporary.checked_add(sop_world::countryside::memory::WORKING_BYTES).ok_or(Error::Limit)?;Ok(self)
    }
    /// Only a current required physical post can use the complete actual-phase
    /// quote below the historical256MiB minimum. Root excludes country jobs.
    #[cfg(feature="rapier-physics")]
    pub fn fit_required_post(&mut self,cache:&Cache<PreparedTile>,homes:&[Option<Ticket>],available:usize)->Result<bool,Error>{
        if !homes.contains(&Some(self.ticket()))||!self.signature.current(cache){return Ok(false);}
        let Some(p)=cache.resident(self.ticket().tile).and_then(|r|r.payload.as_ref())else{return Ok(false);};
        if !p.world.source_ground{return Ok(false);}
        let pins=self.neighbors.iter().try_fold(self.home.temporary_bytes(),|sum,n|sum.checked_add(n.temporary_bytes())).ok_or(Error::Limit)?;
        let quote=pins.checked_add(self.encoded.checked_mul(2).and_then(|n|n.checked_add(1024)).ok_or(Error::Limit)?).and_then(|n|n.checked_add(128*1024*1024)).ok_or(Error::Limit)?;
        if quote>available{return Ok(false);}
        self.temporary=quote;Ok(true)
    }
}
pub struct Work<P> {
    token: Token,
    cancel: Arc<AtomicBool>,
    plan: Plan,
    permit: P,
}
enum Outcome {
    Ready(Arc<Receipt>),
    Native(WireError),
    Fetch(String),
}
pub struct Finished<P> {
    token: Token,
    cancel: Arc<AtomicBool>,
    plan: Plan,
    permit: P,
    result: Outcome,
}
impl<P> Work<P> {
    pub fn permit(&self)->&P{&self.permit}
    pub fn completion_key(&self) -> CompletionKey {
        self.token.key
    }

    pub fn ticket(&self) -> Ticket {
        self.plan.ticket()
    }
    pub fn index(&self) -> Arc<MapIndex> {
        Arc::clone(&self.plan.index)
    }
    pub fn expected_encoded_limit(&self) -> usize {
        self.plan.expected_encoded_limit()
    }
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
    /// Root fetched through its bounded five-read, NO-facades AssetSource.
    pub fn home(&self) -> &sop_world::native_wires::Coverage { &self.plan.home }
    pub fn prepare(self, bytes: impl Into<WireInputs>) -> Finished<P> {
        let result = bytes.into().prepare(
            Arc::clone(&self.plan.index),
            self.plan.sources.clone(),
            &self.plan.home,
            &self.plan.neighbors,
            || self.cancelled(),
            self.plan.temporary,
        );
        let result = match result {
            Ok(v) => Outcome::Ready(v),
            Err(e) => Outcome::Native(e),
        };
        Finished {
            token: self.token,
            cancel: self.cancel,
            plan: self.plan,
            permit: self.permit,
            result,
        }
    }
    pub fn fetch_failed(self, e: impl fmt::Display) -> Finished<P> {
        Finished {
            token: self.token,
            cancel: self.cancel,
            plan: self.plan,
            permit: self.permit,
            result: Outcome::Fetch(message(e)),
        }
    }
}
/// Keeps the reservation through event transit/validation. Root releases it,
/// adds bytes() to the same cache, then publishes synchronously without yielding.
pub struct Candidate<P> {
    scope: Arc<()>,
    home: Seen,
    neighbors: Vec<Seen>,
    permit: Option<P>,
    receipt: Option<Arc<Receipt>>,
    error: Option<Failure>,
}
impl<P> Candidate<P> {
    pub fn ticket(&self) -> Ticket {
        self.home.value.ticket
    }
    pub fn receipt(&self) -> Option<&Arc<Receipt>> {
        self.receipt.as_ref()
    }
    pub fn error(&self) -> Option<&Failure> {
        self.error.as_ref()
    }
    pub fn bytes(&self) -> usize {
        self.receipt.as_ref().map_or(0, |r| r.retained_bytes())
    }
    pub fn release_reservation(&mut self) {
        drop(self.permit.take());
    }
}
#[derive(serde::Serialize)]
pub struct Status {
    pub homes: usize,
    pub pending: usize,
    pub cancelled_pending: bool,
    pub cpu_overrides: usize,
    pub uploaded: usize,
    pub permanent_errors: usize,
    pub needed_neighbors: usize,
    pub metadata_bytes: usize,
}
/// A replacement borrows one exact, already resident pole-height source.
/// A missing input only defers poles, preserving the required street and cook.
pub(crate) struct UpgradeGround {
    source: Seen,
    missing: [f64; 2],
}
impl UpgradeGround {
    pub(crate) fn check(&self, cache: &Cache<PreparedTile>, tile: &mut PreparedTile) {
        let Ok(w) = &tile.wires else { return };
        if w.neighbors().is_empty() { return; }
        if w.neighbors() == [self.source.value] && self.source.current(cache)
            && w.owns_world(&tile.world) && w.source_digest == tile.source_digest
        {
            return;
        }
        // Only the optional wire receipt charged these bytes. Missing
        // coverage re-enters the normal mandatory pole readiness check.
        tile.cpu_budget_bytes = tile.cpu_budget_bytes.checked_sub(w.retained_bytes())
            .expect("retained wire bytes charged with the prepared street");
        tile.wires = Err(WireError::UnreadyCoverage(self.missing));
    }
}

pub struct State {
    scope: Arc<()>,
    scope_id: u64,
    rows: Vec<Row>,
    pending: Option<Pending>,
    serial: u64,
    lamp_revision: u64,
}
impl State {
    pub fn new() -> Result<Self, Error> {
        let mut rows = Vec::new();
        rows.try_reserve_exact(MAX_HOMES)
            .map_err(|_| Error::Allocation)?;
        Ok(Self {
            scope: Arc::new(()),
            scope_id: NEXT_SCOPE
                .try_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1))
                .map_err(|_| Error::Limit)?,
            rows,
            pending: None,
            serial: 0,
            lamp_revision: 0,
        })
    }
    pub fn pending_jobs(&self) -> usize {
        usize::from(self.pending.is_some())
    }
    fn counts(&self) -> Status {
        Status {
            homes: self.rows.len(),
            pending: self.pending_jobs(),
            cancelled_pending: self
                .pending
                .as_ref()
                .is_some_and(|p| p.cancel.load(Ordering::Acquire)),
            cpu_overrides: self.rows.iter().filter(|r| r.ready.is_some()).count(),
            uploaded: self.rows.iter().filter(|r| r.uploaded).count(),
            permanent_errors: self.rows.iter().filter(|r| r.permanent).count(),
            needed_neighbors: self.rows.iter().map(|r| r.needed.len()).sum(),
            metadata_bytes: std::mem::size_of::<Self>()
                + self.rows.capacity() * std::mem::size_of::<Row>()
                + self
                    .rows
                    .iter()
                    .map(|r| {
                        r.needed.capacity() * std::mem::size_of::<TileId>()
                            + r.attempt
                                .as_ref()
                                .map_or(0, |s| s.neighbors.capacity() * std::mem::size_of::<Seen>())
                            + r.error.as_ref().map_or(0, |e| e.message.capacity())
                            + (1 + r.attempt.as_ref().map_or(0, |s| s.neighbors.len()))
                                * (std::mem::size_of::<World>() + 2 * std::mem::size_of::<usize>())
                    })
                    .sum::<usize>(),
        }
    }
    /// Explicit diagnostics/capture only: this allocation is never a frame update.
    pub fn status(&self) -> serde_json::Value {
        let c = self.counts();
        let mut result = serde_json::to_value(c).expect("bounded wire counts");
        result["profile"] = serde_json::json!("NativeKnown");
        result["pending_jobs"] = serde_json::json!(self.pending_jobs());
        result["retained_fine_cpu_bytes"] = serde_json::json!(
            self.rows
                .iter()
                .filter_map(|r| r.ready.as_ref())
                .map(|r| r.retained_bytes())
                .sum::<usize>()
        );
        result["rows"]=serde_json::Value::Array(self.rows.iter().map(|r|{
            let picture=r.ready.as_ref().map(|w|Picture::from(w)).or_else(||r.base.as_ref().map(|p|Picture{wires:p.wires,poles:p.poles,standing:p.standing,work:p.work}));
            serde_json::json!({"ticket":r.home.value.ticket,"source_digest":r.home.value.source_digest,"cpu_ready":picture.is_some(),"uploaded":r.uploaded,"needed_neighbors":r.needed,"last_error":r.error,"permanent":r.permanent,
                "attempted":r.attempt.as_ref().map(|s|serde_json::json!({"home":s.home.value.ticket,"neighbors":s.neighbors.iter().map(|n|serde_json::json!({"ticket":n.value.ticket,"source_digest":n.value.source_digest})).collect::<Vec<_>>()})),
                "geometry":picture.map(|p|serde_json::json!({"wire_vertices":p.wires,"pole_vertices":p.poles,"standing":p.standing,"work":p.work}))})
        }).collect());
        result
    }
    pub fn worker_failed(
        &mut self,
        cache: &Cache<PreparedTile>,
        key: CompletionKey,
        error: impl fmt::Display,
    ) -> bool {
        if self.pending.as_ref().is_none_or(|p| p.token.key != key) {
            return false;
        }
        let p = self.pending.take().expect("matched actual pending worker");
        if p.signature.home.current(cache)
            && let Some(row) = self
                .rows
                .iter_mut()
                .find(|r| r.home.same(&p.signature.home))
        {
            row.permanent = true;
            row.error = Some(Failure {
                kind: "worker",
                message: message(error),
            });
        }
        true
    }
    pub fn budget_refused(&mut self, ticket: Ticket) {
        if let Some(row) = self.rows.iter_mut().find(|r| r.home.value.ticket == ticket) {
            row.error = Some(Failure {
                kind: "budget",
                message: "shared fine-wire job/CPU budget unavailable".into(),
            });
        }
    }
    /// An explicit host Retry may retry a transient transport/worker failure.
    /// It never loops on malformed immutable source or acknowledges live work.
    pub fn retry_failures(&mut self, cache: &Cache<PreparedTile>) -> usize {
        let mut count = 0;
        for row in &mut self.rows {
            if row.permanent
                && row.home.current(cache)
                && row
                    .error
                    .as_ref()
                    .is_some_and(|e| matches!(e.kind, "fetch" | "worker"))
            {
                row.permanent = false;
                row.error = None;
                row.attempt = None;
                count += 1;
            }
        }
        count
    }
    pub fn gpu_reset(&mut self) {
        self.lamp_revision = self.lamp_revision.wrapping_add(1);
        for r in &mut self.rows {
            r.uploaded = false;
        }
    }
    pub fn retire_render(&mut self, ticket: Ticket) {
        for row in &mut self.rows {
            if row.home.value.ticket == ticket && row.uploaded {
                row.uploaded = false;
                self.lamp_revision = self.lamp_revision.wrapping_add(1);
            }
        }
    }
    pub fn retire(&mut self, ticket: Ticket) {
        self.retire_render(ticket);
        if let Some(p) = &self.pending
            && p.signature.contains(ticket)
        {
            p.cancel.store(true, Ordering::Release);
        }
        self.rows.retain(|r| r.home.value.ticket != ticket);
    }
    pub fn cancel_all(&mut self) {
        self.lamp_revision = self.lamp_revision.wrapping_add(1);
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
        self.rows.clear();
    }
    pub fn reconcile(&mut self, cache: &Cache<PreparedTile>) -> Result<(), Error> {
        if cache.residents().filter(|r| r.payload.is_some()).count() > MAX_HOMES {
            return Err(Error::Limit);
        }
        if let Some(p) = &self.pending
            && !p.signature.current(cache)
        {
            p.cancel.store(true, Ordering::Release);
        }
        let before = self.rows.len();
        self.rows.retain(|r| r.home.current(cache));
        if self.rows.len() != before {
            self.lamp_revision = self.lamp_revision.wrapping_add(1);
        }
        for r in cache.residents() {
            let Some(p) = &r.payload else { continue };
            if self.rows.iter().any(|v| v.home.value.ticket == r.ticket) {
                continue;
            }
            let mut needed = Vec::new();
            needed
                .try_reserve_exact(MAX_NEIGHBORS)
                .map_err(|_| Error::Allocation)?;
            let mut row = Row {
                home: Seen::new(r.ticket, p),
                base: p
                    .wires
                    .as_ref()
                    .ok()
                    .filter(|w| w.owns_world(&p.world) && w.source_digest == p.source_digest)
                    .map(|w| Picture::from(w)),
                needed,
                attempt: None,
                permanent: false,
                error: None,
                ready: None,
                uploaded: false,
            };
            match &p.wires {
                Ok(w) if w.owns_world(&p.world) && w.source_digest == p.source_digest => {}
                Ok(_) => failed(&mut row, p, WireError::Invalid("cached wire identity")),
                Err(e) => failed(&mut row, p, *e),
            }
            self.rows.push(row);
        }
        self.rows.sort_by_key(|r| r.home.value.ticket);
        Ok(())
    }
    /// Optional demand only; no unknown mapped tile ever becomes a required gate.
    /// Only actual Source post contact homes upgrade their existing authentic
    /// neighboring height consumers; no new producer or all-map demand.
    #[cfg(feature="rapier-physics")]
    pub fn pole_neighbor_demands(&self,cache:&Cache<PreparedTile>,homes:&[Option<Ticket>])->Result<Vec<Demand>,Error>{
        let mut out=Vec::with_capacity(MAX_HOMES);
        for row in &self.rows{if !homes.contains(&Some(row.home.value.ticket))||!row.home.current(cache)||self.receipt(cache,row.home.value.ticket).is_some(){continue;}
            for &tile in &row.needed{if !out.iter().any(|d:&Demand|d.tile==tile){if out.len()==MAX_HOMES{return Err(Error::Limit);}out.push(Demand{ cpu_required: true, gpu_requested: false,tile,priority:0,required:false});}}
        }Ok(out)
    }
    /// Genuine placement dependency: current home and its actual missing height
    /// donors retain CPU Worlds independently from render residency.
    pub fn parking_demands(&self,cache:&Cache<PreparedTile>,home:Ticket)->Result<Vec<Demand>,Error>{
        let Some(row)=self.rows.iter().find(|r|r.home.value.ticket==home&&r.home.current(cache))else{return Ok(Vec::new());};
        let mut out=Vec::new();out.try_reserve_exact(MAX_HOMES).map_err(|_|Error::Allocation)?;
        out.push(parking_ground(home.tile));
        if self.receipt(cache,home).is_none(){for &tile in &row.needed{
            if !out.iter().any(|d|d.tile==tile){if out.len()==MAX_HOMES{return Err(Error::Limit);}out.push(parking_ground(tile));}
        }}Ok(out)
    }
    pub fn neighbor_demands(&self, cache: &Cache<PreparedTile>) -> Vec<Demand> {
        let mut out = Vec::new();
        for r in &self.rows {
            if r.permanent || self.receipt(cache, r.home.value.ticket).is_some() {
                continue;
            }
            for &tile in &r.needed {
                if !out.iter().any(|d: &Demand| d.tile == tile) && out.len() < MAX_HOMES {
                    out.push(Demand { cpu_required: false, gpu_requested: true,
                        tile,
                        priority: u64::MAX - 1,
                        required: false,
                    });
                }
            }
        }
        out
    }
    pub fn plan(&self,cache:&Cache<PreparedTile>)->Result<Option<Plan>,Error>{self.plan_selected(cache,None)}
    /// A physical post's missing authenticated recipe precedes optional art.
    /// Completed real receipts release priority; stale identities cannot do so.
    #[cfg(feature="rapier-physics")]
    pub fn plan_for_posts(&self,cache:&Cache<PreparedTile>,homes:&[Option<Ticket>])->Result<Option<Plan>,Error>{
        for &home in homes.iter().flatten(){
            if self.receipt(cache,home).is_none()
                && let Some(plan)=self.plan_selected(cache,Some(home))?
            {
                return Ok(Some(plan));
            }
        }
        Ok(None)
    }
    pub fn plan_for_parking(&self,cache:&Cache<PreparedTile>,home:Ticket)->Result<Option<Plan>,Error>{
        // A genuine current receipt completes ONLY this worker prerequisite.
        // Parking retains its home/recipe/publication claim, but must not keep
        // unrelated physical pole homes from obtaining their missing neighbor.
        if self.receipt(cache,home).is_some(){self.plan(cache)}else{self.plan_selected(cache,Some(home))}
    }
    fn plan_selected(&self, cache: &Cache<PreparedTile>,home:Option<Ticket>) -> Result<Option<Plan>, Error> {
        if self.pending.is_some() || cache.counts().pending_jobs >= 2 {
            return Ok(None);
        }
        for row in &self.rows {
            if home.is_some_and(|home|row.home.value.ticket!=home){continue;}
            if row.permanent
                || !row.home.current(cache)
                || self.receipt(cache, row.home.value.ticket).is_some()
            {
                continue;
            }
            if row.attempt.as_ref().is_some_and(|s| {
                s.home.same(&row.home)
                    && s.neighbors.len() == row.needed.len()
                    && s.neighbors
                        .iter()
                        .zip(&row.needed)
                        .all(|(s, id)| s.value.ticket.tile == *id && s.current(cache))
            }) {
                continue;
            }
            let p = cache
                .resident(row.home.value.ticket.tile)
                .and_then(|r| r.payload.as_ref())
                .ok_or(Error::Stale)?;
            let mut neighbors = Vec::new();
            let mut seen = Vec::new();
            let mut complete = true;
            neighbors
                .try_reserve_exact(row.needed.len())
                .map_err(|_| Error::Allocation)?;
            seen.try_reserve_exact(row.needed.len())
                .map_err(|_| Error::Allocation)?;
            for &id in &row.needed {
                let Some(r) = cache.resident(id).filter(|r| r.payload.is_some()) else {
                    complete = false;
                    break;
                };
                let n = r.payload.as_ref().unwrap();
                if !Arc::ptr_eq(&p.world.index, &n.world.index) {
                    return Err(Error::Foreign);
                }
                neighbors.push(Coverage::from_prepared(r.ticket, n).map_err(|_| Error::Foreign)?);
                seen.push(Seen::new(r.ticket, n));
            }
            if !complete {
                continue;
            }
            let signature = Signature {
                home: row.home.clone(),
                neighbors: seen,
            };
            if row.attempt.as_ref().is_some_and(|s| s.same(&signature)) {
                continue;
            }
            let home =
                Coverage::from_prepared(row.home.value.ticket, p).map_err(|_| Error::Foreign)?;
            let pins = neighbors
                .iter()
                .try_fold(home.temporary_bytes(), |a, n| {
                    a.checked_add(n.temporary_bytes())
                })
                .ok_or(Error::Limit)?;
            let io = p
                .encoded_bytes
                .checked_mul(2)
                .and_then(|v| v.checked_add(1024))
                .ok_or(Error::Limit)?;
            let temporary = pins
                .checked_add(io)
                .and_then(|v| v.checked_add(128 * 1024 * 1024))
                .ok_or(Error::Limit)?
                .max(256 * 1024 * 1024);
            return Ok(Some(Plan {
                scope: Arc::clone(&self.scope),
                home,
                neighbors,
                signature,
                index: Arc::clone(&p.world.index),
                sources: p.source_context.clone(),
                encoded: p.encoded_bytes,
                temporary,
            }));
        }
        Ok(None)
    }
    pub fn start<P>(
        &mut self,
        cache: &Cache<PreparedTile>,
        plan: Plan,
        permit: P,
    ) -> Result<Work<P>, Error> {
        if !Arc::ptr_eq(&self.scope, &plan.scope) {
            return Err(Error::Foreign);
        }
        if self.pending.is_some() || cache.counts().pending_jobs >= 2 {
            return Err(Error::Sequence);
        }
        if !plan.signature.current(cache) {
            return Err(Error::Stale);
        }
        let row = self
            .rows
            .iter_mut()
            .find(|r| r.home.same(&plan.signature.home))
            .ok_or(Error::Stale)?;
        if row.ready.is_some()
            || row.permanent
            || row
                .attempt
                .as_ref()
                .is_some_and(|a| a.same(&plan.signature))
        {
            return Err(Error::Sequence);
        }
        self.serial = self.serial.checked_add(1).ok_or(Error::Limit)?;
        let token = Token {
            scope: Arc::clone(&self.scope),
            serial: self.serial,
            key: CompletionKey {
                scope: self.scope_id,
                serial: self.serial,
                ticket: plan.ticket(),
            },
        };
        let cancel = Arc::new(AtomicBool::new(false));
        row.attempt = Some(plan.signature.clone());
        self.pending = Some(Pending {
            token: token.clone(),
            cancel: Arc::clone(&cancel),
            signature: plan.signature.clone(),
        });
        Ok(Work {
            token,
            cancel,
            plan,
            permit,
        })
    }
    pub fn complete<P>(&mut self, cache: &Cache<PreparedTile>, done: Finished<P>) -> Candidate<P> {
        let Finished {
            token,
            cancel,
            plan,
            permit,
            result,
        } = done;
        let acknowledged = self.pending.as_ref().is_some_and(|p| {
            p.token.serial == token.serial && Arc::ptr_eq(&p.token.scope, &token.scope)
        });
        if acknowledged {
            self.pending = None;
        }
        let mut candidate = Candidate {
            scope: token.scope,
            home: plan.signature.home.clone(),
            neighbors: plan.signature.neighbors.clone(),
            permit: Some(permit),
            receipt: None,
            error: None,
        };
        if !acknowledged || cancel.load(Ordering::Acquire) || !plan.signature.current(cache) {
            candidate.error = Some(Failure {
                kind: "stale",
                message: "cancelled, foreign or stale fine-wire completion".into(),
            });
            return candidate;
        }
        let p = cache
            .resident(plan.ticket().tile)
            .and_then(|r| r.payload.as_ref())
            .expect("validated home");
        let row = self
            .rows
            .iter_mut()
            .find(|r| r.home.same(&plan.signature.home));
        match result {
            Outcome::Ready(w)
                if w.owns_world(&p.world)
                    && plan.home.owns_world(&p.world)
                    && w.tile == plan.ticket().tile
                    && w.source_digest == p.source_digest
                    && w.neighbors().iter().copied().eq(plan
                        .signature
                        .neighbors
                        .iter()
                        .map(|n| n.value)) =>
            {
                candidate.receipt = Some(w)
            }
            Outcome::Ready(_) => {
                let error = Failure {
                    kind: "identity",
                    message: "fine-wire output identity mismatch".into(),
                };
                if let Some(row) = row {
                    row.permanent = true;
                    row.error = Some(error.clone());
                }
                candidate.error = Some(error);
            }
            Outcome::Native(e) => {
                if let Some(r) = row {
                    failed(r, p, e);
                    candidate.error = r.error.clone();
                }
            }
            Outcome::Fetch(e) => {
                let f = Failure {
                    kind: "fetch",
                    message: e,
                };
                if let Some(r) = row {
                    r.permanent = true;
                    r.error = Some(f.clone());
                }
                candidate.error = Some(f);
            }
        }
        candidate
    }
    pub fn publish<P>(
        &mut self,
        cache: &Cache<PreparedTile>,
        candidate: Candidate<P>,
    ) -> Result<(), Error> {
        if candidate.permit.is_some() {
            return Err(Error::Reservation);
        }
        if !Arc::ptr_eq(&candidate.scope, &self.scope)
            || !candidate.home.current(cache)
            || !candidate.neighbors.iter().all(|n| n.current(cache))
        {
            return Err(Error::Stale);
        }
        let ticket = candidate.ticket();
        let receipt = candidate.receipt.ok_or(Error::Sequence)?;
        let p = cache
            .resident(ticket.tile)
            .and_then(|r| r.payload.as_ref())
            .ok_or(Error::Stale)?;
        if !receipt.owns_world(&p.world) {
            return Err(Error::Foreign);
        }
        let row = self
            .rows
            .iter_mut()
            .find(|r| r.home.same(&candidate.home))
            .ok_or(Error::Stale)?;
        if row.ready.is_some() {
            return Err(Error::Sequence);
        }
        row.ready = Some(receipt);
        row.error = None;
        row.uploaded = false;
        Ok(())
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn upgrade_ground(
        &self, cache: &Cache<PreparedTile>, ticket: Ticket, available: usize,
    ) -> Option<(Box<sop_world::tile_job::WireGround>, UpgradeGround)> {
        let home = cache.resident(ticket.tile).filter(|r| r.ticket == ticket)?.payload.as_ref()?;
        let &WireError::UnreadyCoverage(missing) = home.wires.as_ref().err()? else { return None };
        let id = mapped_neighbor(home, missing)?;
        let row = cache.resident(id)?;
        let tile = row.payload.as_ref()?;
        if !Arc::ptr_eq(&tile.world.index, &home.world.index) { return None; }
        // A neighbor may itself have been rebuilt. Borrow the current
        // generation, never a cached height or an old pole geometry.
        if let Some(previous) = self.receipt(cache, ticket) {
            let [prior] = previous.neighbors() else { return None };
            if prior.ticket.tile != id || prior.source_digest != tile.source_digest { return None; }
        }
        let ground = sop_world::tile_job::WireGround::borrow(cache, id, missing, available)?;
        Some((ground, UpgradeGround { source: Seen::new(row.ticket, tile), missing }))
    }
    pub fn receipt<'a>(
        &'a self,
        cache: &'a Cache<PreparedTile>,
        ticket: Ticket,
    ) -> Option<&'a Arc<Receipt>> {
        let row = self
            .rows
            .iter()
            .find(|r| r.home.value.ticket == ticket && r.home.current(cache))?;
        row.ready.as_ref().or_else(|| {
            cache
                .resident(ticket.tile)?
                .payload
                .as_ref()?
                .wires
                .as_ref()
                .ok()
        })
    }
    pub fn uploads<'a>(
        &'a self,
        cache: &'a Cache<PreparedTile>,
    ) -> impl Iterator<Item = (Ticket, &'a Arc<Receipt>)> + 'a {
        self.rows
            .iter()
            .filter(|r| !r.uploaded)
            .filter_map(move |r| {
                self.receipt(cache, r.home.value.ticket)
                    .map(|w| (r.home.value.ticket, w))
            })
    }
    pub fn mark_uploaded(&mut self, cache: &Cache<PreparedTile>, ticket: Ticket) -> bool {
        let Some(receipt) = self.receipt(cache, ticket) else { return false };
        let has_lamps = !receipt.geometry.lamp_heads.is_empty();
        if let Some(r) = self.rows.iter_mut().find(|r| r.home.value.ticket == ticket) {
            if !r.uploaded && has_lamps {
                self.lamp_revision = self.lamp_revision.wrapping_add(1);
            }
            r.uploaded = true;
            true
        } else {
            false
        }
    }

    pub fn lamp_revision(&self) -> u64 { self.lamp_revision }

    /// Only published fixtures can replace the fallback streetlight. Never
    /// suppress a lamp merely because its wire tile is queued for upload.
    pub fn lamp_heads<'a>(&'a self, cache: &'a Cache<PreparedTile>) -> impl Iterator<Item=[f64;3]> + Clone + 'a {
        self.rows.iter().filter(|r| r.uploaded).filter_map(move |r| {
            let ticket = r.home.value.ticket;
            let tile = cache.resident(ticket.tile)?;
            if tile.ticket != ticket { return None; }
            let receipt = r.ready.as_ref().or_else(|| tile.payload.as_ref()?.wires.as_ref().ok())?;
            Some(receipt.geometry.lamp_heads.iter().copied())
        }).flatten()
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parking_preserves_home_and_donor_without_requesting_a_tram_image() {
        let home = TileId(51, 58);
        let donor = TileId(51, 57);
        let mut cache = Cache::new(sop_world::streaming::Budget {
            tiles: 2, jobs: 2, cpu_bytes: 131072, gpu_bytes: 4096,
        }).unwrap();
        let parking = [parking_ground(home), parking_ground(donor)];
        cache.reconcile(parking).unwrap();
        let tickets = cache.requests();
        assert_eq!(tickets.len(), 2);
        for &ticket in &tickets {
            assert!(cache.finish(ticket, Ok(((), 128))));
        }
        for view in [None, Some(home), Some(donor), None] {
            let image = view.map(|tile| Demand {
                tile, priority: 1, required: true, cpu_required: false, gpu_requested: true,
            });
            assert!(cache.reconcile(parking.into_iter().chain(image)).unwrap().is_empty());
            for &ticket in &tickets {
                let r = cache.resident(ticket.tile).unwrap();
                assert_eq!(r.ticket, ticket);
                assert!(r.cpu_required() && r.payload.is_some());
                assert_eq!(r.gpu_requested(), Some(ticket.tile) == view);
            }
        }
    }
}
