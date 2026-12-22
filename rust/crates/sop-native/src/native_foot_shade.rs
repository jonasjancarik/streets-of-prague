//! Optional cold contact-shade jobs under the existing tile cache budget.
//! No IO, clock or gameplay readiness. Root supplies the actual cache and GPU.
use sop_render::{Renderer, foot_shade::Upload};
use sop_world::{
    bounded::World,
    chunks::Chunk,
    facade_route,
    facade_shade::{self, Ground, Limits, Prepared, Source},
    streaming::{Cache, Ticket, TileId},
    tile_job::PreparedTile,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
const MAX_HOMES: usize = sop_world::streaming::NATIVE_CPU_WORLDS;
pub const MAX_OUTPUT_CPU_BYTES: usize = facade_shade::PROJECTION_BYTES;
// Added weak IR receipts for retained home/ground signatures, plus one
// pending/work/completion transaction and one pre-overwrite stamp. Reserved
// by Streaming's existing fixed CPU ledger BEFORE allocating these owners.
pub(crate) const PROOF_BYTES: usize = (MAX_HOMES*(MAX_HOMES+1)+4*(MAX_HOMES+1))
    * std::mem::size_of::<Option<Weak<sop_world::physics_source::Prepared>>>();
/// Prefer the authenticated actual render producer. The default unrefined
/// stream can instead use its matching Source IR, with that escaping pin paid
/// BEFORE capture. Render-only/failed legacy packets keep their old behavior.
pub(crate) fn ground_for_shade(ticket: Ticket, p: &PreparedTile) -> Result<Ground, facade_shade::Error> {
    if p.world.render_ground_layers().is_some() || Ground::fallback_source(p).is_some() {
        Ground::from_tile_with_source_proof(ticket, p)
    } else {
        Ground::from_tile(ticket, p)
    }
}
pub(crate) fn ground_pin_bytes(p: &PreparedTile) -> Option<usize> {
    let base=p.ground_world_pin_bytes().checked_add(p.ground_chunks_pin_bytes())?;
    if p.world.render_ground_layers().is_some() { return Some(base); }
    match Ground::fallback_source(p) {
        Some(source)=>base.checked_add(source.retained_bytes())?.checked_add(2*std::mem::size_of::<usize>()),
        None=>Some(base),
    }
}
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
        write!(f, "contact shade coordinator: {self:?}")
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
    facade: Option<Weak<facade_route::PreparedTile>>,
    close: Option<Weak<Vec<Arc<sop_world::building_close::Complete>>>>,
}
impl Seen {
    fn new(ticket: Ticket, p: &PreparedTile, source: bool) -> Self {
        Self {
            ticket,
            digest: p.source_digest,
            world: Arc::downgrade(&p.world),
            chunks: Arc::downgrade(&p.chunks),
            proof: Ground::fallback_source(p).map(Arc::downgrade),
            close: source.then(|| Arc::downgrade(&p.close)),
            facade: if source {
                p.facades.as_ref().map(Arc::downgrade)
            } else {
                None
            },
        }
    }
    fn same_base(&self, b: &Self) -> bool {
        self.ticket == b.ticket && self.world.ptr_eq(&b.world) && self.chunks.ptr_eq(&b.chunks)
            && match (&self.proof,&b.proof) {
                (None,None)=>true,
                (Some(a),Some(b))=>a.ptr_eq(b),
                _=>false,
            }
    }
    fn base_current(&self, c: &Cache<PreparedTile>) -> bool {
        c.resident(self.ticket.tile)
            .filter(|r| r.ticket == self.ticket)
            .and_then(|r| r.payload.as_ref())
            .is_some_and(|p| {
                self.world.ptr_eq(&Arc::downgrade(&p.world))
                    && self.chunks.ptr_eq(&Arc::downgrade(&p.chunks))
                    && match (&self.proof,Ground::fallback_source(p)) {
                        (None,None)=>true,
                        (Some(a),Some(b))=>a.ptr_eq(&Arc::downgrade(b)),
                        _=>false,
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
                    && self
                        .close
                        .as_ref()
                        .is_none_or(|f| f.ptr_eq(&Arc::downgrade(&p.close)))
                    && self.facade.as_ref().is_none_or(|f| {
                        p.facades
                            .as_ref()
                            .is_some_and(|p| f.ptr_eq(&Arc::downgrade(p)))
                    })
            })
    }
}
/// Capture while the actual old base is still installed. Use before changing its
/// CPU total or payload, not after a same-ticket replacement has occurred.
pub struct OwnerStamp(Seen);
#[cfg(test)]
#[allow(dead_code, reason="Actual integration fixture invokes the private stamp guard")]
pub(crate) fn check_actual_ir_stamp(ticket:Ticket,p:&mut PreparedTile) {
    let before=Seen::new(ticket,p,false);
    let original=std::mem::replace(&mut p.physics,Ok(None));
    let changed=Seen::new(ticket,p,false);
    assert!(before.world.ptr_eq(&changed.world)&&before.chunks.ptr_eq(&changed.chunks));
    assert_eq!(before.digest,changed.digest);
    assert!(!before.same_base(&changed),"same World/chunks cannot authenticate a different escaping IR owner");
    p.physics=original;
    assert!(before.same_base(&Seen::new(ticket,p,false)));
}
impl OwnerStamp {
    pub fn ticket(&self) -> Ticket {
        self.0.ticket
    }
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
    selection: Option<Weak<Vec<sop_world::building_close::Key>>>,
}
impl Signature {
    fn current(&self, c: &Cache<PreparedTile>) -> bool {
        self.home.current(c)
            && self.grounds.iter().all(|s| s.current(c))
            && self.selection.as_ref().is_none_or(|s| s.strong_count() > 0)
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
}
impl Key {
    fn same(&self, b: &Self) -> bool {
        Arc::ptr_eq(&self.scope, &b.scope) && self.serial == b.serial && self.ticket == b.ticket
    }
}
struct Pending {
    key: Key,
    signature: Signature,
    cancel: Arc<AtomicBool>,
}
struct Row {
    home: Seen,
    needed: Vec<TileId>,
    attempted: bool,
    ready: Option<Arc<Prepared>>,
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
            key,
            signature,
            source,
            grounds,
            permit,
            cancel,
        } = self;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            facade_shade::prepare_shade_sliced(&source,&grounds,
                &|| cancel.load(Ordering::Acquire), &|_| std::thread::yield_now())
        }))
        .map_err(|_| "contact shade worker panicked".to_owned())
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
pub struct Finished<R> {
    key: Key,
    signature: Signature,
    result: Result<Arc<Prepared>, String>,
    permit: Option<R>,
}
pub struct State {
    scope: Arc<()>,
    serial: u64,
    rows: Vec<Row>,
    pending: Option<Pending>,
    backpressure: Option<&'static str>,
    close_selection: Option<Arc<Vec<sop_world::building_close::Key>>>,
}
impl State {
    pub fn new() -> Result<Self, Error> {
        let mut rows = Vec::new();
        rows.try_reserve_exact(MAX_HOMES)
            .map_err(|_| Error::Allocation)?;
        Ok(Self {
            scope: Arc::new(()),
            serial: 0,
            rows,
            pending: None,
            backpressure: None,
            close_selection: None,
        })
    }
    pub fn pending_jobs(&self) -> usize {
        usize::from(self.pending.is_some())
    }
    pub fn cancel_all(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release)
        }
    }
    /// A global close selection only changes a home's shade when it changes
    /// membership in that home's actual immutable list of completed walls.
    pub fn select_close(
        &mut self,
        keys: &[sop_world::building_close::Key],
        cache: &mut Cache<PreparedTile>,
        renderer: &mut Renderer,
    ) -> Result<(), Error> {
        self.apply_selection(keys, cache, Some(renderer))
    }
    pub(crate) fn apply_selection(
        &mut self,
        keys: &[sop_world::building_close::Key],
        cache: &mut Cache<PreparedTile>,
        mut renderer: Option<&mut Renderer>,
    ) -> Result<(), Error> {
        if renderer.is_none() && self.rows.iter().any(|r| r.gpu.is_some()) {
            return Err(Error::Accounting);
        }
        if keys.len() > sop_world::building_close::MAX_SOURCE_WALLS {
            return Err(Error::Limit);
        }
        if self
            .close_selection
            .as_ref()
            .is_some_and(|old| old.as_slice() == keys)
        {
            return Ok(());
        }
        let next = Arc::new(keys.to_vec());
        let previous = self.close_selection.replace(next.clone());
        for row in &mut self.rows {
            // Same predicate as facade_shade::selected_triangles. Geometry
            // order comes from p.close, never from the global selection.
            let unchanged = row.home.current(cache) && row.home.close.as_ref()
                .and_then(Weak::upgrade)
                .is_some_and(|walls| walls.iter().all(|wall| {
                    let k = &wall.primary.key;
                    previous.as_ref().is_none_or(|old| old.contains(k)) == keys.contains(k)
                }));
            let pending = self.pending.as_mut().filter(|p| p.key.ticket == row.home.ticket);
            if unchanged {
                if let Some(signature) = &mut row.signature {
                    signature.selection = Some(Arc::downgrade(&next));
                }
                if let Some(job) = pending {
                    job.signature.selection = Some(Arc::downgrade(&next));
                }
                continue;
            }
            if let Some(job) = pending {
                job.cancel.store(true, Ordering::Release);
            }
            Self::release(row, cache, renderer.as_deref_mut())?;
            let p = cache
                .resident(row.home.ticket.tile)
                .filter(|r| r.ticket == row.home.ticket)
                .and_then(|r| r.payload.as_ref());
            if let Some(p) = p {
                row.home = Seen::new(row.home.ticket, p, true);
                let result =
                    facade_shade::needed_payload_selected(p, Limits::default(), Some(keys));
                row.needed = result.as_ref().cloned().unwrap_or_default();
                row.error = result.err().map(message);
                row.gpu_error = None;
                row.attempted = row.error.is_some();
            }
        }
        Ok(())
    }
    /// Call together with Cache.reset_render and actual Renderer destruction.
    /// CPU outputs survive. Old GPU receipts NEVER release new owner's charges.
    /// GPU-only retirement after its whole page credit moved to Queue ownership.
    /// Keep genuine CPU recipes and their existing charges for later demand.
    pub fn retire_render(&mut self, ticket: Ticket, renderer: &mut Renderer) {
        for row in &mut self.rows {
            if row.home.ticket == ticket {
                if let Some((upload, _)) = row.gpu.take() { renderer.forget_foot_shade(&upload); }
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
            && renderer.owns_foot_shade_upload(&upload)
        {
            renderer.forget_foot_shade(&upload);
            if base_current {
                fence.retire(renderer,cache,upload.ticket(),upload.bytes()).map_err(|_|Error::Accounting)?;
            }
        }
        row.ready = None;
        if row.cpu_bytes != 0 {
            // A new base may already have removed the old charge. Never subtract
            // from it merely because the numerical tile ticket is unchanged.
            if base_current && !cache.release_fine_cpu_bytes(row.home.ticket, row.cpu_bytes) {
                return Err(Error::Accounting);
            }
            row.cpu_bytes = 0;
        }
        row.signature = None;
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
    pub fn reconcile(
        &mut self,
        cache: &mut Cache<PreparedTile>,
        mut renderer: Option<&mut Renderer>,
    ) -> Result<(), Error> {
        if let Some(p) = &self.pending
            && !p.signature.current(cache)
        {
            p.cancel.store(true, Ordering::Release)
        }
        let mut i = 0;
        while i < self.rows.len() {
            if !self.rows[i].home.current(cache) {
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
            let Some(p) = &r.payload else { continue };
            if p.facades.is_none() && p.close.is_empty() {
                continue;
            }
            if self.rows.iter().any(|row| row.home.ticket == r.ticket) {
                continue;
            }
            if self.rows.len() == MAX_HOMES {
                return Err(Error::Limit);
            }
            let (needed, error) = match facade_shade::needed_payload_selected(
                p,
                Limits::default(),
                self.close_selection.as_deref().map(Vec::as_slice),
            ) {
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
    // A selected wall already has all its ground owners. While an
    // unrelated optional tile loads, let that wall use the free job slot
    // and leave a full Source worker and retained result available. Never
    // admit a general background projection here.
    fn protected_bytes<T>(cache: &Cache<T>, other_jobs: usize, selected: bool) -> Option<usize> {
        use sop_world::tile_job::physics_budget::{RETAINED_BYTES, WORKER_BYTES};
        if other_jobs != 0 {
            return None;
        }
        match cache.counts().pending_jobs {
            0 => Some(0),
            1 if selected && cache.job_limit() >= 2 => Some(WORKER_BYTES + RETAINED_BYTES),
            _ => None,
        }
    }

    pub fn next_work(
        &mut self,
        cache: &Cache<PreparedTile>,
        other_jobs: usize,
    ) -> Result<Option<Work<sop_world::streaming::TemporaryCpu>>, Error> {
        self.work_for(cache, other_jobs, None)
    }
    pub(crate) fn work_for(
        &mut self,
        cache: &Cache<PreparedTile>,
        other_jobs: usize,
        only: Option<Ticket>,
    ) -> Result<Option<Work<sop_world::streaming::TemporaryCpu>>, Error> {
        self.backpressure = None;
        if self.pending.is_some() {
            return Ok(None);
        }
        let Some(protected) = Self::protected_bytes(cache, other_jobs, only.is_some()) else {
            return Ok(None);
        };
        for row in &self.rows {
            if only.is_some_and(|ticket| ticket != row.home.ticket)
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
                pin = pin
                    .checked_add(ground_pin_bytes(p).ok_or(Error::Limit)?)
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
                grounds.push(ground_for_shade(r.ticket, p).map_err(|_| Error::Stale)?);
                seen.push(Seen::new(r.ticket, p, false));
            }
            let plan = Plan {
                scope: self.scope.clone(),
                signature: Signature {
                    home: row.home.clone(),
                    grounds: seen,
                    selection: self.close_selection.as_ref().map(Arc::downgrade),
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
        let selection = plan.signature.selection.as_ref().and_then(Weak::upgrade);
        let source = Source::from_tile_selected(
            plan.signature.home.ticket,
            p,
            Limits::default(),
            &|| false,
            selection.as_deref().map(Vec::as_slice),
        )
        .map_err(|_| Error::Stale)?;
        let cancel = Arc::new(AtomicBool::new(false));
        let key = Key {
            scope: self.scope.clone(),
            serial,
            ticket: plan.signature.home.ticket,
        };
        self.serial = serial;
        self.pending = Some(Pending {
            key: key.clone(),
            signature: plan.signature.clone(),
            cancel: cancel.clone(),
        });
        if let Some(row) = self.rows.iter_mut().find(|r| r.home.ticket == key.ticket) {
            row.attempted = true;
            row.error = None;
        }
        Ok(Work {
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
    ) -> Result<bool, Error> {
        if !self
            .pending
            .as_ref()
            .is_some_and(|p| p.key.same(&finished.key))
        {
            return Err(Error::Stale);
        }
        let pending = self.pending.take().unwrap();
        // A selection change can revalidate the identical wall list while
        // this worker runs. Keep its original home and ground proofs intact.
        finished.signature.selection = pending.signature.selection;
        if pending.cancel.load(Ordering::Acquire) || !finished.signature.current(cache) {
            self.retry_cancelled(finished.key.ticket);
            return Ok(false);
        }
        let Some(row) = self
            .rows
            .iter_mut()
            .find(|r| r.home.ticket == finished.key.ticket)
        else {
            return Ok(false);
        };
        match finished.result {
            Ok(geometry) => {
                let bytes = geometry.retained_bytes().checked_add(2 * std::mem::size_of::<usize>()).ok_or(Error::Limit)?;
                row.signature = Some(finished.signature);
                if bytes > MAX_OUTPUT_CPU_BYTES {
                    row.error = Some("per-tile auxiliary CPU cap".into());
                    return Ok(false);
                }
                let permit=finished.permit.as_mut().ok_or(Error::Accounting)?;
                if !cache.add_fine_cpu_from_permit(row.home.ticket, bytes,permit) {
                    row.error = Some("shared CPU budget".into());
                    return Ok(false);
                }
                row.cpu_bytes = bytes;
                row.ready = Some(geometry);
                Ok(true)
            }
            Err(e) => {
                row.signature = Some(finished.signature);
                row.error = Some(e);
                Ok(false)
            }
        }
    }
    fn retry_cancelled(&mut self, ticket: Ticket) {
        // A replaced receiver can cancel an in-flight job before the home
        // has a published signature. Release its attempt on acknowledgement.
        if let Some(row) = self.rows.iter_mut().find(|r| r.home.ticket == ticket)
            && row.signature.is_none() && row.error.is_none() {
            row.attempted = false;
        }
    }
    pub fn worker_failed(&mut self, key: &Key, error: String) -> Result<(), Error> {
        if !self.pending.as_ref().is_some_and(|p| p.key.same(key)) {
            return Err(Error::Stale);
        }
        if self.pending.take().unwrap().cancel.load(Ordering::Acquire) {
            self.retry_cancelled(key.ticket);
            return Ok(());
        }
        if let Some(row) = self.rows.iter_mut().find(|r| r.home.ticket == key.ticket) {
            row.error = Some(message(error));
        }
        Ok(())
    }
    pub fn upload(
        &mut self,
        cache: &mut Cache<PreparedTile>,
        renderer: &mut Renderer,
        bytes_left: &mut usize,
    ) -> Result<(), Error> {
        if !renderer.foot_shade_ready() {
            return Ok(());
        }
        for row in &mut self.rows {
            if cache.resident(row.home.ticket.tile).is_none_or(|r| !r.gpu_requested())
                || row.gpu.is_some()
                || row.gpu_error.is_some()
                || !row.signature.as_ref().is_some_and(|s| s.current(cache))
            {
                continue;
            }
            let Some(geometry) = &row.ready else { continue };
            let bytes = match renderer.can_install_foot_shade(row.home.ticket, geometry) {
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
            match renderer.install_foot_shade(row.home.ticket, geometry) {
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
    pub fn status(&self) -> serde_json::Value {
        let ready = self.rows.iter().filter_map(|r| r.ready.as_ref());
        serde_json::json!({"per_tile_aux_cpu_cap":MAX_OUTPUT_CPU_BYTES,"pending_jobs":self.pending_jobs(),"source_tiles":self.rows.len(),"ready_tiles":self.rows.iter().filter(|r|r.ready.is_some()).count(),"uploaded_tiles":self.rows.iter().filter(|r|r.gpu.is_some()).count(),"cpu_bytes":self.rows.iter().map(|r|r.cpu_bytes).sum::<usize>(),"source_faces":ready.clone().map(|r|r.source_triangles).sum::<usize>(),"subfaces":ready.clone().map(|r|r.subfaces).sum::<usize>(),"vertices":ready.clone().map(|r|r.vertices().len()).sum::<usize>(),"work":ready.clone().map(|r|r.work).sum::<u64>(),"quantized_area":ready.clone().map(|r|r.quantized_area).sum::<f64>(),"collapsed_area":ready.clone().map(|r|r.collapsed_area).sum::<f64>(),"max_quantized_width":ready.clone().map(|r|r.max_quantized_width).fold(0.,f64::max),"max_quantized_ulp":ready.clone().map(|r|r.max_quantized_ulp).fold(0.,f64::max),"selected_close_keys":self.close_selection.as_ref().map_or(0,|s|s.len()),"bookkeeping_bytes":self.close_selection.as_ref().map_or(0,|s|2*std::mem::size_of::<usize>()+std::mem::size_of::<Vec<sop_world::building_close::Key>>()+s.capacity()*std::mem::size_of::<sop_world::building_close::Key>())+std::mem::size_of::<Self>()+self.rows.capacity()*std::mem::size_of::<Row>()+self.rows.iter().map(|r|r.needed.capacity()*std::mem::size_of::<TileId>()+r.signature.as_ref().map_or(0,|s|s.grounds.capacity()*std::mem::size_of::<Seen>())).sum::<usize>(),"tiles":self.rows.iter().map(|r|serde_json::json!({"ticket":r.home.ticket,"ready":r.ready.is_some(),"uploaded":r.gpu.is_some(),"needed":r.needed,"error":r.error.as_ref().or(r.gpu_error.as_ref())})).collect::<Vec<_>>(),"backpressure":self.backpressure,"errors":self.rows.iter().filter_map(|r|r.error.as_ref().or(r.gpu_error.as_ref()).map(|e|serde_json::json!({"ticket":r.home.ticket,"error":e}))).collect::<Vec<_>>()})
    }
    pub fn uploaded_current(&self, ticket: Ticket, cache: &Cache<PreparedTile>) -> bool {
        self.rows.iter().any(|r| {
            r.home.ticket == ticket
                && r.home.current(cache)
                && r.signature.as_ref().is_some_and(|s| s.current(cache))
                && r.gpu.is_some()
                && r.error.is_none()
                && r.gpu_error.is_none()
        })
    }
    pub fn current_error(&self, ticket: Ticket) -> Option<&str> {
        self.rows
            .iter()
            .find(|r| r.home.ticket == ticket)
            .and_then(|r| r.error.as_deref().or(r.gpu_error.as_deref()))
    }
}
#[test]
fn selected_contact_shade_uses_only_spare_time_and_memory() {
    use sop_world::streaming::{Budget, Demand};
    use sop_world::tile_job::physics_budget::{RETAINED_BYTES, WORKER_BYTES};
    let spare = WORKER_BYTES + RETAINED_BYTES;
    for jobs in [1, 2] {
        let mut cache = Cache::<()>::new(Budget {
            tiles: 2, jobs, cpu_bytes: spare + 1024, gpu_bytes: 1,
        }).unwrap();
        assert_eq!(State::protected_bytes(&cache, 0, false), Some(0));
        cache.reconcile([Demand {
            tile: TileId(62, 60), priority: 1, required: false,
            gpu_requested: true, cpu_required: false,
        }]).unwrap();
        let tile = cache.requests()[0];
        assert_eq!(State::protected_bytes(&cache, 0, false), None);
        assert_eq!(State::protected_bytes(&cache, 1, true), None);
        let budget = State::protected_bytes(&cache, 0, true);
        assert_eq!(budget, (jobs == 2).then_some(spare));
        if let Some(protected) = budget {
            assert!(cache.reserve_background_cpu(1025, protected).is_none());
            let permit = cache.reserve_background_cpu(1024, protected).unwrap();
            assert_eq!(cache.cpu_headroom(), spare);
            drop(permit);
        }
        assert!(cache.finish(tile, Ok(((), 1))));
        assert_eq!(State::protected_bytes(&cache, 0, true), Some(0));
    }
}

impl Drop for State {
    fn drop(&mut self) {
        self.cancel_all()
    }
}
