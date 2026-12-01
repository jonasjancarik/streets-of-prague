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
/// Logical phase bounds, not allocator/RSS measurements. `persistent` includes
/// actual encoded facade/index Vec capacities until those Vecs are dropped.
#[derive(Clone, Copy, Debug)]
pub struct FacadePhases {
    pub capture: usize,
    pub prepare: usize,
    pub apply: usize,
    pub splice: usize,
    pub partition: usize,
}
fn phase_sum(parts: impl IntoIterator<Item = usize>) -> Result<usize> {
    parts.into_iter().try_fold(0usize, |sum, n| {
        sum.checked_add(n).context("R1 phase byte overflow")
    })
}
pub fn facade_phases(
    encoded: usize,
    persistent: usize,
    world_vertices: usize,
    p: &crate::facade_route::Plan,
) -> Result<FacadePhases> {
    ensure!(
        world_vertices <= 262_144 && p.normal_vertices <= 3_000_000,
        "R1 facade phase vertex bound"
    );
    let vertices = world_vertices
        .checked_add(p.normal_vertices)
        .context("R1 facade vertex overflow")?;
    let phases = FacadePhases {
        // Original bounded capture recipe totals336MiB; keep facade Vecs live.
        capture: phase_sum([336 * 1024 * 1024, encoded])?,
        prepare: phase_sum([persistent, p.prepare_peak])?,
        apply: phase_sum([persistent, p.apply_peak, p.normal_vertices * 44])?,
        splice: phase_sum([
            persistent,
            p.retained_bound,
            p.typed_bytes_bound,
            vertices * 44,
            p.normal_vertices * 44,
            1024 * 1024,
        ])?,
        // Conservatively includes old mesh, grouped triangle refs, index/vertex
        // growth and per-chunk lookup scratch, plus policies/records. Raw cache
        // is actually dropped first; retaining its credit here is conservative.
        partition: phase_sum([
            persistent,
            p.retained_bound,
            p.typed_bytes_bound,
            vertices * 640,
            1024 * 1024,
        ])?,
    };
    ensure!(
        [
            phases.capture,
            phases.prepare,
            phases.apply,
            phases.splice,
            phases.partition
        ]
        .into_iter()
        .all(|n| n <= WORKER_BYTES),
        "R1 facade phase exceeds384MiB: {phases:?}"
    );
    Ok(phases)
}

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
    /// Dedicated native qualification path. Facade phases run only after
    /// genuine source capture, under the SAME384MiB worker permit.
    pub fn build_r1(
        mut self,
        index: Arc<MapIndex>,
        sources: Option<Arc<crate::tile_sources::TileSources>>,
        catalogue: Option<Arc<crate::native_bins::Catalogue>>,
        cancelled: impl Fn() -> bool,
    ) -> Result<PreparedTile> {
        ensure!(!cancelled(), "R1 tile cancelled");
        // Optional fetch failure can already have destroyed its cache Vec.
        // Charge only actual live buffers; keep its explicit error diagnostic.
        self.facade_staging_bytes = self
            .facades
            .as_ref()
            .ok()
            .and_then(Option::as_ref)
            .map_or(0, Vec::capacity)
            + self.facade_index.as_ref().map_or(0, Vec::capacity);
        ensure!(
            336 * 1024 * 1024 + self.facade_staging_bytes <= WORKER_BYTES,
            "R1 live facade staging exceeds capture phase budget"
        );
        ensure!(
            self.tin.is_none() && self.levels.is_none(),
            "R1 TIN/structure producer unavailable"
        );
        ensure!(
            self.metadata.capacity()
                + self.heights.capacity()
                + self.ipr.as_ref().map_or(0, Vec::capacity)
                <= 3 * READ_BYTES,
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
            "R1 retained tile limit: {} > {}",
            prepared.cpu_budget_bytes,
            RETAINED_BYTES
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
    #[test]
    fn facade_phases_count_live_encoded_overlap_and_refuse_without_new_allowance() {
        let mut p = crate::facade_route::Plan {
            prepare_peak: 0,
            retained_bound: 0,
            apply_peak: 0,
            normal_vertices: 0,
            typed_bytes_bound: 0,
            primary_triangles: 0,
        };
        assert_eq!(
            facade_phases(48 * 1024 * 1024, 0, 0, &p).unwrap().capture,
            WORKER_BYTES
        );
        assert!(facade_phases(48 * 1024 * 1024 + 1, 0, 0, &p).is_err());
        p.prepare_peak = WORKER_BYTES + 1;
        assert!(facade_phases(0, 0, 0, &p).is_err());
        p.normal_vertices = usize::MAX;
        assert!(facade_phases(0, 0, 0, &p).is_err());
    }
}
