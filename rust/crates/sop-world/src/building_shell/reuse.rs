//! The same map submits overlapping 3x3 neighbourhoods. Recheck every
//! file's bytes, but validate a given metadata digest only once per map.
//! Never retain the worker's input or lend mutable geometry to another job.
use super::*;
use crate::streaming::TileId;
use std::sync::Mutex;

type Digest = [u8; 32];
type Ray = [f64; 7];
const MAPPED: [usize; 2] = [12_288, 2_048];
const SLOTS: usize = 64;

struct Validated {
    next: usize,
    entries: [Option<(TileId, Digest)>; SLOTS],
}

#[derive(Default)]
struct Frontage {
    digest: Option<Digest>,
    rays: Vec<Ray>,
}

pub struct Reuse {
    owner: Weak<MapIndex>,
    checked: Mutex<Validated>,
    mapped: [Mutex<Frontage>; 2],
}

impl Reuse {
    /// Inline fields are already part of MapScope's own charge.
    pub const HEAP_BYTES: usize = (MAPPED[0] + MAPPED[1]) * size_of::<Ray>();

    pub fn new(index: &Arc<MapIndex>) -> Self {
        Self {
            owner: Arc::downgrade(index),
            checked: Mutex::new(Validated {
                next: 0,
                entries: [None; SLOTS],
            }),
            mapped: Default::default(),
        }
    }

    pub(super) fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.owner.ptr_eq(&Arc::downgrade(index))
    }

    pub(super) fn validate(
        &self,
        index: &Arc<MapIndex>,
        tile: TileId,
        digest: Digest,
        raw: &[u8],
    ) -> Result<()> {
        let key = Some((tile, digest));
        if self.checked.lock().is_ok_and(|c| c.entries.contains(&key)) {
            return Ok(());
        }
        // No lock over serde or I/O. Concurrent misses may both validate.
        drop(crate::TileMetadata::decode(raw, index, tile.0, tile.1)?);
        if let Ok(mut c) = self.checked.lock()
            && !c.entries.contains(&key)
        {
            let at = c.next;
            c.entries[at] = key;
            c.next = (at + 1) % SLOTS;
        }
        Ok(())
    }

    pub(super) fn copy(&self, slot: usize, digest: Digest, out: &mut Vec<Ray>) -> bool {
        if let Ok(set) = self.mapped[slot].lock()
            && set.digest == Some(digest)
        {
            // Match the exact per-worker growth and retained capacity invoice.
            if out.try_reserve_exact(set.rays.len()).is_err() { return false; }
            out.extend_from_slice(&set.rays);
            return true;
        }
        false
    }

    pub(super) fn remember(&self, slot: usize, digest: Digest, rays: &[Ray]) {
        let limit = MAPPED[slot];
        if rays.len() > limit {
            return;
        }
        if let Ok(mut set) = self.mapped[slot].lock() {
            if set.rays.capacity() == 0
                && (set.rays.try_reserve_exact(limit).is_err() || set.rays.capacity() > limit)
            {
                *set = Frontage::default();
                return;
            }
            set.rays.clear();
            set.rays.extend_from_slice(rays);
            set.digest = Some(digest);
        }
    }
}
