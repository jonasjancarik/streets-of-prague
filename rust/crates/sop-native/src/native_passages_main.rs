//! Actual source passage material preparation and read-only integrated status.
use crate::{App,assets::Assets};
use anyhow::{Context,Result};
use std::sync::Arc;
use sop_render::{Renderer,native_passages::assets::Prepared};
pub async fn prepare(renderer:&mut Renderer,source:&mut Option<Arc<Prepared>>,location:&str,samples:u32)->Result<()>{
    if source.is_none(){
        let assets=Assets::new(location)?;
        let (passage,shops)=tokio::try_join!(assets.read_bounded("passage-finishes.webp",256366),assets.read_bounded("shop-displays.webp",331738))?;
        *source=Some(tokio::task::spawn_blocking(move||Prepared::decode(&passage,&shops).map(Arc::new)).await??);
    }
    renderer.prepare_native_passages(source.as_deref().context("actual passage atlases")?,samples).await
}
impl App{
    pub(super) fn passage_status(&self)->serde_json::Value{
        serde_json::json!({"material_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.native_passages_ready()),"material_error":self.gpu.as_ref().and_then(|g|g.passage_error.as_deref()),"cpu_atlas_bytes":self.passage_source.as_ref().map_or(0,|p|p.retained_bytes()),"gpu_atlas_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_native_passage_gpu_bytes()),"tiles":self.streaming.as_ref().map(|s|s.passage_status()),"neighbor_upgrade":self.streaming.as_ref().map(|s|s.r1_upgrade_status()),"regular_source_ground_migration_required":true,"regular_neighbor_replacement_required":true,"r2_rail_proxy_interoperability_qualified":false})
    }
}
