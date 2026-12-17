//! Re-read only an already admitted tile's five possible encoded components.
//! The fine worker's global permit covers the retained vectors plus one bounded
//! underlying read. A changed/larger source is refused before a second read.
use crate::profiling::TrackedAssets;
use anyhow::{Result, ensure};
use sop_world::{AssetSource, streaming::TileId};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

pub struct Bounded<'a> {
    source: &'a TrackedAssets,
    country:Option<&'a crate::assets::dynamic_country::Scoped<'a>>,
    prefix: String,
    expected: usize,
    capacity_limit: usize,
    cancelled: Arc<AtomicBool>,
    used: Mutex<Used>,
    attempts: crate::streaming::Attempts,
}
#[derive(Default)]
struct Used {
    reads: usize,
    bytes: usize,
    capacity: usize,
}
impl<'a> Bounded<'a> {
    pub fn new(
        source: &'a TrackedAssets,
        tile: TileId,
        expected: usize,
        cancelled: Arc<AtomicBool>,
    ) -> Result<Self> {
        ensure!(
            expected <= 4 * sop_world::MAX_ASSET_BYTES,
            "wire encoded bound"
        );
        Ok(Self {
            source,
            country:None,
            prefix: format!("tiles/{}_{}.", tile.0, tile.1),
            expected,
            capacity_limit: expected
                .checked_mul(2)
                .and_then(|b| b.checked_add(1024))
                .ok_or_else(|| anyhow::anyhow!("wire encoded capacity overflow"))?,
            cancelled,
            used: Mutex::new(Used::default()),
            attempts: Default::default(),
        })
    }
    pub fn with_country(mut self,country:Option<&'a crate::assets::dynamic_country::Scoped<'a>>)->Self{self.country=country;self}
    fn check_cancelled(&self) -> Result<()> {
        ensure!(
            !self.cancelled.load(Ordering::Acquire),
            "wire fetch cancelled"
        );
        Ok(())
    }
}
impl AssetSource for Bounded<'_> {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        self.check_cancelled()?;
        let suffix = path.strip_prefix(&self.prefix);
        ensure!(
            matches!(
                suffix,
                Some(
                    "json"
                        | "height.bin"
                        | "height.bin.gz"
                        | "ipr.bin"
                        | "ipr.bin.gz"
                        | "tin.bin.gz"
                        | "levels.bin"
                        | "levels.bin.gz"
                )
            ),
            "wire fetch outside the original tile"
        );
        {
            let mut used = self.used.lock().unwrap();
            ensure!(
                used.reads < crate::native_stream_wires::MAX_FETCHES,
                "wire encoded read count"
            );
            used.reads += 1;
        }
        // Count encoded components once. A failed transfer retains no bytes.
        let bytes = self.attempts.read(|| async {
            self.check_cancelled()?;
            if let Some(country) = self.country {
                country.read_bounded(path, self.expected).await
            } else {
                self.source.read(path).await
            }
        }).await?;
        self.check_cancelled()?;
        let mut used = self.used.lock().unwrap();
        let length = used.bytes.checked_add(bytes.len());
        let capacity = used.capacity.checked_add(bytes.capacity());
        ensure!(
            length.is_some_and(|b| b <= self.expected)
                && capacity.is_some_and(|b| b <= self.capacity_limit),
            "wire encoded source grew beyond its original admission"
        );
        used.bytes = length.unwrap();
        used.capacity = capacity.unwrap();
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn actual_reads_refuse_changed_size_foreign_tile_and_cancellation() {
        let root = std::env::temp_dir().join(format!(
            "sop-wire-read-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("tiles")).unwrap();
        std::fs::write(root.join("tiles/2_2.json"), b"{}").unwrap();
        std::fs::write(root.join("tiles/2_2.height.bin"), [0; 8]).unwrap();
        let source = TrackedAssets {
            inner: crate::assets::Assets::Local(root.clone()),
            trace: Arc::new(crate::profiling::Trace::new(false)),
            kind: "wire_test",
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let source = Bounded::new(&source, TileId(2, 2), 10, cancel.clone()).unwrap();
        assert_eq!(source.read("tiles/2_2.json").await.unwrap(), b"{}");
        // The admitted original sum is10B; a changed file must never be accepted.
        std::fs::write(root.join("tiles/2_2.height.bin"), [0; 9]).unwrap();
        assert!(source.read("tiles/2_2.height.bin").await.is_err());
        assert!(source.read("tiles/2_1.json").await.is_err());
        assert!(source.read("tiles/2_2.facades.bin").await.is_err());
        cancel.store(true, Ordering::Release);
        assert!(source.read("tiles/2_2.json").await.is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
