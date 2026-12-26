//! Optional offline source pages, read once on the loader worker. The immutable
//! owner is reused when the GPU is recreated; ordinary frames do no cache IO.
use anyhow::Result;
use sop_world::{
    AssetSource,
    models::{
        formed_coupe::PreparedFormedCoupe, formed_sedan::PreparedFormedSedan,
        near_traffic::PreparedNearTraffic, traffic_drivers::PreparedTrafficDrivers,
    },
};
use std::{path::Path, sync::Arc};
use crate::assets::cache_bytes;
pub struct Prepared {
    pub bodies: Arc<PreparedNearTraffic>,
    pub drivers: Result<Arc<PreparedTrafficDrivers>, String>,
    /// Complete geometry and genuine source instrument pixels, retained for
    /// cold GPU preparation and recovery. No resource work on ordinary frames.
    pub formed_sedan_cpu: Result<Arc<PreparedFormedSedan>, String>,
    pub formed_coupe_cpu: Result<Arc<PreparedFormedCoupe>, String>,
}
pub async fn prepare(path: &Path, assets: &impl AssetSource) -> Result<Box<Prepared>> {
    const LIMIT: usize = 16 * 1024 * 1024;
    let cache = cache_bytes(path, LIMIT).await?;
    let cars = assets.read("cars.glb").await?;
    let base = PreparedNearTraffic::decode(&cache, &cars)?;
    drop(cache);
    let bodies = Arc::new(base.with_street_forms(&cars)?.with_kit(&cars)?);
    let formed_sedan_cpu = async {
        let cache = cache_bytes(&path.with_file_name("formed-sedan-v1.bin"), LIMIT).await?;
        let formed = assets.read("sedan-street.glb").await?;
        let upholstery = assets.read_optional("sedan-upholstery.webp").await?;
        let mut prepared =
            PreparedFormedSedan::decode(&cache, &cars, &formed, upholstery.as_deref())?;
        prepared.attach_instruments(Arc::new(
            sop_world::models::formed_sedan::textures::InstrumentTexture::from_embedded()?,
        ))?;
        Ok::<_, anyhow::Error>(Arc::new(prepared))
    }
    .await
    .map_err(|e| format!("{e:#}"));
    let formed_coupe_cpu = async {
        let cache = cache_bytes(&path.with_file_name("formed-coupe-v1.bin"), LIMIT).await?;
        let formed = assets.read("coupe-street.glb").await?;
        PreparedFormedCoupe::decode(&cache, &cars, &formed).map(Arc::new)
    }
    .await
    .map_err(|error| format!("{error:#}"));
    let drivers = async {
        PreparedTrafficDrivers::decode(&assets.read("car-drivers.glb").await?).map(Arc::new)
    }
    .await
    .map_err(|e| format!("{e:#}"));
    Ok(Box::new(Prepared {
        bodies,
        drivers,
        formed_sedan_cpu,
        formed_coupe_cpu,
    }))
}
