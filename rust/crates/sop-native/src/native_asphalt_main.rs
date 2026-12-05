//! Authenticated Source road scan and actual shared-weather snapshot, no new clock.
use crate::{App, assets::Assets};
use anyhow::{Context, Result};
use sop_render::{
    Renderer,
    native_asphalt::{
        Input,
        assets::{Prepared, SCAN_ENCODED_BYTES},
    },
};
use std::sync::Arc;
pub async fn prepare(
    renderer: &mut Renderer,
    source: &mut Option<Arc<Prepared>>,
    location: &str,
    samples: u32,
) -> Result<()> {
    if source.is_none() {
        let bytes = Assets::new(location)?
            .read_bounded("street-asphalt.webp", SCAN_ENCODED_BYTES)
            .await?;
        *source = Some(
            tokio::task::spawn_blocking(move || Prepared::decode(&bytes).map(Arc::new)).await??,
        );
    }
    renderer
        .prepare_native_asphalt(source.as_deref().context("asphalt source absent")?, samples)
        .await
}
pub fn input(progress: &sop_app::progress::Progress, street: bool) -> Result<Input> {
    let w = progress.weather.conditions();
    Input::from_source(w.wet, w.cover, w.cleared, w.rain, progress.clock.t, street)
}
impl App {
    pub(super) fn asphalt_status(&self) -> serde_json::Value {
        let input = input(
            &self.progress,
            self.game.view != sop_core::play::View::Overhead,
        );
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.native_asphalt_ready()),"error":self.gpu.as_ref().and_then(|g|g.asphalt_error.as_deref()),"input_ready":input.is_ok(),"input_error":input.err().map(|e|e.to_string()),"cpu_bytes":self.asphalt_source.as_ref().map(|s|s.retained_bytes()),"gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_native_asphalt_gpu_bytes()),"chunks":self.gpu.as_ref().map_or(0,|g|g.renderer.world_asphalt_chunks()),"relief_skyview_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.ground_relief_ready()),"ground_relief":self.gpu.as_ref().and_then(|g|g.renderer.ground_relief_status()),"scene_lamp_mirrors_ready":false})
    }
}
