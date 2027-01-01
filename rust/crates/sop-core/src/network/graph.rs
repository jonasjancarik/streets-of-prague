use super::*;
use crate::cpu_lease::CpuLease;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed},
    },
};
#[derive(Clone, Copy, Debug)]
pub struct GraphLimits {
    pub edges: usize,
    pub points: usize,
    pub bytes: usize,
    pub references: usize,
    pub batch_edges: usize,
    pub edge_points: usize,
    pub text_bytes: usize,
    pub candidates: usize,
}
impl Default for GraphLimits {
    fn default() -> Self {
        Self {
            edges: 250_000,
            points: 2_000_000,
            bytes: 256 * 1024 * 1024,
            references: 1_000_000,
            batch_edges: 65_536,
            edge_points: 16_384,
            text_bytes: 4096,
            candidates: 250_000,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct BudgetUsage {
    pub edges: usize,
    pub points: usize,
    pub bytes: usize,
    pub references: usize,
}
#[derive(Debug)]
struct Budget {
    limits: GraphLimits,
    // Optional real CPU credit above the normal graph allowance. The
    // budget outlives every published edge, worker and escaping route.
    extra: Option<Mutex<CpuLease>>,
    edges: AtomicUsize,
    points: AtomicUsize,
    bytes: AtomicUsize,
    references: AtomicUsize,
}
#[derive(Clone, Debug)]
pub struct GraphBudget(Arc<Budget>);
/// Opaque byte reservation on the same budget as graph edges and routes.
/// Ownership can move to a worker; dropping it returns the entire reservation.
#[derive(Debug)]
#[must_use]
pub struct GraphMemory {
    _lease: Lease,
}
impl GraphMemory{
    /// Optional worker scratch. Leave at least three quarters of the current
    /// free allowance to graph publication, routes and independent consumers.
    pub fn borrow_scratch(&self, ceiling: usize) -> Option<Self> {
        let budget = self._lease.budget();
        let spare = budget.limits().bytes.saturating_sub(budget.usage().bytes);
        let bytes = ceiling.min(spare / 4);
        if bytes == 0 { return None; }
        budget.reserve_memory(bytes).ok()
    }
    /// Grow an existing owner in place. The caller must separately fund
    /// any old buffers that coexist during reallocation. No shrink or
    /// owner exchange occurs, and a refusal leaves the lease untouched.
    pub fn grow_to(&mut self, bytes: usize) -> Result<(), NetworkError> {
        if bytes > self._lease.bytes {
            let mut delta = self._lease.budget.reserve_owned(0, bytes - self._lease.bytes)?;
            self._lease.bytes = bytes;
            delta.bytes = 0;
        }
        Ok(())
    }
    /// Actual bytes retained by this non-clone reservation; no credit is moved.
    pub fn bytes(&self)->usize{self._lease.bytes}
    /// Retain only a prepaid escaping byte payload; never acquires new credit.
    pub(crate) fn retain_bytes(&mut self,bytes:usize)->Result<(),NetworkError>{self._lease.retain_owned(0,bytes)}
}
impl GraphBudget {
    /// Identity of the existing shared graph reservation owner, not its usage.
    pub fn same_owner(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn limits(&self) -> GraphLimits {
        let mut limits = self.0.limits;
        limits.bytes += self.extra_bytes();
        limits
    }
    pub fn guaranteed_bytes(&self) -> usize {
        self.0.limits.bytes
    }
    pub fn extra_bytes(&self) -> usize {
        self.0.extra.as_ref().map_or(0, |m| m.lock().unwrap().bytes())
    }
    /// Lend only prepaid, same-ledger capacity. A refused loan refunds
    /// itself and cannot change the active budget.
    pub fn lend(&self, mut credit: CpuLease) -> Result<(), NetworkError> {
        let extra = self.0.extra.as_ref().ok_or(NetworkError::Limit("fixed graph budget"))?;
        let mut held = extra.lock().unwrap();
        let n = credit.bytes();
        self.0.limits.bytes.checked_add(held.bytes()).and_then(|b| b.checked_add(n))
            .ok_or(NetworkError::Limit("graph credit overflow"))?;
        credit.move_bytes_to(&mut held, n).map_err(|_| NetworkError::Limit("foreign graph credit"))
    }
    /// A concurrent acquisition above the base must hold this lock too.
    /// Releases and ordinary reservations below the base remain lock-free.
    pub fn trim_extra(&self, requested: usize) {
        let Some(extra) = &self.0.extra else { return };
        let mut held = extra.lock().unwrap();
        let live = self.0.bytes.load(Relaxed).saturating_sub(self.0.limits.bytes);
        let keep = requested.max(live);
        if keep < held.bytes() {
            held.shrink_to(keep).expect("only release unused graph credit");
        }
    }
    pub fn reserve_memory(&self, bytes: usize) -> Result<GraphMemory, NetworkError> {
        Ok(GraphMemory {
            _lease: self.reserve_owned(0, bytes)?,
        })
    }
    pub(crate) fn reserve_owned(&self, points: usize, bytes: usize) -> Result<Lease, NetworkError> {
        self.acquire(0, points, bytes, 0)
    }
    pub fn new(limits: GraphLimits) -> Self {
        Self::with_budget(limits, None)
    }
    /// Bind an elastic graph to its cache before any owner can escape.
    pub fn with_cpu_ledger(limits: GraphLimits, seed: CpuLease) -> Self {
        assert_eq!(seed.bytes(), 0, "graph ledger seed must not reserve memory");
        Self::with_budget(limits, Some(Mutex::new(seed)))
    }
    fn with_budget(limits: GraphLimits, extra: Option<Mutex<CpuLease>>) -> Self {
        Self(Arc::new(Budget {
            limits,
            extra,
            edges: AtomicUsize::new(0),
            points: AtomicUsize::new(0),
            bytes: AtomicUsize::new(0),
            references: AtomicUsize::new(0),
        }))
    }
    pub fn usage(&self) -> BudgetUsage {
        BudgetUsage {
            edges: self.0.edges.load(Relaxed),
            points: self.0.points.load(Relaxed),
            bytes: self.0.bytes.load(Relaxed),
            references: self.0.references.load(Relaxed),
        }
    }
    fn acquire(
        &self,
        edges: usize,
        points: usize,
        bytes: usize,
        references: usize,
    ) -> Result<Lease, NetworkError> {
        // Reservations are bounded even across graph owners sharing this budget.
        // A failed multi-counter acquisition returns every partial reservation.
        let pairs = [
            (&self.0.edges, edges, self.0.limits.edges, None),
            (&self.0.points, points, self.0.limits.points, None),
            (&self.0.bytes, bytes, self.0.limits.bytes, self.0.extra.as_ref()),
            (&self.0.references, references, self.0.limits.references, None),
        ];
        for (reserved, (counter, n, max, extra)) in pairs.into_iter().enumerate() {
            let claim = |limit| counter.try_update(Relaxed, Relaxed, |used| {
                used.checked_add(n).filter(|v| *v <= limit)
            }).is_ok();
            if claim(max) { continue; }
            if let Some(extra) = extra {
                let held = extra.lock().unwrap();
                if claim(max + held.bytes()) { continue; }
            }
            for (counter, n, _, _) in &pairs[..reserved] {
                counter.fetch_sub(*n, Relaxed);
            }
            return Err(NetworkError::Limit("retained graph budget"));
        }
        Ok(Lease {
            budget: self.clone(),
            edges,
            points,
            bytes,
            references,
        })
    }
}
#[derive(Debug)]
pub(crate) struct Lease {
    budget: GraphBudget,
    edges: usize,
    points: usize,
    bytes: usize,
    references: usize,
}
impl Lease {
    pub(crate) fn budget(&self)->&GraphBudget{&self.budget}
    pub(crate) fn owned_bytes(&self)->usize{self.bytes}
    /// Grow this same real owner before allocation. A failed atomic admission
    /// leaves every original counter/lease unchanged; the delta cannot escape.
    pub(crate) fn ensure_owned(&mut self,points:usize,bytes:usize)->Result<(),NetworkError>{
        let points=points.max(self.points);let bytes=bytes.max(self.bytes);
        let mut delta=self.budget.acquire(0,points-self.points,bytes-self.bytes,0)?;
        self.points=points;self.bytes=bytes;
        // Transfer these already-acquired counters into this lease exactly once.
        delta.points=0;delta.bytes=0;Ok(())
    }
    pub(crate) fn covers_owned(&self,points:usize,bytes:usize)->bool{points<=self.points&&bytes<=self.bytes}
    pub(crate) fn retain_owned(&mut self, points: usize, bytes: usize) -> Result<(), NetworkError> {
        if points > self.points || bytes > self.bytes {
            return Err(NetworkError::Limit("owned routing output"));
        }
        self.budget
            .0
            .points
            .fetch_sub(self.points - points, Relaxed);
        self.budget.0.bytes.fetch_sub(self.bytes - bytes, Relaxed);
        self.points = points;
        self.bytes = bytes;
        Ok(())
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        let b = &self.budget.0;
        b.edges.fetch_sub(self.edges, Relaxed);
        b.points.fetch_sub(self.points, Relaxed);
        b.bytes.fetch_sub(self.bytes, Relaxed);
        b.references.fetch_sub(self.references, Relaxed);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct EdgeSerial(pub u64);
#[derive(Debug)]
pub struct DriveEdge {
    raw: RawStreetEdge,
    path: Polyline,
    lane_offset: f64,
    middle: f64,
    lane_levels: Option<Vec<(f64, i32)>>,
    speed: f64,
    n: EdgeSerial,
    refs: AtomicU32,
    starts_on_rails: AtomicBool,
    turnaround_on_rails: AtomicBool,
    twin: AtomicU64,
    twin_ref: Mutex<Weak<DriveEdge>>,
    owner: Arc<()>,
    _lease: Lease,
}
impl DriveEdge {
    // A busway can share the tram reservation even when the map draws
    // separate lanes for general traffic right beside it.
    pub(crate) fn allows_ordinary(&self, bus: bool) -> bool {
        bus || self.raw.hw != "busway"
    }

    fn set_twin(&self, edge: Option<&Arc<Self>>) {
        self.twin.store(edge.map_or(0, |e| e.n.0), Relaxed);
        *self.twin_ref.lock().expect("graph twin mutation") =
            edge.map_or_else(Weak::new, Arc::downgrade);
    }
    pub fn raw(&self) -> &RawStreetEdge {
        &self.raw
    }
    pub fn path(&self) -> &Polyline {
        &self.path
    }
    pub fn middle(&self)->f64{self.middle}
    pub fn twin_edge(&self)->Option<Arc<Self>>{
        self.twin_ref.lock().expect("graph twin query").upgrade()
    }
    // The last lane can end short of the track while the turning loop
    // reaches it. Keep this separate from a lane shared with a tram.
    // Through traffic on either lane is still legal.
    fn rail_turnaround(&self, ground: &impl crate::play::Ground) -> bool {
        let Some(incoming) = self.twin_edge() else {
            return false;
        };
        let r = incoming.raw();
        if r.oneway
            || r.bridge
            || r.tunnel
            || r.level.unwrap_or(0) != 0
            || r.levels.is_some()
            || r.deck.is_some()
        {
            return false;
        }
        let (end, start) = junction_stations(&incoming, self, false, 0.);
        let a = incoming.path().at(end);
        let b = self.path().at(start);
        if turn_of(a.ang, b.ang).abs() <= SHARP {
            return false;
        }

        // Sample the generated loop. Its tangent can be parallel to
        // either rail, so check both axes at every vertex.
        let mut points = [[0.; 2]; JUNCTION_POINTS];
        junction_samples(a, b, &mut points).iter().any(|&[x, y]| {
            ground.crossing_rail(x, y, 0, [1., 0.]) || ground.crossing_rail(x, y, 0, [0., 1.])
        })
    }

    fn unsafe_return(&self) -> bool {
        self.starts_on_rails.load(Relaxed) || self.turnaround_on_rails.load(Relaxed)
    }

    /// The start of the opposing lane is at our exit. Use the same
    /// double sample on the loaded map as the rail U-turn check.
    pub(crate) fn opposing_track_at_exit(&self) -> bool {
        !self.raw.oneway && self.twin_edge().is_some_and(|e| e.starts_on_rails.load(Relaxed))
    }
    pub fn two_way(&self)->bool{!self.raw.oneway && self.twin_edge().is_some_and(|t|!t.raw.oneway)}
    pub fn lane_offset(&self) -> f64 {
        self.lane_offset
    }
    pub fn lane_levels(&self) -> Option<&[(f64, i32)]> {
        self.lane_levels.as_deref()
    }
    pub fn speed(&self) -> f64 {
        self.speed
    }
    pub fn serial(&self) -> EdgeSerial {
        self.n
    }
    pub fn refs(&self) -> u32 {
        self.refs.load(Relaxed)
    }
    pub fn twin(&self) -> Option<EdgeSerial> {
        match self.twin.load(Relaxed) {
            0 => None,
            n => Some(EdgeSerial(n)),
        }
    }
}
#[derive(Debug)]
pub struct WalkEdge {
    pub(crate) busy: std::sync::OnceLock<f64>,
    raw: RawStreetEdge,
    path: Polyline,
    side: f64,
    n: EdgeSerial,
    refs: AtomicU32,
    owner: Arc<()>,
    _lease: Lease,
}
impl WalkEdge {
    pub fn raw(&self) -> &RawStreetEdge {
        &self.raw
    }
    pub fn path(&self) -> &Polyline {
        &self.path
    }
    pub fn side(&self) -> f64 {
        self.side
    }
    pub fn serial(&self) -> EdgeSerial {
        self.n
    }
    pub fn refs(&self) -> u32 {
        self.refs.load(Relaxed)
    }
}
#[derive(Debug)]
#[must_use = "retain the receipt and release it through its owning graph"]
pub struct DriveBatch {
    owner: Arc<()>,
    edges: Vec<Arc<DriveEdge>>,
    _lease: Lease,
}
impl DriveBatch {
    pub fn edges(&self) -> &[Arc<DriveEdge>] {
        &self.edges
    }
    // The road graph may come from navigation metadata before the actual
    // tracks load. Remember only positive evidence from the matching map.
    // Two samples along the lane exclude a single transverse crossing.
    pub fn record_shared_lanes(&self, ground: &impl crate::play::Ground) {
        for edge in &self.edges {
            let r = edge.raw();
            if r.oneway || r.bridge || r.tunnel || r.level.unwrap_or(0) != 0
                || r.levels.is_some() || r.deck.is_some() || edge.path.length() < 6.
                || edge.starts_on_rails.load(Relaxed)
            {
                continue;
            }
            if [1., 5.].into_iter().all(|d| {
                let p = edge.path.at(d);
                let (s, c) = p.ang.sin_cos();
                ground.crossing_rail(p.x, p.y, 0, [-s, c])
                    && !ground.crossing_rail(p.x, p.y, 0, [c, s])
            }) {
                edge.starts_on_rails.store(true, Relaxed);
            } else if !edge.turnaround_on_rails.load(Relaxed) && edge.rail_turnaround(ground) {
                edge.turnaround_on_rails.store(true, Relaxed);
            }
        }
    }
    /// Conservative owned receipt/edge charge, including repeated references.
    /// Edge leases remain charged until their actual final Arc is dropped.
    pub fn retained_bytes_bound(&self) -> Result<usize, NetworkError> {
        self.edges.iter().try_fold(self._lease.bytes, |n, e| {
            n.checked_add(e._lease.bytes)
                .ok_or(NetworkError::Limit("batch retained bytes"))
        })
    }
}
#[derive(Debug)]
#[must_use = "retain the receipt and release it through its owning graph"]
pub struct WalkBatch {
    owner: Arc<()>,
    edges: Vec<Arc<WalkEdge>>,
    fresh: Vec<Arc<WalkEdge>>,
    _lease: Lease,
}
impl WalkBatch {
    pub fn edges(&self) -> &[Arc<WalkEdge>] {
        &self.edges
    }
    pub fn fresh(&self) -> &[Arc<WalkEdge>] {
        &self.fresh
    }
}
#[derive(Debug)]
pub struct ReleaseError<B> {
    pub batch: B,
}
fn text_cost(e: &RawStreetEdge) -> usize {
    e.id.capacity()
        + e.u.capacity()
        + e.v.capacity()
        + e.hw.capacity()
        + e.name.as_ref().map_or(0, String::capacity)
        + e.surface.as_ref().map_or(0, String::capacity)
}
fn walk_edge_bytes(e:&RawStreetEdge)->Result<usize,NetworkError>{
    edge_bytes(e)?.checked_add(std::mem::size_of::<std::sync::OnceLock<f64>>())
        .ok_or(NetworkError::Limit("walk edge density bytes"))
}
fn edge_bytes(e: &RawStreetEdge) -> Result<usize, NetworkError> {
    let fixed = 1024_usize
        .checked_add(
            text_cost(e)
                .checked_mul(3)
                .ok_or(NetworkError::Limit("edge bytes"))?,
        )
        .ok_or(NetworkError::Limit("edge bytes"))?;
    fixed
        .checked_add(
            e.pts
                .capacity()
                .checked_mul(16)
                .ok_or(NetworkError::Limit("edge bytes"))?,
        )
        // Path points plus both geometrically growing scalar arrays; 64 bytes
        // per input point bounds their capacity, not just their current lengths.
        .and_then(|v| v.checked_add(e.source_lane.as_ref().map_or(e.pts.len(),|l|l.path.len()).checked_mul(64)?))
        .and_then(|v|v.checked_add(e.source_lane.as_ref().map_or(0,|l|l.bytes())))
        .and_then(|v| {
            v.checked_add(
                e.levels
                    .as_ref()
                    .map_or(0, |l| l.capacity())
                    .checked_mul(32)?,
            )
        })
        .and_then(|v| {
            v.checked_add(
                e.deck
                    .as_ref()
                    .map_or(0, |l| l.capacity())
                    .checked_mul(32)?,
            )
        })
        .ok_or(NetworkError::Limit("edge bytes"))
}
/// The graphs' own whole-batch admission (`add_batch` refuses the entire list
/// on Err), without mutating or allocating, for readers of a tile's street
/// receipt that hold no graph.
pub fn admit_batch(list: &[RawStreetEdge], limits: GraphLimits) -> Result<(), NetworkError> {
    validate(list, limits, false)
}
fn validate(list: &[RawStreetEdge], l: GraphLimits, walking:bool) -> Result<(), NetworkError> {
    if list.len() > l.batch_edges {
        return Err(NetworkError::Limit("batch edges"));
    }
    let mut points = 0_usize;
    let mut bytes = 0_usize;
    for e in list {
        if e.id.is_empty()
            || e.u.is_empty()
            || e.v.is_empty()
            || e.hw.is_empty()
            || !e.width.is_finite()
            || e.width <= 0.
        {
            return Err(NetworkError::Invalid("edge identity/width"));
        }
        if e.split.is_some_and(|p|p.iter().any(|v|!v.is_finite() || *v<0. || v.fract()!=0.))
            || e.source_lane.as_ref().is_some_and(|p|walking || !p.valid(l.edge_points)) {
            return Err(NetworkError::Invalid("survey lane"));
        }
        if e.pts.len() < 2 {
            return Err(NetworkError::Invalid("edge points"));
        }
        if e.pts.len() > l.edge_points {
            return Err(NetworkError::Limit("edge points"));
        }
        for s in [&e.id, &e.u, &e.v, &e.hw]
            .into_iter()
            .chain(e.name.iter())
            .chain(e.surface.iter())
        {
            if s.len() > l.text_bytes {
                return Err(NetworkError::Limit("edge text"));
            }
        }
        if e.pts.iter().flatten().any(|v| !v.is_finite())
            || e.lanes.is_some_and(|v| !v.is_finite() || v < 0.)
            || e.maxspeed.is_some_and(|v| !v.is_finite() || v < 0.)
            || e.kerb
                .is_some_and(|k| k.into_iter().flatten().any(|v| !v.is_finite() || v < 0.))
        {
            return Err(NetworkError::Invalid("edge numbers"));
        }
        if let Some(spans) = &e.levels {
            if spans.len() > l.edge_points {
                return Err(NetworkError::Limit("level spans"));
            }
            if spans.iter().any(|(s, _)| !s.is_finite() || *s < 0.)
                || spans.windows(2).any(|s| s[0].0 > s[1].0)
            {
                return Err(NetworkError::Invalid("level spans"));
            }
        }
        if let Some(deck) = &e.deck {
            if deck.len() > l.edge_points {
                return Err(NetworkError::Limit("deck points"));
            }
            if deck.iter().flatten().any(|v| !v.is_finite()) {
                return Err(NetworkError::Invalid("deck points"));
            }
        }
        points = points
            .checked_add(e.pts.len()+e.source_lane.as_ref().map_or(0,|p|p.points()))
            .ok_or(NetworkError::Limit("batch points"))?;
        bytes = bytes
            .checked_add(if walking {walk_edge_bytes(e)?}else{edge_bytes(e)?})
            .ok_or(NetworkError::Limit("batch bytes"))?;
        if points > l.points || bytes > l.bytes {
            return Err(NetworkError::Limit("batch preparation"));
        }
    }
    Ok(())
}
fn serial(count: u64, add: usize) -> Result<u64, NetworkError> {
    count
        .checked_add(add as u64)
        .filter(|n| *n <= 9_007_199_254_740_991)
        .ok_or(NetworkError::Limit("source edge counter"))
}
#[derive(Debug)]
pub struct DriveGraph {
    budget: GraphBudget,
    owner: Arc<()>,
    by_id: HashMap<String, Arc<DriveEdge>>,
    out: HashMap<String, Vec<Arc<DriveEdge>>>,
    edges: Vec<Arc<DriveEdge>>,
    count: u64,
}
/// Shared graph-owner proof; contains no graph/World clone.
#[derive(Clone, Debug)]
pub struct DriveGraphIdentity(Arc<()>);
impl DriveGraphIdentity{pub fn same_graph(&self,other:&Self)->bool{Arc::ptr_eq(&self.0,&other.0)}}
impl Default for DriveGraph {
    fn default() -> Self {
        Self::with_budget(GraphBudget::new(GraphLimits::default()))
    }
}
impl DriveGraph {
    pub fn identity(&self) -> DriveGraphIdentity {
        DriveGraphIdentity(self.owner.clone())
    }
    pub fn owns_identity(&self, identity: &DriveGraphIdentity) -> bool {
        Arc::ptr_eq(&self.owner, &identity.0)
    }
    pub fn owns_batch(&self, batch: &DriveBatch) -> bool {
        Arc::ptr_eq(&self.owner, &batch.owner)
    }
    pub fn owns_edge(&self, e: &DriveEdge) -> bool {
        Arc::ptr_eq(&self.owner, &e.owner)
    }
    pub fn with_budget(budget: GraphBudget) -> Self {
        Self {
            budget,
            owner: Arc::new(()),
            by_id: HashMap::new(),
            out: HashMap::new(),
            edges: vec![],
            count: 0,
        }
    }
    pub fn budget(&self) -> &GraphBudget {
        &self.budget
    }
    pub fn count(&self) -> u64 {
        self.count
    }
    pub fn edges(&self) -> &[Arc<DriveEdge>] {
        &self.edges
    }
    pub fn get(&self, id: &str) -> Option<&Arc<DriveEdge>> {
        self.by_id.get(id)
    }
    pub fn outgoing(&self, node: &str) -> &[Arc<DriveEdge>] {
        self.out.get(node).map_or(&[], Vec::as_slice)
    }
    pub fn add_batch(&mut self, mut list: Vec<RawStreetEdge>) -> Result<DriveBatch, NetworkError> {
        validate(&list, self.budget.0.limits, false)?;
        for e in &mut list {
            lanes::check_junction_middle(e);
        }
        let receipt = self.budget.acquire(
            0,
            0,
            list.len()
                .checked_mul(16)
                .ok_or(NetworkError::Limit("receipt"))?,
            list.len(),
        )?;
        let mut pending = HashMap::<String, Arc<DriveEdge>>::new();
        let mut fresh = Vec::new();
        let mut edges = Vec::with_capacity(list.len());
        let mut increments = HashMap::<EdgeSerial, u32>::new();
        // Source pairs a fresh direction with the first reverse edge. Compute
        // offsets before creating arcs so published paths never need mutation.
        let _scratch=self.budget.reserve_memory(list.len()*128)?;
        let middles={
            let mut first=HashMap::with_capacity(list.len());
            for e in &list {first.entry((e.u.as_str(),e.v.as_str())).or_insert(e);}
            list.iter().map(|e|{
                let own=kerb_middle(e);
                if e.oneway || e.source_lane.is_some(){return own;}
                if let Some(t)=self.outgoing(&e.v).iter().find(|f|f.raw.v==e.u) {
                    return if t.raw.oneway{own}else{-t.middle};
                }
                first.get(&(e.v.as_str(),e.u.as_str())).filter(|t|!t.oneway).map_or(own,|t|(own-kerb_middle(t))/2.)
            }).collect::<Vec<_>>()
        };
        for (raw,middle) in list.into_iter().zip(middles) {
            let e = if let Some(e) = self.by_id.get(&raw.id).or_else(|| pending.get(&raw.id)) {
                e.clone()
            } else {
                let n = EdgeSerial(serial(self.count, fresh.len() + 1)?);
                let off = offset_with_middle(&raw,middle);
                let path = Polyline::new(raw.source_lane.as_ref().map_or_else(||offset_line(&raw.pts,off),|l|l.path.clone()))?;
                let levels = raw
                    .levels
                    .as_ref()
                    .filter(|s| !s.is_empty())
                    .and_then(|_| lane_levels(&raw, &path));
                let speed = drive_speed(&raw);
                let lease = self.budget.acquire(
                    1,
                    raw.pts.len().checked_add(path.pts().len()+raw.source_lane.as_ref().map_or(0,|l|l.points()))
                        .ok_or(NetworkError::Limit("edge points"))?,
                    edge_bytes(&raw)?,
                    0,
                )?;
                let e = Arc::new(DriveEdge {
                    raw,
                    path,
                    lane_offset: off,
                    middle,
                    lane_levels: levels,
                    speed,
                    n,
                    refs: AtomicU32::new(0),
                    starts_on_rails: AtomicBool::new(false),
                    turnaround_on_rails: AtomicBool::new(false),
                    twin: AtomicU64::new(0),
                    twin_ref: Mutex::new(Weak::new()),
                    owner: self.owner.clone(),
                    _lease: lease,
                });
                pending.insert(e.raw.id.clone(), e.clone());
                fresh.push(e.clone());
                e
            };
            let inc = increments.entry(e.n).or_default();
            *inc = inc
                .checked_add(1)
                .filter(|n| e.refs().checked_add(*n).is_some())
                .ok_or(NetworkError::Limit("edge references"))?;
            edges.push(e);
        }
        for e in &fresh {
            self.by_id.insert(e.raw.id.clone(), e.clone());
            self.edges.push(e.clone());
            self.out.entry(e.raw.u.clone()).or_default().push(e.clone());
            if let Some(t) = self.outgoing(&e.raw.v).iter().find(|f| f.raw.v == e.raw.u) {
                e.set_twin(Some(t));
                if t.twin().is_none() {
                    t.set_twin(Some(e));
                }
            }
        }
        for e in &edges {
            e.refs.fetch_add(1, Relaxed);
        }
        self.count += fresh.len() as u64;
        Ok(DriveBatch {
            owner: self.owner.clone(),
            edges,
            _lease: receipt,
        })
    }
    /// A receipt can leave local topology only after every external actor,
    /// Way and learned Network snapshot has released its real edge Arc.
    /// The three internal Arcs are by_id, outgoing and insertion-order edges;
    /// refs counts every occurrence in every currently owned batch.
    pub fn batch_unborrowed(&self, batch: &DriveBatch) -> bool {
        Arc::ptr_eq(&self.owner, &batch.owner) && batch.edges.iter().all(|edge| {
            self.by_id.get(&edge.raw.id).is_some_and(|e| Arc::ptr_eq(e, edge))
                && Arc::strong_count(edge) == edge.refs() as usize + 3
        })
    }
    pub fn release(
        &mut self,
        batch: DriveBatch,
    ) -> Result<Vec<Arc<DriveEdge>>, ReleaseError<DriveBatch>> {
        if !Arc::ptr_eq(&self.owner, &batch.owner) {
            return Err(ReleaseError { batch });
        }
        let mut gone = Vec::new();
        for e in &batch.edges {
            if !self.by_id.get(&e.raw.id).is_some_and(|v| Arc::ptr_eq(v, e))
                || e.refs.fetch_sub(1, Relaxed) > 1
            {
                continue;
            }
            self.by_id.remove(&e.raw.id);
            if let Some(out) = self.out.get_mut(&e.raw.u) {
                out.retain(|f| !Arc::ptr_eq(f, e));
                if out.is_empty() {
                    self.out.remove(&e.raw.u);
                }
            }
            let twin = e.twin_ref.lock().expect("graph twin mutation").upgrade();
            if let Some(t) = twin
                && t.twin() == Some(e.n)
            {
                let next = self.outgoing(&t.raw.v).iter().find(|f| f.raw.v == t.raw.u);
                t.set_twin(next);
            }
            gone.push(e.clone());
        }
        let removed: HashSet<_> = gone.iter().map(|e| e.n).collect();
        self.edges.retain(|e| !removed.contains(&e.n));
        Ok(gone)
    }
    // At Václavské náměstí and Jindřišská the tracks continue beyond
    // the last exit for general traffic. A side street can also end
    // just short of the rails. Look through forced continuations from
    // the last real choice, within the ordinary route horizon.
    // Check live exits as another tile may open the road.
    pub(crate) fn turns_on_rails(&self, e: &DriveEdge) -> bool {
        let mut lane = e;
        for _ in 0..4 {
            let exits = self.outgoing(&lane.raw.v);
            let Some(twin) = lane.twin() else { return false };
            if let [back] = exits {
                return back.n == twin && back.unsafe_return();
            }
            if exits.len() > self.budget.0.limits.candidates {
                return false;
            }
            let mut onward = exits.iter().filter(|f| f.n != twin && f.allows_ordinary(false));
            let Some(next) = onward.next() else {
                return exits.iter().any(|f| f.n == twin && f.unsafe_return());
            };
            if onward.next().is_some() {
                return false;
            }
            lane = next;
        }
        false
    }

    pub fn next_edge(
        &self,
        e: &DriveEdge,
        random: f64,
        main: bool,
        lean: bool,
    ) -> Result<Option<Arc<DriveEdge>>, NetworkError> {
        self.next_after(None, e, random, main, lean, 0.)
    }

    pub(crate) fn next_after(
        &self,
        previous: Option<&DriveEdge>,
        e: &DriveEdge,
        random: f64,
        main: bool,
        lean: bool,
        radius: f64,
    ) -> Result<Option<Arc<DriveEdge>>, NetworkError> {
        if !Arc::ptr_eq(&self.owner, &e.owner) {
            return Err(NetworkError::Invalid("foreign graph edge"));
        }
        if !random.is_finite() || !(0. ..1.).contains(&random) {
            return Err(NetworkError::Invalid("random sample"));
        }
        let all = self.outgoing(&e.raw.v);
        if all.len() > self.budget.0.limits.candidates {
            return Err(NetworkError::Limit("next edge candidates"));
        }
        // Source nextEdge removes avoidable hairpins before applying bus
        // road preference. Retain the original order and single random draw.
        let twin = e.twin();
        // Weighted ambient routes use lean, buses use main. Explicit
        // services and emergency routing retain the complete graph.
        let allowed = |f: &DriveEdge| !lean || f.allows_ordinary(main);
        let onward = |f: &DriveEdge| Some(f.n) != twin && allowed(f);
        let forward = all.iter().filter(|f| onward(f)).take(2).count();
        let end = (forward > 1).then(|| e.path().at(e.path().length()).ang);
        let wide = |f: &DriveEdge| end.is_some_and(|a| {
            if turn_of(a, f.path().at(0.).ang).abs() > 2.6 {
                return false;
            }
            if lean && !main && folds_back(e, f) {
                return false;
            }
            if lean && !main && e.raw.oneway && f.raw.oneway
                && e.raw.name.is_some() && e.raw.name == f.raw.name
            {
                return !turning_loop(e, f);
            }
            true
        });
        let avoid = forward > 1 && all.iter().any(|f| onward(f) && wide(f));
        let candidate = |f: &DriveEdge| onward(f) && (!avoid || wide(f));
        let prefer = main && all.iter().any(|f| candidate(f) && main_road(&f.raw.hw));
        let eligible = |f: &&Arc<DriveEdge>| {
            if forward == 0 { allowed(f) } else { candidate(f) && (!prefer || main_road(&f.raw.hw)) }
        };
        if !lean {
            let count = all.iter().filter(eligible).count();
            return Ok(all
                .iter()
                .filter(eligible)
                .nth((random * count as f64).floor() as usize)
                .cloned());
        }
        // The three short arms of a single junction can form a loop.
        // At Spojovací this sends ordinary cars back across the same
        // double track into the path of the departing tram. Prefer an
        // exit only among the choices already allowed above. Keep the
        // same random draw and let a sole continuation close the loop.
        let back = previous.filter(|p| !main && p.path.length() < 12. && e.path.length() < 12.);
        let loop_back = |f: &DriveEdge| {
            back.is_some_and(|p| f.raw.v == p.raw.u && f.path.length() < 12.)
                || (!main && !f.raw.oneway && self.turns_on_rails(f))
        };
        let exit = !main && forward > 1 && all.iter().filter(eligible).any(|f| !loop_back(f));
        // Keep the original draw when the car can turn. For an acute
        // junction where it cannot, apply that same draw to the remaining
        // legal exits. A sole exit or an assigned route stays available.
        let fits = |f: &DriveEdge| {
            turn_radius(e, f, TurnRoom::WithApproaches).is_none_or(|r| r >= radius)
        };
        let choose = |check_radius: bool| {
            let weighted = |f: &&Arc<DriveEdge>| {
                eligible(f) && (!exit || !loop_back(f)) && (!check_radius || fits(f))
            };
            let total: f64 = all.iter().filter(weighted)
                .map(|f| road_weight(&f.raw.hw).sqrt()).sum();
            let mut x = random * total;
            let mut last = None;
            for f in all.iter().filter(weighted) {
                last = Some(f);
                x -= road_weight(&f.raw.hw).sqrt();
                if x < 0. { break; }
            }
            last
        };
        let first = choose(false);
        if radius > 0. && forward > 1 && first.is_some_and(|f| !fits(f)) {
            return Ok(choose(true).or(first).cloned());
        }
        Ok(first.cloned())
    }
}
/// Small shared owner pin; the capturing receipt charges this value/header.
#[derive(Clone, Debug)]
pub struct WalkGraphIdentity(Arc<()>);
#[derive(Debug)]
pub struct WalkGraph {
    budget: GraphBudget,
    owner: Arc<()>,
    by_id: HashMap<String, Arc<WalkEdge>>,
    adj: HashMap<String, Vec<(Arc<WalkEdge>, bool)>>,
    edges: Vec<Arc<WalkEdge>>,
    count: u64,
}
impl Default for WalkGraph {
    fn default() -> Self {
        Self::with_budget(GraphBudget::new(GraphLimits::default()))
    }
}
pub fn no_strolling(hw: &str) -> bool {
    matches!(
        hw,
        "trunk" | "trunk_link" | "primary" | "primary_link" | "motorway" | "motorway_link"
    )
}
impl WalkGraph {
    pub fn identity(&self) -> WalkGraphIdentity {
        WalkGraphIdentity(self.owner.clone())
    }
    pub fn owns_identity(&self, identity: &WalkGraphIdentity) -> bool {
        Arc::ptr_eq(&self.owner, &identity.0)
    }
    pub fn owns_edge(&self, e: &WalkEdge) -> bool {
        Arc::ptr_eq(&self.owner, &e.owner)
    }
    pub fn with_budget(budget: GraphBudget) -> Self {
        Self {
            budget,
            owner: Arc::new(()),
            by_id: HashMap::new(),
            adj: HashMap::new(),
            edges: vec![],
            count: 0,
        }
    }
    pub fn budget(&self) -> &GraphBudget {
        &self.budget
    }
    pub fn count(&self) -> u64 {
        self.count
    }
    pub fn edges(&self) -> &[Arc<WalkEdge>] {
        &self.edges
    }
    pub fn get(&self, id: &str) -> Option<&Arc<WalkEdge>> {
        self.by_id.get(id)
    }
    pub fn adjacent(&self, node: &str) -> &[(Arc<WalkEdge>, bool)] {
        self.adj.get(node).map_or(&[], Vec::as_slice)
    }
    pub fn add_batch(&mut self, list: Vec<RawStreetEdge>) -> Result<WalkBatch, NetworkError> {
        validate(&list, self.budget.0.limits, true)?;
        let list: Vec<_> = list.into_iter().filter(|e| !no_strolling(&e.hw)).collect();
        let receipt = self.budget.acquire(
            0,
            0,
            list.len()
                .checked_mul(64)
                .ok_or(NetworkError::Limit("receipt"))?,
            list.len(),
        )?;
        let mut pending = HashMap::<String, Arc<WalkEdge>>::new();
        let mut fresh = Vec::new();
        let mut edges = Vec::with_capacity(list.len());
        let mut increments = HashMap::<EdgeSerial, u32>::new();
        for raw in list {
            let e = if let Some(e) = self.by_id.get(&raw.id).or_else(|| pending.get(&raw.id)) {
                e.clone()
            } else {
                let n = EdgeSerial(serial(self.count, fresh.len() + 1)?);
                let path = Polyline::new(raw.pts.clone())?;
                let side = if matches!(
                    raw.hw.as_str(),
                    "residential"
                        | "tertiary"
                        | "secondary"
                        | "primary"
                        | "service"
                        | "unclassified"
                        | "living_street"
                        | "busway"
                ) {
                    (raw.width / 2. - 0.9).max(0.)
                } else {
                    0.
                };
                let lease = self.budget.acquire(
                    1,
                    raw.pts
                        .len()
                        .checked_mul(2)
                        .ok_or(NetworkError::Limit("edge points"))?,
                    walk_edge_bytes(&raw)?,
                    0,
                )?;
                let e = Arc::new(WalkEdge {
                    busy: std::sync::OnceLock::new(),
                    raw,
                    path,
                    side,
                    n,
                    refs: AtomicU32::new(0),
                    owner: self.owner.clone(),
                    _lease: lease,
                });
                pending.insert(e.raw.id.clone(), e.clone());
                fresh.push(e.clone());
                e
            };
            let inc = increments.entry(e.n).or_default();
            *inc = inc
                .checked_add(1)
                .filter(|n| e.refs().checked_add(*n).is_some())
                .ok_or(NetworkError::Limit("edge references"))?;
            edges.push(e);
        }
        for e in &fresh {
            self.by_id.insert(e.raw.id.clone(), e.clone());
            self.edges.push(e.clone());
            self.adj
                .entry(e.raw.u.clone())
                .or_default()
                .push((e.clone(), true));
            self.adj
                .entry(e.raw.v.clone())
                .or_default()
                .push((e.clone(), false));
        }
        for e in &edges {
            e.refs.fetch_add(1, Relaxed);
        }
        self.count += fresh.len() as u64;
        Ok(WalkBatch {
            owner: self.owner.clone(),
            edges,
            fresh,
            _lease: receipt,
        })
    }
    /// Same retirement proof for walking edges. The caller supplies all live
    /// receipts of this graph so the original fresh-occurrence Arcs are counted
    /// exactly; missing/foreign receipts can only prevent retirement.
    pub fn batch_unborrowed<'a>(&self, batch: &WalkBatch, receipts: impl Clone + Iterator<Item=&'a WalkBatch>) -> bool {
        Arc::ptr_eq(&self.owner, &batch.owner) && batch.edges.iter().all(|edge| {
            if !self.by_id.get(&edge.raw.id).is_some_and(|e| Arc::ptr_eq(e, edge)) { return false; }
            let mut occurrences=0usize;
            let mut fresh=0usize;
            for receipt in receipts.clone() {
                if !Arc::ptr_eq(&self.owner, &receipt.owner) { return false; }
                occurrences += receipt.edges.iter().filter(|e| Arc::ptr_eq(e, edge)).count();
                fresh += receipt.fresh.iter().filter(|e| Arc::ptr_eq(e, edge)).count();
            }
            // by_id + insertion order + the two endpoint adjacency entries.
            occurrences == edge.refs() as usize && Arc::strong_count(edge) == occurrences + fresh + 4
        })
    }
    pub fn release(
        &mut self,
        batch: WalkBatch,
    ) -> Result<Vec<Arc<WalkEdge>>, ReleaseError<WalkBatch>> {
        if !Arc::ptr_eq(&self.owner, &batch.owner) {
            return Err(ReleaseError { batch });
        }
        let mut gone = Vec::new();
        for e in &batch.edges {
            if !self.by_id.get(&e.raw.id).is_some_and(|v| Arc::ptr_eq(v, e))
                || e.refs.fetch_sub(1, Relaxed) > 1
            {
                continue;
            }
            self.by_id.remove(&e.raw.id);
            for node in [&e.raw.u, &e.raw.v] {
                if let Some(adj) = self.adj.get_mut(node) {
                    adj.retain(|(f, _)| !Arc::ptr_eq(e, f));
                    if adj.is_empty() {
                        self.adj.remove(node);
                    }
                }
            }
            gone.push(e.clone());
        }
        let removed: HashSet<_> = gone.iter().map(|e| e.n).collect();
        self.edges.retain(|e| !removed.contains(&e.n));
        Ok(gone)
    }
    pub fn nearest(
        &self,
        candidates: &[Arc<WalkEdge>],
        p: Point,
        level: Option<i32>,
        radius: f64,
        mut access: impl FnMut(Point, Point, i32) -> bool,
    ) -> Result<Option<(Arc<WalkEdge>, Projection)>, NetworkError> {
        if candidates.len() > self.budget.0.limits.candidates {
            return Err(NetworkError::Limit("nearest candidates"));
        }
        if !radius.is_finite() || radius <= 0. || p.iter().any(|v| !v.is_finite()) {
            return Err(NetworkError::Invalid("nearest query"));
        }
        let mut seen = HashSet::new();
        let mut best: Option<(Arc<WalkEdge>, Projection)> = None;
        for e in candidates {
            if !Arc::ptr_eq(&self.owner, &e.owner) {
                return Err(NetworkError::Invalid("foreign graph edge"));
            }
            if !seen.insert(e.n) || e.path.length < 0.01 {
                continue;
            }
            let hit = project(&e.path, p[0], p[1], 0., e.path.length);
            if let Some(level) = level {
                let mut edge_level = e.raw.level;
                if let Some(spans) = &e.raw.levels {
                    for &(start, span) in spans {
                        if start > hit.s {
                            break;
                        }
                        edge_level = Some(span);
                    }
                }
                if edge_level.map_or_else(
                    || {
                        level.signum()
                            != if e.raw.bridge {
                                1
                            } else if e.raw.tunnel {
                                -1
                            } else {
                                0
                            }
                    },
                    |l| l != level,
                ) {
                    continue;
                }
            }
            if hit.d >= radius || best.as_ref().is_some_and(|(_, b)| hit.d >= b.d) {
                continue;
            }
            let q = e.path.at(hit.s);
            if access(p, [q.x, q.y], level.unwrap_or(0)) {
                best = Some((e.clone(), hit));
            }
        }
        Ok(best)
    }
}
impl DriveGraph {
    pub fn start_on(
        &self,
        candidates: &[Arc<DriveEdge>],
        p: Point,
        h: f64,
    ) -> Result<Option<(Arc<DriveEdge>, Projection)>, NetworkError> {
        if candidates.len() > self.budget.0.limits.candidates {
            return Err(NetworkError::Limit("start candidates"));
        }
        if !h.is_finite() || p.iter().any(|v| !v.is_finite()) {
            return Err(NetworkError::Invalid("start query"));
        }
        let mut best = None;
        let mut score = f64::INFINITY;
        for e in candidates {
            if !Arc::ptr_eq(&self.owner, &e.owner) {
                return Err(NetworkError::Invalid("foreign graph edge"));
            }
            let hit = project(&e.path, p[0], p[1], 0., e.path.length);
            if hit.d > 25. {
                continue;
            }
            let s = hit.d + turn_of(h, hit.ang).abs() * 6.;
            if s < score {
                score = s;
                best = Some((e.clone(), hit));
            }
        }
        Ok(best)
    }
}

#[cfg(test)]
mod local_receipt_tests {
    use super::*;
    fn raw()->RawStreetEdge{serde_json::from_str(r#"{"id":"a","u":"u","v":"v","hw":"residential","pts":[[0,0],[12,0]],"width":6}"#).unwrap()}
    #[test]
    fn only_a_forced_turnaround_fouling_the_track_closes_the_approach() {
        struct Rail(f64);
        impl crate::play::Ground for Rail {
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
            fn crossing_rail(&self, x: f64, _: f64, level: i32, along: Point) -> bool {
                level == 0 && (x - self.0).abs() <= 1.65 && along[0].abs() > 0.5
            }
        }
        let edge = |from: i32, to: i32| {
            serde_json::from_value::<RawStreetEdge>(serde_json::json!({
                "id":format!("{from}>{to}"), "u":from.to_string(), "v":to.to_string(),
                "hw":"residential", "lanes":2, "width":6., "pts":[[from * 30, 0], [to * 30, 0]]
            }))
            .unwrap()
        };
        let mut graph = DriveGraph::default();
        let roads = graph
            .add_batch(vec![edge(0, 1), edge(1, 0), edge(1, 2), edge(2, 1)])
            .unwrap();
        let first = &roads.edges()[0];
        let last = &roads.edges()[2];
        // An ordinary crossing on the approach and a distant line are fine.
        for x in [15., 80.] {
            roads.record_shared_lanes(&Rail(x));
            assert!(!graph.turns_on_rails(first));
            assert!(!graph.turns_on_rails(last));
        }
        roads.record_shared_lanes(&Rail(64.));
        assert!(graph.turns_on_rails(last));
        assert!(graph.turns_on_rails(first));
        assert!(!last.opposing_track_at_exit());
        // Loading a real exit changes which movements are compulsory.
        let exit = graph.add_batch(vec![edge(2, 3)]).unwrap();
        assert!(!graph.turns_on_rails(first));
        assert!(!graph.turns_on_rails(last));
        graph.release(exit).unwrap();
        assert!(graph.turns_on_rails(first));
    }

    #[test]
    fn elastic_graph_credit_survives_concurrent_acquisition_and_failed_growth() {
        let used = Arc::new(AtomicUsize::new(0));
        let grant = |n| CpuLease::try_reserve(&used, 1000, n).unwrap();
        let graph = GraphBudget::with_cpu_ledger(
            GraphLimits { bytes: 100, references: 0, ..Default::default() }, grant(0)
        );
        let base = graph.reserve_memory(100).unwrap();
        graph.lend(grant(80)).unwrap();
        assert!(graph.acquire(1, 1, 80, 1).is_err());
        assert_eq!((graph.usage().bytes, graph.usage().points, graph.usage().edges), (100, 0, 0));
        let worker = graph.clone();
        let (ready, owned) = std::sync::mpsc::channel();
        let (release, wait) = std::sync::mpsc::channel();
        let job = std::thread::spawn(move || {
            let mut active = worker.reserve_memory(50).unwrap();
            assert!(active.grow_to(81).is_err());
            ready.send(()).unwrap();
            wait.recv().unwrap();
            assert!(active.grow_to(51).is_err());
            drop(active);
        });
        owned.recv().unwrap();
        graph.trim_extra(0);
        assert_eq!(graph.limits().bytes, 150);
        assert_eq!(used.load(Relaxed), 50);
        release.send(()).unwrap();
        job.join().unwrap();
        graph.trim_extra(0);
        assert_eq!(used.load(Relaxed), 0);
        assert_eq!(graph.usage().bytes, 100);
        drop(base);
    }

    #[test]
    fn in_place_growth_requires_only_the_new_bytes_and_refunds_once() {
        let budget = GraphBudget::new(GraphLimits { bytes: 100, ..Default::default() });
        let mut held = budget.reserve_memory(72).unwrap();
        held.grow_to(100).unwrap();
        held.grow_to(1).unwrap();
        assert!(held.grow_to(101).is_err());
        assert_eq!(held.bytes(), 100);
        assert_eq!(budget.usage().bytes, 100);
        drop(held);
        assert_eq!(budget.usage().bytes, 0);
    }
    #[test]
    fn local_receipt_retirement_waits_for_real_route_leases_and_all_fresh_owners(){
        let mut drive=DriveGraph::default();
        let first=drive.add_batch(vec![raw(),raw()]).unwrap();
        let other=drive.add_batch(vec![raw()]).unwrap();
        assert!(drive.batch_unborrowed(&first));
        let held=first.edges()[0].clone();
        assert!(!drive.batch_unborrowed(&first));assert!(!drive.batch_unborrowed(&other));
        drop(held);assert!(drive.batch_unborrowed(&first));
        let foreign=DriveGraph::default();assert!(!foreign.batch_unborrowed(&first));
        drop(drive.release(first).unwrap());assert_eq!(drive.edges().len(),1);
        assert!(drive.batch_unborrowed(&other));drop(drive.release(other).unwrap());assert!(drive.edges().is_empty());
        let mut walk=WalkGraph::default();
        let first=walk.add_batch(vec![raw(),raw()]).unwrap();
        let other=walk.add_batch(vec![raw()]).unwrap();
        assert!(!walk.batch_unborrowed(&first,[&first].into_iter()),"incomplete occurrence witness refuses");
        assert!(walk.batch_unborrowed(&first,[&first,&other].into_iter()));
        let held=other.edges()[0].clone();assert!(!walk.batch_unborrowed(&first,[&first,&other].into_iter()));
        drop(held);let foreign=WalkGraph::default();assert!(!foreign.batch_unborrowed(&first,[&first,&other].into_iter()));
        drop(walk.release(first).unwrap());assert_eq!(walk.edges().len(),1);
        assert!(walk.batch_unborrowed(&other,[&other].into_iter()));drop(walk.release(other).unwrap());assert!(walk.edges().is_empty());
    }
}
