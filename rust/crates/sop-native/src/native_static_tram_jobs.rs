//! Optional cold static tram projections under the existing tile cache budget.
//! No IO, clock or gameplay readiness. Root supplies the actual cache and GPU.
use sop_render::{Renderer, static_tram::Upload};
use sop_world::static_tram::Kind;
use sop_world::{
    bounded::World,
    chunks::Chunk,
    facade_shade::{self, Ground, Limits, RasterProjection, Source},
    streaming::{Cache, Ticket, TileId},
    tile_job::{PreparedTile, physics_budget::beside_tile_bytes},
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::borrow::Cow;
const MAX_HOMES: usize = 49;
#[path="tram_budget.rs"]
mod budget;
pub const MAX_OUTPUT_CPU_BYTES: usize = budget::HARD;
/// Fixed two-coordinator allowance covers bounded row/signature/error capacities
/// and retained renderer overlay descriptors, charged once in the actual Cache.
pub const COORDINATORS_CPU_BYTES: usize = 512 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Limit,
    Allocation,
    Stale,
    Sequence,
    Accounting,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "static tram projection coordinator: {self:?}")
    }
}
impl std::error::Error for Error {}
fn message(e: impl std::fmt::Display) -> String {
    struct Bounded(String);
    impl std::fmt::Write for Bounded {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            let mut n = (1024 - self.0.len()).min(s.len());
            while !s.is_char_boundary(n) {
                n -= 1
            }
            self.0.push_str(&s[..n]);
            Ok(())
        }
    }
    let mut out = Bounded(String::with_capacity(1024));
    let _ = std::fmt::write(&mut out, format_args!("{e}"));
    out.0
}
#[derive(Clone)]
struct Seen {
    ticket: Ticket,
    digest: [u8; 32],
    world: Weak<World>,
    chunks: Weak<Vec<Chunk>>,
    proof: Option<Weak<sop_world::physics_source::Prepared>>,
    tram: Option<sop_world::static_tram::Identity>,
}
impl Seen {
    fn new(ticket: Ticket, p: &PreparedTile, source: bool) -> Self {
        Self {
            ticket,
            digest: p.source_digest,
            world: Arc::downgrade(&p.world),
            chunks: Arc::downgrade(&p.chunks),
            proof: Ground::fallback_source(p).map(Arc::downgrade),
            tram: if source {
                p.static_tram
                    .as_ref()
                    .ok()
                    .and_then(|b| b.as_deref())
                    .map(|b| b.identity())
            } else {
                None
            },
        }
    }
    fn same_base(&self, b: &Self) -> bool {
        self.ticket == b.ticket
            && self.world.ptr_eq(&b.world)
            && self.chunks.ptr_eq(&b.chunks)
            && match (&self.proof, &b.proof) {
                (None, None) => true,
                (Some(a), Some(b)) => a.ptr_eq(b),
                _ => false,
            }
    }
    fn base_current(&self, c: &Cache<PreparedTile>) -> bool {
        c.resident(self.ticket.tile)
            .filter(|r| r.ticket == self.ticket)
            .and_then(|r| r.payload.as_ref())
            .is_some_and(|p| {
                self.world.ptr_eq(&Arc::downgrade(&p.world))
                    && self.chunks.ptr_eq(&Arc::downgrade(&p.chunks))
                    && match (&self.proof, Ground::fallback_source(p)) {
                        (None, None) => true,
                        (Some(a), Some(b)) => a.ptr_eq(&Arc::downgrade(b)),
                        _ => false,
                    }
            })
    }
    fn current(&self, c: &Cache<PreparedTile>) -> bool {
        c.resident(self.ticket.tile)
            .filter(|r| r.ticket == self.ticket)
            .and_then(|r| r.payload.as_ref())
            .is_some_and(|p| {
                p.source_digest == self.digest
                    && self.base_current(c)
                    && self.tram.is_none_or(|f| {
                        p.static_tram
                            .as_ref()
                            .ok()
                            .and_then(|p| p.as_deref())
                            .is_some_and(|p| f == p.identity())
                    })
            })
    }
}
/// Capture while the actual old base is still installed. Use before changing its
/// CPU total or payload, not after a same-ticket replacement has occurred.
pub struct OwnerStamp(Seen);
impl OwnerStamp {
    #[allow(
        dead_code,
        reason = "R1 actual replacement publisher consumes this pre-overwrite proof"
    )]
    pub fn new(ticket: Ticket, p: &PreparedTile) -> Self {
        Self(Seen::new(ticket, p, false))
    }
}
#[derive(Clone)]
struct Signature {
    home: Seen,
    grounds: Vec<Seen>,
}
impl Signature {
    fn current(&self, c: &Cache<PreparedTile>) -> bool {
        self.home.current(c) && self.grounds.iter().all(|s| s.current(c))
    }
    fn contains(&self, s: &Seen) -> bool {
        self.home.same_base(s) || self.grounds.iter().any(|g| g.same_base(s))
    }
}
#[derive(Clone)]
pub struct Key {
    scope: Arc<()>,
    serial: u64,
    ticket: Ticket,
    kind: Kind,
}
impl Key {
    pub fn kind(&self) -> Kind {
        self.kind
    }
    fn same(&self, b: &Self) -> bool {
        Arc::ptr_eq(&self.scope, &b.scope) && self.serial == b.serial && self.ticket == b.ticket
    }
}
struct Pending {
    progress: Arc<AtomicU64>,
    key: Key,
    signature: Signature,
    cancel: Arc<AtomicBool>,
}
struct Row {
    home: Seen,
    needed: Vec<TileId>,
    attempted: bool,
    ready: Option<Arc<RasterProjection>>,
    signature: Option<Signature>,
    cpu_bytes: usize,
    gpu: Option<(Upload, sop_render::PageRetirement)>,
    error: Option<String>,
    gpu_error: Option<String>,
}
struct Plan {
    scope: Arc<()>,
    signature: Signature,
    grounds: Vec<Ground>,
}

pub struct Work<R> {
    progress: Arc<AtomicU64>,
    key: Key,
    signature: Signature,
    source: Source,
    grounds: Vec<Ground>,
    permit: R,
    cancel: Arc<AtomicBool>,
}
impl<R> Work<R> {
    pub fn key(&self) -> Key {
        self.key.clone()
    }
    pub fn run(self) -> Finished<R> {
        let Self {
            progress,
            key,
            signature,
            source,
            grounds,
            permit,
            cancel,
        } = self;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            facade_shade::prepare_tram_sliced(&source,&grounds,budget::LAYER-2*std::mem::size_of::<usize>(),&||cancel.load(Ordering::Acquire),&|work|{
                progress.store(work,Ordering::Release);
                std::thread::yield_now();
            })
                .map_err(|e|format!("tram actual coverage/visibility inputs: {e}"))
        }))
        .map_err(|_| "static tram projection worker panicked".to_owned())
        .and_then(|r| r.map(Arc::new).map_err(message));
        drop(grounds);
        drop(source);
        Finished {
            key,
            signature,
            result,
            permit: Some(permit),
        }
    }
}
impl<R> Finished<R> {
    pub fn kind(&self) -> Kind {
        self.key.kind
    }
    pub fn ticket(&self) -> Ticket {
        self.key.ticket
    }
}
pub struct Finished<R> {
    key: Key,
    signature: Signature,
    result: Result<Arc<RasterProjection>, String>,
    permit: Option<R>,
}
const WAY_STEPS: u8 = 4;
/// Distance on the ground from a point to the nearest part of these tracks.
fn track_gap(bank: &sop_world::static_tram::Prepared, kind: Kind, point: [f64; 2]) -> Option<f64> {
    bank.parts.iter()
        .filter(|part| part.level == 0 && part.kind == kind && !part.indices.is_empty())
        .map(|part| {
            let [lo, hi] = part.bounds;
            let gap = |v: f64, axis: usize| {
                (f64::from(lo[axis]) - v).max(v - f64::from(hi[axis])).max(0.)
            };
            gap(point[0], 0).hypot(gap(-point[1], 2))
        })
        .min_by(f64::total_cmp)
}
pub struct State {
    kind: Kind,
    scope: Arc<()>,
    serial: u64,
    rows: Vec<Row>,
    pending: Option<Pending>,
    backpressure: Option<&'static str>,
}
impl State {
    pub fn new(kind: Kind) -> Result<Self, Error> {
        if !matches!(kind, Kind::Rail | Kind::Trambed) {
            return Err(Error::Sequence);
        }
        let rows = Vec::new();
        Ok(Self {
            kind,
            scope: Arc::new(()),
            serial: 0,
            rows,
            pending: None,
            backpressure: None,
        })
    }
    pub fn charged_for(&self, ticket: Ticket) -> usize {
        self.rows
            .iter()
            .find(|r| r.home.ticket == ticket)
            .map_or(0, |r| r.cpu_bytes)
    }
    pub fn uploaded_for(&self, ticket: Ticket) -> bool {
        self.rows
            .iter()
            .find(|r| r.home.ticket == ticket)
            .is_some_and(|r| r.gpu.is_some())
    }
    pub fn pending_jobs(&self) -> usize {
        usize::from(self.pending.is_some())
    }
    /// Borrow current cached failures without constructing projection diagnostics.
    pub fn first_error(&self, cache: &Cache<PreparedTile>) -> Option<&str> {
        self.rows.iter().filter(|row| row.home.current(cache)
            && row.signature.as_ref().is_none_or(|signature|signature.current(cache)))
            .find_map(|row| row.error.as_deref().or(row.gpu_error.as_deref()))
    }
    pub fn cancel_all(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release)
        }
    }
    /// Call together with Cache.reset_render and actual Renderer destruction.
    /// CPU outputs survive. Old GPU receipts NEVER release new owner's charges.
    /// GPU-only retirement after its whole page credit moved to Queue ownership.
    /// Keep genuine CPU recipes and their existing charges for later demand.
    pub fn retire_render(&mut self, ticket: Ticket, renderer: &mut Renderer) {
        for row in &mut self.rows {
            if row.home.ticket == ticket {
                if let Some((upload, _)) = row.gpu.take() {
                    renderer.forget_static_tram(&upload);
                }
                row.gpu_error = None;
            }
        }
    }
    pub fn reset_render(&mut self) {
        for row in &mut self.rows {
            row.gpu = None;
            row.gpu_error = None
        }
    }
    fn release(
        row: &mut Row,
        cache: &mut Cache<PreparedTile>,
        renderer: Option<&mut Renderer>,
    ) -> Result<(), Error> {
        let base_current = row.home.base_current(cache);
        if let Some((upload, fence)) = row.gpu.take()
            && let Some(renderer) = renderer
            && renderer.owns_static_tram_upload(&upload)
        {
            renderer.forget_static_tram(&upload);
            if base_current {
                fence.retire(renderer,cache,upload.ticket(),upload.bytes()).map_err(|_|Error::Accounting)?;
            }
        }
        // Renderer ownership is Weak. Destroy the retained CPU payload before
        // refunding its actual resident invoice, including cancellation and
        // receiver/source replacement paths.
        row.ready = None;
        if row.cpu_bytes != 0 {
            // A new base may already have removed the old charge. Never subtract
            // from it merely because the numerical tile ticket is unchanged.
            if base_current && !cache.release_fine_cpu_bytes(row.home.ticket, row.cpu_bytes) {
                return Err(Error::Accounting);
            }
            row.cpu_bytes = 0;
        }
        if row.signature.take().is_some() {
            row.error = None;
            row.gpu_error = None;
        }
        Ok(())
    }
    pub fn before_replace(
        &mut self,
        old: &OwnerStamp,
        cache: &mut Cache<PreparedTile>,
        mut renderer: Option<&mut Renderer>,
    ) -> Result<(), Error> {
        if !old.0.base_current(cache) {
            return Err(Error::Stale);
        }
        if let Some(p) = &self.pending
            && p.signature.contains(&old.0)
        {
            p.cancel.store(true, Ordering::Release)
        }
        for row in &mut self.rows {
            if row.signature.as_ref().is_some_and(|s| s.contains(&old.0)) {
                Self::release(row, cache, renderer.as_deref_mut())?;
                row.attempted = false;
            }
        }
        Ok(())
    }
    /// Residency/actual CPU receipt changes only; no clock or frame geometry work.
    #[cfg(test)]
    pub fn reconcile(
        &mut self,
        cache: &mut Cache<PreparedTile>,
        renderer: Option<&mut Renderer>,
    ) -> Result<(), Error> {
        self.reconcile_receivers(cache,renderer,&[])
    }
    /// Explicit ground/query-only tickets keep their complete World/IR while
    /// projection waits for an actual image demand. Retained images stay sources.
    pub fn reconcile_receivers(
        &mut self,cache:&mut Cache<PreparedTile>,mut renderer:Option<&mut Renderer>,receiver_only:&[Ticket],
    )->Result<(),Error>{
        if let Some(p) = &self.pending
            && (!p.signature.current(cache)||receiver_only.contains(&p.signature.home.ticket))
        {
            p.cancel.store(true, Ordering::Release)
        }
        let mut i = 0;
        while i < self.rows.len() {
            if !self.rows[i].home.current(cache)||receiver_only.contains(&self.rows[i].home.ticket) {
                Self::release(&mut self.rows[i], cache, renderer.as_deref_mut())?;
                self.rows.remove(i);
                continue;
            }
            if self.rows[i]
                .signature
                .as_ref()
                .is_some_and(|s| !s.current(cache))
            {
                Self::release(&mut self.rows[i], cache, renderer.as_deref_mut())?;
                self.rows[i].attempted = false;
            }
            i += 1;
        }
        for r in cache.residents() {
            if receiver_only.contains(&r.ticket){continue;}
            let Some(p) = &r.payload else { continue };
            let Some(bank) = p.static_tram.as_ref().ok().and_then(|p| p.as_deref()) else {
                continue;
            };
            if !bank
                .parts
                .iter()
                .any(|c| c.level == 0 && c.kind == self.kind && !c.indices.is_empty())
            {
                continue;
            }
            if self.rows.iter().any(|row| row.home.ticket == r.ticket) {
                continue;
            }
            if self.rows.len() == MAX_HOMES {
                return Err(Error::Limit);
            }
            if self.rows.is_empty() {
                self.rows
                    .try_reserve_exact(MAX_HOMES)
                    .map_err(|_| Error::Allocation)?;
            }
            let (needed, error) =
                match facade_shade::needed_tram_tiles(p, self.kind, Limits::default()) {
                    Ok(n) => (n, None),
                    Err(e) => (Vec::new(), Some(message(e))),
                };
            self.rows.push(Row {
                home: Seen::new(r.ticket, p, true),
                needed,
                attempted: error.is_some(),
                ready: None,
                signature: None,
                cpu_bytes: 0,
                gpu: None,
                error,
                gpu_error: None,
            });
        }
        Ok(())
    }
    /// Demand planning borrows an already qualified current row. A newly
    /// promoted render source computes the same bounded footprint once; no
    /// receiver-only bank is selected merely because its payload arrived.
    pub fn receiver_tiles<'a>(&'a self,cache:&Cache<PreparedTile>,ticket:Ticket)->Result<Cow<'a,[TileId]>,Error>{
        let p=cache.resident(ticket.tile).filter(|r|r.ticket==ticket).and_then(|r|r.payload.as_ref()).ok_or(Error::Stale)?;
        if let Some(row)=self.rows.iter().find(|row|row.home.ticket==ticket&&row.home.current(cache)){
            return Ok(Cow::Borrowed(&row.needed));
        }
        facade_shade::needed_tram_tiles(p,self.kind,Limits::default()).map(Cow::Owned).map_err(|_|Error::Limit)
    }
    /// The waiting tracks that the player reaches first. `way` runs from the
    /// player to where the current movement leads, so tracks ahead come before
    /// equally distant ones behind. Only reads: the caller passes the tile on
    /// to `next_work_for`. Tiles with a requested picture come first.
    pub fn next_on_way(
        &self,
        cache: &Cache<PreparedTile>,
        way: [[f64; 2]; 2],
        reach: f64,
    ) -> Option<((bool, f64), Ticket)> {
        self.rows.iter().filter_map(|row| {
            if row.attempted || !row.home.current(cache)
                || !row.needed.iter().all(|id| cache.resident(*id).is_some_and(|r| r.payload.is_some()))
            {
                return None;
            }
            let page = cache.resident(row.home.ticket.tile)?;
            let bank = page.payload.as_ref()?.static_tram.as_ref().ok()?.as_ref()?;
            let [from, to] = way;
            let length = (to[0] - from[0]).hypot(to[1] - from[1]);
            let gap = (0..=WAY_STEPS).filter_map(|i| {
                let t = f64::from(i) / f64::from(WAY_STEPS);
                let at = [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t];
                track_gap(bank, self.kind, at).map(|gap| gap + 0.5 * length * t)
            }).min_by(f64::total_cmp)?;
            (gap <= reach).then_some(((!page.gpu_requested(), gap), row.home.ticket))
        }).min_by(|(a, x), (b, y)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(x.cmp(y)))
    }
    #[cfg(test)]
    pub fn next_work(
        &mut self,
        cache: &Cache<PreparedTile>,
        other_jobs: usize,
    ) -> Result<Option<Work<sop_world::streaming::TemporaryCpu>>, Error> {
        self.next_work_for(cache, other_jobs, None)
    }
    /// A named request must never spend the foreground slot on a different
    /// bank. Receiver signatures, worker admission and CPU loans are shared.
    pub fn next_work_for(
        &mut self,
        cache: &Cache<PreparedTile>,
        other_jobs: usize,
        only: Option<Ticket>,
    ) -> Result<Option<Work<sop_world::streaming::TemporaryCpu>>, Error> {
        self.backpressure = None;
        if self.pending.is_some() {
            return Ok(None);
        }
        // A drive keeps a map tile loading almost all the time, so tracks that
        // waited for an idle queue appeared under the car. The named tracks may
        // use the free slot beside one tile.
        let Some(protected) = beside_tile_bytes(cache, other_jobs, only.is_some()) else {
            return Ok(None);
        };
        for row in &self.rows {
            if only.is_some_and(|ticket| row.home.ticket != ticket)
                || row.attempted || !row.home.current(cache) {
                continue;
            }
            let mut pin = 0usize;
            let mut complete = true;
            for id in &row.needed {
                let Some(r) = cache.resident(*id) else {
                    complete = false;
                    break;
                };
                let Some(p) = &r.payload else {
                    complete = false;
                    break;
                };
                pin =
                    pin.checked_add(p.ground_world_pin_bytes())
                        .and_then(|b| b.checked_add(p.ground_chunks_pin_bytes()))
                        .and_then(|b| {
                            b.checked_add(Ground::fallback_source(p).map_or(0, |p| {
                                p.retained_bytes() + 2 * std::mem::size_of::<usize>()
                            }))
                        })
                        .ok_or(Error::Limit)?;
            }
            if !complete {
                self.backpressure = Some("actual ground cohort unavailable");
                continue;
            }
            let temporary = pin
                .checked_add(Limits::default().bytes)
                .ok_or(Error::Limit)?;
            let Some(permit) = cache.reserve_background_cpu(temporary, protected) else {
                self.backpressure = Some("shared CPU budget");
                continue;
            };
            // Every allocating/copying worker input is prepared AFTER admission.
            let mut grounds = Vec::new();
            grounds
                .try_reserve_exact(row.needed.len())
                .map_err(|_| Error::Allocation)?;
            let mut seen = Vec::new();
            seen.try_reserve_exact(row.needed.len())
                .map_err(|_| Error::Allocation)?;
            for id in &row.needed {
                let r = cache.resident(*id).ok_or(Error::Stale)?;
                let p = r.payload.as_ref().ok_or(Error::Stale)?;
                grounds.push(
                    Ground::from_tile_with_source_proof(r.ticket, p).map_err(|_| Error::Stale)?,
                );
                seen.push(Seen::new(r.ticket, p, false));
            }
            let plan = Plan {
                scope: self.scope.clone(),
                signature: Signature {
                    home: row.home.clone(),
                    grounds: seen,
                },
                grounds,
            };
            return self.begin(plan, cache, permit).map(Some);
        }
        Ok(None)
    }
    fn begin<R>(
        &mut self,
        plan: Plan,
        cache: &Cache<PreparedTile>,
        permit: R,
    ) -> Result<Work<R>, Error> {
        if self.pending.is_some()
            || !Arc::ptr_eq(&self.scope, &plan.scope)
            || !plan.signature.current(cache)
        {
            return Err(Error::Stale);
        }
        let serial = self.serial.checked_add(1).ok_or(Error::Sequence)?;
        let p = cache
            .resident(plan.signature.home.ticket.tile)
            .and_then(|r| r.payload.as_ref())
            .ok_or(Error::Stale)?;
        let source = Source::from_tram(
            plan.signature.home.ticket,
            p,
            self.kind,
            Limits::default(),
            &|| false,
        )
        .map_err(|_| Error::Stale)?;
        let cancel = Arc::new(AtomicBool::new(false));
        let key = Key {
            scope: self.scope.clone(),
            serial,
            ticket: plan.signature.home.ticket,
            kind: self.kind,
        };
        self.serial = serial;
        let progress=Arc::new(AtomicU64::new(0));
        self.pending = Some(Pending {
            progress:progress.clone(),
            key: key.clone(),
            signature: plan.signature.clone(),
            cancel: cancel.clone(),
        });
        if let Some(row) = self.rows.iter_mut().find(|r| r.home.ticket == key.ticket) {
            row.attempted = true;
            row.error = None;
        }
        Ok(Work {
            progress,
            key,
            signature: plan.signature,
            source,
            grounds: plan.grounds,
            permit,
            cancel,
        })
    }
    pub fn complete(
        &mut self,
        mut finished: Finished<sop_world::streaming::TemporaryCpu>,
        cache: &mut Cache<PreparedTile>,
        other_projection_bytes: usize,
    ) -> Result<bool, Error> {
        if !self
            .pending
            .as_ref()
            .is_some_and(|p| p.key.same(&finished.key))
        {
            return Err(Error::Stale);
        }
        let pending = self.pending.take().unwrap();
        if pending.cancel.load(Ordering::Acquire)
            || !pending.signature.current(cache)
            || !finished.signature.current(cache)
        {
            self.retry_unpublished(finished.key.ticket, cache);
            return Ok(false);
        }
        let Some(row) = self
            .rows
            .iter_mut()
            .find(|r| r.home.ticket == finished.key.ticket)
        else {
            return Ok(false);
        };
        row.signature = Some(finished.signature);
        match finished.result {
            Ok(geometry) => {
                let bytes = geometry.retained_bytes() + 2 * std::mem::size_of::<usize>();
                // The actual worker loan covers the unpublished mesh through
                // every owner/cap refusal. Transfer only this output's bytes
                // into its resident owner before releasing the unused loan.
                let permit = finished.permit.as_mut().ok_or(Error::Accounting)?;
                if let Err(reason)=budget::publish(cache,row.home.ticket,bytes,other_projection_bytes,permit) {
                    row.error = Some(format!("{reason}: output={bytes} peer={other_projection_bytes} hard={MAX_OUTPUT_CPU_BYTES}"));
                    return Ok(false);
                }
                row.cpu_bytes = bytes;
                row.ready = Some(geometry);
                Ok(true)
            }
            Err(e) => {
                row.error = Some(e);
                Ok(false)
            }
        }
    }
    fn retry_unpublished(&mut self, ticket: Ticket, cache: &Cache<PreparedTile>) {
        if let Some(row) = self.rows.iter_mut().find(|r| {
            r.home.ticket == ticket
                && r.home.current(cache)
                && r.signature.is_none()
                && r.ready.is_none()
                && r.error.is_none()
                && r.gpu_error.is_none()
        }) {
            row.attempted = false;
        }
    }
    pub fn worker_failed(
        &mut self,
        key: &Key,
        error: String,
        cache: &Cache<PreparedTile>,
    ) -> Result<(), Error> {
        if !self.pending.as_ref().is_some_and(|p| p.key.same(key)) {
            return Err(Error::Stale);
        }
        let pending = self.pending.take().ok_or(Error::Stale)?;
        if pending.cancel.load(Ordering::Acquire) || !pending.signature.current(cache) {
            self.retry_unpublished(key.ticket, cache);
            return Ok(());
        }
        if let Some(row) = self.rows.iter_mut().find(|r| r.home.ticket == key.ticket) {
            row.signature = Some(pending.signature);
            row.error = Some(message(error));
        }
        Ok(())
    }
    /// After the player's own overlay, prefer a committed neighbor whose
    /// projection actually uses the player's ground. Never request a page or
    /// reorder the worker queue here. Upload still owns all budget checks.
    pub fn crossing(
        &self,
        cache: &Cache<PreparedTile>,
        home: Ticket,
        point: [f64; 2],
        drawable: impl Fn(Ticket) -> bool,
    ) -> Option<Ticket> {
        self.rows.iter().filter_map(|row| {
            let ticket = row.home.ticket;
            if ticket == home || row.gpu.is_some() || row.ready.is_none()
                || row.gpu_error.is_some() || !row.needed.contains(&home.tile)
            {
                return None;
            }
            let signature = row.signature.as_ref()?;
            if !signature.grounds.iter().any(|g| g.ticket == home)
                || !signature.current(cache) || !drawable(ticket)
            {
                return None;
            }
            let page = cache.resident(ticket.tile)?;
            if !page.gpu_requested() { return None; }
            let bank = page.payload.as_ref()?.static_tram.as_ref().ok()?.as_ref()?;
            let distance = track_gap(bank, self.kind, point)?;
            Some((distance, ticket))
        }).min_by(|a,b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)))
          .map(|(_,ticket)| ticket)
    }
    pub fn upload(
        &mut self,
        cache: &mut Cache<PreparedTile>,
        renderer: &mut Renderer,
        bytes_left: &mut usize,
        only: Option<Ticket>,
    ) -> Result<(), Error> {
        if !renderer.static_tram_ready() {
            return Ok(());
        }
        for row in &mut self.rows {
            if only.is_some_and(|ticket| ticket != row.home.ticket) {
                continue;
            }
            if cache
                .resident(row.home.ticket.tile)
                .is_none_or(|r| !r.gpu_requested())
                || row.gpu.is_some()
                || row.gpu_error.is_some()
                || !row.signature.as_ref().is_some_and(|s| s.current(cache))
            {
                continue;
            }
            let Some(geometry) = &row.ready else { continue };
            if !renderer.static_tram_page_ready(row.home.ticket) {
                self.backpressure = Some("primary Page preparing");
                continue;
            }
            let bytes = match renderer.can_install_static_tram_overlay(
                row.home.ticket,
                self.kind,
                geometry,
            ) {
                Ok(b) => b,
                Err(e) => {
                    row.gpu_error = Some(message(e));
                    continue;
                }
            };
            if bytes > *bytes_left {
                self.backpressure = Some("frame upload allowance");
                break;
            }
            let Some(fence) = sop_render::PageRetirement::reserve(cache) else {
                self.backpressure = Some("overlay retirement CPU credit");
                break;
            };
            if !cache.add_fine_gpu_bytes(row.home.ticket, bytes) {
                self.backpressure = Some("shared GPU budget");
                break;
            }
            match renderer.install_static_tram_overlay(row.home.ticket, self.kind, geometry) {
                Ok(upload) => {
                    row.gpu = Some((upload, fence));
                    *bytes_left -= bytes;
                }
                Err(e) => {
                    if !cache.release_fine_gpu_bytes(row.home.ticket, bytes) {
                        return Err(Error::Accounting);
                    }
                    row.gpu_error = Some(message(e));
                }
            }
        }
        Ok(())
    }
    // Derive excess from live ticket owners. The shared Cache already
    // charges every byte. This view cannot outlive or double-charge a loan.
    pub fn tile_budgets(&self,peer:&Self)->serde_json::Value {
        let tiles=self.rows.iter().map(|r|r.home.ticket).chain(peer.rows.iter().map(|r|r.home.ticket)
            .filter(|t|!self.rows.iter().any(|r|r.home.ticket==*t)));
        let mut cpu=0;
        let mut gpu=0;
        let mut loans=Vec::new();
        for ticket in tiles {
            let owned=|s:&Self|s.rows.iter().find(|r|r.home.ticket==ticket)
                .map_or((0,0),|r|(r.cpu_bytes,r.gpu.as_ref().map_or(0,|(u,_)|u.bytes())));
            let (a,b)=owned(self);
            let (c,d)=owned(peer);
            let ram=(a+c).saturating_sub(budget::TARGET);
            let vram=(b+d).saturating_sub(budget::TARGET);
            cpu+=ram;
            gpu+=vram;
            if ram!=0||vram!=0{
                loans.push(serde_json::json!({"ticket":ticket,"cpu_bytes":a+c,"gpu_bytes":b+d,"borrowed_cpu":ram,"borrowed_gpu":vram}));
            }
        }
        serde_json::json!({"target_per_domain":budget::TARGET,"cpu_hard":budget::HARD,"borrowed_cpu":cpu,"borrowed_gpu":gpu,"loans":loans})
    }
    pub fn status(&self) -> serde_json::Value {
        let ready = self.rows.iter().filter_map(|r| r.ready.as_ref());
        serde_json::json!({"projection_representation":"Source/actual receivers + exact seam meshes","gpu_visibility_pieces":ready.clone().map(|r|r.pieces().len()).sum::<usize>(),"per_tile_aux_cpu_target":budget::TARGET,"per_tile_aux_cpu_cap":MAX_OUTPUT_CPU_BYTES,"slice_work":facade_shade::SLICE_WORK,"max_slices":facade_shade::MAX_SLICES,"pending_progress":self.pending.as_ref().map(|p|p.progress.load(Ordering::Acquire)),"completed_yields":ready.clone().map(|r|r.metrics().work/facade_shade::SLICE_WORK).sum::<u64>(),"pending_jobs":self.pending_jobs(),"source_tiles":self.rows.len(),"ready_tiles":self.rows.iter().filter(|r|r.ready.is_some()).count(),"uploaded_tiles":self.rows.iter().filter(|r|r.gpu.is_some()).count(),"cpu_bytes":self.rows.iter().map(|r|r.cpu_bytes).sum::<usize>(),"source_faces":ready.clone().map(|r|r.metrics().source_triangles).sum::<usize>(),"plane_crossings":ready.clone().map(|r|r.metrics().plane_crossings).sum::<usize>(),"subfaces":ready.clone().map(|r|r.metrics().subfaces).sum::<usize>(),"vertices":ready.clone().map(|r|r.stored_vertices()).sum::<usize>(),"indices":ready.clone().map(|r|r.draw_indices()).sum::<usize>(),"preparation_peak":ready.clone().map(|r|r.metrics().preparation_bytes).max().unwrap_or(0),"work":ready.clone().map(|r|r.metrics().work).sum::<u64>(),"source_seam_cells":ready.clone().map(|r|r.metrics().source_seam_cells).sum::<usize>(),"source_seam_area":ready.clone().map(|r|r.metrics().source_seam_area).sum::<f64>(),"quantized_area":ready.clone().map(|r|r.metrics().quantized_area).sum::<f64>(),"collapsed_area":ready.clone().map(|r|r.metrics().collapsed_area).sum::<f64>(),"max_quantized_width":ready.clone().map(|r|r.metrics().max_quantized_width).fold(0.,f64::max),"max_quantized_ulp":ready.clone().map(|r|r.metrics().max_quantized_ulp).fold(0.,f64::max),"bookkeeping_bytes":std::mem::size_of::<Self>()+self.rows.capacity()*std::mem::size_of::<Row>()+self.rows.iter().map(|r|r.needed.capacity()*std::mem::size_of::<TileId>()+r.signature.as_ref().map_or(0,|s|s.grounds.capacity()*std::mem::size_of::<Seen>())).sum::<usize>(),"tiles":self.rows.iter().map(|r|serde_json::json!({"ticket":r.home.ticket,"ready":r.ready.is_some(),"uploaded":r.gpu.is_some(),"needed":r.needed,"error":r.error.as_ref().or(r.gpu_error.as_ref())})).collect::<Vec<_>>(),"backpressure":self.backpressure,"errors":self.rows.iter().filter_map(|r|r.error.as_ref().or(r.gpu_error.as_ref()).map(|e|serde_json::json!({"ticket":r.home.ticket,"error":e}))).collect::<Vec<_>>()})
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.cancel_all()
    }
}
