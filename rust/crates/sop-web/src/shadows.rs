//! Browser adapter for the SAME Source shadow quality/transaction. No clock,
//! actor, shader math, preference schema or alternate renderer lives here.
use anyhow::{Context, Result};
use sop_app::persistence::graphics::Effective;
use sop_render::shadow_quality::Quality;
use sop_world::streaming::{TemporaryCpu, TemporaryGpu};
pub(crate) fn quality(e: Effective) -> Quality {
    Quality {
        sun_size: e.shadow_size,
        sun_blur: e.shadow_blur as f32,
        sun_every_frame: e.sun_every_frame,
        lamp_size: e.lamp_map,
        lamp_level: e.cars,
        soft: e.soft_shadows,
    }
}
pub(crate) fn initial() -> Result<Quality> {
    let window = web_sys::window().context("Source shadow preferences window")?;
    let store = crate::host::WebStorage(window.local_storage().ok().flatten());
    let prefs = sop_app::persistence::graphics::GraphicsPrefs::load(&store);
    let q = quality(prefs.effective().map_err(anyhow::Error::msg)?);
    q.validate()?;
    Ok(q)
}
/// A failed acknowledgement keeps BOTH loans until actual Renderer retirement.
/// GPU resources and module/recipe references drop before BrowserGpu drops this.
pub(crate) struct Credit {
    pub gpu: TemporaryGpu,
    pub cpu: TemporaryCpu,
}
impl Credit {
    pub(crate) fn reserve(
        source: &crate::source::State,
        r: &sop_render::Renderer,
        q: sop_render::shadow_quality::Resources,
    ) -> Result<Self> {
        let bytes = r.shadow_resource_replacement_bytes(q)?;
        let cpu = source
            .cache
            .reserve_temporary_cpu(r.shadow_replacement_cpu_bytes(q.quality)?)
            .context("Source complete shadow pipeline/map candidate CPU credit")?;
        let gpu = source
            .cache
            .reserve_temporary_gpu(usize::try_from(bytes)?)
            .context("Source current/candidate shadow GPU credit")?;
        Ok(Self { gpu, cpu })
    }
}
