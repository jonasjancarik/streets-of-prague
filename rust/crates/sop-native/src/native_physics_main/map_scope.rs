//! One immutable map-source owner, shared by Streaming, CPU physics and every
//! event that can outlive them. Scene shape/record reservations are separate.
use anyhow::{Context, Result, ensure};
use sop_world::{
    MapIndex,
    native_bins::Catalogue,
    streaming::{Cache, Coverage, TemporaryCpu},
    tile_job::PreparedTile,
    tile_sources::TileSources,
};
use std::{mem::size_of, sync::Arc};
pub struct MapScope {
    index: Arc<MapIndex>,
    coverage: Arc<Coverage>,
    _sources: Option<Arc<TileSources>>,
    pub(super) _catalogue: Arc<Catalogue>,
    bytes: usize,
    index_bytes: usize,
    coverage_bytes: usize,
    source_bytes: usize,
    catalogue_bytes: usize,
    // Drop payload owners before their charge. Cloned scopes never duplicate it.
    charge: TemporaryCpu,
}
impl MapScope {
    pub fn prepare(
        index: Arc<MapIndex>,
        coverage: Arc<Coverage>,
        sources: Option<Arc<TileSources>>,
        catalogue: Arc<Catalogue>,
        cache: &Cache<PreparedTile>,
    ) -> Result<Arc<Self>> {
        ensure!(
            catalogue.uses_map(&index),
            "R1 shared catalogue/map owner differs"
        );
        ensure!(
            coverage.matches_index(&index),
            "R1 shared Coverage/map source differs"
        );
        let index_bytes = index.retained_bytes()? + 2 * size_of::<usize>();
        let coverage_bytes = coverage.retained_bytes_bound() + 2 * size_of::<usize>();
        let source_bytes = sources
            .as_ref()
            .map_or(0, |s| s.retained_bytes() + 2 * size_of::<usize>());
        let catalogue_bytes = catalogue.retained_bytes() + 2 * size_of::<usize>();
        let bytes = [
            index_bytes,
            coverage_bytes,
            source_bytes,
            catalogue_bytes,
            size_of::<Self>() + 2 * size_of::<usize>(),
        ]
        .into_iter()
        .try_fold(0usize, |sum, n| {
            sum.checked_add(n).context("R1 shared map byte overflow")
        })?;
        let charge = cache
            .reserve_temporary_cpu(bytes)
            .context("R1 shared map source exceeds cache CPU budget")?;
        let scope = Arc::new(Self {
            index,
            coverage,
            _sources: sources,
            _catalogue: catalogue,
            bytes,
            index_bytes,
            coverage_bytes,
            source_bytes,
            catalogue_bytes,
            charge,
        });
        debug_assert!(scope.coverage().matches_index(scope.index()));
        Ok(scope)
    }
    pub fn index(&self) -> &Arc<MapIndex> {
        &self.index
    }
    pub fn coverage(&self) -> &Arc<Coverage> {
        &self.coverage
    }
    pub fn uses_cache(&self, cache: &Cache<PreparedTile>) -> bool {
        cache.owns_temporary_cpu(&self.charge)
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"bytes":self.bytes(),"index_bytes":self.index_bytes,"coverage_bytes_bound":self.coverage_bytes,"source_bytes":self.source_bytes,"catalogue_bytes":self.catalogue_bytes,"counted_by":"StreamingMapScope"})
    }
}
