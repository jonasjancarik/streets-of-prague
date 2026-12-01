//! First R1 worker admission. These are logical owned-buffer reservations,
//! independent of opaque allocator/triangulator scratch and process RSS.
use super::*;
use std::io::Read;
pub const WORKER_BYTES: usize = 384 * 1024 * 1024;
pub const READ_BYTES: usize = 2 * 1024 * 1024;
const METADATA: usize = 256 * 1024;
const IPR: usize = 1024 * 1024;
const HEIGHTS: usize = 1024 * 1024;
pub const RETAINED_BYTES: usize = 96 * 1024 * 1024;

fn decoded(bytes: &[u8], limit: usize) -> Result<Vec<u8>> {
    ensure!(bytes.len() <= READ_BYTES, "R1 encoded input limit");
    if !bytes.starts_with(&[0x1f, 0x8b, 8]) {
        ensure!(bytes.len() <= limit, "R1 decoded input limit");
        return Ok(bytes.to_vec());
    }
    let mut out = Vec::new();
    out.try_reserve_exact(limit + 1)?;
    flate2::read::GzDecoder::new(bytes)
        .take((limit + 1) as u64)
        .read_to_end(&mut out)?;
    ensure!(out.len() <= limit, "R1 decoded input limit");
    Ok(out)
}
impl TileBytes {
    /// Dedicated native qualification path. Optional facade preparation has an
    /// independent256MiB peak and is explicitly not combined in this first384MiB
    /// admission. No optional failure silently selects an uncaptured solver.
    pub fn build_r1(
        self,
        index: Arc<MapIndex>,
        sources: Option<Arc<crate::tile_sources::TileSources>>,
        catalogue: Option<Arc<crate::native_bins::Catalogue>>,
        cancelled: impl Fn() -> bool,
    ) -> Result<PreparedTile> {
        ensure!(!cancelled(), "R1 tile cancelled");
        ensure!(
            matches!(self.facades, Ok(None)),
            "R1 facade preparation is not admitted"
        );
        ensure!(
            self.tin.is_none() && self.levels.is_none(),
            "R1 TIN/structure producer unavailable"
        );
        ensure!(
            self.encoded_bytes <= 3 * READ_BYTES,
            "R1 aggregate encoded inputs"
        );
        let metadata = decoded(&self.metadata, METADATA)?;
        let tile = TileMetadata::decode(&metadata, &index, self.id.0, self.id.1)?;
        ensure!(
            tile.ipr
                .as_ref()
                .is_none_or(|i| i.triangles <= 32_768 && i.buildings <= 4096),
            "R1 IPR count limit"
        );
        ensure!(
            index
                .terrain
                .n
                .checked_mul(index.terrain.n)
                .is_some_and(|n| n <= 65_536),
            "R1 lattice allocation limit"
        );
        let heights = decoded(&self.heights, HEIGHTS)?;
        let grid = HeightGrid::decode(&heights, &index.terrain, index.reference())?;
        ensure!(grid.heights.len() <= 65_536, "R1 lattice limit");
        if let Some(ipr) = &self.ipr {
            let _ = decoded(ipr, IPR)?;
        }
        // Release preflight copies before the same decoder/builders take ownership.
        drop(grid);
        drop(heights);
        drop(tile);
        drop(metadata);
        let prepared = self.build_with_sources_and_coverage_and_bins_and_physics(
            index,
            sources,
            &[],
            catalogue,
            true,
            cancelled,
        )?;
        ensure!(
            prepared.physics.as_ref().is_ok_and(Option::is_some),
            "R1 required source capture failed: {:?}",
            prepared.physics.as_ref().err()
        );
        ensure!(
            prepared.cpu_budget_bytes <= RETAINED_BYTES,
            "R1 retained tile limit"
        );
        Ok(prepared)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preparation_decompression_is_bounded_before_source_decoding() {
        use std::io::Write;
        let mut zip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        zip.write_all(&[0; 257]).unwrap();
        let bytes = zip.finish().unwrap();
        assert!(decoded(&bytes, 256).is_err());
        assert_eq!(decoded(&bytes, 257).unwrap().len(), 257);
        assert_eq!(WORKER_BYTES, 384 * 1024 * 1024);
    }
}
