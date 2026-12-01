//! Actual Source setts textures; optional layer refusal never gates terrain.
use crate::{App, assets::Assets};
use anyhow::{Context, Result};
use sop_render::{
    Renderer,
    native_setts::assets::{ENCODED, Prepared},
};
use std::sync::Arc;
pub async fn prepare(
    renderer: &mut Renderer,
    source: &mut Option<Arc<Prepared>>,
    location: &str,
    samples: u32,
) -> Result<()> {
    if source.is_none() {
        let assets = Assets::new(location)?;
        let close = assets.read_bounded("street-setts.webp", ENCODED).await?;
        *source = Some(
            tokio::task::spawn_blocking(move || Prepared::decode(&close).map(Arc::new)).await??,
        );
    }
    renderer
        .prepare_native_setts(source.as_deref().context("setts source absent")?, samples)
        .await
}
impl App {
    pub(super) fn setts_status(&self) -> serde_json::Value {
        let layers = self.streaming.as_ref().map(|s| {
            s.cache
                .residents()
                .filter_map(|r| {
                    r.payload.as_ref().and_then(|p| {
                        p.world
                            .paved
                            .as_ref()
                            .map(|v| serde_json::json!({"ticket":r.ticket,"preparation":v}))
                    })
                })
                .collect::<Vec<_>>()
        });
        let input = crate::native_asphalt_main::input(&self.progress, self.render_life_size());
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.native_setts_ready()),"error":self.gpu.as_ref().and_then(|g|g.setts_error.as_deref()),"input_ready":input.is_ok(),"input_error":input.err().map(|e|e.to_string()),"cpu_bytes":self.setts_source.as_ref().map(|s|s.retained_bytes()),"gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_native_setts_gpu_bytes()),"shared_grit_weather":true,"chunks":self.gpu.as_ref().map_or(0,|g|g.renderer.world_setts_chunks()),"layers":layers,"relief_skyview_ready":false,"scene_lamp_mirrors_ready":false})
    }
}
