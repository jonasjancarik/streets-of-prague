//! Narrow Source post adapters; no second physics/publisher loop.
use super::*;
use crate::native_lamp_post_source::Lamp;
use crate::native_physics::lamp_posts::LiveSource;
impl State {
    /// Source page/material preparation precedes a real cold Scene. Only the
    /// physical transaction waits; an existing foreign Scene still refuses.
    pub fn post_sources_initialized(&self,epoch:u64)->Result<bool>{
        ensure!(epoch>0,"post Source invalid epoch");
        if self.scene.is_none(){return Ok(false);}
        ensure!(epoch==self.epoch,"post Source foreign initialized Scene epoch");
        Ok(true)
    }
    /// Plan real terrain/deck support before trying to construct a descriptor.
    /// A lamp on the next tile must not disappear merely because its World is
    /// not resident yet. The2m rings are the unchanged Source deck search.
    pub fn plan_lamp_post_sources(&mut self, epoch: u64) -> Result<()> {
        ensure!(epoch == self.epoch, "lamp Source plan epoch");
        let mut needed = [None; 9];
        let mut failure = None;
        if let (Some(scene), Some(coverage)) = (&self.scene, &self.coverage) {
            scene.visit_post_bounds(&mut |b, _| {
                if failure.is_some() {
                    return;
                }
                let result = (|| -> Result<()> {
                    let lo = coverage
                        .at([b[0] - 2., b[1] - 2.])
                        .context("lamp actual lower support outside map")?;
                    let hi = coverage
                        .at([b[2] + 2., b[3] + 2.])
                        .context("lamp actual upper support outside map")?;
                    ensure!(
                        lo.cells_through(hi).unwrap_or(u64::MAX) <= 9,
                        "lamp actual support envelope"
                    );
                    for x in lo.0..=hi.0 {
                        for y in lo.1..=hi.1 {
                            let tile = TileId(x, y);
                            if !needed.contains(&Some(tile)) {
                                *needed
                                    .iter_mut()
                                    .find(|t| t.is_none())
                                    .context("actual lamp Source tile plan capacity")? = Some(tile);
                            }
                        }
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    failure = Some(e);
                }
            });
        }
        if let Some(e) = failure {
            return Err(e);
        }
        self.lamp_required = needed;
        for tile in needed.into_iter().flatten() {
            self.add_demand(tile)?;
        }
        Ok(())
    }

    pub(crate) fn visit_post_bounds(&self, visit: &mut dyn FnMut([f64; 4], f64)) {
        if let Some(s) = &self.scene {
            s.visit_post_bounds(visit);
        }
    }
    pub fn lamp_posts_requested(&self) -> bool {
        self.r2_requested
    }
    pub fn hold_lamp_posts(&mut self, wait: bool) {
        self.lamp_wait = wait;
    }
    pub fn lamp_post_capacity(&self) -> usize {
        self.scene.as_deref().map_or(0, Scene::lamp_post_capacity)
    }
    pub fn lamp_post_interested(&self, point: [f64; 3]) -> bool {
        self.scene
            .as_ref()
            .is_some_and(|s| s.wire_pole_interested(point))
    }
    pub fn lamp_post_state(
        &self,
        epoch: u64,
        lamp: &Lamp,
    ) -> Result<Option<crate::native_physics::lamp_posts::PostState>> {
        self.scene.as_ref().map_or(Ok(None), |s| {
            s.lamp_post_state(epoch, lamp)
                .map_err(|e| anyhow::anyhow!("Source post current pose: {e:?}"))
        })
    }
    pub fn can_retire_lamp_post(
        &self,
        epoch: u64,
        lamp: &Lamp,
        walker: Option<[f64; 2]>,
    ) -> Result<bool> {
        self.scene.as_ref().map_or(Ok(true), |s| {
            s.can_retire_lamp_post(epoch, lamp, walker)
                .map_err(|e| anyhow::anyhow!("Source post support: {e:?}"))
        })
    }
    pub fn lamp_post_transaction_needed(&self, wanted: &[Arc<Lamp>]) -> bool {
        self.scene
            .as_ref()
            .is_some_and(|s| !s.lamp_post_plan_current(wanted))
    }
    pub fn lamp_post_construction_bytes(&self) -> usize {
        Scene::lamp_post_construction_bytes()
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One atomic Source/Scene/draw publication with actual prepaid work"
    )]
    pub fn publish_lamp_posts(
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
        if !s.lamp_post_plan_current(wanted) {
            if !s.actor_bank_ready() {
                return Ok(false);
            }
            let work = crate::native_physics::lamp_posts::Work::prepare(
                cache,
                scope,
                scratch.context("Source post prepaid construction credit absent")?,
            )
            .map_err(|e| anyhow::anyhow!("Source post work owner: {e:?}"))?;
            let p = match s.prepare_lamp_posts(epoch, sources, wanted, walker, work) {
                Ok(p) => p,
                Err(
                    crate::native_physics::Error::Support(_)
                    | crate::native_physics::Error::Pinned(_),
                ) => return Ok(false),
                Err(e) => anyhow::bail!("complete Source post admission: {e:?}"),
            };
            p.publish();
        }
        publish();
        Ok(true)
    }
    pub fn with_lamp_post_knocks(
        &mut self,
        epoch: u64,
        mut consume: impl FnMut(u64, &crate::native_physics::lamp_posts::Knock) -> Result<()>,
    ) -> Result<()> {
        if let Some(scene) = &mut self.scene {
            let batch = scene
                .take_lamp_post_knocks(epoch)
                .map_err(|e| anyhow::anyhow!("Source post event: {e:?}"))?;
            for hit in batch.records() {
                consume(batch.sequence().context("Source post event sequence")?, hit)?;
            }
        }
        Ok(())
    }
}
