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
#[cfg(feature = "rapier-physics")]
use std::sync::Mutex;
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
    scene_credit: Arc<TemporaryCpu>,
    #[cfg(feature = "rapier-physics")]
    scene_credit_lock: Mutex<()>,
    shell: Option<(sop_world::building_shell::Reuse, TemporaryCpu)>,
    // Drop payload owners before their charge. Cloned scopes never duplicate it.
    charge: TemporaryCpu,
}
impl MapScope {
    #[cfg(test)]
    pub fn prepare(
        index: Arc<MapIndex>,
        coverage: Arc<Coverage>,
        sources: Option<Arc<TileSources>>,
        catalogue: Arc<Catalogue>,
        cache: &Cache<PreparedTile>,
    ) -> Result<Arc<Self>> {
        Self::prepare_for_mode(index,coverage,sources,catalogue,cache,false)
    }
    pub fn prepare_for_mode(
        index:Arc<MapIndex>,coverage:Arc<Coverage>,sources:Option<Arc<TileSources>>,
        catalogue:Arc<Catalogue>,cache:&Cache<PreparedTile>,r2:bool,
    )->Result<Arc<Self>> {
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
        // Required Scene credit precedes optional resident tiles and native
        // asset consumers. State borrows this SAME charge, never a duplicate.
        let scene_credit = Arc::new(
            cache
                .reserve_temporary_cpu(super::scene_reservation(r2))
                .context("R1 required Scene reservation exceeds cache CPU budget")?,
        );
        // Optional scratch for the immutable local city. The same charge
        // follows the last worker, even after the host retires its scene.
        let shell = if r2 && index.countryside.is_none() && cache.cpu_headroom() >= 3*sop_world::tile_job::physics_budget::WORKER_BYTES + sop_world::building_shell::Reuse::HEAP_BYTES {
            cache.reserve_temporary_cpu(sop_world::building_shell::Reuse::HEAP_BYTES)
                .map(|permit|(sop_world::building_shell::Reuse::new(&index),permit))
        }else{None};
        let scope = Arc::new(Self {
            shell,
            index,
            coverage,
            _sources: sources,
            _catalogue: catalogue,
            bytes,
            index_bytes,
            coverage_bytes,
            source_bytes,
            catalogue_bytes,
            scene_credit,
            #[cfg(feature = "rapier-physics")]
            scene_credit_lock: Mutex::new(()),
            charge,
        });
        debug_assert!(scope.coverage().matches_index(scope.index()));
        Ok(scope)
    }
    pub fn shell_reuse(&self)->Option<&sop_world::building_shell::Reuse>{
        self.shell.as_ref().map(|(reuse,_)|reuse)
    }
    /// Work and Finished each carry this very same scope. The World pin
    /// already covers decoded metadata, shelters and both Arc counters.
    /// Only subtract the index after verifying the exact immutable owners.
    #[cfg(feature = "rapier-physics")]
    pub(super) fn resident_cook_pin(&self, tile: &PreparedTile,
        source: &sop_world::physics_source::Prepared) -> Result<usize> {
        source.check_world(&self.index, &tile.world, source.tile(), tile.source_digest)?;
        tile.ground_world_pin_bytes().checked_sub(self.index_bytes)
            .and_then(|bytes| bytes.checked_add(source.retained_bytes()))
            .and_then(|bytes| bytes.checked_add(2 * size_of::<usize>()))
            .context("R1 resident World and collision input pin overflow")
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
        self.bytes + self.shell.as_ref().map_or(0,|(_,permit)|permit.bytes())
    }
    pub fn scene_reservation_bytes(&self)->usize{self.scene_credit.bytes()}
    #[cfg(feature = "rapier-physics")]
    pub(super) fn scene_credit(
        &self,
        cache: &Cache<PreparedTile>,
    ) -> Result<Option<Arc<TemporaryCpu>>> {
        ensure!(
            self.uses_cache(cache),
            "foreign cache for required Scene credit"
        );
        let _lock = self
            .scene_credit_lock
            .lock()
            .map_err(|_| anyhow::anyhow!("required Scene credit lock poisoned"))?;
        if Arc::strong_count(&self.scene_credit) == 1 {
            return Ok(Some(self.scene_credit.clone()));
        }
        // Cancelled/old Scene work still owns the original charge. Actual
        // overlapping storage needs separately charged credit or a real hold.
        Ok(cache
            .reserve_temporary_cpu(self.scene_credit.bytes())
            .map(Arc::new))
    }
    #[cfg(feature = "rapier-physics")]
    pub(super) fn reclaim_scene_credit(
        &self,
        current: &Arc<TemporaryCpu>,
    ) -> Result<Option<Arc<TemporaryCpu>>> {
        if Arc::ptr_eq(current, &self.scene_credit) {
            return Ok(None);
        }
        let _lock = self
            .scene_credit_lock
            .lock()
            .map_err(|_| anyhow::anyhow!("required Scene credit lock poisoned"))?;
        Ok((Arc::strong_count(&self.scene_credit) == 1).then(|| self.scene_credit.clone()))
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"bytes":self.bytes(),"shell_reuse_bytes":self.shell.as_ref().map_or(0,|(_,p)|p.bytes()),"index_bytes":self.index_bytes,"coverage_bytes_bound":self.coverage_bytes,"source_bytes":self.source_bytes,"catalogue_bytes":self.catalogue_bytes,"counted_by":"StreamingMapScope","required_scene_reservation_bytes":self.scene_reservation_bytes(),"required_scene_credit_lent":Arc::strong_count(&self.scene_credit)>1})
    }
}
