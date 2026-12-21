//! Metadata-only ownership over the SAME Navigation graphs. Root owns IO and
//! scheduling; no terrain, renderer, actor, route or source RNG lives here.
use super::*;
use anyhow::{Result, ensure,Context};
use sop_core::network::GraphMemory;
use sop_world::{MapIndex, navigation::Input};
use std::{
    io::Write,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
};
pub const READ_LIMIT: usize = sop_world::navigation::METADATA_BYTES;
pub const MAX_TILES: usize = 128;
pub const CITY_TILES: usize = 1024;
fn table_bytes(tiles: usize) -> usize {
    let extra = tiles.saturating_sub(MAX_TILES);
    TABLE_BYTES + extra * (std::mem::size_of::<TileReceipt>() + 160 + 1024 + 160)
}
// Bound is certified BEFORE typed DTO construction, including encoded/input/
//fingerprint coexistence. Actual MapIndex pin remains charged separately.
pub const WORKER_BYTES: usize = super::memory::WORKER_BYTES;
pub(super) const FINGERPRINT_STAGING: usize = super::memory::FINGERPRINT_BYTES;
const TABLE_BYTES: usize = 512 * 1024;
// Existing paid table covers all current World/metadata records, bounded error
// text and queue/map-node storage, including the scalar receipt.
const _:()=assert!((MAX_TILES+CITY_WORLD_RECEIPTS)*(std::mem::size_of::<TileReceipt>()+160)+MAX_TILES*(1024+160)+65536<=TABLE_BYTES);
static NEXT_SCOPE: AtomicU64 = AtomicU64::new(1);
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct MetadataKey {
    scope: u64,
    epoch: u64,
    serial: u64,
    tile: TileId,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetadataCompletion {
    Deferred,
    Installed,
    Cancelled,
    Stale,
    Failed,
}
struct Pending {
    key: MetadataKey,
    cancel: Arc<AtomicBool>,
}
#[derive(Default)]
pub(super) struct State {
    withdrawing: bool,
    index: Option<Arc<MapIndex>>,
    epoch: u64,
    scope: Option<u64>,
    serial: u64,
    wanted: BTreeSet<TileId>,
    errors: BTreeMap<TileId, String>,
    pending: Option<Pending>,
    tables: Option<GraphMemory>,
    backpressure: bool,
}
impl State {
    pub(super) fn scripted_first_error(&self)->Option<&str>{self.errors.values().next().map(String::as_str)}
    pub(super) fn acknowledge_discarded(&mut self, key: MetadataKey) {
        if self.pending.as_ref().is_some_and(|p| p.key == key) {
            self.pending = None;
        }
    }
    pub(super) fn clear_error(&mut self, tile: TileId) {
        self.errors.remove(&tile);
    }
    pub(super) fn wants(&self, tile: TileId) -> bool {
        self.wanted.contains(&tile)
    }
    pub(super) fn world_failed(&mut self, tile: TileId, error: &str) {
        if self.wanted.contains(&tile) {
            self.errors.insert(tile, bounded_message(error));
        }
    }
}
pub struct MetadataWork {
    key: MetadataKey,
    index: Arc<MapIndex>,
    cancel: Arc<AtomicBool>,
    path: String,
    _memory: GraphMemory,
}
pub struct MetadataFinished {
    work: MetadataWork,
    result: Result<(Input, [u8; 32],Option<sop_world::built_up::Receipt>), String>,
}
impl MetadataFinished {
    pub fn key(&self) -> MetadataKey {
        self.work.key
    }
}
fn bounded_message(error: impl std::fmt::Display) -> String {
    struct Bounded(String);
    impl std::fmt::Write for Bounded {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            let mut n = (1024 - self.0.len()).min(s.len());
            while !s.is_char_boundary(n) {
                n -= 1;
            }
            self.0.push_str(&s[..n]);
            Ok(())
        }
    }
    let mut out = Bounded(String::with_capacity(1024));
    let _ = std::fmt::write(&mut out, format_args!("{error}"));
    out.0
}
pub(super) fn fingerprint(input: &Input) -> Result<[u8; 32]> {
    struct Bytes(Vec<u8>);
    impl Write for Bytes {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            if b.len() > 8 * 1024 * 1024 - self.0.len() {
                return Err(std::io::Error::other("navigation fingerprint limit"));
            }
            self.0.try_reserve(b.len()).map_err(std::io::Error::other)?;
            self.0.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut bytes = Bytes(Vec::new());
    serde_json::to_writer(&mut bytes, &(&input.drive, &input.walk))?;
    ensure!(
        bytes.0.capacity() <= FINGERPRINT_STAGING,
        "navigation fingerprint allocation limit"
    );
    Ok(sop_world::asset_hash::sha256(&bytes.0))
}
impl MetadataWork {
    pub(crate) fn country_generation_credit(&self)->&GraphMemory{&self._memory}
    pub(crate) fn country_index(&self)->Arc<MapIndex>{self.index.clone()}
    pub fn key(&self) -> MetadataKey {
        self.key
    }
    pub fn tile(&self) -> TileId {
        self.key.tile
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn read_limit(&self) -> usize {
        READ_LIMIT
    }
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
    pub fn prepare(self, encoded: Vec<u8>) -> MetadataFinished {
        let result = (|| -> Result<_> {
            ensure!(
                !self.cancel.load(Ordering::Acquire),
                "navigation metadata cancelled"
            );
            ensure!(
                encoded.len() <= READ_LIMIT && encoded.capacity() <= 2 * READ_LIMIT + 1024,
                "navigation metadata read allocation limit"
            );
            // The read has finished. Borrow only for unusually dense jobs
            // and release the extra charge before queueing the owned result.
            let scratch = (encoded.len() > 512 * 1024)
                .then(|| self._memory.borrow_scratch(sop_world::countryside::memory::EXTRA_BYTES))
                .flatten();
            let peak = WORKER_BYTES + scratch.as_ref().map_or(0, GraphMemory::bytes);
            let overhang = encoded.capacity().saturating_sub(2 * encoded.len() + 1024);
            let input = Input::prepare_metadata_bounded(&self.index, self.key.tile, &encoded, &|| {
                self.cancel.load(Ordering::Acquire)
            },peak - overhang)?;
            ensure!(
                input.retained_bytes() <= super::memory::INPUT_BYTES,
                "navigation metadata retained inputs limit"
            );
            let available=peak.checked_sub(encoded.capacity()+input.retained_bytes()).context("built-up metadata remaining worker credit")?;
            let built_up=sop_world::built_up::Receipt::decode_cancellable(
                &self.index,self.key.tile,&encoded,available,&|| self.cancel.load(Ordering::Acquire),
            )?;
            drop(encoded);
            drop(scratch);
            let digest = fingerprint(&input)?;
            ensure!(
                !self.cancel.load(Ordering::Acquire),
                "navigation metadata cancelled"
            );
            Ok((input, digest,built_up))
        })()
        .map_err(bounded_message);
        MetadataFinished { work: self, result }
    }
    pub fn fetch_failed(self, error: impl std::fmt::Display) -> MetadataFinished {
        MetadataFinished {
            work: self,
            result: Err(bounded_message(error)),
        }
    }
}
impl Navigation {
    fn metadata_has_world(&self, tile: TileId) -> bool {
        !self.metadata.errors.contains_key(&tile)
            && self.tiles.get(&tile).is_some_and(|t| {
                t.worlds > 0
                    && self
                        .metadata
                        .index
                        .as_ref()
                        .is_some_and(|index| Arc::ptr_eq(index, &t.index))
            })
    }
    /// Validate the complete real index-selected set before changing owners.
    /// No implicit LRU truncation, replacement goal or extra map fetch occurs.
    pub fn reconcile_metadata(
        &mut self,
        index: Arc<MapIndex>,
        epoch: u64,
        wanted: &[TileId],
    ) -> Result<()> {
        ensure!(self.city_hold.stamp.is_none(),"navigation topology retained by actual city prefix");
        ensure!(wanted.len() <= self.combined_metadata_limit(), "metadata navigation tile limit");
        ensure!(index.tile_ids().count() <= 1_000_000, "metadata index work limit");
        // Keep the old lease through validation and the atomic demand swap.
        // Only a genuinely wider set buys additional table space.
        let bytes = table_bytes(wanted.len().next_power_of_two());
        let tables = if self.metadata.tables.as_ref().is_none_or(|t|t.bytes() < bytes) {
            Some(self.budget.reserve_memory(bytes)?)
        } else {
            None
        };
        ensure!(
            self.tiles
                .values()
                .all(|t| !t.metadata || Arc::ptr_eq(&t.index, &index)),
            "foreign metadata map owner"
        );
        ensure!(
            self.metadata
                .index
                .as_ref()
                .is_none_or(|old| Arc::ptr_eq(old, &index)),
            "metadata map owner changed; replace Navigation"
        );
        let mut next = BTreeSet::new();
        for &tile in wanted {
            if let Some(t) = self.tiles.get(&tile) {
                ensure!(
                    Arc::ptr_eq(&t.index, &index),
                    "World navigation belongs to foreign map owner"
                );
            }
            ensure!(next.insert(tile), "duplicate metadata tile demand");
        }
        let mut missing = next.clone();
        for t in index.tile_ids() {
            missing.remove(&t);
        }
        missing.retain(|t|!index.countryside.as_ref().is_some_and(|c|c.contains_tile(*t)));
        ensure!(missing.is_empty(), "metadata tile absent from map index");
        ensure!(
            self.metadata.index.is_none() || epoch >= self.metadata.epoch,
            "stale navigation metadata epoch"
        );
        if self.metadata.scope.is_none() {
            self.metadata.scope = Some(
                NEXT_SCOPE
                    .try_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1))
                    .map_err(|_| anyhow::anyhow!("navigation metadata owner exhausted"))?,
            );
        }
        let changed_epoch = self.metadata.index.is_some() && epoch != self.metadata.epoch;
        if let Some(p) = &self.metadata.pending
            && (changed_epoch || !next.contains(&p.key.tile))
        {
            p.cancel.store(true, Ordering::Release);
        }
        let _prior_tables = tables.and_then(|t|self.metadata.tables.replace(t));
        let old = std::mem::replace(&mut self.metadata.wanted, next);
        for tile in old {
            if !self.metadata.wanted.contains(&tile) {
                if let Some(t) = self.tiles.get_mut(&tile) {
                    t.metadata = false;
                }
                self.release_unowned(tile);
            }
        }
        if changed_epoch {
            self.metadata.errors.clear();
        }
        self.metadata
            .errors
            .retain(|t, _| self.metadata.wanted.contains(t));
        for tile in &self.metadata.wanted {
            if let Some(t) = self.tiles.get_mut(tile) {
                t.metadata = true;
            }
        }
        self.metadata.index = Some(index);
        self.metadata.epoch = epoch;
        Ok(())
    }
    pub fn next_metadata_work(&mut self) -> Result<Option<MetadataWork>> {
        if self.city_hold.stamp.is_some(){return Ok(None);}
        if self.metadata.pending.is_some() {
            return Ok(None);
        }
        let Some(tile) = self
            .metadata
            .wanted
            .iter()
            .find(|t| !self.tiles.contains_key(t) && !self.metadata.errors.contains_key(t))
            .copied()
        else {
            return Ok(None);
        };
        // The metadata event can retain index after live Streaming is gone.
        // Keep this actual pin charged through Work/Finished stale destruction.
        let map_pin=self.metadata.index.as_ref().expect("reconciled map").retained_bytes()?+2*std::mem::size_of::<usize>();
        let memory = match self.budget.reserve_memory(WORKER_BYTES.checked_add(map_pin).ok_or_else(||anyhow::anyhow!("metadata map pin overflow"))?) {
            Ok(m) => m,
            Err(_) => {
                self.metadata.backpressure = true;
                return Ok(None);
            }
        };
        self.metadata.backpressure = false;
        let serial = self
            .metadata
            .serial
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("navigation metadata serial exhausted"))?;
        let key = MetadataKey {
            scope: self.metadata.scope.expect("reconciled owner"),
            epoch: self.metadata.epoch,
            serial,
            tile,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let work = MetadataWork {
            key,
            index: self
                .metadata
                .index
                .as_ref()
                .expect("reconciled map")
                .clone(),
            cancel: cancel.clone(),
            path: format!("tiles/{}_{}.json", tile.0, tile.1),
            _memory: memory,
        };
        self.metadata.serial = serial;
        self.metadata.pending = Some(Pending { key, cancel });
        Ok(Some(work))
    }
    pub fn pending_metadata_jobs(&self) -> usize {
        usize::from(self.metadata.pending.is_some())
    }
    /// Complete current demand, not merely an empty worker slot. A World
    /// publication can satisfy the same actual receipt without another job.
    /// Cold startup requires every genuine metadata receipt in its Source cohort.
    pub fn startup_scope_ready(&self,index:&Arc<MapIndex>,tiles:&[TileId])->Result<bool>{
        ensure!(tiles.len()<=MAX_TILES,"startup metadata tile bound");
        for tile in tiles{
            if let Some(error)=self.metadata.errors.get(tile){anyhow::bail!("startup metadata {tile:?}: {error}");}
            let Some(receipt)=self.tiles.get(tile)else{return Ok(false);};
            ensure!(Arc::ptr_eq(index,&receipt.index),"foreign startup metadata map");
        }
        Ok(true)
    }
    pub fn metadata_ready(&self) -> bool {
        self.metadata
            .wanted
            .iter()
            .all(|t| self.tiles.contains_key(t) && !self.metadata.errors.contains_key(t))
    }
    // Cancellation is immediate, but topology remains frozen until the
    // real city continuation releases its stamp. Keep pending until ack.
    pub(crate) fn withdraw_metadata(&mut self) {
        self.cancel_metadata();
        self.metadata.withdrawing = true;
        self.finish_withdrawal();
    }
    pub(super) fn finish_withdrawal(&mut self) {
        if !self.metadata.withdrawing || self.city_hold.stamp.is_some() {
            return;
        }
        self.metadata.withdrawing = false;
        for tile in std::mem::take(&mut self.metadata.wanted) {
            if let Some(t) = self.tiles.get_mut(&tile) {
                t.metadata = false;
            }
            self.release_unowned(tile);
        }
        self.metadata.errors.clear();
        self.metadata.tables = None;
        self.metadata.backpressure = false;
    }
    pub fn cancel_metadata(&mut self) {
        if let Some(p) = &self.metadata.pending {
            p.cancel.store(true, Ordering::Release);
        }
    }
    pub fn metadata_worker_failed(
        &mut self,
        key: MetadataKey,
        error: impl std::fmt::Display,
    ) -> Result<MetadataCompletion> {
        let Some(p) = self.metadata.pending.as_ref().filter(|p| p.key == key) else {
            return Ok(MetadataCompletion::Stale);
        };
        let cancelled = p.cancel.load(Ordering::Acquire);
        self.metadata.pending = None;
        if cancelled
            || key.epoch != self.metadata.epoch
            || !self.metadata.wanted.contains(&key.tile)
        {
            return Ok(MetadataCompletion::Cancelled);
        }
        if self.metadata_has_world(key.tile) {
            // The real World completed while optional metadata IO was in
            // flight. Its successful receipt is authoritative; a redundant
            // fetch/panic cannot turn that source tile into a missing graph.
            return Ok(MetadataCompletion::Installed);
        }
        self.metadata
            .errors
            .insert(key.tile, bounded_message(error));
        Ok(MetadataCompletion::Failed)
    }
    pub fn complete_metadata(&mut self, finished: MetadataFinished) -> Result<MetadataCompletion> {
        if self.city_hold.stamp.is_some(){
            if self.metadata.pending.as_ref().is_none_or(|p|p.key!=finished.key()){return Ok(MetadataCompletion::Stale);}
            ensure!(self.city_hold.finished.is_none(),"duplicate held metadata result");
            // MetadataWork's existing reservation remains with the real input.
            // Nothing is copied or installed into the sealed Source topology.
            self.city_hold.finished=Some(finished);return Ok(MetadataCompletion::Deferred);
        }
        let MetadataFinished { work, result } = finished;
        let key = work.key;
        let Some(p) = self.metadata.pending.as_ref().filter(|p| p.key == key) else {
            return Ok(MetadataCompletion::Stale);
        };
        let cancelled = p.cancel.load(Ordering::Acquire) || work.cancel.load(Ordering::Acquire);
        self.metadata.pending = None;
        if cancelled
            || key.epoch != self.metadata.epoch
            || !self.metadata.wanted.contains(&key.tile)
        {
            return Ok(MetadataCompletion::Cancelled);
        }
        ensure!(
            self.metadata
                .index
                .as_ref()
                .is_some_and(|i| Arc::ptr_eq(i, &work.index)),
            "foreign metadata completion map owner"
        );
        let result = if result.is_err() && self.metadata_has_world(key.tile) {
            Ok(())
        } else {
            result.and_then(|(input, fingerprint,built_up)| {
                if let Some(error) = self.metadata.errors.get(&key.tile) {
                    return Err(error.clone());
                }
                if let Some(t) = self.tiles.get_mut(&key.tile) {
                    if t.fingerprint != fingerprint || !Arc::ptr_eq(&t.index, &work.index) {
                        return Err("World/metadata navigation source mismatch".into());
                    }
                    if t.built_up!=built_up{return Err("World/metadata built-up source mismatch".into());}
                    t.metadata = true;
                } else {
                    let batches = self.add_tile_input(key.tile, input).map_err(bounded_message)?;
                    self.tiles.insert(
                        key.tile,
                        TileReceipt {
                            name_bounds: TileReceipt::name_bounds(&batches),
                            built_up,
                            batches,
                            fingerprint,
                            index: work.index.clone(),
                            worlds: 0,
                            metadata: true,
                        },
                    );
                    self.changed();
                }
                Ok(())
            })
        };
        // Work (and its staging reservation) remains alive until the input was
        // consumed/dropped and the same graph admitted both batches atomically.
        drop(work);
        match result {
            Ok(()) => Ok(MetadataCompletion::Installed),
            Err(e) => {
                self.metadata.errors.insert(key.tile, e);
                Ok(MetadataCompletion::Failed)
            }
        }
    }
    pub fn metadata_status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_metadata_only","table_bytes":self.metadata.tables.as_ref().map_or(0,|t|t.bytes()),"tile_limit":self.combined_metadata_limit(),"planner_limit":self.metadata_limit(),"epoch":self.metadata.epoch,"wanted":self.metadata.wanted,"ready":self.metadata_ready(),"ready_tiles":self.tiles.iter().filter(|(_,r)|r.metadata).map(|(t,_)|t).collect::<Vec<_>>(),"pending_jobs":self.pending_metadata_jobs(),"pending":self.metadata.pending.as_ref().map(|p|p.key),"cancelled":self.metadata.pending.as_ref().is_some_and(|p|p.cancel.load(Ordering::Acquire)),"backpressure":self.metadata.backpressure,"worker_bytes":WORKER_BYTES,"read_limit":READ_LIMIT,"errors":self.metadata.errors.iter().map(|(t,e)|serde_json::json!({"tile":t,"error":e})).collect::<Vec<_>>()})
    }
}
impl Drop for Navigation {
    fn drop(&mut self) {
        self.cancel_metadata();
    }
}
