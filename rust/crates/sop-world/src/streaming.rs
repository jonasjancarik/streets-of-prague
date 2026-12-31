//! Host-independent tile lifetime. Jobs return owned data and generation tickets;
//! the application installs at a frame boundary, never from a worker callback.
use crate::{MAX_ASSET_BYTES, MapIndex};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
mod nearby;
mod road_ahead;
pub use road_ahead::RoadAhead;
mod preparation;
mod deferred_land;
pub use deferred_land::{DeferredLand,LandJob,LandResult};
pub use preparation::Preparation;
mod street_view;
pub use street_view::{StreetView,ViewTiles,MAX_VIEW_SCAN};
mod replacement;
mod cpu_admission;
mod close;
pub use cpu_admission::{CpuRejection,RetainedPermit};
pub use nearby::NearbyTiles;
pub use replacement::{Replacement, ReplacementBacking, ReplacementCommit, ReservedReplacementCommit};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct TileId(pub i32, pub i32);
impl TileId {
    /// Inclusive source-grid work, with no unsigned underflow at negative cells.
    pub fn cells_through(self,hi:Self)->Option<u64>{
        let w=i64::from(hi.0)-i64::from(self.0)+1;let h=i64::from(hi.1)-i64::from(self.1)+1;
        if w<=0||h<=0{return None;}(w as u64).checked_mul(h as u64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Ticket {
    pub tile: TileId,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Demand {
    pub tile: TileId,
    /// Lower values load first. Collision/coarse readiness outranks fine detail.
    pub priority: u64,
    /// A complete GPU coarse page is required for this consumer.
    pub required: bool,
    /// Retain genuine prepared CPU/World support independently of render pages.
    pub cpu_required: bool,
    /// Actual view/caster/reflection interest; CPU-only support never uploads.
    pub gpu_requested: bool,
}
impl Demand {
    /// Append to a private demand list before full receiver reconciliation.
    /// Only explicit CPU-only claims can use overflow slots. Unpinned rows
    /// and speculative images keep their original 49-home envelope.
    pub fn donor_fits(rows: &[Self], tile_limit: usize, needs_image: bool) -> bool {
        if rows.len() >= tile_limit.min(NATIVE_CPU_WORLDS) {
            return false;
        }
        let primary = rows.iter().filter(|d| d.required || d.gpu_requested || !d.cpu_required);
        primary.take(50).count() + usize::from(needs_image) <= 49
    }
}
// These flags consume existing padding, not a new per-resident allocation.
const _: () = assert!(std::mem::size_of::<Demand>() == 24);

#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub tiles: usize,
    pub jobs: usize,
    pub cpu_bytes: usize,
    pub gpu_bytes: usize,
}
/// Optional host limits may lower an adapter or WASM ceiling, never raise it.
/// Malformed, zero and unrepresentable overrides keep the platform default.
pub fn capped_bytes(platform: usize, mib: Option<&str>) -> usize {
    mib.and_then(|s| s.parse::<usize>().ok())
        .filter(|n| *n > 0)
        .and_then(|n| n.checked_mul(1024 * 1024))
        .map_or(platform, |n| n.min(platform))
}

#[test]
fn graph_credit_is_real_and_survives_escaped_owners() {
    use sop_core::network::{GraphBudget, GraphLimits};
    let budget = Budget { cpu_bytes: 4096, ..Default::default() };
    let cache = Cache::<()>::new(budget).unwrap();
    let other = Cache::<()>::new(budget).unwrap();
    let limits = GraphLimits { bytes: 100, ..Default::default() };
    let fixed = GraphBudget::new(limits);
    assert!(!cache.lend_graph(&fixed, 200, 1));
    let graph = cache.elastic_graph(limits);
    let base = graph.reserve_memory(100).unwrap();
    assert!(graph.reserve_memory(1).is_err());
    assert!(!other.lend_graph(&graph, 100, 1));
    assert_eq!(other.cpu_headroom(), 4096);
    assert!(!cache.lend_graph(&graph, 200, 3897));
    assert_eq!(cache.cpu_headroom(), 4096);
    assert!(cache.lend_graph(&graph, 200, 3896));
    let escaped = graph.reserve_memory(150).unwrap();
    assert!(cache.reserve_temporary_cpu(3897).is_none());
    graph.trim_extra(0);
    assert_eq!(graph.limits().bytes, 250);
    assert_eq!(cache.cpu_headroom(), 3946);
    drop(base);
    graph.trim_extra(0);
    assert_eq!(graph.extra_bytes(), 50);
    assert_eq!(cache.cpu_headroom(), 4046);
    drop(graph);
    assert_eq!(cache.cpu_headroom(), 4046);
    drop(escaped);
    assert_eq!(cache.cpu_headroom(), 4096);
}

#[test]
fn memory_caps_and_overlapping_loans() {
    let mib = 1024 * 1024;
    for input in [None, Some("0"), Some("6"), Some("bad"), Some("18446744073709551615")] {
        assert_eq!(capped_bytes(4 * mib, input), 4 * mib);
    }
    let cache = Cache::<()>::new(Budget {
        cpu_bytes: capped_bytes(4 * mib, Some("2")),
        gpu_bytes: capped_bytes(4 * mib, Some("1")),
        ..Default::default()
    }).unwrap();
    assert!(cache.reserve_background_cpu(usize::MAX, 1).is_none());
    assert!(cache.reserve_background_cpu(mib + 1, mib).is_none());
    let optional = cache.reserve_background_cpu(mib, mib).unwrap();
    assert_eq!(optional.bytes(), mib);
    let critical = cache.reserve_temporary_cpu(mib).unwrap();
    assert!(cache.reserve_background_cpu(1, 0).is_none());
    drop((critical, optional));
    let worker = cache.reserve_temporary_cpu(mib + 1).unwrap();
    assert!(cache.reserve_temporary_cpu(mib).is_none());
    let upload = cache.reserve_temporary_gpu(mib).unwrap();
    assert!(cache.reserve_temporary_gpu(1).is_none());
    drop((worker, upload));
    assert_eq!(cache.cpu_headroom(), 2 * mib);
    assert_eq!(cache.gpu_limit(), mib);
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            tiles: 64,
            jobs: 2,
            cpu_bytes: 256 * 1024 * 1024,
            gpu_bytes: 256 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
    Queued,
    Loading,
    Collision,
    Coarse,
    Fine,
    Failed,
}

pub struct Resident<T> {
    pub ticket: Ticket,
    pub readiness: Readiness,
    pub payload: Option<T>,
    pub cpu_bytes: usize,
    pub gpu_bytes: usize,
    pub error: Option<String>,
    pub cpu_rejection: Option<CpuRejection>,
    demand: Demand,
}
impl<T> Resident<T> {
    pub fn required(&self) -> bool {
        self.demand.required
    }
    pub fn priority(&self)->u64 {self.demand.priority}
    pub fn cpu_required(&self)->bool {self.demand.cpu_required}
    pub fn gpu_requested(&self)->bool {self.demand.required || self.demand.gpu_requested}
}

#[derive(Debug, Default, Serialize)]
pub struct Counts {
    pub wanted: usize,
    pub pending_jobs: usize,
    pub collision_ready: usize,
    pub coarse_ready: usize,
    pub fine_ready: usize,
    pub failed: usize,
    pub required_missing: usize,
    pub cpu_bytes: usize,
    pub gpu_bytes: usize,
    pub external_gpu_bytes: usize,
    pub stale_results: u64,
}

pub struct Cache<T> {
    budget: Budget,
    entries: BTreeMap<TileId, Resident<T>>,
    // Includes superseded jobs until their host acknowledges completion. Teleport
    // cannot create unlimited background work by repeatedly freeing visible slots.
    in_flight: BTreeSet<Ticket>,
    generation: u64,
    stale_results: u64,
    temporary_cpu: Arc<AtomicUsize>,
    temporary_gpu: Arc<AtomicUsize>,
}
/// A bounded worker pin/staging reservation. It remains charged even when the
/// originating tile retires, and releases on worker/event cancellation as well.
#[repr(transparent)]
pub struct TemporaryCpu{sop:sop_core::cpu_lease::CpuLease}
impl TemporaryCpu{
    /// Reserved replacement only: debit the authentic ledger under exclusive
    /// Cache ownership, against limit minus OTHER residents. The candidate is
    /// still charged here; its later resident transfer cancels its own debit.
    fn reserve_on_ledger(used:&Arc<AtomicUsize>,available:usize,bytes:usize)->Option<Self>{Some(Self{sop:sop_core::cpu_lease::CpuLease::try_reserve(used,available,bytes)?})}
    pub fn bytes(&self)->usize{self.sop.bytes()}
    pub fn same_cache_as(&self,other:&Self)->bool{self.sop.same_ledger(&other.sop)}
    pub(crate) fn core_lease(&self)->&sop_core::cpu_lease::CpuLease{&self.sop}
    pub fn move_bytes_to(&mut self,target:&mut Self,bytes:usize)->Result<()>{Ok(self.sop.move_bytes_to(&mut target.sop,bytes)?)}
    pub fn shrink_to(&mut self,bytes:usize)->Result<()>{Ok(self.sop.shrink_to(bytes)?)}
    pub fn split_owned(&mut self,bytes:usize)->Result<Self>{Ok(Self{sop:self.sop.split_owned(bytes)?})}
    pub(crate) fn into_core(self)->sop_core::cpu_lease::CpuLease{self.sop}

}
const _:()=assert!(std::mem::size_of::<TemporaryCpu>()==2*std::mem::size_of::<usize>());
/// Same-cache external resource reservation, including actual old/new overlap.
/// Dropping cancelled preparation refunds only its own still-owned credit.
pub struct TemporaryGpu {used:Arc<AtomicUsize>,bytes:usize}
/// A whole residency change can remove several uploaded pages at once.
/// The host hands both permits to one queue completion callback.
#[must_use]
pub struct Retirement {
    pub tickets: Vec<Ticket>,
    pub fence: Option<(TemporaryGpu, TemporaryCpu)>,
}
pub const GPU_LEDGER_CPU_BYTES:usize=std::mem::size_of::<AtomicUsize>()+2*std::mem::size_of::<usize>();
impl TemporaryGpu {
 pub fn bytes(&self)->usize{self.bytes}
 /// Exclusively divide ONE already-paid owner. No acquire/refund/re-reserve;
 /// both returned shares retain the exact same ledger until real destruction.
 pub fn split_owned(&mut self,bytes:usize)->Result<Self>{
  ensure!(bytes<=self.bytes,"GPU split exceeds owned credit");
  self.bytes-=bytes;Ok(Self{used:Arc::clone(&self.used),bytes})
 }

 /// Validate before resource publication. The accepted transfer is infallible
 /// and never drops/re-reserves credit between old and new resource owners.
 pub fn prepare_transfer<'a>(&'a mut self,candidate:&'a mut Self,new_bytes:usize)->Result<GpuTransfer<'a>>{
  ensure!(Arc::ptr_eq(&self.used,&candidate.used),"foreign GPU reservation transfer");
  ensure!(new_bytes.saturating_sub(self.bytes)<=candidate.bytes,"GPU candidate does not cover retained delta");
  Ok(GpuTransfer{current:self,candidate,new_bytes})
 }
}
impl Drop for TemporaryGpu {fn drop(&mut self){let previous=self.used.fetch_sub(self.bytes,Ordering::AcqRel);debug_assert!(previous>=self.bytes);}}
pub struct GpuTransfer<'a>{current:&'a mut TemporaryGpu,candidate:&'a mut TemporaryGpu,new_bytes:usize}
impl GpuTransfer<'_>{pub fn publish(self){
 if self.new_bytes>=self.current.bytes{self.candidate.bytes-=self.new_bytes-self.current.bytes;}
 else{let previous=self.current.used.fetch_sub(self.current.bytes-self.new_bytes,Ordering::AcqRel);debug_assert!(previous>=self.current.bytes-self.new_bytes);}
 self.current.bytes=self.new_bytes;
}}
impl<T> Cache<T> {
    pub fn owns_temporary_cpu(&self,permit:&TemporaryCpu)->bool {
        permit.sop.belongs_to(&self.temporary_cpu)
    }
    pub fn new(budget: Budget) -> Result<Self> {
        ensure!(
            budget.tiles > 0 && budget.jobs > 0 && budget.jobs <= budget.tiles,
            "invalid tile/job budget"
        );
        ensure!(
            budget.cpu_bytes > 0 && budget.gpu_bytes > 0,
            "invalid residency budget"
        );
        Ok(Self {
            budget,
            entries: BTreeMap::new(),
            in_flight: BTreeSet::new(),
            generation: 0,
            stale_results: 0,
            temporary_cpu: Arc::new(AtomicUsize::new(0)),
            temporary_gpu: Arc::new(AtomicUsize::new(0)),
        })
    }
    pub fn reserve_temporary_cpu(&self, bytes: usize) -> Option<TemporaryCpu> {
        let resident: usize = self.entries.values().map(|e| e.cpu_bytes).sum();
        let available = self.budget.cpu_bytes.saturating_sub(resident);
        TemporaryCpu::reserve_on_ledger(&self.temporary_cpu,available,bytes)
    }
    /// Admit optional work only when its peak fits alongside the host's
    /// next critical phase. Check both in one ledger operation, then return
    /// the protected room immediately so a real critical owner can use it.
    pub fn reserve_background_cpu(&self, peak: usize, protected: usize) -> Option<TemporaryCpu> {
        let mut loan = self.reserve_temporary_cpu(peak.checked_add(protected)?)?;
        if protected != 0 { loan.shrink_to(peak).ok()?; }
        Some(loan)
    }
    /// Bind an elastic graph to this exact CPU ledger. Its usual allowance
    /// stays independent. Only additional capacity costs cache credit.
    pub fn elastic_graph(&self, limits: sop_core::network::GraphLimits) -> sop_core::network::GraphBudget {
        let seed = self.reserve_temporary_cpu(0).expect("zero-byte graph ledger identity");
        sop_core::network::GraphBudget::with_cpu_ledger(limits, seed.into_core())
    }
    /// The graph may escape the host through routes and worker results.
    /// Transfer the whole loan to its owner before raising the graph limit.
    pub fn lend_graph(&self, graph: &sop_core::network::GraphBudget, bytes: usize, protected: usize) -> bool {
        self.reserve_background_cpu(bytes, protected)
            .is_some_and(|credit| graph.lend(credit.into_core()).is_ok())
    }
    /// Immutable declared admission limit, independent of concurrent loans.
    pub fn job_limit(&self)->usize { self.budget.jobs }
    pub fn tile_limit(&self)->usize { self.budget.tiles }
    pub fn cpu_limit(&self)->usize { self.budget.cpu_bytes }
    /// Page admission headroom after the same-budget external resources.
    pub fn gpu_limit(&self)->usize { self.budget.gpu_bytes.saturating_sub(self.temporary_gpu.load(Ordering::Acquire)) }
    pub fn gpu_capacity(&self)->usize{self.budget.gpu_bytes}
    /// Change both ceilings together when the native device is identified.
    /// Existing permits, including queue retirement, keep their exact ledgers.
    pub fn set_memory_limits(&mut self, cpu: usize, gpu: usize) -> Result<()> {
        let held = self.counts();
        ensure!(cpu > 0 && gpu > 0 && held.cpu_bytes <= cpu
            && held.gpu_bytes.checked_add(held.external_gpu_bytes).is_some_and(|n| n <= gpu),
            "memory limits below resident and in-flight ownership");
        self.budget.cpu_bytes = cpu;
        self.budget.gpu_bytes = gpu;
        Ok(())
    }
    pub fn owns_temporary_gpu(&self,p:&TemporaryGpu)->bool{Arc::ptr_eq(&self.temporary_gpu,&p.used)}
    pub fn reserve_temporary_gpu(&self,bytes:usize)->Option<TemporaryGpu>{
        let pages=self.entries.values().map(|e|e.gpu_bytes).sum::<usize>();
        let available=self.budget.gpu_bytes.saturating_sub(pages);
        self.temporary_gpu.try_update(Ordering::AcqRel,Ordering::Acquire,|used|used.checked_add(bytes).filter(|n|*n<=available)).ok()?;
        Some(TemporaryGpu{used:self.temporary_gpu.clone(),bytes})
    }
    /// Resize an EXCLUSIVELY UNUSED admission claim, never a resource loan.
    /// Failure leaves its old amount charged; no release/reserve gap exists.
    pub fn resize_unused_gpu_claim(&self,claim:&mut TemporaryGpu,bytes:usize)->bool {
        if !self.owns_temporary_gpu(claim){return false;}
        let pages=self.entries.values().map(|e|e.gpu_bytes).sum::<usize>();
        let available=self.budget.gpu_bytes.saturating_sub(pages);
        if self.temporary_gpu.try_update(Ordering::AcqRel,Ordering::Acquire,|used|used.checked_sub(claim.bytes).and_then(|n|n.checked_add(bytes)).filter(|n|bytes<=claim.bytes||*n<=available)).is_err(){return false;}
        claim.bytes=bytes;true
    }
    /// Charge additional retained fine CPU data under the SAME cache budget.
    /// Call only after its worker reservation has been released at publication.
    pub fn add_fine_cpu_bytes(&mut self, ticket: Ticket, bytes: usize) -> bool {
        let used: usize = self.entries.values().map(|e| e.cpu_bytes).sum::<usize>()
            + self.temporary_cpu.load(Ordering::Acquire);
        let Some(entry) = self.entries.get_mut(&ticket.tile) else {
            return false;
        };
        if entry.ticket != ticket
            || entry.payload.is_none()
            || !matches!(
                entry.readiness,
                Readiness::Collision | Readiness::Coarse | Readiness::Fine
            )
            || bytes > self.budget.cpu_bytes.saturating_sub(used)
        {
            return false;
        }
        entry.cpu_bytes += bytes;
        true
    }
    /// Publish an already-paid optional output from an EXCLUSIVE worker loan.
    /// The caller must authenticate its actual payload/source before this
    /// transfer. Refusal changes neither owner; no refund/re-reserve is used.
    pub fn add_fine_cpu_from_permit(&mut self,ticket:Ticket,bytes:usize,permit:&mut TemporaryCpu)->bool {
        if !self.owns_temporary_cpu(permit)||bytes>permit.bytes(){return false;}
        let used=self.entries.values().map(|e|e.cpu_bytes).sum::<usize>()+self.temporary_cpu.load(Ordering::Acquire);
        if used>self.budget.cpu_bytes{return false;}
        let Some(entry)=self.entries.get_mut(&ticket.tile)else{return false;};
        if entry.ticket!=ticket||entry.payload.is_none()||!matches!(entry.readiness,Readiness::Collision|Readiness::Coarse|Readiness::Fine){return false;}
        let Some(next)=entry.cpu_bytes.checked_add(bytes)else{return false;};
        // Exclusive Cache publication establishes the retained owner FIRST,
        // then debits exactly that amount from its authentic existing loan.
        entry.cpu_bytes=next;
        permit.shrink_to(permit.bytes()-bytes).expect("preflighted optional CPU transfer");
        true
    }
    /// Release only an exact optional charge owned by the caller's CURRENT
    /// payload proof, before replacing that base. A ticket alone is insufficient
    /// authorization after same-ticket payload replacement.
    pub fn release_fine_cpu_bytes(&mut self, ticket: Ticket, bytes: usize) -> bool {
        let Some(e) = self.entries.get_mut(&ticket.tile) else {
            return false;
        };
        if e.ticket != ticket
            || e.payload.is_none()
            || bytes > e.cpu_bytes
            || !matches!(
                e.readiness,
                Readiness::Collision | Readiness::Coarse | Readiness::Fine
            )
        {
            return false;
        }
        e.cpu_bytes -= bytes;
        true
    }
    /// A separately retained optional bank shares the existing GPU budget and
    /// does not consume/change the coarse/fine readiness transition.
    pub fn add_fine_gpu_bytes(&mut self, ticket: Ticket, bytes: usize) -> bool {
        let limit=self.gpu_limit();
        let used: usize = self.entries.values().map(|e| e.gpu_bytes).sum();
        let Some(e) = self.entries.get_mut(&ticket.tile) else {
            return false;
        };
        if e.ticket != ticket
            || e.payload.is_none()
            || !matches!(e.readiness, Readiness::Coarse | Readiness::Fine)
            || bytes > limit.saturating_sub(used)
        {
            return false;
        }
        e.gpu_bytes += bytes;
        true
    }
    /// Charge an additional candidate beside its accepted page by transferring
    /// UNUSED same-Cache mandatory quota. Failure changes neither owner.
    pub fn add_fine_gpu_from_claim(&mut self,ticket:Ticket,bytes:usize,claim:&mut TemporaryGpu)->bool {
        if !self.owns_temporary_gpu(claim){return false;}
        let used=self.entries.values().map(|e|e.gpu_bytes).sum::<usize>();
        let limit=self.gpu_limit();
        let Some(e)=self.entries.get_mut(&ticket.tile)else{return false;};
        if e.ticket!=ticket||e.payload.is_none()||!matches!(e.readiness,Readiness::Coarse|Readiness::Fine){return false;}
        let moved=bytes.min(claim.bytes);
        if bytes-moved>limit.saturating_sub(used){return false;}
        let Some(total)=e.gpu_bytes.checked_add(bytes)else{return false;};
        e.gpu_bytes=total;claim.bytes-=moved;
        let previous=self.temporary_gpu.fetch_sub(moved,Ordering::AcqRel);debug_assert!(previous>=moved);
        true
    }
    /// Keep a retired additional bank charged until its actual Queue completes.
    /// Same full-ticket/Renderer proof as release_fine_gpu_bytes is required.
    pub fn retire_fine_gpu_bytes(&mut self,ticket:Ticket,bytes:usize)->Result<TemporaryGpu>{
        let e=self.entries.get_mut(&ticket.tile).filter(|e|e.ticket==ticket&&e.payload.is_some()
            &&matches!(e.readiness,Readiness::Coarse|Readiness::Fine)&&bytes<=e.gpu_bytes)
            .ok_or_else(||anyhow::anyhow!("GPU candidate retirement lost charged ticket"))?;
        self.temporary_gpu.try_update(Ordering::AcqRel,Ordering::Acquire,|used|used.checked_add(bytes))
            .map_err(|_|anyhow::anyhow!("GPU candidate retirement overflow"))?;
        e.gpu_bytes-=bytes;
        Ok(TemporaryGpu{used:self.temporary_gpu.clone(),bytes})
    }
    /// Caller must prove exact actual bank amount AND current Renderer/GPU
    /// owner. Old receipts are discarded at reset; they cannot release new
    /// owner's charges merely because its tile ticket survived that reset.
    pub fn release_fine_gpu_bytes(&mut self, ticket: Ticket, bytes: usize) -> bool {
        let Some(e) = self.entries.get_mut(&ticket.tile) else {
            return false;
        };
        if e.ticket != ticket
            || e.payload.is_none()
            || bytes > e.gpu_bytes
            || !matches!(e.readiness, Readiness::Coarse | Readiness::Fine)
        {
            return false;
        }
        e.gpu_bytes -= bytes;
        true
    }
    /// Return retired tickets so the renderer can remove resources independently.
    /// A rejected demand leaves the previous playable set unchanged.
    pub fn reconcile(&mut self, demands: impl IntoIterator<Item = Demand>) -> Result<Vec<Ticket>> {
        self.reconcile_render_union(demands,&[])
    }
    /// The host authenticates independent view/caster/reflection owners without
    /// changing CPU/physics or gameplay-required flags on their shared tickets.
    pub fn reconcile_render_union(&mut self, demands:impl IntoIterator<Item=Demand>,render_required:&[TileId])->Result<Vec<Ticket>> {
        Ok(self.reconcile_inner(demands,render_required,None,None)?.tickets)
    }

    pub fn reconcile_fenced(&mut self, demands:impl IntoIterator<Item=Demand>,render_required:&[TileId],callback_bytes:usize)->Result<Retirement> {
        self.reconcile_inner(demands,render_required,Some(callback_bytes),None)
    }

    /// The callback runs synchronously after removal and must reserve fresh
    /// CPU credit before keeping a payload. GPU retirement stays with the fence.
    pub fn reconcile_fenced_with_retirement(
        &mut self, demands: impl IntoIterator<Item=Demand>, render_required:&[TileId],
        callback_bytes:usize, mut retired:impl FnMut(&Self, Resident<T>),
    )->Result<Retirement>{
        self.reconcile_inner(demands,render_required,Some(callback_bytes),Some(&mut retired))
    }

    // Called with unique, authenticated tickets just before infallible removal.
    // Transfer callback storage from the retiring CPU cohort under exclusive
    // access. This also works when a full ledger is what forced eviction.
    fn retirement_fence(&self, tickets:&[Ticket], callback_bytes:usize)->Result<Option<(TemporaryGpu,TemporaryCpu)>> {
        let mut bytes=0usize;
        let mut released=0usize;
        for ticket in tickets {
            let entry=&self.entries[&ticket.tile];
            debug_assert_eq!(entry.ticket,*ticket);
            bytes=bytes.checked_add(entry.gpu_bytes).ok_or_else(||anyhow::anyhow!("retired GPU byte overflow"))?;
            released= released.checked_add(entry.cpu_bytes).ok_or_else(||anyhow::anyhow!("retired CPU byte overflow"))?;
        }
        if bytes==0 {return Ok(None);}
        let retained=self.entries.values().map(|e|e.cpu_bytes).sum::<usize>()-released;
        let cpu=TemporaryCpu::reserve_on_ledger(&self.temporary_cpu,self.budget.cpu_bytes-retained,callback_bytes)
            .ok_or_else(||anyhow::anyhow!("retirement callback exceeds CPU budget"))?;
        self.temporary_gpu.try_update(Ordering::AcqRel,Ordering::Acquire,|n|n.checked_add(bytes))
            .map_err(|_|anyhow::anyhow!("queue retirement exceeds GPU ledger"))?;
        Ok(Some((TemporaryGpu { used:self.temporary_gpu.clone(),bytes },cpu)))
    }

    fn reconcile_inner(&mut self, demands:impl IntoIterator<Item=Demand>,render_required:&[TileId],callback_bytes:Option<usize>,mut on_retire:Option<&mut dyn FnMut(&Self,Resident<T>)>)->Result<Retirement> {
        ensure!(render_required.len()<=self.budget.tiles,"independent render union exceeds residency slots");
        let mut wanted = BTreeMap::<TileId, Demand>::new();
        for d in demands {
            wanted
                .entry(d.tile)
                .and_modify(|old| {
                    old.required |= d.required;
                    old.cpu_required |= d.cpu_required;
                    old.gpu_requested |= d.gpu_requested;
                    old.priority = old.priority.min(d.priority);
                })
                .or_insert(d);
        }
        ensure!(
            wanted.values().filter(|d| d.required || d.cpu_required || render_required.contains(&d.tile)).count() <= self.budget.tiles,
            "required tiles exceed residency slots"
        );
        ensure!(render_required.iter().all(|id|wanted.get(id).is_some_and(|d|d.gpu_requested||d.required)),"independent render owner absent from complete demand");
        let mut ranked: Vec<_> = wanted.into_values().collect();
        ranked.sort_by_key(|d| (!(d.required || d.cpu_required || render_required.contains(&d.tile)), d.priority, d.tile));
        ranked.truncate(self.budget.tiles);
        let wanted: BTreeMap<_, _> = ranked.into_iter().map(|d| (d.tile, d)).collect();
        let retired: Vec<_> = self
            .entries
            .iter()
            .filter(|(id, _)| !wanted.contains_key(id))
            .map(|(_, e)| e.ticket)
            .collect();
        let fence=match callback_bytes {
            Some(bytes)=>self.retirement_fence(&retired,bytes)?,
            None=>None,
        };
        for ticket in &retired {
            let row = self.entries.remove(&ticket.tile).expect("authenticated retirement");
            if let Some(callback)=on_retire.as_mut(){ callback(self, row); }
        }
        for (id, demand) in wanted {
            if let Some(entry) = self.entries.get_mut(&id) {
                entry.demand = demand;
            } else {
                self.generation = self
                    .generation
                    .checked_add(1)
                    .expect("tile generation exhausted");
                self.entries.insert(
                    id,
                    Resident {
                        ticket: Ticket {
                            tile: id,
                            generation: self.generation,
                        },
                        readiness: Readiness::Queued,
                        payload: None,
                        cpu_bytes: 0,
                        gpu_bytes: 0,
                        error: None,
                        cpu_rejection: None,
                        demand,
                    },
                );
            }
        }
        Ok(Retirement{tickets:retired,fence})
    }
    /// Claim bounded work. The caller must eventually finish even a cancelled job.
    pub fn requests(&mut self) -> Vec<Ticket> {
        self.requests_with_external_jobs(0)
    }
    pub fn requests_with_external_jobs(&mut self, external_jobs: usize) -> Vec<Ticket> {
        self.requests_admitted(external_jobs, |_, _| true)
    }
    /// Reserve subsystem preparation before marking a queued job Loading.
    /// Refused work stays queued; later ordinary work may use the remaining
    /// shared slots. The callback is synchronous and must not perform IO.
    pub fn requests_admitted(
        &mut self,
        external_jobs: usize,
        admit: impl FnMut(&Self, Ticket) -> bool,
    ) -> Vec<Ticket> {
        self.requests_along_road(external_jobs, None, admit)
    }

    /// Only break ties within an optional priority band. Demand and admission stay authoritative.
    pub fn requests_along_road(
        &mut self,
        external_jobs: usize,
        road: Option<&RoadAhead>,
        mut admit: impl FnMut(&Self, Ticket) -> bool,
    ) -> Vec<Ticket> {
        let room = self
            .budget
            .jobs
            .saturating_sub(self.in_flight.len().saturating_add(external_jobs));
        let mut queued: Vec<_> = self
            .entries
            .values()
            .filter(|e| e.readiness == Readiness::Queued)
            .map(|e| (e.demand, e.ticket))
            .collect();
        queued.sort_by_key(|(d, _)| {
            let optional = !(d.required || d.cpu_required);
            let eta = if optional { road.map_or(u16::MAX, |r| r.rank(d.tile)) } else { 0 };
            (optional, d.priority, eta, d.tile)
        });
        let mut out = Vec::with_capacity(room.min(queued.len()));
        for (_, ticket) in queued {
            if out.len() == room {
                break;
            }
            if admit(self, ticket) {
                self.entries.get_mut(&ticket.tile).unwrap().readiness = Readiness::Loading;
                self.in_flight.insert(ticket);
                out.push(ticket);
            }
        }
        out
    }
    /// Stale completions are dropped without replacing newer collision/geometry.
    /// CPU budget rejection remains visible and requires explicit retry/backpressure.
    pub fn finish(&mut self, ticket: Ticket, result: Result<(T, usize)>) -> bool {
        if !self.in_flight.remove(&ticket) {
            return false;
        }
        if self
            .entries
            .get(&ticket.tile)
            .is_none_or(|e| e.ticket != ticket)
        {
            self.stale_results += 1;
            return false;
        }
        let temporary=self.temporary_cpu.load(Ordering::Acquire);
        let used: usize = self.entries.values().map(|e| e.cpu_bytes).sum::<usize>() + temporary;
        let entry = self.entries.get_mut(&ticket.tile).unwrap();
        entry.cpu_rejection=None;
        match result {
            Ok((payload, bytes)) if bytes <= self.budget.cpu_bytes.saturating_sub(used) => {
                entry.payload = Some(payload);
                entry.cpu_bytes = bytes;
                entry.readiness = Readiness::Collision;
            }
            Ok((_,needed_bytes)) => {
                entry.cpu_rejection=Some(CpuRejection{needed_bytes,used_bytes:used,temporary_bytes:temporary,limit_bytes:self.budget.cpu_bytes});
                entry.readiness = Readiness::Failed;
                entry.error = Some("CPU residency budget exhausted".into());
            }
            Err(error) => {
                entry.readiness = Readiness::Failed;
                entry.error = Some(format!("{error:#}"));
            }
        }
        true
    }
    pub fn retry(&mut self, id: TileId) -> bool {
        if let Some(e) = self.entries.get_mut(&id)
            && e.readiness == Readiness::Failed
        {
            e.error = None;
            e.cpu_rejection=None;
            e.readiness = Readiness::Queued;
            return true;
        }
        false
    }
    pub fn resident(&self, id: TileId) -> Option<&Resident<T>> {
        self.entries.get(&id)
    }
    pub fn residents(&self) -> impl Iterator<Item = &Resident<T>> {
        self.entries.values()
    }
    /// Called only after the renderer has installed a complete, usable coarse mesh.
    /// A failed reservation leaves collision data available and coarse readiness false.
    pub fn coarse_ready(&mut self, ticket: Ticket, gpu_bytes: usize) -> bool {
        let limit=self.gpu_limit();
        let used: usize = self.entries.values().map(|e| e.gpu_bytes).sum();
        let Some(e) = self.entries.get_mut(&ticket.tile) else {
            return false;
        };
        if e.ticket != ticket
            || !e.gpu_requested()
            || e.readiness != Readiness::Collision
            || gpu_bytes > limit.saturating_sub(used - e.gpu_bytes)
        {
            return false;
        }
        e.gpu_bytes = gpu_bytes;
        e.readiness = Readiness::Coarse;
        true
    }
    /// Pending GPU allocations consume the budget before becoming playable.
    pub fn reserve_upload(&mut self, ticket: Ticket, bytes: usize) -> bool {
        let limit=self.gpu_limit();
        let used: usize = self.entries.values().map(|e| e.gpu_bytes).sum();
        let Some(e) = self.entries.get_mut(&ticket.tile) else {
            return false;
        };
        if e.ticket != ticket
            || !e.gpu_requested()
            || e.readiness != Readiness::Collision
            || bytes > limit.saturating_sub(used - e.gpu_bytes)
        {
            return false;
        }
        e.gpu_bytes = bytes;
        true
    }
    /// Transfer already-paid UNUSED same-cache quota directly into one real
    /// page's reservation. The aggregate page+external charge never has a gap.
    pub fn reserve_upload_from_claim(&mut self,ticket:Ticket,bytes:usize,claim:&mut TemporaryGpu)->bool {
        if !self.owns_temporary_gpu(claim){return false;}
        let used=self.entries.values().map(|e|e.gpu_bytes).sum::<usize>();
        let limit=self.gpu_limit();
        let Some(e)=self.entries.get_mut(&ticket.tile)else{return false;};
        if e.ticket!=ticket||!e.gpu_requested()||e.readiness!=Readiness::Collision||bytes<e.gpu_bytes{return false;}
        let delta=bytes-e.gpu_bytes;let moved=delta.min(claim.bytes);
        if delta-moved>limit.saturating_sub(used){return false;}
        e.gpu_bytes=bytes;claim.bytes-=moved;
        let previous=self.temporary_gpu.fetch_sub(moved,Ordering::AcqRel);debug_assert!(previous>=moved);
        true
    }
    /// The host must prove this ticket is outside EVERY accepted/requested
    /// rendering role. Retain all CPU data and actual physics demand.
    pub fn defer_optional_render(&mut self,ticket:Ticket)->bool {
        let Some(e)=self.entries.get_mut(&ticket.tile).filter(|e|e.ticket==ticket&&!e.required())else{return false;};
        e.demand.gpu_requested=false;true
    }
    /// Fine completion has its own generation gate; keep coarse visible until this.
    pub fn fine_ready(&mut self, ticket: Ticket, additional_gpu_bytes: usize) -> bool {
        let limit=self.gpu_limit();
        let used: usize = self.entries.values().map(|e| e.gpu_bytes).sum();
        let Some(e) = self.entries.get_mut(&ticket.tile) else {
            return false;
        };
        if e.ticket != ticket
            || e.readiness != Readiness::Coarse
            || additional_gpu_bytes > limit.saturating_sub(used)
        {
            return false;
        }
        e.gpu_bytes += additional_gpu_bytes;
        e.readiness = Readiness::Fine;
        true
    }
    pub fn playable(&self, id: TileId) -> bool {
        self.entries
            .get(&id)
            .is_some_and(|e| matches!(e.readiness, Readiness::Coarse | Readiness::Fine))
    }
    /// Retire only render allocations. The same full ticket and CPU owner stay
    /// current. The returned credit MUST survive until Queue completion (or
    /// actual device retirement), so another page cannot reuse in-flight bytes.
    pub fn retire_render(&mut self, ticket: Ticket) -> Result<TemporaryGpu> {
        let e = self.entries.get_mut(&ticket.tile).filter(|e| e.ticket == ticket)
            .ok_or_else(|| anyhow::anyhow!("GPU retirement lost CPU ticket"))?;
        ensure!(!e.gpu_requested(), "GPU retirement still has render demand");
        let bytes = e.gpu_bytes;
        self.temporary_gpu.try_update(Ordering::AcqRel, Ordering::Acquire, |used| used.checked_add(bytes))
            .map_err(|_| anyhow::anyhow!("GPU retirement credit overflow"))?;
        e.gpu_bytes = 0;
        if matches!(e.readiness, Readiness::Coarse | Readiness::Fine) {
            e.readiness = Readiness::Collision;
        }
        Ok(TemporaryGpu { used: self.temporary_gpu.clone(), bytes })
    }
    /// Device recovery retains CPU/collision data and reinstalls demanded GPU pages.
    pub fn reset_render(&mut self) {
        for e in self.entries.values_mut() {
            if matches!(e.readiness, Readiness::Coarse | Readiness::Fine) {
                e.readiness = Readiness::Collision;
            }
            e.gpu_bytes = 0;
        }
    }
    pub fn counts(&self) -> Counts {
        let mut c = Counts {
            wanted: self.entries.len(),
            pending_jobs: self.in_flight.len(),
            stale_results: self.stale_results,
            cpu_bytes: self.temporary_cpu.load(Ordering::Acquire),
            external_gpu_bytes:self.temporary_gpu.load(Ordering::Acquire),
            ..Default::default()
        };
        for e in self.entries.values() {
            if e.payload.is_some() {
                c.collision_ready += 1;
            }
            if matches!(e.readiness, Readiness::Coarse | Readiness::Fine) {
                c.coarse_ready += 1;
            }
            if e.readiness == Readiness::Fine {
                c.fine_ready += 1;
            }
            if e.readiness == Readiness::Failed {
                c.failed += 1;
            }
            if (e.demand.required && !self.playable(e.ticket.tile)) || (e.demand.cpu_required && e.payload.is_none()) {
                c.required_missing += 1;
            }
            c.cpu_bytes += e.cpu_bytes;
            c.gpu_bytes += e.gpu_bytes;
        }
        c
    }
}

/// Native FullCity metadata bound shared by the independent Source consumers.
/// 49 image homes, retained origin support and the chosen destination
/// support query (up to 16 worlds per support region). Actual
/// allocations still need the Cache's per-profile residency and byte credits.
pub const NATIVE_CPU_WORLDS: usize = 49 + 2 * 16;

mod membership;
mod source_support;

/// Indexed tile membership avoids scanning the entire city every redraw.
pub struct Coverage {
    available: membership::Membership,
    country:Option<Arc<crate::countryside::Extent>>,
    tile: f64,
    origin: [f64; 2],
    size: [f64; 2],
}
impl Coverage {
    /// Conservative logical BTree node allowance, independent of allocator/RSS.
    /// Membership/order are unchanged when this owner is shared through Arc.
    pub fn retained_bytes_bound(&self)->usize {
        std::mem::size_of::<Self>()+self.available.heap_bound()
    }
    pub fn matches_index(&self,index:&MapIndex)->bool {
        self.tile==index.tile && self.origin==index.origin && self.size==index.size
            && (match(&self.country,&index.countryside){(None,None)=>true,(Some(a),Some(b))=>Arc::ptr_eq(a,b),_=>false})
            && self.available.len()==index.tile_ids().count()
            && index.tile_ids().all(|t|self.available.contains(&t))
    }
    pub fn new(index: &MapIndex) -> Self {
        Self {
            available: membership::Membership::new(index.cols, index.rows, index.tile_ids()),
            country:index.countryside.clone(),
            tile: index.tile,
            origin: index.origin,
            size: index.size,
        }
    }
    pub fn contains_tile(&self,id:TileId)->bool{self.available.contains(&id)||self.country.as_ref().is_some_and(|c|c.contains_tile(id))}
    pub fn at(&self, point: [f64; 2]) -> Option<TileId> {
        if point.iter().any(|p| !p.is_finite()) {
            return None;
        }
        let bounds=self.country.as_ref().map_or([-self.origin[0],-self.origin[1],self.size[0]-self.origin[0],self.size[1]-self.origin[1]],|c|c.bounds());
        if (0..2).any(|a| point[a] < bounds[a] || point[a] >= bounds[a+2]) {
            return None;
        }
        let i = ((point[0] + self.origin[0]) / self.tile).floor();
        let j = ((point[1] + self.origin[1]) / self.tile).floor();
        if i < i32::MIN as f64 || j < i32::MIN as f64 || i > i32::MAX as f64 || j > i32::MAX as f64 {
            return None;
        }
        let id = TileId(i as i32, j as i32);
        let bounds=self.country.as_ref().and_then(|c|c.tile_bounds(id)).unwrap_or_else(||{
            let x=i*self.tile-self.origin[0];let y=j*self.tile-self.origin[1];
            [x,y,(x+self.tile).min(self.size[0]-self.origin[0]),(y+self.tile).min(self.size[1]-self.origin[1])]
        });
        if (0..2).any(|a|point[a]<bounds[a]||point[a]>=bounds[a+2]){return None;}
        self.contains_tile(id).then_some(id)
    }
    /// Separate player/occupied-vehicle ground from camera-driven render demand.
    /// Supply prediction in metres; a distant orbit or teleport changes demand now.
    pub fn demand(
        &self,
        player: [f64; 2],
        eye: [f64; 2],
        predicted: [f64; 2],
        radius: u32,
    ) -> Result<Vec<Demand>> {
        ensure!(
            radius <= 8,
            "streaming radius exceeds bounded request window"
        );
        ensure!(
            [player, eye, predicted]
                .iter()
                .flatten()
                .all(|p| p.is_finite()),
            "nonfinite streaming position"
        );
        let mut out = Vec::new();
        for (point, required, tier) in [(player, true, 0), (predicted, true, 1), (eye, false, 2)] {
            let Some(center) = self.at(point) else {
                continue;
            };
            let reach = if required { 1 } else { radius as i64 };
            for dj in -reach..=reach {
                for di in -reach..=reach {
                    let i = center.0 as i64 + di;
                    let j = center.1 as i64 + dj;
                    if i < i64::from(i32::MIN) || j < i64::from(i32::MIN) || i > i64::from(i32::MAX) || j > i64::from(i32::MAX) {
                        continue;
                    }
                    let id = TileId(i as i32, j as i32);
                    if self.contains_tile(id) {
                        out.push(Demand { cpu_required: false, gpu_requested: true,
                            tile: id,
                            required,
                            priority: tier * 1000 + (di * di + dj * dj) as u64,
                        });
                    }
                }
            }
        }
        Ok(out)
    }
}

/// Bound the sum of retained components before adding to the cache. Encoded reads
/// are separately bounded by AssetSource; a host also limits concurrent builders.
pub fn checked_bytes(parts: impl IntoIterator<Item = usize>) -> Result<usize> {
    let mut bytes = 0usize;
    for part in parts {
        bytes = bytes
            .checked_add(part)
            .ok_or_else(|| anyhow::anyhow!("tile byte count overflow"))?;
    }
    ensure!(
        bytes <= MAX_ASSET_BYTES * 4,
        "prepared tile exceeds decoded byte budget"
    );
    Ok(bytes)
}

#[cfg(test)]
mod signed_grid_tests {
    use super::*;
    #[test]
    fn whole_page_eviction_transfers_upload_and_fine_credit_through_ack() {
        let mut c=Cache::new(Budget{tiles:2,jobs:2,cpu_bytes:100,gpu_bytes:100}).unwrap();
        let row=|i| Demand{tile:TileId(i,0),priority:0,required:true,cpu_required:true,gpu_requested:true};
        c.reconcile([row(0),row(1)]).unwrap();
        let old=c.requests();
        for &t in &old {assert!(c.finish(t,Ok(((),50))));}
        assert!(c.coarse_ready(old[0],40));
        assert!(c.fine_ready(old[0],20));
        assert!(c.reserve_upload(old[1],40));
        assert!(c.reconcile_fenced([row(2)],&[],101).is_err());
        assert!(c.playable(old[0].tile));
        assert_eq!(c.counts().external_gpu_bytes,0);
        let retired=c.reconcile_fenced([row(2)],&[],10).unwrap();
        assert_eq!(retired.tickets.len(),2);
        let fence=retired.fence.unwrap();
        assert_eq!((fence.0.bytes(),fence.1.bytes()),(100,10));
        let next=c.requests()[0];
        assert!(c.finish(next,Ok(((),10))));
        assert!(!c.reserve_upload(next,1));
        assert!(c.set_memory_limits(90,99).is_err());
        assert_eq!(c.cpu_limit(),100);
        drop(fence);
        assert_eq!(c.counts().cpu_bytes,10);
        assert!(c.reserve_upload(next,100));
    }
    #[test]
    fn actual_sign_candidate_fits_only_its_new_mapped_buffers_and_retains_current_credit(){
        let mut cache=Cache::<()>::new(Budget{tiles:1,jobs:1,cpu_bytes:8,gpu_bytes:949402044}).unwrap();
        let home=TileId(52,61);cache.reconcile([Demand{tile:home,required:true,cpu_required:true,gpu_requested:true,priority:0}]).unwrap();let ticket=cache.requests()[0];assert!(cache.finish(ticket,Ok(((),1))));assert!(cache.coarse_ready(ticket,393331352));
        let others=cache.reserve_temporary_gpu(555975092-40142520).unwrap();let mut current=cache.reserve_temporary_gpu(40142520).unwrap();
        assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,95600);assert!(cache.reserve_temporary_gpu(154176).is_none());
        let candidate=cache.reserve_temporary_gpu(77088).expect("actual single mapped candidate fits beside paid current");
        assert_eq!(current.bytes(),40142520);drop(candidate);assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,95600,"cancel returns only candidate credit; current never refunded");
        let mut candidate=cache.reserve_temporary_gpu(77088).unwrap();
        // Renderer waits its real Queue before publishing/retiring old buffers.
        // Model that acknowledgement here; this is a CPU ledger check only.
        current.prepare_transfer(&mut candidate,40142520).unwrap().publish();assert_eq!(current.bytes(),40142520);assert_eq!(candidate.bytes(),77088);
        drop(candidate);assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,95600);assert!(cache.playable(home));
        let mut addition=cache.reserve_temporary_gpu(77088).unwrap();current.prepare_transfer(&mut addition,40142520+77088).unwrap().publish();
        assert_eq!(current.bytes(),40142520+77088,"new actor joins beside all retained current meshes/art");assert_eq!(addition.bytes(),0);assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,18512);drop(addition);
        drop(current);drop(others);assert_eq!(cache.counts().external_gpu_bytes,0);assert_eq!(cache.counts().gpu_bytes,393331352);
    }
    #[test]
    fn retired_payload_needs_new_cpu_credit_and_never_restores_gpu_readiness() {
        let mut c = Cache::<u32>::new(Budget {tiles:1,jobs:1,cpu_bytes:64,gpu_bytes:16}).unwrap();
        let tile = TileId(2, 3);
        let d = || Demand {tile,required:true,cpu_required:true,gpu_requested:true,priority:0};
        c.reconcile([d()]).unwrap();
        let old = c.requests()[0];
        assert!(c.finish(old,Ok((13,48))));
        assert!(c.coarse_ready(old,12));
        let mut saved = None;
        let retired = c.reconcile_fenced_with_retirement([], &[], 8, |ledger,row| {
            assert!(ledger.resident(tile).is_none());
            assert!(ledger.reserve_temporary_cpu(57).is_none());
            saved = Some((row.payload.unwrap(),ledger.reserve_temporary_cpu(row.cpu_bytes).unwrap()));
        }).unwrap();
        assert_eq!(retired.tickets,vec![old]);
        assert_eq!(c.counts().cpu_bytes,56);
        assert_eq!(c.counts().external_gpu_bytes,12);
        c.reconcile([d()]).unwrap();
        let new = c.requests()[0];
        assert_ne!(old,new);
        assert_eq!(c.resident(tile).unwrap().readiness,Readiness::Loading);
        let (p,credit) = saved.unwrap();
        assert_eq!(p,13);
        drop(retired);
        assert_eq!(c.counts().external_gpu_bytes,0);
        drop(credit);
        assert!(c.finish(new,Ok((p,48))));
        assert_eq!(c.resident(tile).unwrap().readiness,Readiness::Collision);
    }
    #[test]
    fn actual_required_sign_overlap_precedes_optional_detail_and_survives_queue_cancel(){
        let capacity=949402044;
        let mut cache=Cache::<()>::new(Budget{tiles:1,jobs:1,cpu_bytes:8,gpu_bytes:capacity}).unwrap();
        let home=TileId(52,61);
        cache.reconcile([Demand{tile:home,required:true,cpu_required:true,gpu_requested:true,priority:0}]).unwrap();
        let ticket=cache.requests()[0];assert!(cache.finish(ticket,Ok(((),1))));
        // Actual R187 current invoice before policy correction: no old/current
        // protected upload may be removed simply because its gameplay flag differs.
        assert!(cache.coarse_ready(ticket,365730280));
        let mut current=cache.reserve_temporary_gpu(39515256).unwrap();
        let others=cache.reserve_temporary_gpu(583667532-39515256).unwrap();
        assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,4232);
        assert!(cache.reserve_temporary_gpu(19008).is_none());
        assert!(cache.playable(home));assert_eq!(cache.counts().gpu_bytes,365730280);
        // Recreate the policy's earlier admission point: the optional new bank
        // has not yet been allocated. Its 652212B can only return after authentic
        // retirement when outside the render union; the host never drops this
        // captured protected tile. Here model that earlier-before-allocation point.
        drop(current);drop(others);
        let mut earlier=Cache::<()>::new(Budget{tiles:1,jobs:1,cpu_bytes:8,gpu_bytes:capacity}).unwrap();
        earlier.reconcile([Demand{tile:home,required:true,cpu_required:true,gpu_requested:true,priority:0}]).unwrap();
        let t=earlier.requests()[0];assert!(earlier.finish(t,Ok(((),1))));
        assert!(earlier.coarse_ready(t,365730280-652212));
        current=earlier.reserve_temporary_gpu(39515256).unwrap();
        let others=earlier.reserve_temporary_gpu(583667532-39515256).unwrap();
        // Captured candidate432 vertices *44B, genuine configured32-body pool.
        let future=19008*32;
        let mut overlap=earlier.reserve_temporary_gpu(future).unwrap();
        assert!(!earlier.add_fine_gpu_bytes(t,652212),"paid mandatory future quota precedes optional detail");
        let cancelled=overlap.split_owned(19008).unwrap();drop(cancelled);
        assert_eq!(current.bytes(),39515256);assert!(earlier.resize_unused_gpu_claim(&mut overlap,future));
        let mut candidate=overlap.split_owned(19008).unwrap();
        current.prepare_transfer(&mut candidate,39515256+19008).unwrap().publish();
        assert_eq!(candidate.bytes(),0);drop(candidate);
        assert!(earlier.resize_unused_gpu_claim(&mut overlap,future));
        // A newly observed larger future pool may remain partly funded. The
        // genuine next candidate can still use existing paid quota; unchanged
        // live actors need no new allocation and must not wait for future room.
        assert!(!earlier.resize_unused_gpu_claim(&mut overlap,2*future));assert_eq!(overlap.bytes(),future);
        let mut next=overlap.split_owned(19008).unwrap();
        current.prepare_transfer(&mut next,39515256+2*19008).unwrap().publish();drop(next);
        assert!(!earlier.resize_unused_gpu_claim(&mut overlap,2*future));
        let unchanged=overlap.split_owned(0).unwrap();drop(unchanged);
        assert!(!earlier.add_fine_gpu_bytes(t,652212));
        let before=earlier.counts().external_gpu_bytes;
        let foreign=Cache::<()>::new(Budget{gpu_bytes:capacity,..Default::default()}).unwrap();
        assert!(!foreign.resize_unused_gpu_claim(&mut overlap,0));assert_eq!(earlier.counts().external_gpu_bytes,before);
        assert!(earlier.playable(home));assert_eq!(earlier.counts().gpu_bytes,365730280-652212);
        drop(overlap);drop(current);drop(others);assert_eq!(earlier.counts().external_gpu_bytes,0);
        assert_eq!(earlier.counts().gpu_bytes,365730280-652212);
    }
    #[test]
    fn same_cache_gpu_replacement_counts_pending_pages_and_transfers_without_gap() {
        // A genuine required union fits100, but an optional60-byte image
        // blocks it. Its CPU/support ticket survives render-only retirement;
        // the GPU claim cannot reuse that image's charge before Queue release.
        {
            let mut c=Cache::<()>::new(Budget{tiles:3,jobs:3,cpu_bytes:128,gpu_bytes:100}).unwrap();
            let a=TileId(0,0);let sun=TileId(1,0);let optional=TileId(2,0);
            let row=|tile,required|Demand{tile,required,cpu_required:true,gpu_requested:true,priority:0};
            c.reconcile_render_union([row(a,true),row(sun,false),row(optional,false)],&[a,sun]).unwrap();
            for ticket in c.requests(){assert!(c.finish(ticket,Ok(((),8))));}
            let at=c.resident(a).unwrap().ticket;let st=c.resident(sun).unwrap().ticket;let ot=c.resident(optional).unwrap().ticket;
            assert!(c.reserve_upload(ot,60));assert!(c.coarse_ready(ot,60));
            assert!(c.reserve_temporary_gpu(60).is_none());
            assert!(!c.defer_optional_render(at));assert!(c.defer_optional_render(ot));
            let queued=c.retire_render(ot).unwrap();
            assert_eq!(c.resident(optional).unwrap().ticket,ot);assert!(c.resident(optional).unwrap().payload.is_some());assert!(c.resident(optional).unwrap().cpu_required());assert_eq!(c.resident(optional).unwrap().readiness,Readiness::Collision);
            assert!(c.reserve_temporary_gpu(60).is_none());drop(queued);
            let mut claim=c.reserve_temporary_gpu(60).unwrap();
            assert!(!c.resize_unused_gpu_claim(&mut claim,101));assert_eq!(claim.bytes(),60);
            assert!(c.reserve_temporary_gpu(41).is_none());
            assert!(c.reserve_upload_from_claim(at,40,&mut claim));assert_eq!((claim.bytes(),c.counts().gpu_bytes,c.counts().external_gpu_bytes),(20,40,20));
            assert!(c.coarse_ready(at,40));assert!(c.reserve_upload_from_claim(st,20,&mut claim));assert_eq!(claim.bytes(),0);assert!(c.coarse_ready(st,20));
            assert!(!c.resident(sun).unwrap().required(),"a protected caster is independent of gameplay readiness");
            let foreign=Cache::<()>::new(Budget{tiles:1,jobs:1,cpu_bytes:8,gpu_bytes:100}).unwrap();let mut wrong=foreign.reserve_temporary_gpu(1).unwrap();
            assert!(!c.resize_unused_gpu_claim(&mut wrong,0));assert!(!c.reserve_upload_from_claim(ot,1,&mut wrong));assert_eq!(wrong.bytes(),1);
            assert_eq!(c.counts().gpu_bytes,60);assert!(c.resize_unused_gpu_claim(&mut claim,0));
            // Mandatory Scene candidate needs its FULL retained allocation
            // beside the accepted image, not merely its eventual size delta.
            assert!(c.resize_unused_gpu_claim(&mut claim,30));
            let stale=Ticket{generation:at.generation+1,..at};
            assert!(!c.add_fine_gpu_from_claim(stale,30,&mut claim));
            assert!(!c.add_fine_gpu_from_claim(at,1,&mut wrong));
            assert_eq!(claim.bytes(),30);assert_eq!(c.counts().gpu_bytes,60);
            assert!(c.add_fine_gpu_from_claim(at,30,&mut claim));
            assert_eq!((claim.bytes(),c.counts().gpu_bytes,c.counts().external_gpu_bytes),(0,90,0));
            assert!(c.reserve_temporary_gpu(11).is_none());
            assert!(c.retire_fine_gpu_bytes(stale,30).is_err());
            let cancelled=c.retire_fine_gpu_bytes(at,30).unwrap();
            assert_eq!((c.counts().gpu_bytes,c.counts().external_gpu_bytes),(60,30));
            assert_eq!(c.resident(a).unwrap().ticket,at);assert!(c.playable(a));
            assert!(c.reserve_temporary_gpu(11).is_none(),"cancelled buffers stay charged until their actual ACK");
            drop(cancelled);
            assert_eq!((c.counts().gpu_bytes,c.counts().external_gpu_bytes),(60,0));
            // Successful publication keeps OLD queued buffers charged too;
            // no admission can spend the old image before its real ACK.
            assert!(c.resize_unused_gpu_claim(&mut claim,30));
            assert!(c.add_fine_gpu_from_claim(at,30,&mut claim));
            let key=c.begin_replacement(at,0).unwrap();
            let mut permit=c.reserve_temporary_cpu(32).unwrap();
            let retired=c.prepare_reserved_replacement(&key,8,30,&mut permit).unwrap().publish_retiring_gpu(());
            assert_eq!(retired.bytes(),40);
            assert_eq!((c.counts().gpu_bytes,c.counts().external_gpu_bytes),(50,40));
            assert_eq!(c.resident(a).unwrap().ticket,key.next());assert!(c.playable(a));
            assert!(c.reserve_temporary_gpu(11).is_none());
            drop(retired);drop(permit);
            assert_eq!((c.counts().gpu_bytes,c.counts().external_gpu_bytes),(50,0));
        }
        // Render-only caster ownership outranks optional rows without changing
        // CPU or gameplay flags, and refusal leaves accepted residents intact.
        {
            let mut c=Cache::<()>::new(Budget{tiles:1,jobs:1,cpu_bytes:128,gpu_bytes:100}).unwrap();
            let caster=TileId(1,0);let optional=TileId(0,0);
            let row=|tile,priority|Demand{tile,priority,required:false,cpu_required:false,gpu_requested:true};
            c.reconcile_render_union([row(optional,0),row(caster,99)],&[caster]).unwrap();
            assert!(c.resident(optional).is_none());let before=c.resident(caster).unwrap().ticket;
            assert!(!c.resident(caster).unwrap().required());assert!(!c.resident(caster).unwrap().cpu_required());
            assert!(c.reconcile_render_union([row(optional,0),row(caster,99)],&[caster,optional]).is_err());
            assert_eq!(c.resident(caster).unwrap().ticket,before);
        }
        let budget=Budget{tiles:2,jobs:1,cpu_bytes:128,gpu_bytes:100};
        let mut cache=Cache::<()>::new(budget).unwrap();
        cache.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:TileId(0,0),priority:0,required:true}]).unwrap();
        let ticket=cache.requests()[0];assert!(cache.finish(ticket,Ok(((),8))));
        assert!(cache.reserve_upload(ticket,30)); // unpublished allocation counts too
        {
            let mut combined=cache.reserve_temporary_gpu(60).unwrap();
            let queued=combined.split_owned(20).unwrap();
            assert_eq!((combined.bytes(),queued.bytes()),(40,20));
            assert_eq!(cache.counts().external_gpu_bytes,60);
            assert!(combined.split_owned(41).is_err());
            assert_eq!((combined.bytes(),cache.counts().external_gpu_bytes),(40,60));
            assert!(cache.owns_temporary_gpu(&combined)&&cache.owns_temporary_gpu(&queued));
            drop(combined);assert_eq!(cache.counts().external_gpu_bytes,20);
            drop(queued);assert_eq!(cache.counts().external_gpu_bytes,0);
        }
        let mut current=cache.reserve_temporary_gpu(40).unwrap();
        assert!(cache.reserve_temporary_gpu(31).is_none());
        let mut candidate=cache.reserve_temporary_gpu(30).unwrap();
        assert!(!cache.reserve_upload(ticket,31));
        assert_eq!(cache.counts().external_gpu_bytes,70);
        assert!(cache.owns_temporary_gpu(&current));
        let other=Cache::<()>::new(budget).unwrap();
        let mut foreign=other.reserve_temporary_gpu(10).unwrap();
        assert!(current.prepare_transfer(&mut foreign,50).is_err());
        {let _cancel=current.prepare_transfer(&mut candidate,50).unwrap();}
        assert_eq!((current.bytes(),candidate.bytes()),(40,30));
        current.prepare_transfer(&mut candidate,50).unwrap().publish();
        assert_eq!((current.bytes(),candidate.bytes()),(50,20));
        assert_eq!(cache.counts().external_gpu_bytes,70); // no drop/reserve gap
        drop(candidate);assert_eq!(cache.gpu_limit(),50);
        assert!(cache.coarse_ready(ticket,30));assert!(cache.fine_ready(ticket,20));
        assert!(!cache.add_fine_gpu_bytes(ticket,1));
        let mut empty=cache.reserve_temporary_gpu(0).unwrap();
        current.prepare_transfer(&mut empty,20).unwrap().publish();
        assert_eq!(cache.counts().external_gpu_bytes,20);assert_eq!(cache.gpu_capacity(),100);
        drop(current);assert_eq!(cache.counts().external_gpu_bytes,0);
        assert!(cache.add_fine_gpu_bytes(ticket,50));
    }
    #[test]
    fn signed_keys_preserve_positive_format_and_bound_span_work() {
        assert_eq!(std::mem::size_of::<TileId>(),8);
        assert_eq!(serde_json::to_string(&TileId(52,61)).unwrap(),"[52,61]");
        assert_eq!(serde_json::to_string(&TileId(-1,2)).unwrap(),"[-1,2]");
        assert_ne!(TileId(-1,2),TileId(1,2));
        assert_eq!(TileId(-1,1).cells_through(TileId(1,3)),Some(9));
        assert_eq!(TileId(1,1).cells_through(TileId(-1,3)),None);
        assert_eq!(TileId(i32::MIN,i32::MIN).cells_through(TileId(i32::MAX,i32::MAX)),None);
    }
#[test]
fn cpu_constructor_support_and_queue_retirement_preserve_the_same_owner() {
    let demand = |i:i32, required| Demand { tile:TileId(i,0), priority:i as u64, required, cpu_required:false, gpu_requested:true };
    assert_eq!(std::mem::size_of::<Demand>(),24);
    let mut c = Cache::new(Budget { tiles:3, jobs:3, cpu_bytes:100, gpu_bytes:100 }).unwrap();
    let cpu = |i| Demand { tile:TileId(i,0), priority:0, required:false, cpu_required:true, gpu_requested:false };
    c.reconcile([cpu(0),demand(1,true)]).unwrap();
    assert_eq!(c.counts().required_missing,2); // missing CPU is never ready
    let work=c.requests();
    let a=*work.iter().find(|t|t.tile==TileId(0,0)).unwrap();
    let b=*work.iter().find(|t|t.tile==TileId(1,0)).unwrap();
    let floor=Arc::new("authenticated prepared floor");
    assert!(c.finish(a,Ok((floor.clone(),10))));
    assert!(c.finish(b,Ok((Arc::new("rendered world"),10))));
    assert!(!c.reserve_upload(a,1)); // CPU-only demand cannot allocate a GPU page
    assert!(!c.playable(a.tile));
    assert_eq!(c.counts().required_missing,1); // only genuine GPU consumer remains
    assert!(c.reserve_upload(b,90));assert!(c.coarse_ready(b,90));
    assert_eq!(c.counts().required_missing,0);
    assert!(c.retire_render(b).is_err()); // actual render demand cannot be retired
    c.reconcile([cpu(0),cpu(1),demand(2,true)]).unwrap();
    let next=c.requests()[0];assert!(c.finish(next,Ok((Arc::new("next view"),10))));
    let queued_credit=c.retire_render(b).unwrap();
    assert_eq!(queued_credit.bytes(),90);
    assert!(!c.playable(b.tile));
    assert_eq!(c.resident(b.tile).unwrap().ticket,b);
    assert_eq!(c.counts().gpu_bytes,0);assert_eq!(c.counts().external_gpu_bytes,90);
    assert!(!c.reserve_upload(next,20)); // old queued work still owns the credit
    assert!(Arc::ptr_eq(c.resident(a.tile).unwrap().payload.as_ref().unwrap(),&floor));
    assert_eq!(c.counts().cpu_bytes,30);
    assert!(c.replacement_room_candidates(80, |_| false).is_none());
    assert!(!c.retire_optional_for_replacement(a));
    drop(queued_credit); // the host performs this only on actual Queue acknowledgement
    assert!(c.reserve_upload(next,20));assert!(c.coarse_ready(next,20));
    assert_eq!(c.counts().required_missing,0);
    // Merge CPU retention and actual render interest without losing either.
    c.reconcile([cpu(0),demand(0,true),cpu(1),demand(2,true)]).unwrap();
    assert!(c.resident(a.tile).unwrap().cpu_required());
    assert!(c.resident(a.tile).unwrap().gpu_requested());
    assert_eq!(c.counts().required_missing,1);
    assert!(c.coarse_ready(a,1));assert_eq!(c.counts().required_missing,0);
    let before=c.resident(a.tile).unwrap().ticket;
    assert!(c.reconcile((0..4).map(cpu)).is_err()); // no protected-floor truncation
    assert_eq!(c.resident(a.tile).unwrap().ticket,before);
    // R197: a genuine partial optional upload remains CPU-required when the
    // cold worker withdraws view demand. Publication must refuse; transfer its
    // whole reserved resident+window into a Queue owner without a refund gap.
    let mut partial=Cache::new(Budget{tiles:1,jobs:1,cpu_bytes:100,gpu_bytes:512*1024*1024}).unwrap();
    let external=partial.reserve_temporary_gpu(502_674_586).unwrap();
    partial.reconcile([demand(0,false)]).unwrap();let t=partial.requests()[0];
    assert!(partial.finish(t,Ok((floor.clone(),10))));
    assert!(partial.reserve_upload(t,6_791_992+1_261_512));
    partial.reconcile([cpu(0)]).unwrap();
    assert!(!partial.coarse_ready(t,6_791_992));
    let prior=partial.counts();let queued=partial.retire_render(t).unwrap();
    assert_eq!(queued.bytes(),8_053_504);assert!(queued.bytes()-6_791_992>=767_602);
    let after=partial.counts();assert_eq!(prior.gpu_bytes+prior.external_gpu_bytes,after.gpu_bytes+after.external_gpu_bytes);
    assert_eq!(partial.resident(t.tile).unwrap().ticket,t);assert!(Arc::ptr_eq(partial.resident(t.tile).unwrap().payload.as_ref().unwrap(),&floor));
    assert_eq!(partial.counts().cpu_bytes,10);assert!(!partial.playable(t.tile));
    partial.reconcile([demand(0,true),cpu(0)]).unwrap();
    drop(queued); // Only the real renderer Queue callback permits this refund.
    assert!(partial.reserve_upload(t,8_053_504));assert!(partial.coarse_ready(t,6_791_992));
    assert!(partial.playable(t.tile));drop(external);
}

}
