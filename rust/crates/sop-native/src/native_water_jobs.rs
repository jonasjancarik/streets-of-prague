//! One bounded optional Source water job; exact existing cache/Renderer owners.
use anyhow::{Context, Result, ensure};
use sop_render::{Renderer, mapped_water::Upload};
use sop_world::{
    bounded::World,
    chunks::Chunk,
    mapped_water::{self, Prepared},
    streaming::{Cache, TemporaryCpu, Ticket},
    tile_job::PreparedTile,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
pub const COORDINATOR_BYTES: usize = 128 * 1024
    + (ROWS - 49) * (std::mem::size_of::<Row>() + 2 * 1024);
const ROWS: usize = sop_world::streaming::NATIVE_CPU_WORLDS;
fn restoring_page<T>(cache: &Cache<T>, ticket: Ticket, restoring: bool) -> bool {
    restoring && cache.resident(ticket.tile).is_some_and(|p|
        p.ticket == ticket && p.gpu_requested() && p.payload.is_some())
}
#[derive(Clone)]
struct Seen {
    ticket: Ticket,
    world: Weak<World>,
    chunks: Weak<Vec<Chunk>>,
    digest: [u8; 32],
}
impl Seen {
    fn new(ticket: Ticket, p: &PreparedTile) -> Self {
        Self {
            ticket,
            world: Arc::downgrade(&p.world),
            chunks: Arc::downgrade(&p.chunks),
            digest: p.source_digest,
        }
    }
    fn base(&self, c: &Cache<PreparedTile>) -> bool {
        c.resident(self.ticket.tile)
            .filter(|r| r.ticket == self.ticket)
            .and_then(|r| r.payload.as_ref())
            .is_some_and(|p| {
                self.world.ptr_eq(&Arc::downgrade(&p.world))
                    && self.chunks.ptr_eq(&Arc::downgrade(&p.chunks))
            })
    }
    fn current(&self, c: &Cache<PreparedTile>) -> bool {
        self.base(c)
            && c.resident(self.ticket.tile)
                .and_then(|r| r.payload.as_ref())
                .is_some_and(|p| p.source_digest == self.digest)
    }
}
pub struct OwnerStamp(Seen);
impl OwnerStamp {
    pub fn new(ticket: Ticket, p: &PreparedTile) -> Self {
        Self(Seen::new(ticket, p))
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
    seen: Seen,
    cancel: Arc<AtomicBool>,
}
struct Row {
    seen: Seen,
    attempted: bool,
    ready: Option<Arc<Prepared>>,
    cpu: usize,
    cpu_meta: usize,
    gpu: Option<(Upload, sop_render::PageRetirement)>,
    restoring: bool,
    error: Option<String>,
    gpu_error: Option<String>,
}
pub struct Work<R> {
    key: Key,
    seen: Seen,
    world: Arc<World>,
    chunks: Arc<Vec<Chunk>>,
    cancel: Arc<AtomicBool>,
    permit: R,
}
pub struct Finished<R> {
    key: Key,
    seen: Seen,
    result: Result<Arc<Prepared>, String>,
    permit: Option<R>,
}
impl<R> Work<R> {
    pub fn key(&self) -> Key {
        self.key.clone()
    }
    pub fn run(self) -> Finished<R> {
        let Self {
            key,
            seen,
            world,
            chunks,
            cancel,
            permit,
        } = self;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            mapped_water::weir::prepare_native(
                &world,
                &chunks,
                seen.digest,
                mapped_water::Budget {
                    preparation_bytes: mapped_water::PREPARATION_BYTES,
                    retained_bytes: mapped_water::PAIR_LIMIT,
                },
                &|| cancel.load(Ordering::Acquire),
            )
            .map(Arc::new)
            .map_err(message)
        }))
        .unwrap_or_else(|_| Err("water worker panicked".into()));
        drop(chunks);
        drop(world);
        Finished {
            key,
            seen,
            result,
            permit: Some(permit),
        }
    }
}
fn message(error: impl std::fmt::Display) -> String {
    // Keep the actual nested Source failure within the same bounded message.
    let s = format!("{error:#}");
    let mut end = s.len().min(1024);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}
// A live settings change can replace the whole wet district faster
// than the ordinary idle lane can repaint it. Prepare a fresh pair on
// the replacement worker while the old page is still drawable. Never
// bind a prior world's clipped indices to the incoming ground chunks.
pub(crate) struct Replacement {
    bank: Arc<Prepared>,
    permit: TemporaryCpu,
    meta: usize,
}

impl Replacement {
    pub(crate) fn prepare(
        tile: &PreparedTile,
        mut permit: TemporaryCpu,
        cancel: &AtomicBool,
    ) -> Result<Self> {
        let bank = Arc::new(mapped_water::weir::prepare_native(
            &tile.world,
            &tile.chunks,
            tile.source_digest,
            mapped_water::Budget {
                preparation_bytes: mapped_water::PREPARATION_BYTES,
                retained_bytes: mapped_water::PAIR_LIMIT,
            },
            &|| cancel.load(Ordering::Acquire),
        )?);
        let meta = Renderer::mapped_water_upload_cpu_requirement(&bank);
        let bytes = bank.retained_bytes().checked_add(meta).context("water refresh metadata")?;
        ensure!(bytes <= mapped_water::PAIR_LIMIT, "water refresh packet limit");
        permit.shrink_to(bytes)?;
        Ok(Self { bank, permit, meta })
    }
}

impl State {
    pub(crate) fn reserve_replacement(&self, cache: &Cache<PreparedTile>, old: Ticket) -> Option<TemporaryCpu> {
        self.rows.iter().find(|r| r.seen.ticket == old && r.gpu.is_some() && r.seen.current(cache))?;
        cache.reserve_temporary_cpu(mapped_water::PREPARATION_BYTES)
    }

    pub(crate) fn publish_replacement(
        &mut self,
        cache: &mut Cache<PreparedTile>,
        renderer: &mut Renderer,
        next: Ticket,
        mut replacement: Replacement,
        left: &mut usize,
    ) -> Result<()> {
        self.reconcile(cache, Some(renderer))?;
        let Some(row) = self.rows.iter_mut().find(|r| r.seen.ticket == next && r.seen.current(cache))
        else { return Ok(()); };
        let tile = cache.resident(next.tile).and_then(|r| r.payload.as_ref()).context("water replacement owner")?;
        replacement.bank.check(&tile.world, tile.source_digest)?;
        ensure!(!row.attempted && replacement.bank.matches_chunks(&row.seen.chunks),
            "water replacement must match the new untouched page");
        let bytes = replacement.permit.bytes();
        if !cache.add_fine_cpu_from_permit(next, bytes, &mut replacement.permit) {
            // No resident admission. Leave the normal bounded worker eligible.
            self.backpressure = Some("water replacement CPU admission");
            return Ok(());
        }
        row.attempted = true;
        row.cpu = bytes;
        row.cpu_meta = replacement.meta;
        row.ready = Some(replacement.bank);
        row.restoring = true;
        self.upload(cache, renderer, left, Some(next))
    }
}

pub struct State {
    scope: Arc<()>,
    serial: u64,
    rows: Vec<Row>,
    pending: Option<Pending>,
    backpressure: Option<&'static str>,
}
impl State {
    pub fn new() -> Result<Self> {
        ensure!(
            std::mem::size_of::<Self>()
                + ROWS * (std::mem::size_of::<Row>() + 2 * 1024)
                + std::mem::size_of::<Pending>()
                + 64
                <= COORDINATOR_BYTES,
            "water bounded coordinator reservation"
        );
        let rows = Vec::new();
        Ok(Self {
            scope: Arc::new(()),
            serial: 0,
            rows,
            pending: None,
            backpressure: None,
        })
    }
    pub fn pending_jobs(&self) -> usize {
        usize::from(self.pending.is_some())
    }
    /// Borrow current cached failures without constructing the full tile status.
    pub fn first_error(&self, cache: &Cache<PreparedTile>) -> Option<&str> {
        self.rows.iter().filter(|row| row.seen.current(cache))
            .find_map(|row| row.error.as_deref().or(row.gpu_error.as_deref()))
    }
    pub fn cancel_all(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
    }
    /// GPU-only retirement after its whole page credit moved to Queue ownership.
    /// Keep genuine CPU recipes and their existing charges for later demand.
    pub fn retire_render(&mut self, ticket: Ticket, renderer: &mut Renderer) {
        for r in &mut self.rows {
            if r.seen.ticket == ticket {
                if let Some((upload, _)) = r.gpu.take() { renderer.forget_mapped_water(&upload); }
                r.restoring = false;
                r.gpu_error = None;
            }
        }
    }
    pub fn reset_render(&mut self) {
        for r in &mut self.rows {
            // Renderer teardown and publication can both reset the same
            // coordinator. Only a real prior upload establishes priority.
            r.restoring |= r.gpu.is_some();
            r.gpu = None;
            r.gpu_error = None;
        }
    }
    /// Keep a new optional water page from spending the overlap needed
    /// for the previous view. No stale ticket or CPU-only donor can hold it.
    pub fn defer_new_page(&self, cache: &Cache<PreparedTile>, ticket: Ticket) -> bool {
        self.rows.iter().any(|r| r.seen.ticket == ticket && !r.restoring
            && r.gpu.is_none() && r.ready.is_some() && r.seen.current(cache))
            && self.rows.iter().any(|r| restoring_page(cache, r.seen.ticket, r.restoring)
                && r.gpu_error.is_none() && r.seen.current(cache))
    }
    fn release(
        r: &mut Row,
        cache: &mut Cache<PreparedTile>,
        renderer: Option<&mut Renderer>,
    ) -> Result<()> {
        let current = r.seen.base(cache);
        if let Some((u, fence)) = r.gpu.take()
            && let Some(g) = renderer
            && g.owns_mapped_water_upload(&u)
        {
            g.forget_mapped_water(&u);
            if current {
                fence.retire(g,cache,u.ticket(),u.bytes())?;
            }
        }
        // Destroy real CPU ownership before returning its resident credit.
        r.ready = None;
        if r.cpu != 0 {
            if current {
                ensure!(
                    cache.release_fine_cpu_bytes(r.seen.ticket, r.cpu),
                    "water CPU release accounting"
                );
            }
            r.cpu = 0;
            r.cpu_meta = 0;
        }
        Ok(())
    }
    pub fn before_replace(
        &mut self,
        old: &OwnerStamp,
        cache: &mut Cache<PreparedTile>,
        mut renderer: Option<&mut Renderer>,
    ) -> Result<()> {
        let ticket = old.0.ticket;
        ensure!(old.0.current(cache), "water stale pre-overwrite owner");
        if let Some(p) = &self.pending
            && p.seen.ticket == ticket
            && p.seen.current(cache)
        {
            p.cancel.store(true, Ordering::Release);
        }
        for r in &mut self.rows {
            if r.seen.ticket == ticket && r.seen.current(cache) {
                Self::release(r, cache, renderer.as_deref_mut())?;
                r.attempted = false;
            }
        }
        Ok(())
    }
    pub fn reconcile(
        &mut self,
        cache: &mut Cache<PreparedTile>,
        mut renderer: Option<&mut Renderer>,
    ) -> Result<()> {
        if let Some(p) = &self.pending
            && !p.seen.current(cache)
        {
            p.cancel.store(true, Ordering::Release);
        }
        let mut i = 0;
        while i < self.rows.len() {
            if !self.rows[i].seen.current(cache) {
                Self::release(&mut self.rows[i], cache, renderer.as_deref_mut())?;
                self.rows.remove(i);
            } else {
                let row = &mut self.rows[i];
                row.restoring = restoring_page(cache, row.seen.ticket, row.restoring);
                i += 1;
            }
        }
        for r in cache.residents() {
            let Some(p) = &r.payload else {
                continue;
            };
            if p.world.static_tram_request != sop_world::static_tram::Request::Requested
                || self.rows.iter().any(|q| q.seen.ticket == r.ticket)
            {
                continue;
            }
            let m = &p.world.tiles[0].metadata;
            if !m.has_water_overlay() {
                continue;
            }
            ensure!(self.rows.len() < ROWS, "water retained row bound");
            if self.rows.capacity() < ROWS {
                self.rows.try_reserve_exact(ROWS - self.rows.len())?;
            }
            let error = None;
            self.rows.push(Row {
                seen: Seen::new(r.ticket, p),
                attempted: error.is_some(),
                ready: None,
                cpu: 0,
                cpu_meta: 0,
                gpu: None,
                restoring: false,
                error,
                gpu_error: None,
            });
        }
        Ok(())
    }
    pub fn next_work(
        &mut self,
        cache: &Cache<PreparedTile>,
        other_jobs: usize,
        only: Option<Ticket>,
    ) -> Result<Option<Work<TemporaryCpu>>> {
        self.backpressure = None;
        if self.pending.is_some() || other_jobs != 0 || cache.counts().pending_jobs != 0 {
            return Ok(None);
        }
        let Some(r) = self
            .rows
            .iter_mut()
            .find(|r| !r.attempted && only.is_none_or(|t| t == r.seen.ticket) && r.seen.current(cache))
        else {
            return Ok(None);
        };
        let p = cache
            .resident(r.seen.ticket.tile)
            .and_then(|r| r.payload.as_ref())
            .context("water live payload")?;
        let bytes = p
            .ground_world_pin_bytes()
            .checked_add(p.ground_chunks_pin_bytes())
            .and_then(|b| b.checked_add(mapped_water::PREPARATION_BYTES))
            .context("water actual worker overlap")?;
        let Some(permit) = cache.reserve_temporary_cpu(bytes) else {
            self.backpressure = Some("shared CPU budget including actual cook reservation");
            return Ok(None);
        };
        let serial = self
            .serial
            .checked_add(1)
            .context("water sequence overflow")?;
        let cancel = Arc::new(AtomicBool::new(false));
        let key = Key {
            scope: self.scope.clone(),
            serial,
            ticket: r.seen.ticket,
        };
        let seen = r.seen.clone();
        let world = p.world.clone();
        let chunks = p.chunks.clone();
        r.attempted = true;
        self.serial = serial;
        self.pending = Some(Pending {
            key: key.clone(),
            seen: seen.clone(),
            cancel: cancel.clone(),
        });
        Ok(Some(Work {
            key,
            seen,
            world,
            chunks,
            cancel,
            permit,
        }))
    }
    pub fn complete(
        &mut self,
        mut done: Finished<TemporaryCpu>,
        cache: &mut Cache<PreparedTile>,
    ) -> Result<bool> {
        ensure!(
            self.pending.as_ref().is_some_and(|p| p.key.same(&done.key)),
            "water stale completion"
        );
        let pending = self.pending.take().unwrap();
        if pending.cancel.load(Ordering::Acquire) || !done.seen.current(cache) {
            return Ok(false);
        }
        let Some(r) = self
            .rows
            .iter_mut()
            .find(|r| r.seen.ticket == done.key.ticket)
        else {
            return Ok(false);
        };
        match done.result {
            Ok(p) => {
                let meta=Renderer::mapped_water_upload_cpu_requirement(&p);
                // Prepared::retained_bytes includes the Arc header. Transfer this
                // packet and its upload metadata once from the paid worker.
                let bytes = p.retained_bytes().checked_add(meta)
                    .context("water complete retained and uploader reservation")?;
                ensure!(
                    p.matches_chunks(&r.seen.chunks),
                    "water SourceAux output owner"
                );
                if bytes > mapped_water::PAIR_LIMIT {
                    r.error = Some("water CPU packet and upload metadata exceed hard limit".into());
                    return Ok(false);
                }
                if !cache.add_fine_cpu_from_permit(r.seen.ticket, bytes, done.permit.as_mut().context("water missing worker reservation")?) {
                    r.error = Some("shared CPU admission unavailable".into());
                    return Ok(false);
                }
                r.cpu = bytes;
                r.cpu_meta = meta;
                r.ready = Some(p);
                Ok(true)
            }
            Err(e) => {
                r.error = Some(e);
                Ok(false)
            }
        }
    }
    pub fn worker_failed(&mut self, key: &Key, error: String) -> Result<()> {
        ensure!(
            self.pending.as_ref().is_some_and(|p| p.key.same(key)),
            "water foreign failed completion"
        );
        self.pending = None;
        if let Some(r) = self.rows.iter_mut().find(|r| r.seen.ticket == key.ticket) {
            r.error = Some(message(error));
        }
        Ok(())
    }
    pub fn upload(
        &mut self,
        cache: &mut Cache<PreparedTile>,
        renderer: &mut Renderer,
        left: &mut usize,
        only: Option<Ticket>,
    ) -> Result<()> {
        if !renderer.mapped_water_ready() {
            return Ok(());
        }
        for r in &mut self.rows {
            if only.is_some_and(|ticket| ticket != r.seen.ticket) {
                continue;
            }
            if cache.resident(r.seen.ticket.tile).is_none_or(|r| !r.gpu_requested()) || r.gpu.is_some() || r.gpu_error.is_some() || !r.seen.current(cache) {
                continue;
            }
            let Some(bank) = &r.ready else {
                continue;
            };
            let bytes = match renderer.can_install_mapped_water(r.seen.ticket, bank) {
                Ok(b) => b,
                Err(e) => {
                    if !renderer.mapped_water_page_ready(r.seen.ticket) {
                        self.backpressure = Some("committed Page preparing");
                        continue;
                    }
                    r.gpu_error = Some(message(e));
                    continue;
                }
            };
            if bytes > *left {
                self.backpressure = Some("frame upload allowance");
                break;
            }
            let meta = renderer.mapped_water_upload_cpu_bytes(bank);
            // Metadata was included in the authenticated worker-to-resident
            // transfer. Other active jobs may now hold all remaining headroom.
            // GPU reset/retirement keeps this reservation for repeat upload.
            ensure!(meta <= r.cpu_meta, "water GPU metadata reservation changed");
            let Some(fence) = sop_render::PageRetirement::reserve(cache) else {
                self.backpressure = Some("overlay retirement CPU credit");
                break;
            };
            if !cache.add_fine_gpu_bytes(r.seen.ticket, bytes) {
                self.backpressure = Some("shared GPU budget");
                break;
            }
            match renderer.install_mapped_water(r.seen.ticket, bank) {
                Ok(u) => {
                    r.gpu = Some((u, fence));
                    r.restoring = false;
                    *left -= bytes;
                }
                Err(e) => {
                    ensure!(
                        cache.release_fine_gpu_bytes(r.seen.ticket, bytes),
                        "water failed upload release"
                    );
                    r.gpu_error = Some(message(e));
                }
            }
        }
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"pending_jobs":self.pending_jobs(),"source_tiles":self.rows.len(),"ready_tiles":self.rows.iter().filter(|r|r.ready.is_some()).count(),"uploaded_tiles":self.rows.iter().filter(|r|r.gpu.is_some()).count(),"aux_target":mapped_water::OUTPUT_BYTES,"aux_limit":mapped_water::PAIR_LIMIT,"cpu_bytes":self.rows.iter().map(|r|r.cpu).sum::<usize>(),"backpressure":self.backpressure,"tiles":self.rows.iter().map(|r|serde_json::json!({"ticket":r.seen.ticket,"source_digest":r.seen.digest,"ready":r.ready.is_some(),"uploaded":r.gpu.is_some(),"cpu_bytes":r.cpu,"cpu_borrowed_bytes":r.cpu.saturating_sub(mapped_water::OUTPUT_BYTES),"gpu_borrowed_bytes":r.gpu.as_ref().map_or(0,|(u,_)|u.bytes()).saturating_sub(mapped_water::OUTPUT_BYTES),"gpu_cpu_metadata_reserved":r.cpu_meta,"pair":r.ready.as_ref().and_then(|p|p.pair()).map(|p|p.stats),"gpu_bytes":r.gpu.as_ref().map_or(0,|(u,_)|u.bytes()),"stats":r.ready.as_ref().map(|p|p.stats),"error":r.error.as_ref().or(r.gpu_error.as_ref())})).collect::<Vec<_>>()})
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.cancel_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Demand, TileId};

    #[test]
    fn water_recovery_only_prioritizes_current_requested_images() -> Result<()> {
        let _coordinator = State::new()?;
        let mut cache = Cache::new(Budget { tiles: 2, jobs: 1, cpu_bytes: 131072, gpu_bytes: 4096 })?;
        let mut demand = Demand { tile: TileId(53, 60), priority: 0, required: false,
            cpu_required: true, gpu_requested: true };
        cache.reconcile([demand])?;
        let ticket = cache.requests()[0];
        assert!(cache.finish(ticket, Ok(((), 128))));
        assert!(cache.coarse_ready(ticket, 256));
        assert!(cache.fine_ready(ticket, 128));
        cache.reset_render();
        cache.reset_render();
        assert!(restoring_page(&cache, ticket, true));
        assert!(!restoring_page(&cache, ticket, false));
        assert_eq!(cache.counts().gpu_bytes, 0);
        demand.gpu_requested = false;
        cache.reconcile([demand])?;
        assert!(!restoring_page(&cache, ticket, true));
        cache.reconcile([])?;
        demand.gpu_requested = true;
        cache.reconcile([demand])?;
        let fresh = cache.requests()[0];
        assert!(cache.finish(fresh, Ok(((), 128))));
        assert_ne!(ticket, fresh);
        assert!(!restoring_page(&cache, ticket, true));
        Ok(())
    }
}
