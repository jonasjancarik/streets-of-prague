//! Narrow Source post adapters; no second physics/publisher loop.
use super::*;
use sop_world::native_wire_poles::{LiveSource, Pole};
impl State {
    pub fn wire_poles_requested(&self) -> bool {
        self.r2_requested
    }
    pub fn hold_wire_poles(&mut self, wait: bool) {
        self.pole_wait = wait;
    }
    pub fn wire_pole_capacity(&self) -> usize {
        self.scene.as_deref().map_or(0, Scene::wire_pole_capacity)
    }
    pub fn post_queries(&self) -> impl Fn([f64; 3]) -> bool + Copy + '_ {
        let queries = self.scene.as_deref().map(Scene::post_queries);
        move |point| queries.as_ref().is_some_and(|q| q(point))
    }
    pub fn sign_queries(&self) -> impl Fn([f64;3],bool)->bool + Copy + '_ {
        let queries=self.scene.as_deref().map(Scene::sign_queries);
        move |point,check_level| queries.as_ref().is_some_and(|q|q(point,check_level))
    }
    pub fn wire_pole_source_interest(&self, bounds: [f64; 4]) -> bool {
        self.scene
            .as_ref()
            .is_some_and(|s| s.wire_pole_source_interest(bounds))
    }
    pub fn wire_pole_state(
        &self,
        epoch: u64,
        pole: &Pole,
    ) -> Result<Option<crate::native_physics::wire_poles::PoleState>> {
        self.scene.as_ref().map_or(Ok(None), |s| {
            s.wire_pole_state(epoch, pole)
                .map_err(|e| anyhow::anyhow!("Source post current pose: {e:?}"))
        })
    }
    pub fn can_retire_wire_pole(
        &self,
        epoch: u64,
        pole: &Pole,
        walker: Option<[f64; 2]>,
    ) -> Result<bool> {
        self.scene.as_ref().map_or(Ok(true), |s| {
            s.can_retire_wire_pole(epoch, pole, walker)
                .map_err(|e| anyhow::anyhow!("Source post support: {e:?}"))
        })
    }
    pub fn wire_pole_transaction_needed(&self, wanted: &[Arc<Pole>]) -> bool {
        self.scene
            .as_ref()
            .is_some_and(|s| !s.wire_pole_plan_current(wanted))
    }
    pub fn wire_pole_construction_bytes(&self) -> usize {
        Scene::wire_pole_construction_bytes()
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One atomic Source/Scene/draw publication with actual prepaid work"
    )]
    pub fn publish_wire_poles(
        &mut self,
        epoch: u64,
        sources: &[LiveSource<'_>],
        wanted: &[Arc<Pole>],
        walker: Option<[f64; 2]>,
        cache: &Cache<PreparedTile>,
        scratch: Option<&TemporaryCpu>,
        publish: impl FnOnce(),
    ) -> Result<bool> {
        let (Some(s), Some(scope)) = (&mut self.scene, &self._charge) else {
            return Ok(false);
        };
        if !s.wire_pole_plan_current(wanted) {
            if !s.actor_bank_ready() {
                return Ok(false);
            }
            let work = crate::native_physics::wire_poles::Work::prepare(
                cache,
                scope,
                scratch.context("Source post prepaid construction credit absent")?,
            )
            .map_err(|e| anyhow::anyhow!("Source post work owner: {e:?}"))?;
            let p = match s.prepare_wire_poles(epoch, sources, wanted, walker, work) {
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
    pub fn with_wire_pole_knocks(
        &mut self,
        epoch: u64,
        mut consume: impl FnMut(u64, &crate::native_physics::wire_poles::Knock) -> Result<()>,
    ) -> Result<()> {
        if let Some(scene) = &mut self.scene {
            let batch = scene
                .take_wire_pole_knocks(epoch)
                .map_err(|e| anyhow::anyhow!("Source post event: {e:?}"))?;
            for hit in batch.records() {
                consume(batch.sequence().context("Source post event sequence")?, hit)?;
            }
        }
        Ok(())
    }
}
