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
    // Inner holds only Weak keys, so this is not a cycle. The final live
    // Lease/Work/Completed keeps the actual pool/key Graph charge paid.
    _pool:Pool,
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
struct ReadyCaption{set:CaptionSet,cpu:TemporaryCpu}
impl std::ops::Deref for ReadyCaption{type Target=CaptionSet;fn deref(&self)->&CaptionSet{&self.set}}
type UploadTurn=[Option<(usize,Arc<ReadyCaption>)>;2];
struct Slot {
    key: Weak<Key>,
    ready: Option<Arc<ReadyCaption>>,
    pending: bool,
}
struct Inner {
    budget:Option<sop_core::network::GraphBudget>,
    scope: Arc<()>,
    asset: ModelIdentity,
    serial: u64,
    slots: [Slot; RESIDENT_SETS],
    _memory:Option<sop_core::network::GraphMemory>,
}
pub struct Work {
    key: Arc<Key>,
    models: Arc<PreparedBuses>,
    _owner:Option<Arc<crate::native_bus_assets::Prepared>>,
    cancel: Arc<AtomicBool>,
    cpu: TemporaryCpu,
}
pub struct Completed {
    key: Arc<Key>,
    result: Result<CaptionSet, String>,
    _cpu: TemporaryCpu,
}
impl Work {
    pub fn keep_owner(mut self,owner:Arc<crate::native_bus_assets::Prepared>)->Result<Self>{ensure!(Arc::ptr_eq(&self.models,&owner.models)&&owner.has_credit(),"caption actual model/retained credit owner");self._owner=Some(owner);Ok(self)}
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
impl Inner {
    pub fn new(models: &PreparedBuses) -> Self {
        Self {
            _memory:None,budget:None,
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
    pub fn reserve(&mut self, models: &PreparedBuses, raw_route: usize, pool:Pool) -> Result<Lease> {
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
            _pool:pool,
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
            models,_owner:None,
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
        let mut cpu=c._cpu;
        let set = c.result.map_err(anyhow::Error::msg)?;
        ensure!(
            set.route == c.key.route,
            "bus caption completion actual route"
        );
        let bytes=std::mem::size_of::<ReadyCaption>()+2*std::mem::size_of::<usize>()+set.images.iter().map(|i|i.pixels.capacity()).sum::<usize>();
        cpu.shrink_to(bytes)?;
        s.ready = Some(Arc::new(ReadyCaption{set,cpu}));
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
    fn uploads(&self,r:&Renderer,models:&PreparedBuses)->Result<UploadTurn>{
        self.check(models)?;let mut uploads=[None,None];let mut n=0;
        for (slot,s) in self.slots.iter().enumerate(){if s.key.strong_count()>0&&let Some(set)=&s.ready&&!r.bus_caption_ready(models,slot,set.route){uploads[n]=Some((slot,set.clone()));n+=1;if n==2{break;}}}
        Ok(uploads)
    }
    #[cfg(any(target_arch="wasm32",test))]
    fn has_uploads(&self,models:&PreparedBuses,ready:&mut impl FnMut(usize,usize)->bool)->Result<bool>{
        self.check(models)?;
        Ok(self.slots.iter().enumerate().any(|(slot,s)|s.key.strong_count()>0&&s.ready.as_ref().is_some_and(|set|!ready(slot,set.route))))
    }
    pub fn needs_work(&self, l: &Lease) -> bool {
        self.valid(l) && self.slots[l.slot()].ready.is_none() && !self.slots[l.slot()].pending
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"capacity":RESIDENT_SETS,"spare":self.spare(),"reserved":self.slots.iter().filter_map(|s|s.key.upgrade()).map(|k|serde_json::json!({"slot":k.slot,"route":k.route,"serial":k.serial})).collect::<Vec<_>>(),"preparing":self.slots.iter().filter(|s|s.pending).count(),"decoded":self.slots.iter().filter(|s|s.ready.is_some()&&s.key.strong_count()>0).count(),"retained_credit":self.slots.iter().filter_map(|s|s.ready.as_ref()).map(|r|r.cpu.bytes()).sum::<usize>(),"decoded_bytes":self.slots.iter().filter(|s|s.key.strong_count()>0).filter_map(|s|s.ready.as_ref()).map(|s|s.images.iter().map(|i|i.pixels.capacity()).sum::<usize>()).sum::<usize>()})
    }
}

/// One model-qualified slot owner shared across current/candidate City owners.
/// Each lease/work still pins its actual slot until its real completion.
#[derive(Clone)]
pub struct Pool{inner:Arc<std::sync::Mutex<Inner>>}
impl Pool{
    #[cfg(target_arch="wasm32")]
    pub fn has_uploads(&self,r:&Renderer,m:&PreparedBuses)->Result<bool>{self.inner.lock().expect("bus pool").has_uploads(m,&mut|slot,route|r.bus_caption_ready(m,slot,route))}
    #[cfg(target_arch="wasm32")]
    pub fn same_owner(&self,other:&Self)->bool{Arc::ptr_eq(&self.inner,&other.inner)}
    #[cfg(target_arch="wasm32")]
    pub fn cpu_bytes(&self)->usize{self.inner.lock().expect("bus pool").slots.iter().filter_map(|s|s.ready.as_ref()).map(|r|r.cpu.bytes()).sum()}
    pub fn ownership_bytes()->usize{std::mem::size_of::<std::sync::Mutex<Inner>>()+2*std::mem::size_of::<usize>()+RESIDENT_SETS*(std::mem::size_of::<Key>()+2*std::mem::size_of::<usize>())+2*std::mem::size_of::<usize>()}
    pub fn with_budget(models:&PreparedBuses,budget:&sop_core::network::GraphBudget)->Result<Self>{
        let memory=budget.reserve_memory(Self::ownership_bytes())?;
        let mut inner=Inner::new(models);inner._memory=Some(memory);inner.budget=Some(budget.clone());Ok(Self{inner:Arc::new(std::sync::Mutex::new(inner))})
    }
    #[cfg(test)]pub fn new(models:&PreparedBuses)->Self{Self{inner:Arc::new(std::sync::Mutex::new(Inner::new(models)))}}
    pub fn owns(&self,models:&PreparedBuses,budget:&sop_core::network::GraphBudget)->bool{let inner=self.inner.lock().expect("bus pool");inner.check(models).is_ok()&&inner.budget.as_ref().is_some_and(|b|b.same_owner(budget))}
    /// A completed worker can still be in the event queue. Gate replay
    /// on the actual owner acknowledgement, including a retired slot.
    #[cfg(any(not(target_arch="wasm32"),test))]
    pub(crate) fn decoding(&self)->bool{
        self.inner.lock().expect("bus pool").slots.iter().any(|slot|slot.pending)
    }
    pub fn spare(&self)->usize{self.inner.lock().expect("bus pool").spare()}
    pub fn reserve(&mut self,models:&PreparedBuses,route:usize)->Result<Lease>{self.inner.lock().expect("bus pool").reserve(models,route,self.clone())}
    pub fn work(&mut self,l:&Lease,models:Arc<PreparedBuses>,cpu:TemporaryCpu)->Result<Work>{self.inner.lock().expect("bus pool").work(l,models,cpu)}
    pub fn complete(&mut self,c:Completed)->Result<bool>{self.inner.lock().expect("bus pool").complete(c)}
    #[cfg(test)]
    pub fn cpu_ready(&self,l:&Lease)->bool{self.inner.lock().expect("bus pool").cpu_ready(l)}
    pub fn ready(&self,l:&Lease,r:&Renderer,m:&PreparedBuses)->bool{self.inner.lock().expect("bus pool").ready(l,r,m)}
    pub fn upload_turn(&self,r:&mut Renderer,m:&PreparedBuses)->Result<usize>{let uploads=self.inner.lock().expect("bus pool").uploads(r,m)?;let mut count=0;for(slot,set)in uploads.into_iter().flatten(){r.upload_bus_caption(m,slot,&set)?;count+=1;}Ok(count)}
    pub fn needs_work(&self,l:&Lease)->bool{self.inner.lock().expect("bus pool").needs_work(l)}
    pub fn status(&self)->serde_json::Value{self.inner.lock().expect("bus pool").status()}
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
        // The actual first Praha constructor selected canonical route153.
        // CPU decode is independent of an unacknowledged picture Flight;
        // only a decoded, live set is eligible to start its paid GPU turn.
        let cold_cache=sop_world::streaming::Cache::<()>::new(Default::default()).unwrap();
        let mut cold=Pool::new(&models);
        let first=cold.reserve(&models,153).unwrap();
        assert_eq!((first.raw_route(),first.key.route),(153,153));
        assert!(cold.needs_work(&first));
        assert!(!cold.inner.lock().unwrap().has_uploads(&models,&mut|_,_|panic!("undecoded caption queried GPU")).unwrap());
        let work=cold.work(&first,models.clone(),cold_cache.reserve_temporary_cpu(sop_world::models::bus_service::CAPTION_PEAK_BYTES).unwrap()).unwrap();
        assert!(!cold.needs_work(&first));
        let completed=work.run();
        assert!(cold.decoding(),"a decoded but unacknowledged slot must hold replay");
        assert!(cold.complete(completed).unwrap());
        assert!(!cold.decoding());
        assert!(cold.cpu_ready(&first));
        assert!(cold.inner.lock().unwrap().has_uploads(&models,&mut|slot,route|{assert_eq!((slot,route),(first.slot(),153));false}).unwrap());
        // Renderer readiness is read-only here; this CPU case does not claim
        // a device ACK. Runtime frame ordering must wait for the real Queue
        // callback before the initial actor constructor can observe readiness.
        assert!(!cold.inner.lock().unwrap().has_uploads(&models,&mut|slot,route|slot==first.slot()&&route==153).unwrap());
        assert!(!cold.needs_work(&first));
        drop(first);drop(cold);assert_eq!(cold_cache.counts().cpu_bytes,0);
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
        assert!(pool.decoding());
        assert!(!pool.complete(work.run()).unwrap());
        assert!(!pool.decoding());
        assert_eq!(pool.spare(), 64);
        let next = pool.reserve(&models, 153).unwrap();
        assert!(!pool.cpu_ready(&next));
        let work = pool
            .work(
                &next,
                models.clone(),
                cache
                    .reserve_temporary_cpu(sop_world::models::bus_service::CAPTION_PEAK_BYTES)
                    .unwrap(),
            )
            .unwrap();
        assert!(pool.complete(work.run()).unwrap());
        assert!(pool.cpu_ready(&next));
        assert_eq!(pool.status()["decoded_bytes"], 438272);
        let escaped=pool.inner.lock().unwrap().slots[next.slot()].ready.as_ref().unwrap().clone();
        let paid=cache.counts().cpu_bytes;
        assert_eq!(paid,escaped.cpu.bytes());
        drop(next);
        assert_eq!(pool.spare(), 64);
        drop(pool);assert_eq!(cache.counts().cpu_bytes,paid,"escaped upload pixels keep actual credit after pool drop");
        drop(escaped);assert_eq!(cache.counts().cpu_bytes,0);
        // Candidate/current share one canonical slot. Cancellation ACK through
        // the surviving pool clears pending before that actual lease retries.
        let mut current=Pool::new(&models);let mut candidate=current.clone();
        let retained=current.reserve(&models,152).unwrap();
        let temporary=candidate.reserve(&models,152).unwrap();
        let work=candidate.work(&temporary,models.clone(),cache.reserve_temporary_cpu(sop_world::models::bus_service::CAPTION_PEAK_BYTES).unwrap()).unwrap();
        work.cancel_flag().store(true,Ordering::Release);drop(temporary);drop(candidate);
        assert!(current.complete(work.run()).is_err());assert!(current.needs_work(&retained));assert_eq!(cache.counts().cpu_bytes,0);
        let graph=sop_core::network::GraphBudget::new(Default::default());
        let mut pool=Pool::with_budget(&models,&graph).unwrap();let key=pool.reserve(&models,152).unwrap();
        let work=pool.work(&key,models,cache.reserve_temporary_cpu(sop_world::models::bus_service::CAPTION_PEAK_BYTES).unwrap()).unwrap();
        drop(key);drop(pool);assert_eq!(graph.usage().bytes,Pool::ownership_bytes(),"escaped Work retains real pool/key headers");
        let completed=work.run();assert_eq!(graph.usage().bytes,Pool::ownership_bytes());drop(completed);assert_eq!(graph.usage().bytes,0);assert_eq!(cache.counts().cpu_bytes,0);
    }
}
