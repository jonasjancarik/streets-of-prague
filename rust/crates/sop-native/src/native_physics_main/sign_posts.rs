//! Narrow Source post adapters; no second physics/publisher loop.
use super::*;
use crate::native_physics::sign_posts::LiveSource;
use sop_world::traffic_signs::post::Post as Lamp;
impl State {
    pub fn sign_posts_requested(&self) -> bool {
        self.r2_requested
    }
    pub fn hold_sign_posts(&mut self, wait: bool) {
        self.sign_wait = wait;
    }
    pub fn sign_post_capacity(&self) -> usize {
        self.scene.as_deref().map_or(0, Scene::sign_post_capacity)
    }
    pub fn signal_delta(&self,epoch:u64,lamp:&Lamp)->Result<Option<[[f64;4];4]>> {
        self.scene.as_ref().map_or(Ok(None),|s|s.signal_delta(epoch,lamp)
            .map_err(|e|anyhow::anyhow!("signal pole readback: {e:?}")))
    }
    pub fn sign_post_state(
        &self,
        epoch: u64,
        lamp: &Lamp,
    ) -> Result<Option<crate::native_physics::sign_posts::PostState>> {
        self.scene.as_ref().map_or(Ok(None), |s| {
            s.sign_post_state(epoch, lamp)
                .map_err(|e| anyhow::anyhow!("Source post current pose: {e:?}"))
        })
    }
    pub fn can_retire_sign_post(
        &self,
        epoch: u64,
        lamp: &Lamp,
        walker: Option<[f64; 2]>,
    ) -> Result<bool> {
        self.scene.as_ref().map_or(Ok(true), |s| {
            s.can_retire_sign_post(epoch, lamp, walker)
                .map_err(|e| anyhow::anyhow!("Source post support: {e:?}"))
        })
    }
    pub fn sign_post_transaction_needed(&self, wanted: &[Arc<Lamp>]) -> bool {
        self.scene
            .as_ref()
            .is_some_and(|s| !s.sign_post_plan_current(wanted))
    }
    pub fn sign_post_construction_bytes(&self) -> usize {
        Scene::sign_post_construction_bytes()
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One atomic Source/Scene/draw publication with actual prepaid work"
    )]
    pub fn publish_sign_posts(
        &mut self,
        epoch: u64,
        sources: &[LiveSource<'_>],
        wanted: &[Arc<Lamp>],
        walker: Option<[f64; 2]>,
        cache: &Cache<PreparedTile>,
        scratch: Option<&TemporaryCpu>,
        publish: impl FnOnce(),
    ) -> Result<bool> {
        let (Some(s), Some(scope)) = (&mut self.scene, &self._charge) else {
            return Ok(false);
        };
        if !s.sign_post_plan_current(wanted) {
            if s.r2_pending_contacts() {
                return Ok(false);
            }
            if !s.actor_bank_ready() {
                return Ok(false);
            }
            let work = crate::native_physics::sign_posts::Work::prepare(
                cache,
                scope,
                scratch.context("Source post prepaid construction credit absent")?,
            )
            .map_err(|e| anyhow::anyhow!("Source post work owner: {e:?}"))?;
            let p = match s.prepare_sign_posts(epoch, sources, wanted, walker, work) {
                Ok(p) => p,
                Err(
                    crate::native_physics::Error::Funding
                    | crate::native_physics::Error::Support(_)
                    | crate::native_physics::Error::Pinned(_),
                ) => return Ok(false),
                Err(e) => anyhow::bail!("complete Source post admission: {e:?}"),
            };
            p.publish();
        }
        publish();
        Ok(true)
    }
    pub fn with_sign_post_knocks(
        &mut self,
        epoch: u64,
        mut consume: impl FnMut(u64, &crate::native_physics::sign_posts::Knock) -> Result<()>,
    ) -> Result<()> {
        if let Some(scene) = &mut self.scene {
            let batch = scene
                .take_sign_post_knocks(epoch)
                .map_err(|e| anyhow::anyhow!("Source post event: {e:?}"))?;
            for hit in batch.records() {
                consume(batch.sequence().context("Source post event sequence")?, hit)?;
            }
        }
        Ok(())
    }
}
