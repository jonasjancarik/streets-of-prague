//! Unpublish on the game thread. Release large CPU arrays and buffer
//! handles in one blocking-pool task, under the same cache's byte limits.
use super::{Cache, Renderer, Ticket, retire_after_submission};
use sop_world::streaming::{Resident, TemporaryCpu, TemporaryGpu};
use std::mem::size_of;
use std::sync::Arc;
use tokio::{runtime::Runtime, task::JoinHandle};

pub(super) type Task = Option<JoinHandle<()>>;

struct Item<T> {
    ticket: Ticket,
    // Both sets of resources drop before the ledger permit.
    page: Option<sop_render::RetiredTile>,
    _recipe: Option<Box<dyn Send>>,
    _payload: T,
    _cpu: TemporaryCpu,
}

pub(super) struct Batch<T> {
    items: Vec<Item<T>>,
    _storage: Option<TemporaryCpu>,
}

impl<T: Send + 'static> Batch<T> {
    pub(super) fn new() -> Self {
        Self { items: Vec::new(), _storage: None }
    }

    /// Reconcile has already removed this ticket. Transfer the released
    /// credit before retaining it. On a full ledger destruction stays inline.
    pub(super) fn take(&mut self, cache: &Cache<T>, row: Resident<T>) {
        let Some(payload) = row.payload else { return };
        let Some(cpu) = cache.reserve_temporary_cpu(row.cpu_bytes) else { return };
        if self._storage.is_none() {
            // At most the old resident count can retire in one reconciliation.
            // Include the task envelope, queue fence reference and vector.
            let count = cache.tile_limit();
            let Some(bytes) = count.checked_mul(size_of::<Item<T>>()).and_then(|b| b.checked_add(2048)) else { return };
            let Some(credit) = cache.reserve_temporary_cpu(bytes) else { return };
            if self.items.try_reserve_exact(count).is_err() { return; }
            self._storage = Some(credit);
        }
        self.items.push(Item { ticket: row.ticket, page: None, _recipe: None, _payload: payload, _cpu: cpu });
    }

    pub(super) fn attach(&mut self, ticket: Ticket, page: sop_render::RetiredTile, recipe: Option<Box<dyn Send>>) {
        if let Some(item) = self.items.iter_mut().find(|item| item.ticket == ticket) {
            item.page = Some(page);
            item._recipe = recipe;
        }
    }

    pub(super) fn submit(self, renderer: &Renderer, runtime: &Runtime,
        fence: Option<(TemporaryGpu, TemporaryCpu)>, task: &mut Task,
    ) {
        if self.items.is_empty() {
            if let Some((gpu, cpu)) = fence { retire_after_submission(renderer, gpu, cpu); }
            return;
        }
        // Both completion orders are possible. Even unfinished uploads have
        // real writes. GPU credit follows the slower of the queue and drop.
        let worker = fence.map(|credit| {
            let worker = Arc::new(credit);
            let queue = Arc::clone(&worker);
            renderer.queue.submit([]);
            renderer.queue.on_submitted_work_done(move || drop(queue));
            worker
        });
        *task = Some(runtime.spawn_blocking(move || {
            // Keep the normal drop order and all credit through the last
            // use. A long release can also delay a different thread.
            if crate::native_cpu_spans_enabled() {
                let _all = crate::native_cpu_phase("release_worker");
                let mut batch = self;
                for item in batch.items.drain(..) {
                    let image = crate::native_cpu_phase("release_worker_images");
                    drop(item.page);
                    drop(image);
                    let recipe = crate::native_cpu_phase("release_worker_recipe");
                    drop(item._recipe);
                    drop(recipe);
                    let _tile = crate::native_cpu_phase("release_worker_tile");
                    drop(item._payload);
                }
            } else {
                drop(self);
            }
            drop(worker);
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Demand, TileId};

    #[test]
    fn old_world_stays_paid_until_drop_and_full_ledger_falls_back() {
        for limit in [64, 256 * 1024] {
            let mut cache = Cache::new(Budget { tiles: 1, jobs: 1, cpu_bytes: limit, gpu_bytes: 16 }).unwrap();
            let tile = TileId(2, 3);
            let demand = Demand { tile, required: true, cpu_required: true, gpu_requested: true, priority: 0 };
            cache.reconcile([demand]).unwrap();
            let ticket = cache.requests()[0];
            let payload = Arc::new(());
            let weak = Arc::downgrade(&payload);
            assert!(cache.finish(ticket, Ok((payload, 48))));
            assert!(cache.coarse_ready(ticket, 12));
            let mut batch = Batch::new();
            let retired = cache.reconcile_fenced_with_retirement([], &[], 8, |ledger, row| batch.take(ledger, row)).unwrap();
            assert!(cache.resident(tile).is_none());
            assert_eq!(weak.strong_count(), usize::from(limit > 64));
            assert_eq!(cache.counts().external_gpu_bytes, 12);
            if limit > 64 { assert!(cache.counts().cpu_bytes >= 56); }
            else { assert_eq!(cache.counts().cpu_bytes, 8); }
            cache.reconcile([demand]).unwrap();
            assert_ne!(ticket, cache.requests()[0]);
            drop(batch);
            assert_eq!(weak.strong_count(), 0);
            assert_eq!(cache.counts().cpu_bytes, 8);
            drop(retired);
            assert_eq!(cache.counts().external_gpu_bytes, 0);
            assert_eq!(cache.cpu_headroom(), limit);
        }
    }
}
