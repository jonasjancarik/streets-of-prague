//! The exclusive existing worker loan returns only the same Scene shape slack.
use anyhow::{Context,Result, ensure};
use sop_world::streaming::TemporaryCpu;
use std::sync::Arc;
/// No mutable dereference: every Scene preparation, allocation, publication and
/// sole solve must pass the same funding hold. The support worker is immutable.
pub(crate) struct SceneAccess {
    pub(super) inner:Box<sop_physics::Scene>,
    pub(super) credit:Arc<std::sync::Mutex<SceneCredit>>,
}
impl std::ops::Deref for SceneAccess {
    type Target=sop_physics::Scene;
    fn deref(&self)->&Self::Target {&self.inner}
}
impl SceneAccess {
    pub(super) fn funded(&self)->bool {self.credit.lock().expect("exclusive Scene credit").funded()}
    /// Existing stopped-Scene transfer, also used by immutable SupportWorld.
    /// This method never treats an unfinished contact tail as stopped.
    pub(crate) fn lend_stopped_worker_credit(&mut self,epoch:u64,target:&mut TemporaryCpu,bytes:usize)->Result<bool>{
        if !self.funded()||!self.inner.external_stop_epoch_ready(epoch).map_err(|e|anyhow::anyhow!("Source stopped worker Scene: {e:?}"))?{return Ok(false);}
        let available=sop_physics::R2_SHAPE_BYTES.checked_sub(self.inner.status().shape_reservation_bytes).context("Source actual shapes exceed prepaid category")?;
        if bytes==0||bytes>available{return Ok(false);}
        self.credit.lock().expect("exclusive Scene credit").charge.move_bytes_to(target,bytes)?;
        Ok(true)
    }
    pub(crate) fn checked_mut(&mut self)->Result<&mut sop_physics::Scene> {
        ensure!(self.funded(),"Source Scene awaits returned capturing-worker shape credit");
        Ok(&mut self.inner)
    }
}
/// Read-only physical half of the private Population authority. The City must
/// additionally authenticate its retained phase, current key and Motion owner.
pub(crate) fn population_contact_current(scene:&sop_physics::Scene,epoch:u64,stamp:(u64,u64))->bool {
    let status=scene.status();
    stamp.0==epoch&&stamp.1>0&&!status.fault
        &&status.epoch==epoch&&status.steps==stamp.1&&scene.r2_pending_contacts()
        &&scene.r2_contacts_stamp()==Ok(stamp)
}
/// Quote only an already-supported Generated recipe. The caller must still
/// authenticate its stop/birth phase before transferring any Scene credit.
pub(crate) fn generated_shape_recipe(head:usize,unused_shape:usize)->Option<(sop_world::tile_job::physics_budget::WorkerBudget,usize)>{
    use sop_world::tile_job::physics_budget::WorkerBudget;
    let bytes=head.checked_add(unused_shape)?.min(WorkerBudget::Generated.bytes());
    let recipe=if bytes==WorkerBudget::Generated.bytes(){WorkerBudget::Generated}else{WorkerBudget::generated_within(bytes).ok()?};
    let borrowed=bytes.checked_sub(head)?;
    (borrowed>0).then_some((recipe,borrowed))
}
pub(crate) struct SceneCredit {
    pub(super) charge: TemporaryCpu,
    pub(super) full: usize,
}
impl SceneCredit {
    pub(super) fn funded(&self)->bool{self.charge.bytes()==self.full}
    /// The Traffic path restores the real loan without calling State::ready.
    /// Report that live hold from its owner, never as a cached Scene refusal.
    pub(super) fn reported_wait(&self,otherwise:Option<&'static str>)->Option<&'static str>{
        if self.funded(){otherwise}else{Some("capturing_worker_shape_credit")}
    }
}
/// Drops AFTER its worker payload. Even a JS-discarded job/result returns the
/// same borrowed bytes before releasing the remainder of its exclusive loan.
pub(crate) struct WorkerCredit {
    permit: Option<TemporaryCpu>,
    scene: Option<Arc<std::sync::Mutex<SceneCredit>>>,
}
impl WorkerCredit {
    pub(crate) fn new(
        permit: TemporaryCpu,
        scene: Option<Arc<std::sync::Mutex<SceneCredit>>>,
    ) -> Self {
        Self {
            permit: Some(permit),
            scene,
        }
    }
    pub(crate) fn borrowed(&self) -> usize {
        self.scene.as_ref().map_or(0, |s| {
            let c = s.lock().expect("exclusive Scene credit");
            c.full - c.charge.bytes()
        })
    }
    pub(crate) fn restore(&mut self, live: usize) -> Result<bool> {
        let missing = self.borrowed();
        if self.bytes().checked_sub(missing).is_none_or(|n| live > n) {
            return Ok(false);
        }
        if let Some(scene) = self.scene.as_ref() {
            let mut c = scene.lock().expect("exclusive Scene credit");
            self.permit
                .as_mut()
                .expect("exclusive worker permit")
                .move_bytes_to(&mut c.charge, missing)?;
            ensure!(
                c.charge.bytes() == c.full,
                "Source Scene exact reservation restoration"
            );
        }
        Ok(true)
    }
    pub(crate) fn into_inner(mut self) -> TemporaryCpu {
        assert_eq!(
            self.borrowed(),
            0,
            "worker publication before Scene credit restoration"
        );
        self.scene = None;
        self.permit.take().expect("exclusive worker permit")
    }
}
impl std::ops::Deref for WorkerCredit {
    type Target = TemporaryCpu;
    fn deref(&self) -> &TemporaryCpu {
        self.permit.as_ref().expect("exclusive worker permit")
    }
}
impl Drop for WorkerCredit {
    fn drop(&mut self) {
        if let Some(scene) = self.scene.take() {
            let mut c = scene.lock().expect("exclusive Scene credit");
            let missing = c.full - c.charge.bytes();
            self.permit
                .as_mut()
                .expect("exclusive worker permit")
                .move_bytes_to(&mut c.charge, missing)
                .expect("same-cache Scene credit remains in exclusive worker permit");
        }
    }
}

#[cfg(test)]
mod credit_tests {
    use super::*;
    use sop_world::streaming::Cache;
    #[test]
    fn actual_r190_material_recovery_keeps_live_shapes_and_restores_before_pixels_escape(){
        let cache=Cache::<()>::new(sop_world::streaming::Budget{cpu_bytes:768*1024*1024,..Default::default()}).unwrap();
        let scene_bytes=152_124_960;let shape=12_893_128;let cold=299_906_880;
        let other=cache.reserve_temporary_cpu(571_530_791-scene_bytes).unwrap();
        let mut charge=cache.reserve_temporary_cpu(scene_bytes).unwrap();
        let base=cache.cpu_headroom();assert_eq!(base,233_775_577);
        assert!(cache.reserve_temporary_cpu(cold).is_none());
        let missing=cold-base;assert_eq!(missing,66_131_303);assert!(missing<=sop_physics::R2_SHAPE_BYTES-shape);
        let foreign=Cache::<()>::new(Default::default()).unwrap();let mut wrong=foreign.reserve_temporary_cpu(1).unwrap();
        assert!(charge.move_bytes_to(&mut wrong,missing).is_err());assert_eq!(charge.bytes(),scene_bytes);
        let mut permit=cache.reserve_temporary_cpu(base).unwrap();charge.move_bytes_to(&mut permit,missing).unwrap();
        let scene=Arc::new(std::sync::Mutex::new(SceneCredit{charge,full:scene_bytes}));
        let mut worker=WorkerCredit::new(permit,Some(scene.clone()));
        assert!(!scene.lock().unwrap().funded());assert_eq!(worker.bytes(),cold);
        assert!(!worker.restore(base+1).unwrap());assert_eq!(worker.borrowed(),missing);
        let total=cache.counts().cpu_bytes;
        assert!(worker.restore(base).unwrap());assert!(scene.lock().unwrap().funded());assert_eq!(cache.counts().cpu_bytes,total);
        let mut permit=worker.into_inner();
        // The real decode failure/cancel path returns the same old Scene
        // charge after its private pixels/future have dropped.
        scene.lock().unwrap().charge.move_bytes_to(&mut permit,missing).unwrap();
        drop(WorkerCredit::new(permit,Some(scene.clone())));
        assert!(scene.lock().unwrap().funded());assert_eq!(cache.counts().cpu_bytes,571_530_791);
        drop((scene,other));assert_eq!(cache.counts().cpu_bytes,0);
    }
    #[test]
    fn actual_r182_birth_remaining_recipe_keeps_used_shapes_and_restores_before_publish(){
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let cache=Cache::<()>::new(sop_world::streaming::Budget{cpu_bytes:768*1024*1024,..Default::default()}).unwrap();
        let scene_bytes=152_124_960;let actual_shape=17_248_016;
        let other=cache.reserve_temporary_cpu(566_611_908-scene_bytes).unwrap();
        let mut charge=cache.reserve_temporary_cpu(scene_bytes).unwrap();
        let head=cache.cpu_headroom();assert_eq!(head,238_694_460);
        let unused=sop_physics::R2_SHAPE_BYTES-actual_shape;
        assert!(WorkerBudget::generated_within(head).is_ok());
        assert!(WorkerBudget::Generated.bytes()-head>unused);
        let(recipe,borrowed)=generated_shape_recipe(head,unused).unwrap();
        assert_eq!((recipe.bytes(),borrowed),(352_518_444,113_823_984));
        assert!(generated_shape_recipe(1,unused).is_none());
        assert!(generated_shape_recipe(usize::MAX,unused).is_none());
        let mut permit=cache.reserve_temporary_cpu(recipe.bytes()-borrowed).unwrap();
        let foreign=Cache::<()>::new(Default::default()).unwrap();
        let mut foreign_loan=foreign.reserve_temporary_cpu(1).unwrap();
        assert!(charge.move_bytes_to(&mut foreign_loan,borrowed).is_err());
        assert_eq!(charge.bytes(),scene_bytes);
        charge.move_bytes_to(&mut permit,borrowed).unwrap();
        assert_eq!(permit.bytes(),recipe.bytes());
        assert_eq!(charge.bytes(),scene_bytes-unused);
        let scene=Arc::new(std::sync::Mutex::new(SceneCredit{charge,full:scene_bytes}));
        let mut worker=WorkerCredit::new(permit,Some(scene.clone()));
        assert!(!scene.lock().unwrap().funded());
        assert!(!worker.restore(head+1).unwrap());
        assert_eq!(worker.borrowed(),borrowed);
        let used=cache.counts().cpu_bytes;
        assert!(worker.restore(32*1024*1024).unwrap());
        assert_eq!(cache.counts().cpu_bytes,used);
        assert!(scene.lock().unwrap().funded());
        let mut permit=worker.into_inner();
        assert_eq!(permit.bytes(),head);
        // The same discarded/cancelled worker restores before its own loan
        // refunds; no constructor, solve or State::ready is called here.
        scene.lock().unwrap().charge.move_bytes_to(&mut permit,borrowed).unwrap();
        drop(WorkerCredit::new(permit,Some(scene.clone())));
        assert!(scene.lock().unwrap().funded());
        assert_eq!(cache.counts().cpu_bytes,scene_bytes+other.bytes());
        drop((scene,other));assert_eq!(cache.counts().cpu_bytes,0);
    }
    fn credit() -> (
        Cache<()>,Arc<std::sync::Mutex<SceneCredit>>,WorkerCredit,TemporaryCpu,
    ) {credit_at(435_201_732,152_124_856,63_794_096)}
    fn credit_at(used:usize,scene_room:usize,actual_shape:usize) -> (
        Cache<()>,
        Arc<std::sync::Mutex<SceneCredit>>,
        WorkerCredit,
        TemporaryCpu,
    ) {
        // Captured R117 full-route Cache ledger. All required pages and every
        // unrelated owner stay charged; this tests tokens, not fake geometry.
        let cache = Cache::new(sop_world::streaming::Budget {
            tiles: 5,
            jobs: 1,
            cpu_bytes: 768 * 1024 * 1024,
            gpu_bytes: 1,
        })
        .unwrap();
        let used_bytes=used;let scene_bytes=scene_room;
        let unrelated = cache.reserve_temporary_cpu(used_bytes - scene_bytes).unwrap();
        let mut charge = cache.reserve_temporary_cpu(scene_bytes).unwrap();
        let remaining = cache.cpu_headroom();
        let job = 368 * 1024 * 1024;
        assert_eq!(remaining,768*1024*1024-used_bytes);
        assert!(cache.reserve_temporary_cpu(job).is_none());
        let mut permit = cache.reserve_temporary_cpu(remaining).unwrap();
        let deficit = job - remaining;
        assert!(deficit>0);
        assert!(deficit <= sop_physics::R2_SHAPE_BYTES - actual_shape);
        charge.move_bytes_to(&mut permit, deficit).unwrap();
        assert_eq!(permit.bytes(), job);
        assert!(charge.bytes() >= scene_bytes - (sop_physics::R2_SHAPE_BYTES - actual_shape));
        let scene = Arc::new(std::sync::Mutex::new(SceneCredit {
            charge,
            full: scene_bytes,
        }));
        let worker = WorkerCredit::new(permit, Some(scene.clone()));
        assert_eq!(cache.cpu_headroom(), 0);
        (cache, scene, worker, unrelated)
    }
    #[test]
    fn actual_r145_birth_worker_deficit_stays_paid_until_full_restoration(){
        // Exact captured first-frame ledger; the worker token test certifies
        // ownership transfer, not geometry readiness or the separate Scene seal.
        let(cache,scene,mut worker,unrelated)=credit_at(442_055_920,152_124_960,14_669_408);
        assert_eq!(worker.borrowed(),22_625_520);
        assert_eq!(scene.lock().unwrap().reported_wait(None),Some("capturing_worker_shape_credit"));
        assert_eq!(worker.bytes(),385_875_968);
        assert!(!worker.restore(363_250_449).unwrap());
        assert_eq!(worker.borrowed(),22_625_520);
        let total=cache.counts().cpu_bytes;
        assert!(worker.restore(100*1024*1024).unwrap());
        assert_eq!(cache.counts().cpu_bytes,total);
        assert_eq!(scene.lock().unwrap().charge.bytes(),152_124_960);
        // No State::ready/preflight ran: the actual token restoration itself
        // clears only the credit hold, preserving any independent Scene wait.
        assert_eq!(scene.lock().unwrap().reported_wait(None),None);
        assert_eq!(scene.lock().unwrap().reported_wait(Some("source_colliders")),Some("source_colliders"));
        let permit=worker.into_inner();assert_eq!(permit.bytes(),363_250_448);
        drop(permit);assert_eq!(cache.counts().cpu_bytes,152_124_960+unrelated.bytes());

        // R154 reached this exact legitimate active-borrow boundary, then a
        // new frame tried to allocate its Flight/callback despite the lock.
        // The production frame and read-only queue poll now share funded().
        let(cache,scene,mut worker,unrelated)=credit_at(442_056_248,152_124_960,14_669_408);
        assert_eq!(worker.borrowed(),22_625_848);
        assert_eq!(cache.cpu_headroom(),0);
        let used=cache.counts().cpu_bytes;
        assert!(!scene.lock().unwrap().funded());
        // Holding the frame requires no receipt, callback, or extra loan.
        assert_eq!(cache.counts().cpu_bytes,used);
        assert!(worker.restore(100*1024*1024).unwrap());
        assert!(scene.lock().unwrap().funded());
        assert_eq!(cache.counts().cpu_bytes,used);
        // finish() owns the mutable host until the acknowledged worker's
        // remaining loan/payload is installed/dropped; no frame interleaves.
        drop(worker.into_inner());
        assert!(cache.cpu_headroom()>0);
        assert_eq!(cache.counts().cpu_bytes,152_124_960+unrelated.bytes());
    }
    #[test]
    fn capturing_worker_restores_exact_scene_credit_before_publication() {
        let (cache, scene, mut worker, _unrelated) = credit();
        let deficit = worker.borrowed();
        assert!(!worker.restore(worker.bytes() - deficit + 1).unwrap());
        assert_eq!(worker.borrowed(), deficit);
        let used = cache.counts().cpu_bytes;
        assert!(worker.restore(100 * 1024 * 1024).unwrap());
        assert_eq!(worker.borrowed(), 0);
        assert_eq!(cache.counts().cpu_bytes, used);
        let permit = worker.into_inner();
        assert_eq!(permit.bytes(), 370_104_636);
        let c = scene.lock().unwrap();
        assert_eq!(c.charge.bytes(), c.full);
    }
    #[test]
    fn discarded_worker_repays_after_payload_and_preserves_old_scene_owner() {
        let (cache, scene, worker, unrelated) = credit();
        let before = scene.lock().unwrap().charge.bytes();
        struct Payload(Arc<std::sync::Mutex<SceneCredit>>, usize);
        impl Drop for Payload {
            fn drop(&mut self) {
                assert_eq!(self.0.lock().unwrap().charge.bytes(), self.1);
            }
        }
        struct Packet {
            _payload: Payload,
            _worker: WorkerCredit,
        }
        drop(Packet {
            _payload: Payload(scene.clone(), before),
            _worker: worker,
        });
        let c = scene.lock().unwrap();
        assert_eq!(c.charge.bytes(), c.full);
        assert_eq!(cache.counts().cpu_bytes, c.full + unrelated.bytes());
    }
    #[test]
    fn stale_worker_keeps_old_credit_owner_until_payload_drop() {
        let (cache, scene, worker, unrelated) = credit();
        drop(scene); // new-epoch Scene publication cannot retarget this loan
        drop(worker); // the old actual charge is restored, then its last owner drops
        assert_eq!(cache.counts().cpu_bytes, unrelated.bytes());
    }
}
