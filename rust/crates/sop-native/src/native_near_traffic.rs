//! Optional offline source pages, read once on the loader worker. The immutable
//! owner is reused when the GPU is recreated; ordinary frames do no cache IO.
use anyhow::{Context, Result, ensure};
use sop_world::{AssetSource, models::near_traffic::PreparedNearTraffic};
use std::{path::Path, sync::Arc};
use tokio::io::AsyncReadExt;
pub async fn prepare(path: &Path, assets: &impl AssetSource) -> Result<Arc<PreparedNearTraffic>> {
    const LIMIT: usize = 16 * 1024 * 1024;
    let mut cache = Vec::new();
    tokio::fs::File::open(path)
        .await
        .with_context(|| format!("read near traffic cache {}", path.display()))?
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut cache)
        .await?;
    ensure!(cache.len() <= LIMIT, "near traffic encoded cache budget");
    Ok(Arc::new(PreparedNearTraffic::decode(
        &cache,
        &assets.read("cars.glb").await?,
    )?))
}
