//! The exclusive existing worker loan returns only the same Scene shape slack.
use anyhow::{Result, ensure};
use sop_world::streaming::TemporaryCpu;
use std::sync::Arc;
pub(crate) struct SceneCredit {
    pub(super) charge: TemporaryCpu,
    pub(super) full: usize,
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
    fn credit() -> (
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
        const USED: usize = 435_201_732;
        const SCENE: usize = 152_124_856;
        let unrelated = cache.reserve_temporary_cpu(USED - SCENE).unwrap();
        let mut charge = cache.reserve_temporary_cpu(SCENE).unwrap();
        let remaining = cache.cpu_headroom();
        let job = 368 * 1024 * 1024;
        assert_eq!(remaining, 370_104_636);
        assert!(cache.reserve_temporary_cpu(job).is_none());
        let mut permit = cache.reserve_temporary_cpu(remaining).unwrap();
        let deficit = job - remaining;
        assert_eq!(deficit, 15_771_332);
        assert!(deficit <= sop_physics::R2_SHAPE_BYTES - 63_794_096);
        charge.move_bytes_to(&mut permit, deficit).unwrap();
        assert_eq!(permit.bytes(), job);
        assert!(charge.bytes() >= SCENE - (sop_physics::R2_SHAPE_BYTES - 63_794_096));
        let scene = Arc::new(std::sync::Mutex::new(SceneCredit {
            charge,
            full: SCENE,
        }));
        let worker = WorkerCredit::new(permit, Some(scene.clone()));
        assert_eq!(cache.cpu_headroom(), 0);
        (cache, scene, worker, unrelated)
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
