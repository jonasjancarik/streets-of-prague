//! Optional source surface0; no world/collision or simulation mutations.
use crate::{App, assets::Assets};
use anyhow::{Context, Result};
use sop_render::{
    Renderer,
    masonry_mask::{CanonicalMasonryMask, ENCODED_BYTES},
};
use std::sync::Arc;
pub async fn prepare(
    renderer: &mut Renderer,
    source: &mut Option<Arc<CanonicalMasonryMask>>,
    location: &str,
) -> Result<()> {
    if source.is_none() {
        let bytes = Assets::new(location)?
            .read_bounded("street-facade-masks.webp", ENCODED_BYTES)
            .await?;
        *source = Some(
            tokio::task::spawn_blocking(move || CanonicalMasonryMask::decode(&bytes).map(Arc::new))
                .await??,
        );
    }
    renderer
        .prepare_native_masonry(source.as_deref().context("canonical masonry mask absent")?)
        .await
}
impl App {
    pub(super) fn masonry_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":(self.options.facade_cache.is_some()||self.options.stream)&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.native_masonry_ready()),"error":self.gpu.as_ref().and_then(|g|g.masonry_error.as_deref()),"cpu_bytes":self.masonry_source.as_ref().map(|m|m.retained_cpu_bytes()),"gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_native_masonry_texture_bytes()),"chunks":self.gpu.as_ref().map_or(0,|g|g.renderer.world_masonry_chunks())})
    }
}
