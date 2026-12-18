//! Native cold/recovery prewarm; Source visible policy remains camera-driven.
use crate::{App, assets::Assets};
use anyhow::{Context, Result, ensure};
use sop_render::castle_horizon as render;
use sop_world::{
    MapIndex,
    streaming::{Cache, TemporaryCpu, TemporaryGpu},
};
use std::{mem::size_of, sync::Arc};
pub struct PaidSource {
    pub data: Arc<render::assets::Prepared>,
    _cpu: TemporaryCpu,
}
pub type Source = Arc<PaidSource>;
pub const NATIVE_HEADERS: usize = 5 * size_of::<Option<Source>>()
    + 2 * size_of::<Option<Credit>>()
    + 3 * size_of::<render::MapBinding>()
    + size_of::<render::Input<'static>>();
fn source_bytes(data: &render::assets::Prepared) -> usize {
    data.retained_bytes() + size_of::<PaidSource>() + 4 * size_of::<usize>()
}
pub struct Credit {
    _cpu: TemporaryCpu,
    _gpu: TemporaryGpu,
    queue: TemporaryGpu,
}
impl Credit {
    pub fn reserve<T>(cache: &Cache<T>) -> Result<Self> {
        let cpu = cache
            .reserve_temporary_cpu(render::CPU_COLD + size_of::<Self>())
            .context("castle typed renderer cold CPU credit")?;
        let gpu = cache
            .reserve_temporary_gpu(render::GPU_RETAINED)
            .context("castle actual full candidate GPU credit")?;
        let queue = cache
            .reserve_temporary_gpu(render::QUEUE_COLD + render::MIP_TEMPORARY_BYTES)
            .context("castle complete Queue and temporary mip GPU credit")?;
        Ok(Self {
            _cpu: cpu,
            _gpu: gpu,
            queue,
        })
    }
    pub fn prepared(&mut self, renderer: &sop_render::Renderer) -> Result<()> {
        let current = renderer
            .castle_horizon_status()
            .context("castle completed actual GPU kit")?;
        ensure!(
            current.ready && current.gpu_bytes <= self._gpu.bytes(),
            "castle authenticated completed full/half GPU owner"
        );
        self._gpu
            .prepare_transfer(&mut self.queue, current.gpu_bytes)?
            .publish();
        self.queue
            .prepare_transfer(&mut self._gpu, render::FRAME_BYTES)?
            .publish();
        self._cpu
            .shrink_to(render::CPU_RETAINED + size_of::<Self>())?;
        Ok(())
    }
    fn reused<T>(cache: &Cache<T>, renderer: &sop_render::Renderer) -> Result<Self> {
        let current = renderer
            .castle_horizon_status()
            .context("castle reused actual GPU kit")?;
        ensure!(current.ready, "castle current kit before incoming Cache");
        let cpu = cache
            .reserve_temporary_cpu(render::CPU_RETAINED + size_of::<Self>())
            .context("castle incoming renderer CPU prepayment")?;
        let gpu = cache
            .reserve_temporary_gpu(current.gpu_bytes)
            .context("castle incoming resident GPU prepayment")?;
        let queue = cache
            .reserve_temporary_gpu(render::FRAME_BYTES)
            .context("castle incoming recurring Queue prepayment")?;
        Ok(Self {
            _cpu: cpu,
            _gpu: gpu,
            queue,
        })
    }
    fn owns<T>(&self, cache: &Cache<T>) -> bool {
        cache.owns_temporary_cpu(&self._cpu)
            && cache.owns_temporary_gpu(&self._gpu)
            && cache.owns_temporary_gpu(&self.queue)
    }
    fn bytes(&self) -> (usize, usize) {
        (self._cpu.bytes(), self._gpu.bytes() + self.queue.bytes())
    }
}
pub(super) async fn prepare(
    renderer: &mut sop_render::Renderer,
    source: &mut Option<Source>,
    assets: &Assets,
    cold: Option<TemporaryCpu>,
    binding: render::MapBinding,
) -> Result<()> {
    if source.is_none() {
        let mut credit = cold.context("castle Source cold CPU owner")?;
        let glb = assets
            .read_bounded("hradcany-horizon.glb", sop_world::castle_horizon::GLB_BYTES)
            .await?;
        let lights = assets.read_bounded("hradcany-lights.webp", 68_786).await?;
        let tower = assets.read_bounded("city-landmarks/zizkov.glb", render::TOWER_BYTES).await?;
        let data = render::assets::Prepared::decode(&glb, &lights, &tower)?;
        drop(tower);
        drop(glb);
        drop(lights);
        let bytes = source_bytes(&data);
        ensure!(
            bytes <= credit.bytes(),
            "castle actual canonical retained CPU quote"
        );
        credit.shrink_to(bytes)?;
        *source = Some(Arc::new(PaidSource {
            data: Arc::new(data),
            _cpu: credit,
        }));
    }
    renderer
        .prepare_castle_horizon(&source.as_ref().unwrap().data, binding)
        .await
}
pub(super) struct CacheHandoff {
    source: Option<Source>,
    credit: Option<Credit>,
    binding: render::MapBinding,
}
impl CacheHandoff {
    pub(super) fn prepare<T>(
        cache: &Cache<T>,
        index: &Arc<MapIndex>,
        source: Option<&Source>,
        gpu: Option<&crate::Gpu>,
    ) -> Result<Self> {
        let binding = render::MapBinding::prepare(index)?;
        let source = source
            .map(|s| -> Result<Source> {
                let bytes = source_bytes(&s.data);
                ensure!(
                    bytes <= s._cpu.bytes(),
                    "castle current canonical ownership"
                );
                let credit = cache
                    .reserve_temporary_cpu(bytes)
                    .context("castle incoming canonical CPU prepayment")?;
                Ok(Arc::new(PaidSource {
                    data: s.data.clone(),
                    _cpu: credit,
                }))
            })
            .transpose()?;
        let credit = gpu
            .filter(|g| g.castle_credit.is_some())
            .map(|g| Credit::reused(cache, &g.renderer))
            .transpose()?;
        Ok(Self {
            source,
            credit,
            binding,
        })
    }
    pub(super) fn publish(self, app: &mut App) {
        app.castle_source = self.source;
        if let Some(gpu) = app.gpu.as_mut() {
            gpu.castle_source = app.castle_source.clone();
            gpu.castle_credit = self.credit;
            gpu.renderer.bind_castle_horizon_map(self.binding);
        }
    }
}
impl App {
    pub(super) fn refresh_castle_horizon(&self) -> Result<()> {
        let (Some(gpu), Some(stream), Some(camera)) =
            (self.gpu.as_ref(), self.streaming.as_ref(), self.camera)
        else {
            return Ok(());
        };
        if gpu.renderer.castle_horizon_status().is_none() {
            return Ok(());
        }
        ensure!(
            gpu.castle_credit
                .as_ref()
                .is_some_and(|c| c.owns(&stream.cache))
                && self
                    .castle_source
                    .as_ref()
                    .is_some_and(|s| stream.cache.owns_temporary_cpu(&s._cpu)),
            "castle actual current Cache kit/canonical funding"
        );
        gpu.renderer.stage_castle_horizon(render::Input {
            index: stream.index(),
            camera,
            extent: gpu.render_extent()?,
            street: self.render_detail(),
            sky: self.sky_state.context("castle actual Source sky frame")?,
            seconds: self.progress.clock.t,
            weather: self.progress.weather.conditions(),
            elapsed: self.launched.elapsed().as_secs_f64(),
        })
    }
    pub(super) fn castle_horizon_status(&self) -> serde_json::Value {
        let render = self
            .gpu
            .as_ref()
            .and_then(|g| g.renderer.castle_horizon_status());
        let prewarmed = render.as_ref().is_some_and(|s| s.ready);
        serde_json::json!({"render":render,"kit_credit":self.gpu.as_ref().and_then(|g|g.castle_credit.as_ref()).map(Credit::bytes),"source_cpu_bytes":self.castle_source.as_ref().map(|s|s._cpu.bytes()),"prewarmed":prewarmed,"native_only":true})
    }
}
