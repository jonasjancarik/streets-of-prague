//! Optional Source 38-word artwork, retained across device recreation.
use crate::App;
use anyhow::{Context, Result};
use sop_render::{
    Renderer,
    shop_signs::{self, PreparedShopSigns},
};
use std::sync::Arc;
pub async fn prepare(
    renderer: &mut Renderer,
    source: &mut Option<Arc<PreparedShopSigns>>,
) -> Result<()> {
    if source.is_none() {
        *source = Some(
            tokio::task::spawn_blocking(|| PreparedShopSigns::embedded().map(Arc::new)).await??,
        );
    }
    renderer
        .prepare_native_shop_signs(source.as_deref().context("shop sign atlas absent")?)
        .await
}
impl App {
    pub(super) fn shop_signs_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":(self.options.facade_cache.is_some()||self.options.stream)&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.native_shop_signs_ready()),"error":self.gpu.as_ref().and_then(|g|g.shop_signs_error.as_deref()),"cpu_bytes":self.shop_signs_source.as_ref().map(|m|m.retained_cpu_bytes()),"encoded_static_bytes":PreparedShopSigns::encoded().len(),"asset_sha256":shop_signs::CACHE_SHA256,"gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_native_shop_signs_texture_bytes()),"chunks":self.gpu.as_ref().map_or(0,|g|g.renderer.world_shop_sign_chunks())})
    }
}
