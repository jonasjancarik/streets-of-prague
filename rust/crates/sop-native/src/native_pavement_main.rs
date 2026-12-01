//! Actual Source pavement textures; optional layer refusal never gates terrain.
use crate::{App, assets::Assets};
use anyhow::{Context, Result};
use sop_render::{
    Renderer,
    pavement_assets::{CLOSE_ENCODED, Prepared, RELIEF_ENCODED},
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
        let close = assets
            .read_bounded("street-mosaic.webp", CLOSE_ENCODED)
            .await?;
        let relief = assets
            .read_bounded("street-mosaic-relief.webp", RELIEF_ENCODED)
            .await?;
        *source = Some(
            tokio::task::spawn_blocking(move || Prepared::decode(&close, &relief).map(Arc::new))
                .await??,
        );
    }
    renderer
        .prepare_native_pavement(
            source.as_deref().context("pavement source absent")?,
            samples,
        )
        .await
}
impl App {
    pub(super) fn pavement_status(&self) -> serde_json::Value {
        let layers = self.streaming.as_ref().map(|s| {
            s.cache
                .residents()
                .filter_map(|r| {
                    r.payload.as_ref().and_then(|p| {
                        p.world
                            .pavement
                            .as_ref()
                            .map(|v| serde_json::json!({"ticket":r.ticket,"preparation":v}))
                    })
                })
                .collect::<Vec<_>>()
        });
        let input = crate::native_asphalt_main::input(&self.progress, self.render_life_size());
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.native_pavement_ready()),"error":self.gpu.as_ref().and_then(|g|g.pavement_error.as_deref()),"input_ready":input.is_ok(),"input_error":input.err().map(|e|e.to_string()),"cpu_bytes":self.pavement_source.as_ref().map(|s|s.retained_bytes()),"gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_native_pavement_gpu_bytes()),"shared_grit_weather":true,"chunks":self.gpu.as_ref().map_or(0,|g|g.renderer.world_pavement_chunks()),"layers":layers,"relief_skyview_ready":false,"scene_lamp_mirrors_ready":false})
    }
}
