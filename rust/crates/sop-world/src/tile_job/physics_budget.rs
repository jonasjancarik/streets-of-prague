//! First R1 worker admission. These are logical owned-buffer reservations,
//! independent of opaque allocator/triangulator scratch and process RSS.
use super::*;
use std::io::Read;
pub const WORKER_BYTES: usize = 384 * 1024 * 1024;
pub const CAPTURE_BYTES: usize = 336 * 1024 * 1024;
/// Existing capture proof: 48 MiB inputs + 64 MiB IR/growth + 32 MiB
/// stairs + 64 MiB other meshes + 128 MiB publication. A non-capturing
/// support donor has NO IR Collector; every other category stays intact.
const IR_GROWTH_BYTES: usize = 64 * 1024 * 1024;
/// Same geometry recipe plus the unchanged Source pavement scratch. Offline
/// facade buffers use the separately qualified maximum recipe instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerBudget {
    Maximum,
    Generated,
    /// Same generated content under an actual smaller prepaid loan. Every
    /// publication/phase must prove its live overlap before allocating.
    GeneratedWithin { bytes: usize },
    /// Same complete Source producer, only for non-capturing support donors.
    SourceGround,
    /// Full non-capturing ground worker plus exact immutable donor models.
    /// Resolved and revalidated before the first terrain phase.
    SourceGroundDonors { bytes: usize },
    /// Complete ordinary SourceGround output, no IR, under actual live phases.
    SourceGroundWithin { bytes: usize },
    /// Same CPU support World, without the unused128MiB render publication.
    SourceSupport,
}
// GeneratedWithin prepays the complete EARLY construction owners:48MiB
// inputs,32MiB stairs,64MiB other meshes and the32MiB Collector peak.
// Pavement's32MiB scratch is prepaid later by its actual live StageScope; it
// does not coexist with the entire early maximum. No category/output limit
// changes. Source stairs additionally authenticate their actual complete old/
// new overlap before allocation. Historical recipes keep their original sums.
pub const GENERATED_MIN_BYTES:usize=INPUT_BYTES+crate::surveyed_stairs::SOURCE_PREPARATION_BYTES
    +64*1024*1024+crate::physics_source::TILE_CAPTURE_BYTES;
const _:()=assert!(GENERATED_MIN_BYTES==176*1024*1024);
/// Preflight decoding finishes before stairs, Collector growth and render
/// publication. Only genuine generated input can use the existing
/// actual-phase early category; facade errors keep the historical guard.
// Validated render spacing is applied later, after physical capture, under
// the complete StageScope loan and unchanged subdivision/work ceilings.
fn r1_preflight_bytes(budget:WorkerBudget,plain_input:bool)->Result<usize>{
    match budget {
        WorkerBudget::GeneratedWithin{bytes}=>{
            WorkerBudget::generated_within(bytes)?;
            Ok(if plain_input{GENERATED_MIN_BYTES}else{CAPTURE_BYTES})
        }
        _=>Ok(CAPTURE_BYTES),
    }
}
impl WorkerBudget {
    /// A refined passage may pin an already decoded landmark in a donor.
    /// The parent pays for that model throughout the job. The terrain child
    /// must independently fit the generated minimum after this subtraction.
    pub fn generated_passage(
        coverage: &[crate::native_wires::Coverage],
        available: usize,
    ) -> Result<Option<Self>> {
        let parent = available.min(Self::Generated.bytes());
        let models = donor_models(coverage)?;
        if coverage.is_empty() || parent.saturating_sub(models) < GENERATED_MIN_BYTES {
            return Ok(None);
        }
        Ok(Some(Self::generated_within(parent)?))
    }

    pub fn for_ground_donors(coverage: &[crate::native_wires::Coverage]) -> Result<Self> {
        let models = donor_models(coverage)?;
        // The entire pin still counts against input bytes in donor_loan.
        // A reciprocal alias uses the parent's remaining live allowance.
        // Only models already held by the donors need a separate model loan.
        if models == 0 && !coverage.is_empty() {
            // Use the full existing ground reservation under the metered
            // overlap contract. The donor bytes are live inputs to paving,
            // not an addition to every unrelated phase's maximum.
            return Self::source_ground_within(Self::SourceGround.bytes());
        }
        let bytes = Self::SourceGround.bytes().checked_add(models)
            .context("ground donor reservation overflow")?;
        Ok(if models > 0 && bytes < WORKER_BYTES {
            Self::SourceGroundDonors { bytes }
        } else {
            Self::Maximum
        })
    }
    pub fn generated_within(bytes:usize)->Result<Self>{ensure!((GENERATED_MIN_BYTES..=Self::Generated.bytes()).contains(&bytes),"bounded Generated worker allowance");Ok(Self::GeneratedWithin{bytes})}
    pub fn source_ground_within(bytes:usize)->Result<Self>{ensure!((GENERATED_MIN_BYTES..=Self::SourceGround.bytes()).contains(&bytes),"bounded SourceGround worker allowance");Ok(Self::SourceGroundWithin{bytes})}
    pub(crate) const fn actual_phases(self)->bool{matches!(self,Self::GeneratedWithin{..}|Self::SourceGroundWithin{..})}
    pub const fn for_facade_cache(cache: bool) -> Self {
        if cache {
            Self::Maximum
        } else {
            Self::Generated
        }
    }
    pub const fn bytes(self) -> usize {
        match self {
            Self::Maximum => WORKER_BYTES,
            Self::Generated => CAPTURE_BYTES + crate::pavement_laying::SCRATCH_BYTES,
            Self::GeneratedWithin{bytes}|Self::SourceGroundWithin{bytes}|Self::SourceGroundDonors{bytes} => bytes,
            Self::SourceGround => CAPTURE_BYTES - IR_GROWTH_BYTES + crate::pavement_laying::SCRATCH_BYTES,
            Self::SourceSupport => CAPTURE_BYTES - IR_GROWTH_BYTES - 128 * 1024 * 1024 + crate::pavement_laying::SCRATCH_BYTES,
        }
    }
    pub(crate) const fn source_phase_bytes(self) -> usize {
        match self {
            Self::SourceGround => CAPTURE_BYTES - IR_GROWTH_BYTES,
            Self::SourceSupport => CAPTURE_BYTES - IR_GROWTH_BYTES - 128 * 1024 * 1024,
            Self::Maximum | Self::Generated => CAPTURE_BYTES,
            Self::GeneratedWithin{..}|Self::SourceGroundWithin{..}|Self::SourceGroundDonors{..} => 0,
        }
    }
}
pub const READ_BYTES: usize = 2 * 1024 * 1024;
/// The terrain reader already funds this transport size. Permit a dense
/// JSON to use it too, within the aggregate encoded and decoded budgets.
pub const METADATA: usize = READ_BYTES;

/// The map's index carries every tram and railway line: 2.3 MB with the surveyed curves.
pub const INDEX_BYTES: usize = 8 * 1024 * 1024;

/// The map-wide catalogue has its own decoder and retained owner. Tile
/// metadata is still covered by the worker's aggregate input allowance.
pub fn source_input_limit(path: &str) -> usize {
    match path {
        "index.json" => INDEX_BYTES,
        "traffic-signs.json" => crate::sign_placement::raw::ReaderLimits::default().raw_bytes,
        p if p.starts_with("tiles/") && p.ends_with(".json") => METADATA,
        _ => READ_BYTES,
    }
}

#[test]
fn shared_survey_read_limit_is_scoped() {
    assert!(source_input_limit("traffic-signs.json") >= 2_632_292);
    assert_eq!(source_input_limit("tiles/52_61.json"), METADATA);
    assert_eq!(source_input_limit("other/traffic-signs.json"), READ_BYTES);
    assert_eq!(source_input_limit("index.json"), 8 * 1024 * 1024);
    assert_eq!(source_input_limit("tiles/index.json"), METADATA);
}
const _: () = assert!(METADATA * 16 + 3 * READ_BYTES + METADATA <= INPUT_BYTES);
const IPR: usize = 1024 * 1024;
const HEIGHTS: usize = 1024 * 1024;
// Shares the existing bounded lattice reservation. At n=63 this admits at most
// sixteen actual levels; decoded grids <=512KiB and their 0.5m masks <=4MiB.
const LEVEL_SAMPLES: usize = 65_536;
/// Ordinary output target retained for comparisons with earlier receipts.
/// A dense page can use its own prepaid worker space until cache transfer.
pub const RETAINED_BYTES: usize = 96 * 1024 * 1024;

/// Room that a small optional job must leave free, or `None` when it has to
/// wait. A named wall or stretch of track already has all its ground owners.
/// While one map tile loads it may use the free job slot, and leaves a full
/// Source worker and retained result available. Work that nobody is about to
/// see waits until no tile loads.
pub fn beside_tile_bytes<T>(
    cache: &crate::streaming::Cache<T>, other_jobs: usize, named: bool,
) -> Option<usize> {
    if other_jobs != 0 {
        return None;
    }
    match cache.counts().pending_jobs {
        0 => Some(0),
        1 if named && cache.job_limit() >= 2 => Some(WORKER_BYTES + RETAINED_BYTES),
        _ => None,
    }
}

/// At the publication tail, decoded/encoded inputs still own their full
/// reservation. `live` includes the donor pins, but not separately charged
/// model loans, which were already deducted by donor_loan.
pub(super) fn retained_room(worker:usize,live:usize)->Result<usize>{
    let used=phase_sum([INPUT_BYTES,live])?;
    worker.checked_sub(used).with_context(||format!(
        "R1 retained tile exceeds paid worker: inputs and live owners {used}, worker {worker}"))
}

#[test]
fn retained_output_can_borrow_only_unspent_worker_bytes(){
    let spare=8*1024*1024;
    let pins=3*1024*1024;
    let loan=INPUT_BYTES+RETAINED_BYTES+pins+spare;
    assert_eq!(retained_room(loan,RETAINED_BYTES+pins).unwrap(),spare);
    assert_eq!(retained_room(loan,RETAINED_BYTES+pins+spare).unwrap(),0);
    assert!(retained_room(loan,RETAINED_BYTES+pins+spare+1).is_err());
    assert!(retained_room(usize::MAX,usize::MAX).is_err());
}
/// Same input/metadata category in the existing336MiB capture recipe.
pub(crate) const INPUT_BYTES: usize = 48 * 1024 * 1024;
/// Bounded TIN triangulation completes before IPR/World output construction.
pub(super) const TIN_BUILD_BYTES: usize = crate::tin::CAPTURE_TRANSIENT_BYTES;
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
pub(super) fn phase_sum(parts: impl IntoIterator<Item = usize>) -> Result<usize> {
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
    facade_phases_with_budget(
        encoded,
        persistent,
        world_vertices,
        p,
        WorkerBudget::Maximum,
    )
}
pub(super) fn facade_phases_with_budget(
    encoded: usize,
    persistent: usize,
    world_vertices: usize,
    p: &crate::facade_route::Plan,
    budget: WorkerBudget,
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
        capture: phase_sum([CAPTURE_BYTES, encoded])?,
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
        .all(|n| n <= budget.bytes()),
        "R1 facade phase exceeds384MiB: {phases:?}"
    );
    Ok(phases)
}

/// Bounded decode: the output's whole capacity (limit + 1) is reserved once,
/// so callers charge that bound before calling, never a later measurement.
pub(crate) fn decoded(bytes: &[u8], limit: usize) -> Result<Vec<u8>> {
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
pub(super) fn tin(
    bytes: Option<&[u8]>,
    tile: &TileMetadata,
    index: &MapIndex,
    profile:crate::ground_work::Profile,
) -> Result<Option<Vec<u8>>> {
    let declared = index
        .tin
        .as_ref()
        .is_some_and(|t| t.tiles.contains(&format!("{}_{}", tile.i, tile.j)));
    ensure!(
        declared == bytes.is_some(),
        "R1 declared TIN input missing or unexpected"
    );
    bytes
        .map(|bytes| {
            let raw = decoded(bytes, 1024 * 1024)?;
            if profile==crate::ground_work::Profile::Shared{crate::tin::File::capture_preflight(&raw)?;}else{crate::tin::File::capture_preflight_with_profile(&raw,profile)?;}
            Ok(raw)
        })
        .transpose()
}
pub(super) fn levels(
    bytes: Option<&[u8]>,
    tile: &TileMetadata,
    index: &MapIndex,
) -> Result<Option<Vec<u8>>> {
    ensure!(
        tile.structures.iter().all(|s| match s.kind {
            crate::levels::Kind::Bridge => s.level > 0,
            crate::levels::Kind::Tunnel => s.level < 0,
        }),
        "R1 invalid declared structure level"
    );
    let count = tile.structures.len();
    ensure!(
        bytes.is_some() == (count > 0),
        "R1 declared level input missing or unexpected"
    );
    let samples = index
        .terrain
        .n
        .checked_mul(index.terrain.n)
        .and_then(|n| n.checked_mul(count))
        .context("R1 level sample overflow")?;
    ensure!(
        count <= 16 && samples <= LEVEL_SAMPLES,
        "R1 aggregate level allocation limit"
    );
    bytes
        .map(|b| {
            let out = decoded(b, LEVEL_SAMPLES * 2)?;
            ensure!(out.len() == samples * 2, "R1 level lattice length");
            Ok(out)
        })
        .transpose()
}
fn donor_models(coverage: &[crate::native_wires::Coverage]) -> Result<usize> {
    checked_bytes(coverage.iter().flat_map(|pin| {
        pin.world().landmarks.replacements.iter().map(|r| r.model.retained_bytes())
    }))
}

impl TileBytes {
    /// Dedicated native qualification path. Facade phases run only after
    /// genuine source capture, under the SAME384MiB worker permit.
    pub fn build_r1(
        self,
        index: Arc<MapIndex>,
        sources: Option<Arc<crate::tile_sources::TileSources>>,
        catalogue: Option<Arc<crate::native_bins::Catalogue>>,
        cancelled: impl Fn() -> bool,
    ) -> Result<PreparedTile> {
        self.build_r1_with_coverage(index,sources,catalogue,&[],cancelled)
    }
    /// A ground pin can own several fully decoded landmark models. Reserve
    /// those immutable buffers for the entire job outside the terrain
    /// decoder, reducing the actual child loan by the same number of bytes.
    /// All other donor allocations still enter the ordinary input category.
    pub(super) fn donor_loan(
        &self,
        coverage: &[crate::native_wires::Coverage],
        capture: bool,
    ) -> Result<(WorkerBudget, usize)> {
        let full = checked_bytes(coverage.iter().map(crate::native_wires::Coverage::temporary_bytes))?;
        let ground_donors = matches!(self.worker_budget, WorkerBudget::SourceGroundDonors { .. });
        if ground_donors {
            ensure!(!capture && !self.support_world_only && self.ground_spacing.is_none()
                && WorkerBudget::for_ground_donors(coverage)? == self.worker_budget,
                "ground donor worker requires its original non-capture loan");
        }
        let refined_donors = !capture && !self.support_world_only && self.ground_spacing.is_some()
            && !coverage.is_empty() && matches!(self.worker_budget, WorkerBudget::GeneratedWithin { .. });
        if refined_donors {
            ensure!(WorkerBudget::generated_passage(coverage, self.worker_budget.bytes())?
                == Some(self.worker_budget), "refined passage donor model loan");
        }
        // A reciprocal alias samples the old home, which may now pin a
        // decoded model too. Keep those model bytes outside the terrain
        // input category and subtract them from this nested loan exactly
        // as for the outer worker. All original pins remain live.
        let alias_donors = !capture && !self.support_world_only && self.ground_spacing.is_none()
            && matches!(self.worker_budget, WorkerBudget::SourceGroundWithin { .. })
            && self.landmarks.as_ref().is_some_and(crate::landmarks::Inputs::is_alias);
        if (!ground_donors && !refined_donors && !alias_donors && self.worker_budget != WorkerBudget::Maximum)
            || !self.facades.as_ref().is_ok_and(Option::is_none)
            || self.facade_index.is_some()
            || (!capture && !self.source_ground_requested)
        {
            ensure!(!ground_donors && !refined_donors, "plain Source ground required for donor loan");
            return Ok((self.worker_budget, full));
        }
        let models = donor_models(coverage)?;
        if models == 0 {
            return Ok((self.worker_budget, full));
        }
        let remaining = self.worker_budget.bytes().checked_sub(models)
            .context("landmark donor model loan")?;
        // A refined render-only replacement also uses the generated builder.
        // Its donor models remain pinned for the whole parent loan, outside
        // the terrain decoder. Only the remaining bytes can fund subdivision.
        let child = if capture || self.ground_spacing.is_some() {
            WorkerBudget::generated_within(remaining.min(WorkerBudget::Generated.bytes()))?
        } else {
            WorkerBudget::source_ground_within(remaining.min(WorkerBudget::SourceGround.bytes()))?
        };
        Ok((child, full.checked_sub(models).context("donor model pin accounting")?))
    }

    pub fn build_r1_with_coverage(
        mut self,index:Arc<MapIndex>,sources:Option<Arc<crate::tile_sources::TileSources>>,
        catalogue:Option<Arc<crate::native_bins::Catalogue>>,coverage:&[crate::native_wires::Coverage],cancelled:impl Fn()->bool,
    )->Result<PreparedTile>{
        ensure!(!cancelled(), "R1 tile cancelled");
        self.check_worker_profile()?;
        // Optional fetch failure can already have destroyed its cache Vec.
        // Charge only actual live buffers; keep its explicit error diagnostic.
        self.facade_staging_bytes = self
            .facades
            .as_ref()
            .ok()
            .and_then(Option::as_ref)
            .map_or(0, Vec::capacity)
            + self.facade_index.as_ref().map_or(0, Vec::capacity);
        let (budget, _) = self.donor_loan(coverage, true)?;
        ensure!(
            phase_sum([r1_preflight_bytes(budget,
                self.facades.as_ref().is_ok_and(Option::is_none)
                    &&self.facade_index.is_none())?,
                self.facade_staging_bytes])? <= budget.bytes(),
            "R1 live facade staging exceeds capture phase budget"
        );
        ensure!(
            self.metadata.capacity()
                + self.heights.capacity()
                + self.ipr.as_ref().map_or(0, Vec::capacity)
                + self.levels.as_ref().map_or(0, Vec::capacity)
                + self.tin.as_ref().map_or(0, Vec::capacity)
                <= 3 * READ_BYTES,
            "R1 aggregate encoded inputs"
        );
        let metadata = decoded(&self.metadata, METADATA)?;
        let tile = TileMetadata::decode(&metadata, &index, self.id.0, self.id.1)?;
        drop(tin(self.tin.as_deref(), &tile, &index,self.ground_work)?);
        drop(levels(self.levels.as_deref(), &tile, &index)?);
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
            coverage,
            catalogue,
            true,
            cancelled,
        )?;
        ensure!(
            prepared.physics.as_ref().is_ok_and(Option::is_some),
            "R1 required source capture failed: {:?}",
            prepared.physics.as_ref().err()
        );
        // The inner builder checked the complete overlap before releasing donor pins.
        retained_room(budget.bytes(),prepared.cpu_budget_bytes)?;
        Ok(prepared)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[path = "tin_tests.rs"]
    mod tin_tests;
    #[path = "worker_profile_tests.rs"]
    mod worker_profile_tests;
    #[test]
    fn actual_bridge_level_inputs_are_bounded_and_missing_is_not_absence() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now");
        let mut index = MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
        let mut tile = TileMetadata::decode(
            &std::fs::read(root.join("tiles/2_2.json")).unwrap(),
            &index,
            2,
            2,
        )
        .unwrap();
        let encoded = std::fs::read(root.join("tiles/2_2.levels.bin.gz")).unwrap();
        assert_eq!(
            levels(Some(&encoded), &tile, &index)
                .unwrap()
                .unwrap()
                .len(),
            63 * 63 * 2
        );
        assert!(levels(None, &tile, &index).is_err());
        assert!(levels(Some(&[]), &tile, &index).is_err());
        index.terrain.n = 1024;
        assert!(
            levels(Some(&encoded), &tile, &index)
                .unwrap_err()
                .to_string()
                .contains("allocation limit")
        );
        index.terrain.n = 63;
        tile.structures[0].kind = crate::levels::Kind::Tunnel;
        assert!(
            levels(Some(&encoded), &tile, &index)
                .unwrap_err()
                .to_string()
                .contains("structure level")
        );
        tile.structures[0].level = -1;
        assert!(levels(Some(&encoded), &tile, &index).unwrap().is_some());
        tile.structures.clear();
        assert!(levels(Some(&encoded), &tile, &index).is_err());
        assert!(levels(None, &tile, &index).unwrap().is_none());
    }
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
