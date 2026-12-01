//! Optional offline source pages, read once on the loader worker. The immutable
//! owner is reused when the GPU is recreated; ordinary frames do no cache IO.
use anyhow::{Context, Result, ensure};
use sop_world::{
    AssetSource,
    models::{
        formed_sedan::PreparedFormedSedan, near_traffic::PreparedNearTraffic,
        traffic_drivers::PreparedTrafficDrivers,
    },
};
use std::{path::Path, sync::Arc};
use tokio::io::AsyncReadExt;
pub struct Prepared {
    pub bodies: Arc<PreparedNearTraffic>,
    pub drivers: Result<Arc<PreparedTrafficDrivers>, String>,
    /// Complete cold geometry only. It never replaces bodies in the Phong bank.
    #[allow(
        dead_code,
        reason = "CPU preparation staged for the explicit future formed material family"
    )]
    pub formed_sedan_cpu: Result<Arc<PreparedFormedSedan>, String>,
}
async fn cache_bytes(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let mut file = tokio::fs::File::open(path)
        .await
        .with_context(|| format!("read optional source cache {}", path.display()))?;
    let metadata = file.metadata().await?;
    ensure!(
        metadata.is_file() && metadata.len() <= limit as u64,
        "source cache file budget"
    );
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(metadata.len() as usize)?;
    bytes.resize(metadata.len() as usize, 0);
    file.read_exact(&mut bytes).await?;
    let mut trailing = [0];
    ensure!(
        file.read(&mut trailing).await? == 0,
        "source cache grew during bounded read"
    );
    Ok(bytes)
}
pub async fn prepare(path: &Path, assets: &impl AssetSource) -> Result<Box<Prepared>> {
    const LIMIT: usize = 16 * 1024 * 1024;
    let cache = cache_bytes(path, LIMIT).await?;
    let cars = assets.read("cars.glb").await?;
    let bodies = Arc::new(PreparedNearTraffic::decode(&cache, &cars)?);
    drop(cache);
    let formed_sedan_cpu = async {
        let cache = cache_bytes(&path.with_file_name("formed-sedan-v1.bin"), LIMIT).await?;
        let formed = assets.read("sedan-street.glb").await?;
        let upholstery = assets.read_optional("sedan-upholstery.webp").await?;
        PreparedFormedSedan::decode(&cache, &cars, &formed, upholstery.as_deref()).map(Arc::new)
    }
    .await
    .map_err(|e| format!("{e:#}"));
    let drivers = async {
        PreparedTrafficDrivers::decode(&assets.read("car-drivers.glb").await?).map(Arc::new)
    }
    .await
    .map_err(|e| format!("{e:#}"));
    Ok(Box::new(Prepared {
        bodies,
        drivers,
        formed_sedan_cpu,
    }))
}
