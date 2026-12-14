//! Cold complete actual-feed bus/model preparation; no actor, selection RNG,
//! timetable clock or live-world mutation occurs in this worker.
use crate::assets::Assets;
use anyhow::{Context, Result, ensure};
use sop_core::network::{DriveGraphIdentity, GraphBudget};
use sop_world::{
    MapIndex,
    bus_service::Prepared as Service,
    models::bus_service::{MAX_CACHE_BYTES, PreparedBuses},
};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
pub struct Prepared {
    pub models: Arc<PreparedBuses>,
    pub service: Arc<Service>,
    pub(crate) credit:Option<Arc<std::sync::Mutex<sop_world::streaming::TemporaryCpu>>>,
}
pub async fn prepare(
    data: &Assets,
    assets: &Assets,
    cache: &Path,
    index: Arc<MapIndex>,
    graph: DriveGraphIdentity,
    budget: &GraphBudget,
    cancel: &AtomicBool,
) -> Result<Prepared> {
    ensure!(!cancel.load(Ordering::Acquire), "bus preparation canceled");
    let source = Assets::new(
        cache
            .parent()
            .context("bus cache directory")?
            .to_str()
            .context("bus cache UTF8")?,
    )?;
    let name = cache
        .file_name()
        .and_then(|n| n.to_str())
        .context("bus cache filename")?;
    let bytes = source.read_bounded(name, MAX_CACHE_BYTES).await?;
    ensure!(
        bytes.capacity() <= bytes.len() * 2 + 1024,
        "bus encoded allocation envelope"
    );
    let drivers = assets.read_bounded("car-drivers.glb", 1024 * 1024).await?;
    ensure!(!cancel.load(Ordering::Acquire), "bus preparation canceled");
    let models = Arc::new(PreparedBuses::decode(Arc::from(bytes), &drivers)?);
    drop(drivers);
    let bytes = data
        .read_bounded("buses.json", sop_world::bus_service::READ_LIMIT)
        .await?;
    let service = Service::prepare_with_owner(index, graph, budget, &bytes, &|| {
        cancel.load(Ordering::Acquire)
    })?;
    ensure!(
        models.metadata.captions.routes.len() == service.lines.len()
            && models.metadata.captions.lines_sha256 == service.source_sha256.iter().map(|b| format!("{b:02x}")).collect::<String>()
            && models
                .metadata
                .captions
                .routes
                .iter()
                .zip(&service.lines)
                .all(|(m, l)| m.reference == l.reference && m.to == l.destination),
        "actual bus raw route order/caption association"
    );
    Ok(Prepared { models, service,credit:None })
}
impl Prepared {
    pub fn has_credit(&self)->bool{self.credit.as_ref().is_some_and(|c|c.lock().is_ok_and(|c|c.bytes()>=self.models.retained_bytes()+std::mem::size_of::<Self>()))}
    pub fn retained_bytes(&self) -> Result<usize> {
        Ok(std::mem::size_of::<Self>()
            + self.models.retained_bytes()
            + self.service.retained_bytes()?
            + 6 * std::mem::size_of::<usize>()+std::mem::size_of::<std::sync::Mutex<sop_world::streaming::TemporaryCpu>>())
    }
}
