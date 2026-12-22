//! Optional Source paved area layers. Existing ground/support/IR are never rewritten.
use super::*;
pub(crate) mod index;
use crate::pavement_laying::{PreparationBudget, sum_bytes};
const OUTPUT: usize = 8 * 1024 * 1024;
const SCRATCH: usize = 12 * 1024 * 1024;
const WORK: u64 = 20_000_000;
/// Source ground.layers ordering, including later currently-unrendered families.
const AREAS: &[&str] = &[
    "cover_asphalt",
    "garden",
    "lawn",
    "park",
    "meadow",
    "ipr_lawn",
    "ipr_grove",
    "ipr_meadow",
    "ipr_shrubs",
    "ipr_bed",
    "plot_dry",
    "plot_lush",
    "worn_edge",
    "worn",
    "orchard",
    "wood",
    "wood_clearing",
    "pitch_site",
    "pitch_tartan",
    "pitch_sand",
    "pitch_play",
    "pitch_clay",
    "pitch_grey",
    "pitch_blue",
    "pitch_green",
    "pitch_red",
    "pitch_turf",
    "pitch",
    "square",
    "square_setts",
    "square_asphalt",
    "square_loose",
    "pool",
    "water",
    "parking",
];
const ROADS: &[&str] = &[
    "dirt",
    "path",
    "pavement_asphalt",
    "pavement",
    "sett",
    "road",
    "trambed",
    "raised_grass",
    "raised_gravel",
];
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Error {
    Unbudgeted,
    Limit,
    Preparation,
    Cancelled,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub source_triangles: usize,
    pub index_bytes: usize,
    pub candidates: usize,
    pub polygons: usize,
    pub triangles: usize,
    pub bytes: usize,
    pub work: u64,
    pub work_cap: u64,
    pub parent_clip_work: Option<u64>,
    // Portion already charged to independent native detail passes.
    pub detail_work: u64,
    pub combined_clip_work: Option<u64>,
    pub scratch_bound: usize,
    pub phase_peak: usize,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Receipt {
    /// Authenticated empty effective Source roster, not a positive paving pass.
    pub source_absent: bool,
    pub error: Option<Error>,
    pub stats: Stats,
    pub path_laying: Option<crate::pavement_laying::Receipt>,
    pub road_laying: Option<crate::pavement_laying::Receipt>,
    pub square_laying: Option<crate::pavement_laying::Receipt>,
}
const PASS_WORK: u64 = 100_000_000;
/// Large squares on the PC, whose passes have the profile's limit each.
const DETAIL_WORK: u64 = 60_000_000;
/// Ground faces under one square, and the pieces it cuts them into.
const FACES: usize = 32_768;
fn remaining_work(parent_work:Option<u64>)->u64{WORK.min(PASS_WORK.saturating_sub(parent_work.unwrap_or(0)))}

#[derive(Clone, Copy)]
pub(super) struct Parent {
    // Both traversals stay on the receipt and are charged to land use.
    pub clip: u64,
    pub physical: u64,
    pub mask: u64,
    pub metadata: u64,
}
impl Parent {
    fn allowance(self, profile: crate::ground_work::Profile) -> Result<u64> {
        if profile == crate::ground_work::Profile::Shared {
            return Ok(remaining_work(Some(self.clip)));
        }
        if self.physical == 0 {
            return Ok(DETAIL_WORK.min(profile.limit().saturating_sub(self.clip.saturating_add(self.metadata))));
        }
        // Explicit spacing builds the solid IR first, then drops its cut
        // index. Only the second pass emits the mesh consumed by paving.
        // Bound each pass, plus both together under the same native meter.
        ensure!(self.physical <= PASS_WORK, "paved physical pass work");
        let render = self.clip.checked_sub(self.physical).context("paved render work")?;
        let remaining = profile.limit().checked_sub(self.clip)
            .and_then(|n| n.checked_sub(self.metadata)).context("paved native phase work")?;
        Ok(remaining_work(Some(render)).min(remaining))
    }
}
fn source_count<'a>(tiles:impl IntoIterator<Item=&'a TileMetadata>,captured:bool,ordered:bool,work:&mut u64)->Result<usize>{
    let mut count=0usize;
    for tile in tiles{for &name in AREAS{
        *work=work.checked_add(8).context("paved roster work overflow")?;
        ensure!(*work<=WORK,"paved roster work limit");
        if selected(name,captured,ordered){
            count=count.checked_add(tile.areas.get(name).map_or(0,Vec::len)).context("paved source roster count overflow")?;
        }
    }}
    Ok(count)
}
#[cfg(test)]
fn has_source<'a>(tiles:impl IntoIterator<Item=&'a TileMetadata>,captured:bool,work:&mut u64)->Result<bool>{Ok(source_count(tiles,captured,false,work)?>0)}
fn validate_absence(ground:&Mesh,parent_work:Option<u64>,limit:u64,stats:&mut Stats,cancel:&dyn Fn()->bool)->Result<()>{
    // This traversal allocates no index. Preflight every triangle against
    // the same finite validation budget, then charge and poll per face.
    ensure!(ground.vertices.len().is_multiple_of(3)
        && ground.vertices.len() as u64 <= WORK.saturating_sub(stats.work) / 8,
        "paved complete ground validation bound");
    for t in ground.vertices.as_chunks::<3>().0{
        ensure!(!cancel(),"paved cancelled");
        stats.work=stats.work.checked_add(24).context("paved absence validation work overflow")?;
        ensure!(stats.work<=WORK,"paved absence validation work limit");
        ensure!(t.iter().flat_map(|v|v.position).all(f32::is_finite),"paved finite ground");
    }
    ensure!(!cancel(),"paved cancelled");
    ensure!(parent_work.unwrap_or(0).checked_add(stats.work).is_some_and(|w|w<=limit),"paved absence same Source work profile");
    Ok(())
}
// Land-use pages include aerial asphalt in Source order, before
// translucent garden and worn-path layers. Keep the independent paved
// producer for profiles without the ordered material bank.
fn selected(name:&str,captured:bool,ordered:bool)->bool{
    kind(name).is_some() && !(captured && name=="parking" || ordered && name=="cover_asphalt")
}
fn kind(name: &str) -> Option<([f32; 3], crate::MaterialFamily)> {
    use crate::MaterialFamily::*;
    let (c, f) = match name {
        "cover_asphalt" => ([110, 113, 116], AreaAsphalt),
        "square_setts" => ([156, 149, 138], AreaSetts),
        "square_asphalt" => ([122,121,122], AreaAsphalt),
        "parking" => ([128,127,125], AreaAsphalt),
        _ => return None,
    };
    Some((c.map(crate::linear), f))
}
fn area_triangle(mesh: &mut Mesh, t: [[f64; 3]; 3], color: [f32; 3]) -> Result<()> {
    const MAX: usize = (OUTPUT - 256 * 1024) / std::mem::size_of::<crate::Vertex>();
    ensure!(mesh.vertices.len() + 3 <= MAX, "paved output limit");
    if mesh.vertices.capacity() < mesh.vertices.len() + 3 {
        let n = (mesh.vertices.capacity().max(64) * 2).min(MAX);
        let mut next = Vec::new();
        next.try_reserve_exact(n)?;
        ensure!(next.capacity() <= MAX, "paved allocation capacity");
        next.append(&mut mesh.vertices);
        mesh.vertices = next;
    }
    mesh.triangle(t.map(|p| point([p[0], p[1]], p[2])), color);
    for v in mesh.vertices.iter_mut().rev().take(3) {
        v.normal = [0., 1., 0.];
    }
    Ok(())
}
impl World {
    pub(super) fn paved_areas(
        &self,
        budget: Option<Result<PreparationBudget, crate::pavement_laying::Error>>,
        live: usize,
        captured: bool,
        ground: &Mesh,
        parent: Option<Parent>,
        cancel: &dyn Fn() -> bool,
    ) -> (Mesh, Receipt) {
        let mut receipt = Receipt::default();
        let mut phase_admitted = false;
        let parent_work = parent.map(|p| p.clip);
        receipt.stats.parent_clip_work = parent_work;
        let result = (|| -> Result<Mesh> {
            let b = budget
                .ok_or_else(|| anyhow::anyhow!("unbudgeted"))?
                .map_err(|e| anyhow::anyhow!("{e:?}"))?;
            let phase = b
                .phase_base
                .max(sum_bytes([live, b.external_bytes]).map_err(|e| anyhow::anyhow!("{e:?}"))?);
            receipt.stats.phase_peak = phase
                .checked_add(OUTPUT + SCRATCH)
                .context("paved phase overflow")?;
            ensure!(
                b.phase_limit <= 384 * 1024 * 1024 && receipt.stats.phase_peak <= b.phase_limit,
                "paved phase limit"
            );
            phase_admitted = true;
            let mut output = Mesh::default();
            ensure!(
                ground.vertices.len().is_multiple_of(3),
                "paved complete ground bound"
            );
            receipt.stats.source_triangles = ground.vertices.len() / 3;
            let ordered=self.land_use_request==crate::land_use::Request::Requested;
            let queries=source_count(self.tiles.iter().map(|t|&t.metadata),captured,ordered,&mut receipt.stats.work)?;
            if queries==0{
                // There is no optional paving/index/clip work. Validate the
                // actual ground under the existing Source and20M bounds, keep
                // its full parent count, and explicitly publish only absence.
                receipt.stats.work_cap=WORK;
                if let Some(p) = parent {
                    let profile = b.ground_work;
                    let cap = profile.aggregate(self.display_spacing().is_some(), p.physical != 0);
                    let total = p.clip.checked_add(p.metadata).context("paved parent overflow")?;
                    ensure!(total <= cap, "paved parent work");
                    if cap > profile.limit() {
                        receipt.stats.detail_work = p.clip.checked_sub(p.mask).context("paved detail passes")?;
                    }
                    validate_absence(ground,Some(total),cap,&mut receipt.stats,cancel)?;
                } else {
                    validate_absence(ground,None,b.ground_work.limit(),&mut receipt.stats,cancel)?;
                }
                receipt.source_absent=true;
                receipt.stats.bytes=crate::pavement_laying::mesh_bytes(&output);
                return Ok(output);
            }
            // The refinement and physical passes have already been admitted
            // independently. Only the displayed mask shares the clip budget
            // with paving. Carry the other charges into land-use accounting
            // exactly as for an empty paving roster above.
            let work_cap = if let Some(p) = parent
                && b.ground_work != crate::ground_work::Profile::Shared
                && self.display_spacing().is_some()
            {
                ensure!(p.physical <= b.ground_work.limit(), "paved physical pass work");
                let cap = b.ground_work.aggregate(true, p.physical != 0);
                let total = p.clip.checked_add(p.metadata).context("paved parent overflow")?;
                let remaining = cap.checked_sub(total).context("paved parent work")?;
                receipt.stats.detail_work = p.clip.checked_sub(p.mask).context("paved detail passes")?;
                DETAIL_WORK.min(b.ground_work.limit().saturating_sub(p.mask)).min(remaining)
            } else {
                parent.map_or(Ok(WORK), |p| p.allowance(b.ground_work))?
            };
            receipt.stats.work_cap = work_cap;
            ensure!(receipt.stats.work < work_cap, "paved source roster work limit");
            let linear = queries == 1 || (queries <= 8 && ground.vertices.len() / 3 > 16384);
            let index = index::Index::prepare_for_queries(ground, &mut receipt.stats.work, work_cap, cancel,linear)?;
            receipt.stats.index_bytes = index.bytes();
            let mut nearby = Vec::new();
            for tile in &self.tiles {
                for (order, &name) in AREAS.iter().enumerate() {
                    let Some((color, family)) = kind(name) else {
                        continue;
                    };
                    if !selected(name,captured,ordered) {
                        continue;
                    }
                    let polys = tile.metadata.areas.get(name).map_or(&[][..], Vec::as_slice);
                    for (i, p) in polys.iter().enumerate() {
                        ensure!(!cancel(), "paved cancelled");
                        receipt.stats.polygons += 1;
                        ensure!(
                            p.iter().map(Vec::len).sum::<usize>() <= 8192,
                            "paved polygon corners"
                        );
                        ensure!(receipt.stats.polygons <= 4096, "paved polygon limit");
                        let mut bounds = [
                            f64::INFINITY,
                            f64::INFINITY,
                            f64::NEG_INFINITY,
                            f64::NEG_INFINITY,
                        ];
                        for q in p.iter().flatten() {
                            ensure!(q.iter().all(|v| v.is_finite()), "paved source point");
                            bounds = [
                                bounds[0].min(q[0]),
                                bounds[1].min(q[1]),
                                bounds[2].max(q[0]),
                                bounds[3].max(q[1]),
                            ];
                        }
                        let wide = !index.query_bounded(
                            bounds, &mut nearby, &mut receipt.stats.work, cancel,
                        )?;
                        let (mut authored, scans) = physics::coverage(
                            std::iter::once(p),
                            &[],
                            Some(cancel),
                            work_cap.checked_sub(receipt.stats.work).context("paved query work")?,
                            Some(bounds),
                        )?;
                        receipt.stats.work += scans;
                        let mut candidates = Vec::new();
                        if wide {
                            // A concave square can span the whole tile. Reject
                            // only faces that cannot survive the Source mask,
                            // before occupying a bounded candidate slot.
                            nearby.clear();
                            for (id, face) in ground.vertices.as_chunks::<3>().0.iter().enumerate() {
                                ensure!(!cancel(), "paved cancelled");
                                let xy = face.map(|v| [f64::from(v.position[0]), -f64::from(v.position[2])]);
                                if authored.intersects_ground_face(xy)? {
                                    ensure!(nearby.len() < FACES, "paved candidate limit");
                                    nearby.try_reserve(1)?;
                                    nearby.push(id as u32);
                                }
                            }
                            ensure!(receipt.stats.work + authored.work() < work_cap, "paved query work limit");

                        }
                        receipt.stats.candidates += nearby.len();
                        for &id in &nearby {
                            let tri: &[crate::Vertex; 3] = ground.vertices
                                [id as usize * 3..id as usize * 3 + 3]
                                .try_into()
                                .expect("validated ground index");
                            let t = tri.map(|v| {
                                [
                                    f64::from(v.position[0]),
                                    -f64::from(v.position[2]),
                                    f64::from(v.position[1]),
                                ]
                            });
                            physics::push(&mut candidates, t)?;
                        }
                        let mut input = Vec::new();
                        let mut emit = |t| {
                            ensure!(input.len() < FACES, "paved intersection triangles");
                            physics::push(&mut input, t)
                        };
                        // A dense square can fill the intersection budget with
                        // internal ear diagonals even when its AABB still fits
                        // the query buffer. Use the same perimeter and hole
                        // planes as an overflowing AABB before fragmentation.
                        if wide || candidates.len() > 8192 {
                            authored.intersect_paved(&candidates, cancel, &mut emit)?;
                        } else {
                            authored.intersect_source_cancellable(&candidates, Some(cancel), &mut emit)?;
                        }
                        receipt.stats.work = receipt
                            .stats
                            .work
                            .checked_add(authored.work())
                            .context("paved ground work overflow")?;
                        ensure!(receipt.stats.work < work_cap, "paved ground work limit");
                        drop(authored);
                        drop(candidates);
                        let mut bounds = [
                            f64::INFINITY,
                            f64::INFINITY,
                            f64::NEG_INFINITY,
                            f64::NEG_INFINITY,
                        ];
                        for p in input.iter().flatten() {
                            bounds = [
                                bounds[0].min(p[0]),
                                bounds[1].min(p[1]),
                                bounds[2].max(p[0]),
                                bounds[3].max(p[1]),
                            ];
                        }
                        if input.is_empty() {
                            continue;
                        }
                        // Same-family overlaps are emitted once, in source polygon order. Higher
                        // Source areas and actual roads win; bridge shadow footprints never erase earth.
                        let later =
                            polys[i + 1..]
                                .iter()
                                .chain(AREAS[order + 1..].iter().flat_map(|k| {
                                    tile.metadata.areas.get(*k).into_iter().flatten()
                                }))
                                .chain(ROADS.iter().flat_map(|k| {
                                    tile.metadata.roads.get(*k).into_iter().flatten()
                                }));
                        let (mut mask, scans) = physics::coverage(
                            later,
                            &[],
                            Some(cancel),
                            work_cap.checked_sub(receipt.stats.work).context("paved mask work")?,
                            Some(bounds),
                        )?;
                        receipt.stats.work += scans;
                        let first = output.vertices.len();
                        mask.clip_source_cancellable(&input, Some(cancel), |t| {
                            ensure!(
                                output.vertices.len() + 3
                                    <= OUTPUT / std::mem::size_of::<crate::Vertex>(),
                                "paved output limit"
                            );
                            area_triangle(&mut output, t, color)
                        })?;
                        receipt.stats.work = receipt
                            .stats
                            .work
                            .checked_add(mask.work())
                            .context("paved work overflow")?;
                        ensure!(receipt.stats.work <= work_cap, "paved aggregate work limit");
                        if output.vertices.len() > first {
                            output.materials.try_reserve(1)?;
                            output.materials.push(crate::MaterialRange {
                                vertices: first..output.vertices.len(),
                                family,
                            });
                        }
                    }
                }
            }
            ensure!(!cancel(), "paved cancelled");
            receipt.stats.scratch_bound = SCRATCH;
            receipt.stats.triangles = output.vertices.len() / 3;
            if !output.vertices.is_empty() {
                output.double_sided.try_reserve_exact(1)?;
                output.double_sided.push(0..output.vertices.len());
            }
            crate::render_roles::mark(&mut output, crate::render_roles::Role::GroundOverlay)?;
            receipt.stats.bytes = crate::pavement_laying::mesh_bytes(&output);
            ensure!(receipt.stats.bytes <= OUTPUT, "paved retained output limit");
            Ok(output)
        })();
        match result {
            Ok(mesh) => {
                receipt.stats.combined_clip_work =
                    parent_work.and_then(|w| w.checked_add(receipt.stats.work));
                (mesh, receipt)
            }
            Err(e) => {
                receipt.error = Some(if cancel() {
                    Error::Cancelled
                } else if budget.is_none() {
                    Error::Unbudgeted
                } else if !phase_admitted {
                    Error::Limit
                } else {
                    Error::Preparation
                });
                #[cfg(test)]
                eprintln!("optional Source paved areas refused: {e:#}");
                let _ = e;
                (Mesh::default(), receipt)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::bridge_source_tests::{Files, ready};
    use super::*;
    use crate::{AssetSource, tile_job::TileBytes};
    #[test]
    #[cfg(not(target_arch="wasm32"))]
    fn actual_central_squares_keep_full_high_ground_and_paving() -> Result<()> {
        let files=Files(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        let mut complete = 0;
        for explicit in [false,true] {
        for (id,original) in [(crate::streaming::TileId(60,59),17424),(crate::streaming::TileId(60,63),21614)] {
            let mut input=ready(TileBytes::fetch(&files,&index,id))?
                .with_source_ground().with_static_tram_request(crate::static_tram::Request::Requested)
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49);
            if explicit {
                input=input.with_ground_spacing(crate::ground_quality::Spacing{fine:2.,flat:8.})?;
            }
            let prepared=input.build_with_sources_and_coverage_and_bins(index.clone(),Some(sources.clone()),&[],None,||false)?;
            let paved=prepared.world.paved.as_ref().context("actual High paved receipt")?;
            eprintln!("{id:?} error={:?} stats={:?}",paved.error,paved.stats);
            if !explicit { assert_eq!(paved.stats.source_triangles,original); }
            if paved.error.is_none() && !paved.source_absent && paved.stats.triangles>0 {
                ensure!(paved.stats.work<=paved.stats.work_cap && paved.stats.bytes<=OUTPUT, "paving limits");
                complete += 1;
            }
        }
        }
        assert_eq!(complete,4);
        Ok(())
    }
    #[test]
    #[cfg(not(target_arch="wasm32"))]
    fn actual_fine_55_58_paved_preparation_keeps_original_limits()->Result<()>{
        let files=Files(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        let prepared=ready(TileBytes::fetch(&files,&index,crate::streaming::TileId(55,58)))?
            .with_source_ground().with_static_tram_request(crate::static_tram::Request::Requested)
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_spacing(crate::ground_quality::Spacing{fine:2.,flat:8.})?
            .build_r1(index,Some(sources),None,||false)?;
        let paved=prepared.world.paved.as_ref().context("actual fine paved receipt")?;
        ensure!(paved.error.is_none(),"actual55_58 fine paving: {paved:?}");
        ensure!(!paved.source_absent&&paved.stats.polygons>0&&paved.stats.triangles>0,"actual authored paved output missing");
        ensure!(paved.stats.work<=WORK&&paved.stats.combined_clip_work.is_some_and(|w|w<=100_000_000),"original paved work guards {paved:?}");
        eprintln!("55_58 {paved:?}");
        // Captured from the accepted pre-change production World Rlib. Every
        // existing physical f64 word/index and non-paving render word stays
        // identical while the formerly refused authored paving becomes real.
        check_geometry(&prepared,[217,181,137,48,71,89,221,209,119,71,137,150,154,253,106,187,42,255,58,75,76,229,48,144,150,61,213,52,5,105,191,198],[92,152,190,210,37,98,138,2,209,184,35,203,211,160,174,57,19,155,95,216,42,249,8,176,171,160,24,154,160,122,59,152])
    }

    #[cfg(not(target_arch="wasm32"))]
    fn check_geometry(prepared:&crate::tile_job::PreparedTile, solid:[u8;32], picture:[u8;32])->Result<()> {
        let ir=prepared.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("actual physical IR")?;
        let mut physical=Vec::new();for l in ir.layers(){
            physical.extend_from_slice(format!("{:?}{:?}{:?}{:?}",l.kind(),l.provenance(),l.role(),l.level()).as_bytes());
            for x in l.origin(){physical.extend_from_slice(&x.to_bits().to_le_bytes());}
            for p in l.positions(){for x in p{physical.extend_from_slice(&x.to_bits().to_le_bytes());}}
            for t in l.triangles(){for i in t{physical.extend_from_slice(&i.to_le_bytes());}}
        }
        assert_eq!(crate::asset_hash::sha256(&physical),solid);
        let mut render=Vec::new();for c in prepared.chunks.iter().filter(|c|!matches!(c.material,crate::MaterialFamily::AreaAsphalt|crate::MaterialFamily::AreaSetts)){
            render.extend_from_slice(format!("{:?}{:?}{:?}{}",c.role,c.material,c.visibility,c.double_sided).as_bytes());
            for v in &c.vertices{for x in v.position.into_iter().chain(v.normal).chain(v.color).chain(v.uv){render.extend_from_slice(&x.to_bits().to_le_bytes());}}
            for i in &c.indices{render.extend_from_slice(&i.to_le_bytes());}
        }
        assert_eq!(crate::asset_hash::sha256(&render),picture);
        Ok(())
    }

    #[cfg(not(target_arch="wasm32"))]
    #[test]
    fn separate_capture_keeps_native_and_per_pass_limits() -> Result<()> {
        use crate::ground_work::Profile::{NativeFullCityCache49 as Native,Shared};
        let p = Parent { clip:132_367_225, mask:60_000_000, physical:61_000_000, metadata:1_000_000 };
        assert_eq!(p.allowance(Shared)?, 0);
        assert_eq!(p.allowance(Native)?, WORK);
        assert_eq!(Parent{physical:0,..p}.allowance(Native)?, DETAIL_WORK);
        assert_eq!(Parent{clip:199_500_000,physical:0,..p}.allowance(Native)?, 0);
        assert_eq!(Parent{clip:160_000_000,..p}.allowance(Native)?, 1_000_000);
        assert_eq!(Parent{metadata:66_632_775,..p}.allowance(Native)?, 1_000_000);
        assert!(Parent{physical:100_000_001,..p}.allowance(Native).is_err());
        assert!(Parent{clip:0,..p}.allowance(Native).is_err());
        assert!(Parent{metadata:u64::MAX,..p}.allowance(Native).is_err());
        Ok(())
    }

    #[cfg(not(target_arch="wasm32"))]
    #[test]
    fn actual_custom_55_54_pays_both_passes_and_publishes_paving() -> Result<()> {
        use crate::{ground_work::Profile, tile_job::physics_budget::WorkerBudget};
        let files=Files(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        let catalogue=Arc::new(crate::native_bins::Catalogue::decode(index.clone(),
            &ready(files.read("street-furniture.json"))?,&ready(files.read("lamps.bin.gz"))?)?);
        let mut bytes=ready(TileBytes::fetch(&files,&index,crate::streaming::TileId(55,54)))?
            .with_source_ground().with_ground_work(Profile::NativeFullCityCache49)
            .with_worker_budget(WorkerBudget::generated_within(256_826_749)?).with_roof_clutter(false)
            .with_standing_request(crate::standing_trees::Request::Requested)
            .with_static_tram_request(crate::static_tram::Request::Requested)
            .with_land_use_request(crate::land_use::Request::Requested)
            .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
            .with_ground_relief_request(crate::ground_relief::Request::Requested)
            .with_ground_spacing(crate::ground_quality::Spacing{fine:4.,flat:8.})?;
        ready(bytes.fetch_shell(&files,&index,crate::building_shell::Request::Requested));
        ready(bytes.fetch_ground_relief(&files,&index));
        ready(bytes.fetch_traffic_signs(&files,&index,&sources,Default::default(),&||false))?;
        let prepared=bytes.build_r1(index,Some(sources),Some(catalogue),||false)?;
        let paved=prepared.world.paved.context("missing paving receipt")?;
        eprintln!("55_54 {paved:?}");
        assert!(paved.error.is_none() && paved.stats.triangles>0 && paved.stats.bytes<=OUTPUT);
        assert!(paved.stats.work<=paved.stats.work_cap && paved.stats.work_cap<=WORK);
        assert!(paved.stats.combined_clip_work.unwrap()+prepared.world.render_ground_metadata_work()
            <=Profile::NativeFullCityCache49.limit());
        let land=prepared.land_use.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("missing land use")?;
        assert!(land.stats.prior_work>=paved.stats.combined_clip_work.unwrap());
        // Before separate-pass accounting this same asset set only returned
        // geometry under Generated, with an explicit optional paving error.
        check_geometry(&prepared,[55,142,147,26,1,30,87,118,165,224,84,189,217,117,119,127,179,234,81,172,18,28,50,34,251,146,37,64,5,181,216,34],[98,75,147,27,154,215,156,191,232,55,121,229,255,127,16,253,32,77,133,121,168,42,225,151,116,84,194,22,50,113,245,5])
    }
    #[test]
    #[cfg(not(target_arch="wasm32"))]
    fn actual_empty_source_roster_keeps_validation_and_present_area_limits()->Result<()>{
        let data=std::env::var_os("SOP_REAL_DATA").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index=MapIndex::decode(&std::fs::read(data.join("index.json"))?)?;
        let mut tile=TileMetadata::decode(&std::fs::read(data.join("tiles/52_66.json"))?,&index,52,66)?;
        assert_eq!(tile.areas.get("parking").unwrap().len(),5);
        let mut work=0;assert!(!has_source([&tile],true,&mut work)?);assert!(work>0);
        let mut stats=Stats{work,..Default::default()};
        let mut ground=Mesh::default();ground.triangle([[0.,0.,0.],[1.,0.,0.],[0.,0.,1.]],[1.;3]);
        let words=|m:&Mesh|m.vertices.iter().flat_map(|v|v.position.into_iter().chain(v.normal).chain(v.color).chain(v.uv)).map(f32::to_bits).collect::<Vec<_>>();
        let original=words(&ground);
        let profile=crate::ground_work::Profile::NativeFullCityCache49;
        validate_absence(&ground,Some(108_318_832),profile.limit(),&mut stats,&||false)?;
        assert_eq!(stats.work,work+24);assert_eq!(original,words(&ground));
        assert!(has_source([&tile],false,&mut 0)?,"parking remains eligible on the original noncaptured path");
        tile.areas.entry("square_setts".into()).or_default().push(vec![vec![[0.,0.],[1.,0.],[0.,1.]]]);
        assert!(has_source([&tile],true,&mut 0)?,"real eligible Source input must never take absence path");
        assert_eq!(remaining_work(Some(108_318_832)),0);assert_eq!(remaining_work(Some(99_000_000)),1_000_000);assert_eq!(remaining_work(None),WORK);
        assert!(validate_absence(&ground,Some(108_318_832),profile.limit(),&mut Stats::default(),&||true).is_err());
        ground.vertices[0].position[0]=f32::NAN;
        assert!(validate_absence(&ground,None,profile.limit(),&mut Stats::default(),&||false).is_err());
        ground.vertices[0].position[0]=0.;ground.vertices.pop();
        assert!(validate_absence(&ground,None,profile.limit(),&mut Stats::default(),&||false).is_err());
        assert!(validate_absence(&Mesh::default(),Some(profile.limit()+1),profile.limit(),&mut Stats::default(),&||false).is_err());
        let mut exhausted=WORK;assert!(has_source([&tile],true,&mut exhausted).is_err());
        Ok(())
    }
    #[test]
    fn actual_area_refusal_keeps_world_and_ground_owned() -> Result<()> {
        let files = Files(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/data/ujezd_now"),
        );
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let p = ready(TileBytes::fetch(
            &files,
            &index,
            crate::streaming::TileId(2, 1),
        ))?
        .build(index)?;
        let mut ground = Mesh::default();
        for c in p
            .chunks
            .iter()
            .filter(|c| c.role == crate::render_roles::Role::GroundBase)
        {
            for &i in &c.indices {
                ground.vertices.push(c.vertices[i as usize]);
            }
        }
        let before = crate::asset_hash::sha256(bytemuck::cast_slice(&ground.vertices));
        let cells = p.world.cells.clone();
        for (budget, cancelled) in [
            (None, false),
            (
                Some(Ok(PreparationBudget {
                    actual_phases:false,
                    ground_work:Default::default(),
                    phase_limit:384*1024*1024,
                    external_bytes: 0,
                    phase_base: 384 * 1024 * 1024,
                })),
                false,
            ),
            (
                Some(Ok(PreparationBudget {
                    actual_phases:false,
                    ground_work:Default::default(),
                    phase_limit:384*1024*1024,
                    external_bytes: 0,
                    phase_base: 0,
                })),
                true,
            ),
        ] {
            let (out, r) = p
                .world
                .paved_areas(budget, 0, false, &ground, None, &|| cancelled);
            assert!(r.error.is_some() && out.vertices.is_empty());
            assert_eq!(
                before,
                crate::asset_hash::sha256(bytemuck::cast_slice(&ground.vertices))
            );
            assert_eq!(cells, p.world.cells);
        }
        Ok(())
    }
}
