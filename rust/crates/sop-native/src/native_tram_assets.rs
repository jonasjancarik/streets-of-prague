//! One bounded cold preparation of the real scoped timetable and complete model bank.
//! Caller owns the existing 192 MiB cache loan through worker completion and GPU
//! publication. No actor, service clock, RNG draw or live scene is touched here.
use crate::assets::Assets;
use anyhow::{Context, Result, ensure};
use sop_world::{
    MapIndex,
    asset_hash::sha256,
    models::tram_service::{MAX_CACHE_BYTES, PreparedTrams},
    tram_service::PreparedService,
};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
pub const LINE_READ_LIMIT: usize = sop_world::tram_service::READ_LIMIT;
pub struct Prepared {
    pub models: Arc<PreparedTrams>,
    pub service: Arc<PreparedService>,
}
pub async fn prepare(
    data: &Assets,
    assets: &Assets,
    cache: &Path,
    index: Arc<MapIndex>,
    cpu:&mut sop_world::tram_service::Preparation,
    cancel: &AtomicBool,
) -> Result<Prepared> {
    ensure!(cpu.bytes()>=sop_world::models::tram_service::PREPARATION_PEAK_BYTES,"tram actual prepaid model decode/current catalogue overlap");
    ensure!(
        !cancel.load(Ordering::Acquire),
        "tram preparation cancelled"
    );
    let parent = cache.parent().context("tram cache directory")?;
    let file = cache
        .file_name()
        .and_then(|s| s.to_str())
        .context("tram cache filename")?;
    let cache_source = Assets::new(parent.to_str().context("tram cache directory UTF8")?)?;
    let encoded = cache_source.read_bounded(file, MAX_CACHE_BYTES).await?;
    ensure!(
        encoded.capacity() <= encoded.len() * 2 + 1024,
        "tram encoded allocation budget"
    );
    let trams = assets.read_bounded("trams.glb", 4 * 1024 * 1024).await?;
    let drivers = assets.read_bounded("car-drivers.glb", 1024 * 1024).await?;
    ensure!(
        trams.capacity() + drivers.capacity() <= 10 * 1024 * 1024 + 2048,
        "tram raw allocation budget"
    );
    ensure!(
        !cancel.load(Ordering::Acquire),
        "tram preparation cancelled"
    );
    let models = Arc::new(PreparedTrams::decode(&encoded, &trams, &drivers)?);
    drop(encoded);
    drop(trams);
    drop(drivers);
    let bytes = data.read_bounded("lines.json", LINE_READ_LIMIT).await?;
    // Check the actual Source document before DOM construction. A changed map
    // requires a regenerated canonical destination bank, never guessed labels.
    let hash: String = sha256(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    ensure!(
        models.metadata.label_source["lines_sha256"].as_str() == Some(hash.as_str()),
        "tram actual timetable/label source changed"
    );
    ensure!(
        !cancel.load(Ordering::Acquire),
        "tram preparation cancelled"
    );
    // The full192MiB original loan still covers the decoded model. Its exact
    // retained bytes cannot be borrowed by DOM/route construction. Escaping
    // immutable Lines split genuine credit; unused phase bytes return to this
    // SAME loan and stay paid through the original GPU/constructor boundary.
    let models_bytes=models.retained_bytes()+std::mem::size_of::<Prepared>()+4*std::mem::size_of::<usize>();
    let mut lines=cpu.split(cpu.bytes().checked_sub(models_bytes).context("tram model/current catalogue cold overlap")?)?;
    let service = PreparedService::prepare_all_source(index,&bytes,sha256(&bytes),&mut lines,&|| {
        cancel.load(Ordering::Acquire)
    })?;
    cpu.absorb(lines.into_remaining())?;
    ensure!(
        service.lines.iter().all(
            |line| models
                .metadata
                .labels
                .iter()
                .any(|label| label.reference == line.reference
                    && label.from == line.from
                    && label.to == line.to
                    && label.colour == line.colour)
        ),
        "The tram bank does not contain every actual route and destination; regenerate it with --all for this data"
    );
    Ok(Prepared { models, service })
}
impl Prepared {
    pub fn retained_bytes(&self) -> Result<usize> {
        Ok(std::mem::size_of::<Self>()
            + self.models.retained_bytes()
            + self.service.retained_bytes()?
            + 4 * std::mem::size_of::<usize>())
    }
}
