//! One bounded caption pool. Linear native body records retain their exact
//! slot; pending workers pin the same reservation through cancellation/ack.
use anyhow::{Context, Result, ensure};
use sop_render::Renderer;
use sop_world::{
    models::{
        ModelIdentity,
        bus_service::{CaptionSet, PreparedBuses, RESIDENT_SETS},
    },
    streaming::TemporaryCpu,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
struct Key {
    scope: Arc<()>,
    serial: u64,
    slot: usize,
    route: usize,
}
pub struct Lease {
    key: Arc<Key>,
    raw_route: usize,
}
impl Lease {
    pub fn slot(&self) -> usize {
        self.key.slot
    }
    pub fn route(&self) -> usize {
        self.key.route
    }
    pub fn raw_route(&self) -> usize {
        self.raw_route
    }
}
struct Slot {
    key: Weak<Key>,
    ready: Option<Arc<CaptionSet>>,
    pending: bool,
}
pub struct Pool {
    scope: Arc<()>,
    asset: ModelIdentity,
    serial: u64,
    slots: [Slot; RESIDENT_SETS],
}
pub struct Work {
    key: Arc<Key>,
    models: Arc<PreparedBuses>,
    cancel: Arc<AtomicBool>,
    cpu: TemporaryCpu,
}
pub struct Completed {
    key: Arc<Key>,
    result: Result<CaptionSet, String>,
    _cpu: TemporaryCpu,
}
impl Work {
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
    pub fn run(self) -> Completed {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.models
                .decode_caption_set(self.key.route, &|| self.cancel.load(Ordering::Acquire))
        }))
        .map_err(|_| "bus caption worker panicked".to_owned())
        .and_then(|r| r.map_err(|e| format!("{e:#}")));
        Completed {
            key: self.key,
            result,
            _cpu: self.cpu,
        }
    }
}
impl Pool {
    pub fn new(models: &PreparedBuses) -> Self {
        Self {
            scope: Arc::new(()),
            asset: models.identity(),
            serial: 0,
            slots: std::array::from_fn(|_| Slot {
                key: Weak::new(),
                ready: None,
                pending: false,
            }),
        }
    }
    fn check(&self, models: &PreparedBuses) -> Result<()> {
        ensure!(
            models.owns(&self.asset),
            "bus caption pool actual model owner"
        );
        Ok(())
    }
    fn valid(&self, l: &Lease) -> bool {
        Arc::ptr_eq(&self.scope, &l.key.scope)
            && self.slots[l.key.slot]
                .key
                .upgrade()
                .is_some_and(|k| Arc::ptr_eq(&k, &l.key))
    }
    pub fn spare(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.key.strong_count() == 0)
            .count()
    }
    pub fn reserve(&mut self, models: &PreparedBuses, raw_route: usize) -> Result<Lease> {
        self.check(models)?;
        let r = models
            .metadata
            .captions
            .routes
            .get(raw_route)
            .context("actual raw bus caption route")?;
        let canonical = models
            .metadata
            .captions
            .routes
            .iter()
            .position(|q| q.front == r.front && q.side == r.side && q.roof == r.roof)
            .unwrap();
        for s in &self.slots {
            if let Some(key) = s.key.upgrade()
                && key.route == canonical
            {
                return Ok(Lease { key, raw_route });
            }
        }
        let slot = self
            .slots
            .iter()
            .position(|s| s.key.strong_count() == 0)
            .context("bus caption residency is full")?;
        self.serial = self
            .serial
            .checked_add(1)
            .context("bus caption reservation sequence")?;
        let key = Arc::new(Key {
            scope: self.scope.clone(),
            serial: self.serial,
            slot,
            route: canonical,
        });
        self.slots[slot] = Slot {
            key: Arc::downgrade(&key),
            ready: None,
            pending: false,
        };
        Ok(Lease { key, raw_route })
    }
    /// Caller lends the existing one-MiB cache reservation. No file read, caption
    /// decompression, ID or RNG work occurs on the simulation thread.
    pub fn work(
        &mut self,
        l: &Lease,
        models: Arc<PreparedBuses>,
        cpu: TemporaryCpu,
    ) -> Result<Work> {
        self.check(&models)?;
        ensure!(self.valid(l), "foreign bus caption reservation");
        let s = &mut self.slots[l.slot()];
        ensure!(
            s.ready.is_none() && !s.pending,
            "bus caption is already ready/preparing"
        );
        s.pending = true;
        Ok(Work {
            key: l.key.clone(),
            models,
            cancel: Arc::new(AtomicBool::new(false)),
            cpu,
        })
    }
    pub fn complete(&mut self, c: Completed) -> Result<bool> {
        if !Arc::ptr_eq(&self.scope, &c.key.scope)
            || self.slots[c.key.slot]
                .key
                .upgrade()
                .is_none_or(|k| !Arc::ptr_eq(&k, &c.key))
        {
            return Ok(false);
        }
        let s = &mut self.slots[c.key.slot];
        ensure!(s.pending, "duplicate bus caption completion");
        s.pending = false;
        if Arc::strong_count(&c.key) == 1 {
            return Ok(false);
        }
        let set = c.result.map_err(anyhow::Error::msg)?;
        ensure!(
            set.route == c.key.route,
            "bus caption completion actual route"
        );
        s.ready = Some(Arc::new(set));
        Ok(true)
    }
    pub fn cpu_ready(&self, l: &Lease) -> bool {
        self.valid(l) && self.slots[l.slot()].ready.is_some()
    }
    pub fn ready(&self, l: &Lease, r: &Renderer, models: &PreparedBuses) -> bool {
        self.cpu_ready(l) && r.bus_caption_ready(models, l.slot(), l.route())
    }
    /// At most two actual sets/oneMiB per publication turn; reuse all geometry and
    /// bindings. The current cohort must already omit genuinely retired owners.
    pub fn upload_turn(&self, r: &mut Renderer, models: &PreparedBuses) -> Result<usize> {
        self.check(models)?;
        let mut uploaded = 0;
        for (slot, s) in self.slots.iter().enumerate() {
            if s.key.strong_count() > 0
                && let Some(set) = &s.ready
                && !r.bus_caption_ready(models, slot, set.route)
            {
                r.upload_bus_caption(models, slot, set)?;
                uploaded += 1;
                if uploaded == 2 {
                    break;
                }
            }
        }
        Ok(uploaded)
    }
    pub fn needs_work(&self, l: &Lease) -> bool {
        self.valid(l) && self.slots[l.slot()].ready.is_none() && !self.slots[l.slot()].pending
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"capacity":RESIDENT_SETS,"spare":self.spare(),"reserved":self.slots.iter().filter_map(|s|s.key.upgrade()).map(|k|serde_json::json!({"slot":k.slot,"route":k.route,"serial":k.serial})).collect::<Vec<_>>(),"preparing":self.slots.iter().filter(|s|s.pending).count(),"decoded":self.slots.iter().filter(|s|s.ready.is_some()&&s.key.strong_count()>0).count(),"decoded_bytes":self.slots.iter().filter(|s|s.key.strong_count()>0).filter_map(|s|s.ready.as_ref()).map(|s|s.images.iter().map(|i|i.pixels.capacity()).sum::<usize>()).sum::<usize>()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires existing actual bank; set SOP_BUS_MODEL_CACHE"]
    fn bus_caption_pool_retains_worker_credit_until_ack_and_rejects_retired_results() {
        let path = std::env::var_os("SOP_BUS_MODEL_CACHE").expect("existing actual bus bank");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let bytes = std::fs::read(path).unwrap();
        let drivers = std::fs::read(root.join("car-drivers.glb")).unwrap();
        let models = Arc::new(PreparedBuses::decode(Arc::from(bytes), &drivers).unwrap());
        let mut pool = Pool::new(&models);
        let cache = sop_world::streaming::Cache::<()>::new(Default::default()).unwrap();
        let lease = pool.reserve(&models, 152).unwrap();
        assert_eq!(lease.raw_route(), 152);
        assert_eq!(pool.spare(), 63);
        let work = pool
            .work(
                &lease,
                models.clone(),
                cache
                    .reserve_temporary_cpu(sop_world::models::bus_service::CAPTION_PEAK_BYTES)
                    .unwrap(),
            )
            .unwrap();
        work.cancel_flag().store(true, Ordering::Release);
        drop(lease);
        assert_eq!(
            pool.spare(),
            63,
            "retired work must keep its exact slot pinned until acknowledgement"
        );
        assert!(!pool.complete(work.run()).unwrap());
        assert_eq!(pool.spare(), 64);
        let next = pool.reserve(&models, 153).unwrap();
        assert!(!pool.cpu_ready(&next));
        let work = pool
            .work(
                &next,
                models,
                cache
                    .reserve_temporary_cpu(sop_world::models::bus_service::CAPTION_PEAK_BYTES)
                    .unwrap(),
            )
            .unwrap();
        assert!(pool.complete(work.run()).unwrap());
        assert!(pool.cpu_ready(&next));
        assert_eq!(pool.status()["decoded_bytes"], 393216);
        drop(next);
        assert_eq!(pool.spare(), 64);
    }
}
