//! Bounded cold local catalogue loading. No file IO runs on a render frame.
use crate::native_departures::Prepared;
use anyhow::{Context, Result, ensure};
use sop_world::{
    asset_hash::sha256,
    models::stop_signs::{Expected, MAX_CACHE_BYTES, PreparedStopSigns},
    timetables::buses::{Book, Routes, Stops},
};
use std::{path::Path, sync::Arc};
use tokio::io::AsyncReadExt;

pub struct Loaded {
    pub prepared: Prepared,
    pub catalog_sha256: [u8; 32],
    pub signs: Option<Arc<PreparedStopSigns>>,
    pub encoded_bytes: usize,
}
async fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    tokio::fs::File::open(path)
        .await
        .with_context(|| format!("open {}", path.display()))?
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .await?;
    ensure!(bytes.len() <= limit, "departure asset encoded byte bound");
    Ok(bytes)
}
pub async fn prepare(
    directory: &Path,
    sign_cache: Option<&Path>,
    map_area: &str,
) -> Result<Box<Loaded>> {
    let raw = read(&directory.join("buses.json"), 8 * 1024 * 1024).await?;
    let catalog_sha256 = sha256(&raw);
    let routes = Routes::decode(&raw)?;
    let mut encoded_bytes = raw.len();
    drop(raw);
    let mut book = Book::default();
    let mut fingerprints = [[0u8; 32]; 64];
    // Load only declared source shards, one at a time. Book applies its own
    // complete-payload cap; an encoded catalogue never accumulates in memory.
    for (id, needed) in routes.shards.iter().enumerate() {
        if *needed {
            let bytes = read(
                &directory.join(format!("bus-timetable-{id}.json")),
                4 * 1024 * 1024,
            )
            .await?;
            fingerprints[id] = sha256(&bytes);
            book.insert(id, &bytes)?;
            encoded_bytes += bytes.len();
        }
    }
    if routes.pilot.is_some() {
        sop_world::bus_service::verify_pilot_book(catalog_sha256, &fingerprints)?;
    }
    let stops = Stops::prepare(&routes);
    let signs = if let Some(path) = sign_cache {
        let bytes = read(path, MAX_CACHE_BYTES).await?;
        let prepared = PreparedStopSigns::decode(
            &bytes,
            Expected {
                catalog_sha256,
                routes: &routes,
                stops: &stops,
            },
        )?;
        ensure!(
            prepared
                .map()
                .strip_suffix("_now")
                .unwrap_or(prepared.map())
                == map_area,
            "stop-sign cache belongs to another world map"
        );
        Some(Arc::new(prepared))
    } else {
        None
    };
    Ok(Box::new(Loaded {
        prepared: Prepared {
            routes,
            stops,
            book,
        },
        catalog_sha256,
        signs,
        encoded_bytes,
    }))
}
