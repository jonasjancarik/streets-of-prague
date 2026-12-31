//! Bounded Stage 2 CPU world: immutable terrain, source polygons and a 0.5m collision raster.
mod landmark_cut;
pub mod roof_projection;
pub mod weather_projection;
mod bridge_opening;
use crate::{HeightGrid, MapIndex, Mesh, TileMetadata};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::sync::Arc;
fn point(p: [f64; 2], h: f64) -> [f32; 3] {
    sop_core::render_position(p[0], p[1], h)
}
pub(crate) mod physics;
mod tunnels;
mod wall_separation;
pub mod paved;
mod tram_source;
#[cfg(test)]
#[path = "bounded/bridge_source_tests.rs"]
mod bridge_source_tests;
pub(crate) use physics::IprSpan;
pub type Polygon = Vec<Vec<[f64; 2]>>;
/// Cold f64 bridge faces with their actual declared source level. Returning an
/// error cancels/refuses the preparation; this callback is not a ready receipt.
pub type BridgeSource<'a> = dyn FnMut(i32, crate::bridges::Part, [[f64; 3]; 3]) -> Result<()> + 'a;
#[derive(Debug, Deserialize)]
pub struct Building {
    #[serde(default)]
    pub id:String,
    #[serde(default)]
    pub kind:String,
    #[serde(default)]
    pub name:Option<String>,
    #[serde(default)]
    pub h:Option<f64>,
    #[serde(default)]
    pub roof:Option<String>,
    #[serde(default)]
    pub cover:Option<String>,
    #[serde(default)]
    pub church:bool,
    pub rings: Polygon,
    #[serde(default)]
    pub part: bool,
    #[serde(default)]
    pub own:bool,
    #[serde(default,rename="noIpr")]
    pub no_ipr:bool,
    #[serde(default)]
    pub minh: f64,
    pub shelter:Option<u8>,
    #[serde(skip)]
    pub canopy_base:Option<[f64;2]>,
}
#[derive(Debug, Deserialize)]
pub struct Structure {
    #[serde(default)]
    pub roads:bool,
    pub level: i32,
    pub kind: crate::levels::Kind,
    pub polys: Vec<Polygon>,
    #[serde(default)]
    pub ramps: Vec<crate::levels::Ramp>,
    #[serde(default, rename = "deckSurface")]
    pub deck_surface: Option<crate::bridges::DeckSurface>,
}
#[derive(Debug, Deserialize)]
pub struct Barrier {
    #[serde(default)]
    pub level:Option<i32>,
    #[serde(default)]
    pub s: Option<f64>,
    pub pts: Vec<[f64; 2]>,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub h: Option<f64>,
    #[serde(default)]
    pub look: Option<f64>,
}
pub struct Tile {
    pub metadata: TileMetadata,
    pub grid: HeightGrid,
}
#[derive(Default)]
pub struct TileSurfaces {
    /// Effective only in a private support build with no renderer or collector.
    pub placement_queries: bool,
    pub survey: Option<crate::road_surfaces::Prepared<'static>>,
    pub source_metadata_digest:[u8;32],
    pub original_ipr_digest:Option<[u8;32]>,
    pub source_shelters_expected:bool,
    pub ground_spacing:Option<crate::ground_quality::Spacing>,
    /// Request policy for every receiver in the consumer's cohort, including
    /// tiles with no local rail geometry. Ordinary Source ground stays lean.
    pub render_ground_witness:bool,
    pub section_fences:bool,
    pub roof_clutter:Option<bool>,
    pub marking_sources:Option<Arc<crate::tile_sources::TileSources>>,
    pub land_use_request:crate::land_use::Request,
    pub landmarks:crate::landmarks::Outcome,
    pub shelter_rows:Vec<u32>,
    pub furniture_sites:Option<crate::native_bins::sites::Sites>,
    pub osm_excluded_rows:Vec<u32>,
    pub passages:crate::passages::State,
    pub ipr_source:Option<Arc<Vec<u8>>>,
    pub pavement_budget:Option<Result<crate::pavement_laying::PreparationBudget,crate::pavement_laying::Error>>,
    pub tin: Option<crate::tin::Tin>,
    pub levels: Vec<crate::levels::Level>,
    pub roofs: Option<crate::roof_surface::RoofSurface>,
}
pub struct World {
    pub osm_buildings:Option<Arc<crate::osm_buildings::Prepared>>,
    source_landmarks_expected:Option<usize>,
    pub(crate) planned_furniture:Vec<crate::furniture_placement::Spot>,
    source_osm_expected:bool,
    source_shelters_expected:bool,
    pub traffic_signs:std::sync::OnceLock<Arc<crate::traffic_signs::Prepared>>,
    pub traffic_signs_requested:bool,
    pub traffic_signs_error:std::sync::OnceLock<String>,
    source_metadata_digest:[u8;32],
    source_ipr_digest:Option<[u8;32]>,
    pub render_spacing:Option<crate::ground_quality::Spacing>,
    pub render_roof_clutter:bool,
    pub sheds:crate::sheds::Stats,
    pub villa_fences:Vec<crate::villa_fences::Piece>,
    pub utility:crate::utility_covers::Stats,
    pub sports:crate::sports_ground::Stats,
    pub road_markings:crate::road_markings::Stats,
    pub road_paint:crate::road_markings::RoadStats,
    pub built_up:Vec<crate::built_up::Receipt>,
    pub landmarks:crate::landmarks::Outcome,
    pub shelters:Option<Box<crate::stop_shelters::Prepared>>,
    /// Actual shared f64 ground/render producer; independent of IR emission.
    pub source_ground:bool,
    physical_wall_cuts:crate::terrain_cut::BaseCuts,
    wall_cuts:crate::terrain_cut::BaseCuts,
    render_ground:Option<crate::physics_source::render_ground::Witness>,
    pub(crate) render_bore:crate::tunnel_earth::Witness,
    pub passages:crate::passages::State,
    pub index: Arc<MapIndex>,
    pub standing_request:crate::standing_trees::Request,
    pub land_use_request:crate::land_use::Request,
    pub fence_sections:std::sync::OnceLock<Arc<crate::mapped_fences::Standing>>,
    pub mapped_fences_request:crate::mapped_fences::Request,
    pub static_tram_request:crate::static_tram::Request,
    pub standing:Option<crate::standing_trees::Prepared>,
    pub standing_error:Option<String>,
    lane_cells: Option<crate::static_tram::LaneCells>,
    pub tiles: Vec<Tile>,
    pub mesh: Mesh,
    pub terrain_triangles: usize,
    pub building_triangles: usize,
    pub surface_triangles: usize,
    pub pavement:Option<crate::pavement_laying::Receipt>,
    pub paved:Option<paved::Receipt>,
    pub step_triangles: usize,
    pub structure_triangles: usize,
    pub bounds: [f64; 4],
    cells: Vec<u8>,
    // Source worker grid before panel contacts and model substitution.
    // Only tiles where the two masks may differ need a separate bitset.
    placement: Vec<u64>,
    wall_and_rail_bytes: usize,
    fence_only:Vec<u64>,
    isolated:crate::tile_grid::reach::Islands,
    base_grid_digest:[u8;32],
    width: usize,
    height: usize,
    perimeter: bool,
    terrain_samplers: Vec<crate::terrain::Sampler>,
    pub(crate) tin: Option<crate::tin::Tin>,
    pub(crate) levels: Vec<crate::levels::Level>,
    pub(crate) landings: Vec<crate::path_bridges::Landing>,
    pub(crate) tram_parts:crate::tram_parts::Parts,
    pub(crate) deck_ends:Vec<crate::bridge_ends::Ends>,
    pub(crate) landing_rails:Vec<[[f64;3];2]>,
    grades: crate::levels::Grades,
    underpass: Option<Box<crate::bridge_walk::Fit>>,
    road_profile: Option<crate::road_height::Prepared>,
    survey: Option<crate::road_surfaces::Prepared<'static>>,
    roofs: crate::roof_surface::RoofSurface,
    water: Vec<crate::water_surface::WaterSurface>,
    carriageway: Option<crate::carriageway::Mask>,
    carriageway_error: Option<String>,
    kerbs: Option<Arc<crate::kerb_height::Raster>>,
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) gutter_edges:Vec<u8>,
}
pub fn in_ring(ring: &[[f64; 2]], x: f64, y: f64) -> bool {
    if ring.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let [a, b] = ring[i];
        let [c, d] = ring[j];
        if (b > y) != (d > y) && x < (c - a) * (y - b) / (d - b) + a {
            inside = !inside;
        }
        j = i;
    }
    inside
}
pub fn in_polygon(p: &Polygon, x: f64, y: f64) -> bool {
    p.first().is_some_and(|r| in_ring(r, x, y)) && !p.iter().skip(1).any(|r| in_ring(r, x, y))
}
impl World {
    // ground.ts finish cuts the displayed pavement at terrace outlines even
    // when the underlying TIN spans the drop. Keep the requested page key
    // and the independent R1 capture unchanged at default detail.
    fn display_spacing(&self) -> Option<crate::ground_quality::Spacing> {
        self.render_spacing.or_else(|| {
            (self.source_ground && self.tin.is_some() && self.tiles.len() == 1
                && self.tiles[0].metadata.terraces.as_ref().is_some_and(|sides|
                    sides.iter().any(|side| side.label != 1 && !side.polys.is_empty())))
                .then(crate::ground_quality::Spacing::default)
        })
    }

    pub fn new(
        index: MapIndex,
        tiles: Vec<Tile>,
        mesh: Mesh,
        terrain_triangles: usize,
        building_triangles: usize,
    ) -> Result<Self> {
        ensure!(!tiles.is_empty(), "no tiles loaded");
        // Ground-level MVP only: keep away from the river and Petřín's stepped terraces.
        let bounds = [
            (-index.origin[0]).max(-355.),
            (-index.origin[1]).max(-525.),
            (index.size[0] - index.origin[0]).min(135.),
            (index.size[1] - index.origin[1]).min(440.),
        ];
        Self::build(
            Arc::new(index),
            tiles,
            mesh,
            (terrain_triangles, building_triangles),
            bounds,
            true,
            TileSurfaces::default(),
            None,
            None,
            None,
            None,
            &[],
        )
    }
    /// Build one collision/render tile away from the frame thread. Streamed tiles
    /// have no artificial play-area panels or solid half-metre seams.
    /// `mesh` contains buildings only; terrain is built from the supplied data.
    pub fn streamed_tile(
        index: Arc<MapIndex>,
        tile: Tile,
        mesh: Mesh,
        terrain_triangles: usize,
        building_triangles: usize,
    ) -> Result<Self> {
        Self::streamed_tile_with_tin(
            index,
            tile,
            mesh,
            terrain_triangles,
            building_triangles,
            None,
        )
    }
    pub fn streamed_tile_with_tin(
        index: Arc<MapIndex>,
        tile: Tile,
        mesh: Mesh,
        terrain_triangles: usize,
        building_triangles: usize,
        tin: Option<crate::tin::Tin>,
    ) -> Result<Self> {
        Self::streamed_tile_with_surfaces(
            index,
            tile,
            mesh,
            terrain_triangles,
            building_triangles,
            TileSurfaces {
                tin,
                levels: Vec::new(),
                roofs: None,
                pavement_budget:None,
                ..Default::default()
            },
        )
    }
    pub fn streamed_tile_with_surfaces(
        index: Arc<MapIndex>,
        tile: Tile,
        mesh: Mesh,
        terrain_triangles: usize,
        building_triangles: usize,
        surfaces: TileSurfaces,
    ) -> Result<Self> {
        let bounds = tile.metadata.r#box;
        ensure!(
            terrain_triangles == 0,
            "streamed terrain must be built separately from buildings"
        );
        Self::build(
            index,
            vec![tile],
            mesh,
            (terrain_triangles, building_triangles),
            bounds,
            false,
            surfaces,
            None,
            None,
            None,
            None,
            &[],
        )
    }
    /// Render append location for an optional native Source facade shell.
    /// This does not capture physical faces or reconstruct them from Mesh.
    pub(crate) fn streamed_tile_with_shell_span(index:Arc<MapIndex>,tile:Tile,mesh:Mesh,buildings:usize,surfaces:TileSurfaces)->Result<(Self,usize)>{
        let bounds=tile.metadata.r#box;let mut span=None;
        let world=Self::build(index,vec![tile],mesh,(0,buildings),bounds,false,surfaces,None,Some(&mut span),None,None,&[])?;
        Ok((world,span.context("shell actual IPR append location missing")?))
    }
    /// Opt-in R1 build: source f64 collider faces beside coherent kerb support.
    /// The returned World.mesh is remaining structural/IPR scratch, NOT the
    /// complete display world. The sole TileJob consumer must finish RenderParts
    /// with that scratch (after the authenticated IPR splice) into one ChunkArc.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn streamed_tile_with_capture(
        index: Arc<MapIndex>,
        tile: Tile,
        mesh: Mesh,
        building_triangles: usize,
        surfaces: TileSurfaces,
        capture: &mut crate::physics_source::Collector<'_>,
        passage_coverage:&[crate::native_wires::Coverage],
    ) -> Result<(Self, IprSpan, physics::RenderParts)> {
        let bounds = tile.metadata.r#box;
        let pristine = IprSpan::pristine(&mesh)?;
        let mut span = None;
        let mut render = physics::RenderParts::default();
        let world = Self::build(
            index,
            vec![tile],
            mesh,
            (0, building_triangles),
            bounds,
            false,
            surfaces,
            Some(capture),
            Some(&mut span),
            Some(&mut render),
            None,
            passage_coverage,
        )?;
        Ok((world, pristine.at(span.context("captured IPR append span missing")?), render))
    }
    /// Same Source ground/render producer without allocating an IR Collector.
    /// Called only after actual input and phase admission by the tile worker.
    #[allow(clippy::too_many_arguments,reason="Same Source producer with explicit CPU-support versus render publication purpose")]
    pub(crate) fn streamed_tile_with_source_ground(
        index:Arc<MapIndex>,tile:Tile,mesh:Mesh,buildings:usize,surfaces:TileSurfaces,cancelled:&dyn Fn()->bool,passage_coverage:&[crate::native_wires::Coverage],support_only:bool,
    )->Result<(Self,usize,physics::RenderParts)>{
        let bounds=tile.metadata.r#box;let mut span=None;let mut render=if support_only{physics::RenderParts::support_only()}else{physics::RenderParts::default()};
        let world=Self::build(index,vec![tile],mesh,(0,buildings),bounds,false,surfaces,None,Some(&mut span),Some(&mut render),Some(cancelled),passage_coverage)?;
        Ok((world,span.context("Source ground actual IPR append location missing")?,render))
    }
    // Keep source owners explicit at the one cold builder boundary.
    #[allow(clippy::too_many_arguments)]
    fn build(
        index: Arc<MapIndex>,
        mut tiles: Vec<Tile>,
        mesh: Mesh,
        counts: (usize, usize),
        bounds: [f64; 4],
        perimeter: bool,
        surfaces: TileSurfaces,
        mut capture: Option<&mut crate::physics_source::Collector<'_>>,
        ipr_span: Option<&mut Option<usize>>,
        mut render_parts: Option<&mut physics::RenderParts>,
        ground_cancel:Option<&dyn Fn()->bool>,
        passage_coverage:&[crate::native_wires::Coverage],
    ) -> Result<Self> {
        let captured = capture.is_some();
        let placement_queries = surfaces.placement_queries && !captured
            && render_parts.as_ref().is_some_and(|p| p.is_support_only());
        let source_ground=captured||ground_cancel.is_some();
        let markings_requested=surfaces.land_use_request==crate::land_use::Request::Requested;let marking_sources=surfaces.marking_sources;
        let source_cancel=ground_cancel.or_else(||capture.as_deref().and_then(crate::physics_source::Collector::cancellation));
        ensure!(
            bounds.iter().all(|v| v.is_finite()) && bounds[2] > bounds[0] && bounds[3] > bounds[1],
            "invalid collision bounds"
        );
        let width = ((bounds[2] - bounds[0]) * 2.).ceil() as usize;
        let height = ((bounds[3] - bounds[1]) * 2.).ceil() as usize;
        ensure!(
            width
                .checked_mul(height)
                .is_some_and(|n| n <= 16 * 1024 * 1024),
            "collision tile exceeds cell budget"
        );
        let terrain_samplers = if perimeter {
            Vec::new()
        } else {
            tiles
                .iter()
                .map(|t| {
                    crate::terrain::Sampler::new(
                        &t.grid,
                        t.metadata.terraces.as_deref().unwrap_or_default(),
                        &t.metadata.step_lines,
                        index.reference(),
                        index.terrain.unit,
                    )
                })
                .collect::<Result<Vec<_>>>()?
        };
        // The lattice fallback retains its original terrace index. Fitted banks
        // supply additional wall boundaries to the geometry and collision stages.
        let fit=surfaces.tin.as_ref().and_then(|t|t.fit.as_deref());
        if let Some(bank)=fit.and_then(|f|f.terrace()){
            tiles[0].metadata.terraces.get_or_insert_default().push(crate::terrain::Terrace{label:bank.label,h:bank.h,polys:bank.polys.clone()});
        }
        if let Some(fits) = &surfaces.survey {
            ensure!(!perimeter && tiles.len() == 1 && fits.owns_source()
                && fits.reference() == index.reference(), "road survey owner or datum");
        }
        let underpass = if perimeter { None } else {
            crate::bridge_walk::for_tile(&tiles[0].metadata)
                .map_err(|e| anyhow::anyhow!("Source bridge walk: {e:?}"))?
        };
        let grades = crate::levels::Grades::new(if perimeter {
            &[]
        } else {
            &tiles[0].metadata.magistrala
        })?;
        ensure!(
            surfaces.levels.is_empty()
                || surfaces.levels.len() == tiles[0].metadata.structures.len(),
            "level grids disagree with ordered structures"
        );
        let mut numbers = std::collections::BTreeSet::new();
        for s in &tiles[0].metadata.structures {
            ensure!(
                s.level != 0
                    && s.level.unsigned_abs() < sop_core::support::ROOFTOP as u32
                    && numbers.insert(s.level)
                    && ((s.level > 0) == (s.kind == crate::levels::Kind::Bridge)),
                "invalid or duplicate structure level"
            );
        }
        let roofs = if perimeter {
            // The historical bounded baseline interleaves earth and buildings.
            // Streamed builders supply only rendered building faces here.
            crate::roof_surface::RoofSurface::default()
        } else if let Some(roofs) = surfaces.roofs {
            roofs
        } else {
            ensure!(
                mesh.vertices.len() <= crate::MAX_ASSET_BYTES / 12,
                "roof position budget exceeded"
            );
            let positions: Vec<_> = mesh.vertices.iter().map(|v| v.position).collect();
            crate::roof_surface::RoofSurface::new(&positions)?
        };
        let water = tiles
            .iter()
            .map(|t| {
                crate::water_surface::WaterSurface::new(
                    t.metadata.areas.get("water").map_or(&[][..], Vec::as_slice),
                    &t.metadata.weirs,
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let mut gutter_edges=Vec::new();
        let source_kerbs = if source_ground {
            ensure!(
                !perimeter
                    && surfaces.levels.len() == tiles[0].metadata.structures.len()
                    && tiles[0].metadata.structures.iter().filter(|s|s.kind==crate::levels::Kind::Tunnel)
                        .flat_map(|s|s.polys.iter().flatten()).map(Vec::len).sum::<usize>()<=512,
                "R1 source capture declared levels/tunnel polygon bound"
            );
            Some(crate::physics_source::kerbs::Prepared::with_gutter(
                &tiles[0].metadata,fit.map_or(&[],|f|f.footprint.as_slice()),
                || source_cancel.is_some_and(|f|f()),
                (cfg!(not(target_arch="wasm32"))&&markings_requested).then_some(&mut gutter_edges),
            )?)
        } else {
            None
        };
        let pavement_budget=surfaces.pavement_budget;
        let render_profile=pavement_budget.as_ref().and_then(|b|b.as_ref().ok()).map_or(crate::ground_work::Profile::Shared,|b|b.ground_work);
        let mut built_up=Vec::new();built_up.try_reserve_exact(tiles.len())?;
        for tile in &tiles{if let Some(receipt)=crate::built_up::Receipt::prepare(&index,&tile.metadata)?{built_up.push(receipt);}}
        let source_landmarks_expected=marking_sources.as_ref().and_then(|s|s.landmark_entries(crate::streaming::TileId(tiles[0].metadata.i,tiles[0].metadata.j)).ok().map(|rows|rows.filter(|e|e.applies(&tiles[0].metadata)).count()));
        let source_osm_expected=tiles[0].metadata.buildings.iter().enumerate().any(|(i,b)|b.own&&(tiles[0].metadata.ipr.is_none()||b.no_ipr)&&!surfaces.landmarks.excludes_house(i as u32)&&!surfaces.osm_excluded_rows.contains(&(i as u32)));
        let lane_cells = match tiles.as_slice() {
            [tile] => tile.metadata.rails.as_deref().and_then(|rails|
                crate::static_tram::LaneCells::new(tile.metadata.r#box, rails)),
            _ => None,
        };
        let mut world = Self {
            lane_cells,
            osm_buildings:None,
            planned_furniture:Vec::new(),
            source_osm_expected,source_landmarks_expected,source_shelters_expected:surfaces.source_shelters_expected,
            traffic_signs:Default::default(),traffic_signs_requested:false,traffic_signs_error:Default::default(),
            source_metadata_digest:surfaces.source_metadata_digest,
            source_ipr_digest:surfaces.ipr_source.as_ref().map(|b|crate::asset_hash::sha256(b)).or(surfaces.original_ipr_digest),
            render_spacing:surfaces.ground_spacing.map(crate::ground_quality::Spacing::validate).transpose()?,
            render_roof_clutter:surfaces.roof_clutter.unwrap_or(true),
            sheds:Default::default(),
            villa_fences:Vec::new(),
            utility:Default::default(),
            sports:Default::default(),
            road_markings:Default::default(),
            road_paint:Default::default(),
            built_up,
            landmarks:surfaces.landmarks,
            shelters:None,
            source_ground,
            physical_wall_cuts:Default::default(),
            wall_cuts:Default::default(),
            render_ground:None,
            render_bore:Default::default(),
            road_profile: index.road_trial.as_ref().and_then(|trial|{
                let [t]=tiles.as_slice() else{return None};
                trial.profile(crate::streaming::TileId(t.metadata.i,t.metadata.j))
            }),
            index,
            tiles,
            mesh,
            terrain_triangles: counts.0,
            building_triangles: counts.1,
            surface_triangles: 0,
            passages:surfaces.passages,
            pavement:None,
            paved:None,
            step_triangles: 0,
            structure_triangles: 0,
            bounds,
            standing_request:Default::default(),standing:None,standing_error:None,land_use_request:surfaces.land_use_request,mapped_fences_request:Default::default(),fence_sections:Default::default(),static_tram_request:Default::default(),
            cells: vec![0; width * height],
            placement: Vec::new(),
            wall_and_rail_bytes: 0,
            fence_only:Vec::new(),
            isolated:Default::default(),
            base_grid_digest:[0;32],
            width,
            height,
            perimeter,
            terrain_samplers,
            underpass,
            survey: surfaces.survey,
            tin: surfaces.tin,
            levels: surfaces.levels,
            landings: Vec::new(),
            tram_parts:Default::default(),
            deck_ends:Vec::new(),
            landing_rails: Vec::new(),
            grades,
            roofs,
            water,
            carriageway: None,
            carriageway_error: None,
            #[cfg(not(target_arch="wasm32"))]
            gutter_edges,
            kerbs: source_kerbs.as_ref().and_then(|k| k.raster.clone()),
        };
        if !world.perimeter && let Some(tin) = &mut world.tin {
            tin.trim_bridge_crests(&world.tiles[0].metadata, &world.levels, world.index.reference());
        }
        if !world.perimeter && world.underpass.is_none() && !world.tiles[0].metadata.path_bridges.is_empty() {
            world.landings=crate::path_bridges::prepare(&world)?;
        }
        if !world.perimeter{world.tram_parts=crate::tram_parts::prepare(&world)?;world.deck_ends=crate::bridge_ends::prepare(&world)?}
        let mut passage_state=std::mem::take(&mut world.passages);
        passage_state.verify(&world,surfaces.ipr_source.as_deref().map(Vec::as_slice),passage_coverage);world.passages=passage_state;
        ensure!(world.passages.prepared.as_ref().is_none_or(|p|p.edits.iter().all(|e|!world.landmarks.excludes(e.parent))),"whole landmark and passage original-parent ownership overlap");
        if let Some(p)=&world.passages.prepared && surfaces.ipr_source.is_some(){
            let bound=crate::roof_surface::RoofSurface::passage_preparation_bound(p)?;
            let retained=world.retained_bytes()?;
            let captured=capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes);
            // INPUT_BYTES bounds the still-live fetched/decoded caller inputs;
            // retained already includes the old lookup during replacement.
            ensure!(retained.checked_add(captured).and_then(|n|n.checked_add(crate::tile_job::physics_budget::INPUT_BYTES)).and_then(|n|n.checked_add(bound)).is_some_and(|n|n<=crate::tile_job::physics_budget::WORKER_BYTES),"same passage roof worker envelope");
            let raw=surfaces.ipr_source.as_deref().context("passage roof original IPR")?;world.roofs=if world.landmarks.is_empty(){crate::roof_surface::RoofSurface::ipr_passages(raw,p)?}else{crate::roof_surface::RoofSurface::ipr_passages_filtered(raw,p,&world.landmarks.parents())?};
        }
        if source_ground {
            let mut excluded=surfaces.osm_excluded_rows;
            if let Some(sites)=surfaces.furniture_sites{
                world.planned_furniture=sites.plan(&world,marking_sources.as_deref().context("kiosk landmark exclusions")?,&mut excluded)?;
            }
            let budget=pavement_budget.as_ref().map(|b|b.as_ref().map_err(|e|anyhow::anyhow!("OSM actual worker recipe: {e:?}"))).transpose()?;
            let limit=budget.map_or(crate::tile_job::physics_budget::WORKER_BYTES,|b|b.phase_limit);
            let external=budget.map_or(crate::tile_job::physics_budget::INPUT_BYTES,|b|b.external_bytes);
            // TileBytes moves the billed landmark outcome into World. Charge
            // that allocation once, plus the separate decompressed IPR pin,
            // just as StageScope does after the building mesh is detached.
            let external = if render_parts.as_ref().is_some_and(|p| p.is_support_only()) {
                let budget = budget.context("support building worker credit")?;
                let raw_ipr = surfaces.ipr_source.as_ref().map_or(0, |p|
                    p.capacity() + std::mem::size_of::<Vec<u8>>() + 2 * std::mem::size_of::<usize>());
                physics::StageScope::external_inputs(budget.external_bytes, world.landmarks.retained_bytes(), raw_ipr)?
            } else { external };
            let held=crate::streaming::checked_bytes([external,world.retained_bytes()?,capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes)])?;
            let available=limit.checked_sub(held).with_context(||format!("OSM same paid worker remaining: {held} > {limit}, external {external}, landmarks {}", world.landmarks.retained_bytes()))?;
            let mut prepared=crate::osm_buildings::prepare(&world,&excluded,available,&||source_cancel.is_some_and(|c|c()))?;
            prepared.stats.phase_bytes=prepared.stats.phase_bytes.checked_add(held).context("OSM complete worker phase")?;
            let n=prepared.vertices.len();
            let picture=n.checked_mul(std::mem::size_of::<crate::Vertex>()).and_then(|n|n.checked_add(std::mem::size_of::<Mesh>()+std::mem::size_of::<crate::render_roles::Range>())).context("OSM actual picture allocation")?;
            let target=(world.mesh.vertices.len()+n).checked_mul(2*std::mem::size_of::<crate::Vertex>()).context("OSM target append allocation")?;
            ensure!(prepared.retained_bytes().checked_add(picture).and_then(|n|n.checked_add(target)).is_some_and(|b|b<=available),"OSM actual old/new source/render overlap before allocation");
            let mut mesh=Mesh::default();mesh.vertices.try_reserve_exact(n)?;mesh.vertices.extend_from_slice(&prepared.vertices);
            crate::render_roles::mark(&mut mesh,crate::render_roles::Role::OsmBuilding)?;
            physics::append(&mut world.mesh,mesh,captured,render_profile)?;
            world.building_triangles+=prepared.stats.triangles;
            world.osm_buildings=Some(Arc::new(prepared));
            let held=crate::streaming::checked_bytes([external,world.retained_bytes()?,capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes)])?;
            let available=limit.checked_sub(held).context("OSM same worker roof-table remaining")?;
            if n>0{world.roofs=world.roofs.append_osm(world.osm_buildings.as_ref().unwrap(),available)?;}
            let held=crate::streaming::checked_bytes([external,world.retained_bytes()?,capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes)])?;
            let available=limit.checked_sub(held).context("station worker remaining")?;
            #[cfg(not(target_arch="wasm32"))]
            if let Some(station)=crate::stations::prepare(&world,available,source_cancel)? {
                world.building_triangles+=station.vertices.len()/3;
                physics::append(&mut world.mesh,station,captured,render_profile)?;
            }
            let held=crate::streaming::checked_bytes([external,world.retained_bytes()?,capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes)])?;
            let available=limit.checked_sub(held).context("stairwell worker remaining")?;
            if let Some(stairs)=crate::models::station_stairwells::prepare(&world,available,source_cancel)?{
                let n=stairs.frame.vertices.len()+stairs.glass.vertices.len();
                let room=available.checked_sub(n*std::mem::size_of::<crate::Vertex>()+1024).context("station roof overlap")?;
                physics::append(&mut world.mesh,stairs.frame,captured,render_profile)?;
                physics::append(&mut world.mesh,stairs.glass,captured,render_profile)?;
                let pane=world.mesh.render_roles.last().context("missing station glazing")?;
                ensure!(pane.role==crate::render_roles::Role::StationGlass,"station glass range");
                let held=crate::streaming::checked_bytes([external,world.retained_bytes()?,capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes)])?;
                world.roofs=world.roofs.append_vertices(&world.mesh.vertices[pane.vertices.clone()],room.min(limit.checked_sub(held).context("station rooftop budget")?))?;
                world.building_triangles+=n/3;
            }
            if let Some(c)=capture.as_deref_mut(){let held=crate::streaming::checked_bytes([external,world.retained_bytes()?,c.observed_stats().retained_bytes])?;c.source_buildings(&world,surfaces.ipr_source.as_deref().map(Vec::as_slice),world.tiles[0].metadata.ipr.as_ref(),limit.checked_sub(held).context("OSM actual capture worker remaining")?)?;}
        }else if let (Some(c),Some(raw),Some(counts))=(capture.as_deref_mut(),surfaces.ipr_source.as_deref(),world.tiles[0].metadata.ipr.as_ref()){c.pristine_ipr_with_landmarks(raw,counts,world.passages.prepared.as_deref(),Some(&world.landmarks))?;}

        let mut buildings = if perimeter {
            None
        } else {
            Some(std::mem::take(&mut world.mesh))
        };
        // Source onceAPixel gives the opaque stair layers priority over ordinary
        // ground, whose depth prepass sits below its visible surface. Native
        // depth-writing earth/road meshes instead remove their covered surface.
        // Use the final rendered tread AND nose triangles; no flight bounds or
        // collision/support heights are changed. Structural faces enter later.
        let mut stair_coverage = Vec::new();
        if source_ground&&let Some(Ok(budget))=pavement_budget.as_ref()&&budget.actual_phases{
            // Pay the producer's WHOLE32MiB max (including its own mesh-copy
            // scratch), plus old/new growth of the separate4096-face visitor.
            // Both the authentic raw IPR and all already-built Source owners
            // coexist with the Collector during this early phase.
            let scope=physics::StageScope{external:budget.external_bytes,world:world.retained_bytes()?,model_alias:world.landmarks.retained_bytes(),
                raw_ipr:surfaces.ipr_source.as_ref().map_or(0,|p|p.capacity()+std::mem::size_of::<Vec<u8>>()+2*std::mem::size_of::<usize>()),
                buildings:buildings.as_ref().map_or(0,crate::pavement_laying::mesh_bytes),stairs:0,other_meshes:2*4096*72,
                capture:capture.as_deref().map_or(0,|c|c.construction_limit_bytes()),bores:0,limit:budget.phase_limit};
            ensure!(scope.held()?.checked_add(crate::surveyed_stairs::SOURCE_PREPARATION_BYTES).is_some_and(|n|n<=budget.phase_limit),"Source stairs complete early worker overlap before allocation");
        }
        let stairs = if source_ground {
            let prepared = crate::surveyed_stairs::prepare_with_source(
                &world.tiles[0].metadata.flights,
                world.index.reference(),
                |x, y| Ok(world.capture_base_on(x, y, None)),
                |t, n| {
                    ensure!(!source_cancel.is_some_and(|f|f()),"Source stair preparation cancelled");
                    if let Some(c)=capture.as_deref_mut(){c.triangle(
                        crate::physics_source::Kind::SurveyedStair,
                        crate::physics_source::Provenance::SurveyedStair,
                        0,
                        crate::physics_source::Role::Solid,
                        t,
                    )?;}
                    if n == [0., 0., 1.] {
                        ensure!(stair_coverage.len() < 4096, "R1 stair footprint limit");
                        physics::push(&mut stair_coverage, t)?;
                    }
                    Ok(())
                },
            )?;
            if let Some(c)=capture.as_deref_mut(){if world.tiles[0].metadata.flights.is_empty() {
                c.absent(crate::physics_source::Kind::SurveyedStair)?;
            } else {
                c.complete(crate::physics_source::Kind::SurveyedStair)?;
            }}
            prepared
        } else if perimeter {
            crate::surveyed_stairs::Prepared::default()
        } else {
            crate::surveyed_stairs::prepare(
                &world.tiles[0].metadata.flights,
                world.index.reference(),
                |x, y| Ok(world.ground(x, y)),
            )?
        };
        // Source stairGeometry draws inferred flights over the continuous
        // walk surface. Only the surveyed faces above cut the R1 support.
        #[cfg(not(target_arch="wasm32"))]
        let mapped=if source_ground&&!perimeter{
            crate::surveyed_stairs::mapped::prepare(&world,&stairs,source_cancel)?
        }else{crate::surveyed_stairs::Prepared::default()};
        let stair_bytes=stairs.retained_bytes();
        #[cfg(not(target_arch="wasm32"))]
        let stair_bytes=stair_bytes+mapped.retained_bytes();
        let mut stair_ground = if source_ground { None } else { Some(crate::stair_ground::Mask::prepare(&stairs)?) };
        let mut cut_index = if !perimeter && world.tin.is_none() {
            let t = &world.tiles[0].metadata;
            crate::steps::Sides::new(
                t.terraces.as_deref(),
                t.areas.get("water").map_or(&[][..], Vec::as_slice),
            )
            .map(|sides| crate::terrain_cut::Index::new(sides.outlines().map(|(_, p)| p)))
            .transpose()?
        } else {
            None
        };
        let mut physical_only_work = 0;
        let mut captured_ground =
            if let Some(k) = source_kerbs.as_ref() {
                // Default retains its single physical/render traversal. Explicit
                // detail captures the same physical stream first, then drops its
                // cut index. Both modes prepay the identical immutable bounds.
                let budget=pavement_budget.as_ref().context("ground actual worker absent")?.as_ref().map_err(|e|anyhow::anyhow!("ground worker: {e:?}"))?;
                let extra=physics::ground_attribute_bytes()+physics::ground_bounds_bytes();
                if !budget.actual_phases{ensure!(budget.phase_base.checked_add(extra).is_some_and(|n|n<=budget.phase_limit),"ground attributes same capture reservation");}
                let kerb_scratch=k.owned_bytes();
                let raw_ipr=surfaces.ipr_source.as_ref().map_or(0,|p|p.capacity()+std::mem::size_of::<Vec<u8>>()+2*std::mem::size_of::<usize>());
                let held_for=|capture_bytes|physics::StageScope{external:budget.external_bytes,world:world.retained_bytes()?,model_alias:world.landmarks.retained_bytes(),raw_ipr,buildings:buildings.as_ref().map_or(0,crate::pavement_laying::mesh_bytes),stairs:stair_bytes,other_meshes:stair_coverage.capacity()*72+kerb_scratch,capture:capture_bytes,bores:0,limit:budget.phase_limit}.held();
                if budget.actual_phases{ensure!(held_for(capture.as_deref().map_or(0,|c|c.construction_limit_bytes()))?.checked_add(extra).is_some_and(|n|n<=budget.phase_limit),"ground attributes actual complete worker overlap");}
                let mut physical_cuts=crate::terrain_cut::BaseCuts::default();
                let spacing = world.display_spacing();
                let physical_work=if spacing.is_some(){
                    let bytes=budget.phase_limit.checked_sub(held_for(capture.as_deref().map_or(0,|c|c.construction_limit_bytes()))?).context("ground physical remaining worker")?;
                    let work=if let Some(c)=capture.as_deref_mut(){
                        let ground=world.source_ground_mode(Some(c),k,&stair_coverage,&mut cut_index,source_cancel,physics::GroundPicture::None{bytes},budget.ground_work,false,false)?;
                        physical_cuts=ground.wall_cuts;
                        physical_cuts.sort();
                        ground.work
                    }else{0};
                    cut_index=None;work
                }else{0};
                let held=held_for(capture.as_deref().map_or(0,|c|if spacing.is_some(){c.observed_stats().retained_bytes}else{c.construction_limit_bytes()}))?;
                world.physical_wall_cuts=physical_cuts;
                let remaining=budget.phase_limit.checked_sub(held).and_then(|n|n.checked_sub(world.physical_wall_cuts.bytes())).context("ground actual remaining worker")?;
                // Support-only donors have neither a display consumer nor an
                // IR collector. Keep the physical terrain, kerb and road queries
                // but never allocate a throwaway display lattice or witness.
                let support_only = render_parts.as_ref().is_some_and(|p| p.is_support_only());
                let quality=|spacing| {
                    // The refinement kernel enforces its own byte limit in
                    // seed() and finish(). Native also retains completed
                    // display layers and a tram witness beside the kernel.
                    // Pay those from the actual remainder of this worker.
                    let bytes = if budget.ground_work == crate::ground_work::Profile::Shared {
                        remaining.min(crate::ground_subdivision::Limits::default().bytes)
                    } else {
                        remaining
                    };
                    physics::GroundPicture::Quality { spacing, bytes }
                };
                let picture=if support_only && capture.is_none() {
                    physics::GroundPicture::None { bytes: remaining }
                } else if let Some(spacing)=spacing{quality(spacing)}else{physics::GroundPicture::Default{bytes:remaining}};
                let physical=if spacing.is_some(){None}else{capture.as_deref_mut()};
                let witness=surfaces.render_ground_witness&&!support_only&&crate::physics_source::render_ground::requested();
                let drawn=world.source_ground_mode(physical,k,&stair_coverage,&mut cut_index,source_cancel,picture,budget.ground_work,witness,placement_queries);
                // The densest tiles (Mala Strana's 52_66) don't fit the display mesh at the finest
                // spacing. Draw those a step coarser instead of leaving the tile out. This pass
                // only makes the picture: contacts were captured above and stay as they are.
                let mut ground=match (drawn,picture,spacing.and_then(|s|s.coarser())) {
                    (Err(error),physics::GroundPicture::Quality{..},Some(coarser)) if !source_cancel.is_some_and(|f|f()) => {
                        cut_index=None;
                        world.source_ground_mode(None,k,&stair_coverage,&mut cut_index,source_cancel,quality(coarser),budget.ground_work,witness,placement_queries)
                            .with_context(||format!("coarser ground after: {error:#}"))?
                    }
                    (drawn,..)=>drawn?,
                };
                world.wall_cuts=std::mem::take(&mut ground.wall_cuts);
                world.wall_cuts.sort();
                world.render_ground=ground.witness.take();
                if let Some(parts)=render_parts.as_deref_mut(){parts.enable_bore_witness(world.render_ground.is_some());}
                let render_work=ground.work;
                physical_only_work = physical_work;
                ground.work=ground.work.checked_add(physical_work).context("ground physical/render combined work")?;
                let aggregate=budget.ground_work.aggregate(spacing.is_some(),physical_work!=0);
                ensure!(ground.work<=aggregate,"ground physical/render combined work limit; physical={physical_work},render={render_work},combined={},limit={},render_mask={},render_refine={}",ground.work,aggregate,ground.mask_work,ground.refine_work);
                Some(ground)
            } else {
                None
            };
        drop(stair_coverage);
        let captured_kerbs = source_kerbs.is_some();
        // World owns the raster Arc. The line/recipe scratch is not needed by
        // any later source producer or support query.
        drop(source_kerbs);
        // No captured draping remains after this point. Release its retained
        // clipping index before the component partition reuses that category.
        if captured_ground.is_some() {
            cut_index = None;
        }
        let mut captured_bores=if source_ground {Some(world.tunnel_index()?)}else{None};
        let stage_raw_ipr=surfaces.ipr_source.as_ref().map_or(0,|p|p.capacity()+std::mem::size_of::<Vec<u8>>()+2*std::mem::size_of::<usize>());
        macro_rules! stage_scope {($other:expr)=>{{
            let budget=pavement_budget.as_ref().context("Source stage requires actual worker loan")?.as_ref().map_err(|e|anyhow::anyhow!("Source stage worker: {e:?}"))?;
            physics::StageScope{external:budget.external_bytes,world:world.retained_bytes()?,model_alias:world.landmarks.retained_bytes(),raw_ipr:stage_raw_ipr,buildings:buildings.as_ref().map_or(0,crate::pavement_laying::mesh_bytes),stairs:stair_bytes,other_meshes:crate::streaming::checked_bytes($other)?,capture:capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes),bores:captured_bores.as_ref().map_or(0,crate::tunnel_earth::Index::retained_bytes),limit:budget.phase_limit}
        }}}
        // These actual siblings remain alive during all pavement topology phases.
        // Historical recipes already cover them in the fixed capture floor.
        let actual_pavement_siblings=if pavement_budget.as_ref().is_some_and(|b|b.as_ref().is_ok_and(|b|b.actual_phases)){crate::streaming::checked_bytes([stage_raw_ipr,buildings.as_ref().map_or(0,crate::pavement_laying::mesh_bytes),stair_bytes,captured_bores.as_ref().map_or(0,crate::tunnel_earth::Index::retained_bytes)])?}else{0};
        let mut paved_areas=Mesh::default();
        if !perimeter {
            let mut terrain = if let Some(g) = captured_ground.as_mut() {
                std::mem::take(&mut g.terrain)
            } else if let Some(tin) = &world.tin {
                tin.mesh(world.index.reference())
            } else {
                world.lattice_mesh(&mut cut_index)?
            };
            // Source ground.finish() uses up normals after draping. Sloping
            // per-triangle normals turn the native lattice into shaded facets.
            // Walls, buildings and authored stairs are appended separately.
            for vertex in &mut terrain.vertices {
                vertex.normal = [0., 1., 0.];
            }
            if captured_ground.is_none() {
                terrain = stair_ground.as_mut().unwrap().replace(terrain)?;
            }
            let area_live=crate::pavement_laying::sum_bytes([actual_pavement_siblings,world.retained_bytes()?,crate::pavement_laying::mesh_bytes(&terrain),captured_ground.as_ref().map_or(0,|g|crate::pavement_laying::mesh_bytes(&g.road)+g.kerb_and_parts_bytes()),render_parts.as_ref().map_or(0,|p|p.retained_bytes()),capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes)]).map_err(|e|anyhow::anyhow!("{e:?}"))?;
            let parent = captured_ground.as_ref().map(|g| paved::Parent {
                clip: g.clip_work(), mask: g.mask_work, physical: physical_only_work, metadata: g.witness_work,
            });
            let (areas,receipt)=world.paved_areas(pavement_budget,area_live,source_ground,&terrain,parent,&||source_cancel.is_some_and(|f|f()));
            ensure!(!matches!(receipt.error,Some(paved::Error::Cancelled)),"paved area cancelled");
            paved_areas=areas;world.paved=Some(receipt);
            crate::render_roles::mark(&mut terrain, crate::render_roles::Role::GroundBase)?;
            world.terrain_triangles = terrain.vertices.len() / 3;
            if let Some(parts) = render_parts.as_deref_mut() {
                let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas),captured_ground.as_ref().map_or(0,|g|crate::pavement_laying::mesh_bytes(&g.road)+g.kerb_and_parts_bytes())]);parts.stage_ground(terrain,captured_bores.as_ref(),scope,render_profile,source_cancel,world.tiles[0].metadata.r#box)?;
            } else {
                physics::append(&mut world.mesh, terrain, captured,render_profile)?;
            }
        }
        let stroke_walls = source_ground && !perimeter && pavement_budget.is_some();
        if stroke_walls && world.tiles.len()==1 && surfaces.section_fences {
            world.villa_fences=crate::villa_fences::plan(&world.index,&mut world.tiles[0].metadata,
                &||source_cancel.is_some_and(|f|f()))?;
        }
        if stroke_walls && world.tiles.len()==1 && !world.tiles[0].metadata.walls.is_empty(){
            let scope=stage_scope!([
                crate::pavement_laying::mesh_bytes(&paved_areas),
                render_parts.as_ref().map_or(0,|p|p.retained_bytes()),
                captured_ground.as_ref().map_or(0, |g|crate::pavement_laying::mesh_bytes(&g.road)+g.kerb_and_parts_bytes())
            ]);
            let available=scope.limit.checked_sub(scope.held()?).context("shared wall worker credit")?;
            if let Some((walls,bytes))=world.separated_walls(available,source_cancel)?{
                world.tiles[0].metadata.walls=walls;
                world.wall_and_rail_bytes=bytes;
            }
        }
        if stroke_walls && world.tiles.len() == 1 && surfaces.section_fences {
            let scope = stage_scope!([
                crate::pavement_laying::mesh_bytes(&paved_areas),
                render_parts.as_ref().map_or(0, |p| p.retained_bytes()),
                captured_ground.as_ref().map_or(0, |g| {
                    crate::pavement_laying::mesh_bytes(&g.road) + g.kerb_and_parts_bytes()
                })
            ]);
            let available = scope.limit.checked_sub(scope.held()?).context("surveyed railing worker credit")?;
            crate::mapped_fences::places::classify(&world.index, &mut world.tiles[0].metadata.fences,
                available, &|| source_cancel.is_some_and(|f| f()))?;
            world.wall_and_rail_bytes += crate::mapped_fences::places::crossings(
                &world.index, &mut world.tiles[0].metadata, marking_sources.as_deref(),
                available, &|| source_cancel.is_some_and(|f| f()))?;
        }
        let outlines = (stroke_walls && world.tiles.len() == 1).then(|| crate::tile_grid::Outlines {
            levels: world.index.terrain.structures.is_some(),
            tile: &world.tiles[0].metadata, landmarks: &world.landmarks, shelter_rows: &surfaces.shelter_rows,
            sources: marking_sources.as_deref().filter(|s| s.known()),
        });
        let mut polys = Vec::new();
        for tile in &world.tiles {
            let m = &tile.metadata;
            if let Some(o) = &outlines {
                // Only partially replaced solids require point-wise ownership.
                // All other polygons retain Canvas coverage until passage paint.
                if o.surveyed() && !world.landmarks.is_empty() {
                    let id = crate::streaming::TileId(m.i, m.j);
                    polys.extend(m.solid.iter().enumerate()
                        .filter(|(row,_)| !world.landmarks.excludes_solid(*row as u32)
                            && world.landmarks.partial_solid_work(id,*row as u32)>0)
                        .map(|(row,p)| (p, Some((id,row as u32)))));
                }
                continue;
            }
            if m.solid.is_empty() {
                polys.extend(
                    m.buildings.iter().enumerate()
                        .filter(|(row,b)|!b.part&&b.minh<0.5&&!surfaces.shelter_rows.contains(&(*row as u32))&&!world.landmarks.excludes_house(*row as u32))
                        .map(|(_,b)| (&b.rings,None)),
                );
            } else {
                polys.extend(m.solid.iter().enumerate().filter(|(row,_)|!world.landmarks.sites().any(|p|p.tile==crate::streaming::TileId(m.i,m.j)&&p.solids.binary_search(&(*row as u32)).is_ok())).map(|(row,p)|(p,Some((crate::streaming::TileId(m.i,m.j),row as u32)))));
            }
            polys.extend(m.areas.get("water").into_iter().flatten().map(|p|(p,None)));
            if perimeter || world.levels.is_empty() {
                for s in &m.structures {
                    polys.extend(s.polys.iter().map(|p|(p,None)));
                }
            }
        }
        // Rasterize source rings with holes using even-odd scan lines, like Grid in geo.ts.
        let geo = crate::raster::Geo::from_bounds(bounds);
        let south = if outlines.is_some() {geo.south_edge(height)} else {bounds[1]};
        let mut landmark_cut_work = 0usize;
        for (p,owner) in polys {
            let cut=owner.map_or(0,|(tile,row)|world.landmarks.partial_solid_work(tile,row));
            let mut y0 = f64::INFINITY;
            let mut y1 = f64::NEG_INFINITY;
            for ring in p {
                for &[_, y] in ring {
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
            let row0 = (((y0 - south) * 2.).floor() as isize).max(0) as usize;
            let row1 = (((y1 - south) * 2.).ceil() as usize).min(height);
            for row in row0..row1 {
                let y = south + (row as f64 + 0.5) / 2.;
                let mut xs = Vec::new();
                for ring in p {
                    if ring.len() < 3 {
                        continue;
                    }
                    let mut j = ring.len() - 1;
                    for i in 0..ring.len() {
                        let [a, b] = ring[j];
                        let [c, d] = ring[i];
                        if (b > y) != (d > y) {
                            xs.push(a + (y - b) * (c - a) / (d - b));
                        }
                        j = i;
                    }
                }
                xs.sort_by(f64::total_cmp);
                for pair in xs.as_chunks::<2>().0 {
                    let start =
                        (((pair[0] - bounds[0]) * 2. - 0.5).ceil() as isize).max(0) as usize;
                    let end = (((pair[1] - bounds[0]) * 2. - 0.5).floor() as isize)
                        .min(width as isize - 1);
                    if end >= start as isize {
                        let cells = &mut world.cells[row*width+start..=row*width+end as usize];
                        if cut == 0 {
                            cells.fill(1);
                        } else {
                            let (tile,solid) = owner.expect("typed partial solid owner");
                            landmark_cut::paint(cells,start,bounds[0],y,
                                world.landmarks.partial_footprints(tile,solid),&mut landmark_cut_work)?;
                        }
                    }
                }
            }
        }
        if outlines.is_some() || world.passages.prepared.is_some() || (!perimeter && pavement_budget.is_some()
            && world.tiles.iter().any(|t| !t.metadata.sheds.is_empty()
                || (stroke_walls && !t.metadata.walls.is_empty()))) {
            let scope = stage_scope!([
                crate::pavement_laying::mesh_bytes(&paved_areas),
                render_parts.as_ref().map_or(0, |p| p.retained_bytes()),
                captured_ground.as_ref().map_or(0, |g| {
                    crate::pavement_laying::mesh_bytes(&g.road) + g.kerb_and_parts_bytes()
                })
            ]);
            let held = scope.held()?;
            let available = scope.limit.checked_sub(held).context("detail grid worker credit")?;
            let passages = if let Some(p) = world.passages.prepared.as_ref() {
                ensure!(p.r#box == bounds && world.tiles.len() == 1, "passage raster owner/frame");
                p.raw_passages.as_slice()
            } else { &[] };
            for tile in &world.tiles {
                let walls = if stroke_walls { tile.metadata.walls.as_slice() } else { &[] };
                let stats = crate::tile_grid::paint_detail(geo, &mut world.cells, outlines.as_ref(), walls,
                    &tile.metadata.sheds, passages, available, &|| source_cancel.is_some_and(|f| f()))?;
                if let Some(o) = outlines.as_ref()
                    && (!tile.metadata.fences.is_empty() || !world.landmarks.is_empty())
                {
                    let words = world.cells.len().div_ceil(64);
                    let spare = available.checked_sub(words * size_of::<u64>())
                        .context("Source placement grid credit")?;
                    world.placement.try_reserve_exact(words)?;
                    ensure!(world.placement.capacity() == words, "Source placement grid allocation");
                    world.placement.resize(words, 0);
                    // tiles.ts givesWay affects the visual extrusion, never
                    // the worker's outlines. Repaint only when a model owns
                    // cells, using the same walls, sheds and black passages.
                    let mut original = Vec::new();
                    let source = if world.landmarks.is_empty() {
                        &world.cells
                    } else {
                        let scratch = spare.checked_sub(world.cells.len())
                            .context("Source placement canvas credit")?;
                        original.try_reserve_exact(world.cells.len())?;
                        ensure!(original.capacity() == world.cells.len(), "Source placement canvas allocation");
                        original.resize(world.cells.len(), 0);
                        let uncut = crate::landmarks::Outcome::default();
                        let source = crate::tile_grid::Outlines {
                            levels: o.levels, tile: o.tile, landmarks: &uncut, sources: o.sources, shelter_rows: o.shelter_rows,
                        };
                        crate::tile_grid::paint_detail(geo, &mut original, Some(&source), walls,
                            &tile.metadata.sheds, passages, scratch, &||source_cancel.is_some_and(|f| f()))?;
                        &original
                    };
                    for (word, group) in world.placement.iter_mut().zip(source.chunks(64)) {
                        *word = group.iter().enumerate().fold(0, |bits, (i, &v)|
                            bits | (u64::from(v != 0) << i));
                    }
                }
                if stats.peak > 0 {
                    world.sheds.mask_phase = world.sheds.mask_phase.max(
                        held.checked_add(stats.peak).context("shed mask phase")?);
                    world.sheds.work += stats.work;
                    ensure!(world.sheds.work <= 20_000_000, "shed whole mask work");
                    world.sheds.mask_cells += stats.added;
                }
            }
        }
        if !world.landmarks.is_empty(){
            let budget=surfaces.pavement_budget.as_ref().context("landmark raster requires actual Source-worker credit")?.as_ref().map_err(|e|anyhow::anyhow!("landmark raster worker: {e:?}"))?;
            let raster = world.landmarks.raster_preparation_bound(&world)?;
            let live = if render_parts.as_ref().is_some_and(|p| p.is_support_only()) {
                stage_scope!([
                    raster,
                    crate::pavement_laying::mesh_bytes(&paved_areas),
                    render_parts.as_ref().map_or(0, |p| p.retained_bytes()),
                    captured_ground.as_ref().map_or(0, |g|
                        crate::pavement_laying::mesh_bytes(&g.road) + g.kerb_and_parts_bytes()),
                ]).held()?
            } else {
                crate::streaming::checked_bytes([world.retained_bytes()?,budget.external_bytes,capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes),raster])?
            };
            ensure!(budget.phase_limit<=crate::tile_job::physics_budget::WORKER_BYTES&&live<=budget.phase_limit,"landmark raster same actual Source-worker phase");
        }
        let landmark_cells=world.landmarks.raster_cells(&world)?;
        for cell in landmark_cells{world.cells[cell]=1;}
        // Keep the pristine grid for constructors. Remember cells that had no
        // prior obstacle, so a fallen panel can never open a wall or a building.
        if surfaces.section_fences && world.tiles.iter().any(|t|!t.metadata.fences.is_empty()){
            let words=world.cells.len().div_ceil(64);
            world.fence_only.try_reserve_exact(words)?;
            world.fence_only.resize(words,0);
        }
        let mut barriers = Mesh::default();
        for tile in &world.tiles {
            for (i, barrier) in tile
                .metadata
                .walls
                .iter()
                .chain(&tile.metadata.fences)
                .enumerate()
            {
                let first_panel=barriers.vertices.len();
                let h = if i < tile.metadata.walls.len() {
                    barrier.h.unwrap_or(1.5).clamp(0.3, 5.)
                } else {
                    crate::mapped_fences::source_height(&barrier.kind, barrier.h)
                };
                ensure!(h.is_finite() && h >= 0., "invalid Source fence height");
                // Streamed walls already have their complete collision stroke.
                // Their visible faces are built separately below.
                if stroke_walls && i < tile.metadata.walls.len() {
                    continue;
                }
                if surfaces.section_fences && i>=tile.metadata.walls.len(){
                    let profile=crate::mapped_fences::Profile::new(&world,barrier)?;
                    let kind=crate::mapped_fences::Kind::from_source(&barrier.kind);
                    let mut cursor=0;
                    for pair in profile.points.windows(2){
                        let [a,b]=[pair[0],pair[1]];
                        let len=crate::source_math::hypot2(b[0]-a[0],b[1]-a[1]);
                        let n=kind.sections_for_length(len);
                        ensure!(n<=crate::mapped_fences::MAX_SECTIONS,"survey fence panel budget");
                        for j in 0..n {
                            let p=crate::mapped_fences::boundary(a,b,j,n);
                            let q=crate::mapped_fences::boundary(a,b,j+1,n);
                            let Some([z,k])=profile.span(&world,p,q,&mut cursor) else{continue};
                            ensure!(z.is_finite()&&k.is_finite(),"survey fence heights");
                            let steps=(len/n as f64/0.2).ceil().max(1.) as usize;
                            for step in 0..=steps {
                                let [x,y]=crate::mapped_fences::boundary(p,q,step,steps);
                                if let Some(cell)=world.base_index(x,y) {
                                    if world.cells[cell]==0{world.fence_only[cell/64]|=1<<(cell%64);}
                                    world.cells[cell]=1;
                                }
                            }
                            if let Some(c)=capture.as_deref_mut(){
                                crate::mapped_fences::capture_span(c,p,q,h,kind,[z,k])?;
                            }
                            let ps=[point(p,z),point(q,k),point(q,k+h),point(p,z+h)];
                            for indices in [[0,1,2],[0,2,3],[2,1,0],[3,2,0]]{
                                barriers.triangle(indices.map(|i|ps[i]),[0.23,0.24,0.21]);
                            }
                        }
                    }
                    if barriers.vertices.len()>first_panel{
                        barriers.render_roles.push(crate::render_roles::Range{vertices:first_panel..barriers.vertices.len(),role:crate::render_roles::Role::MappedFence});
                    }
                    continue;
                }
                for pair in barrier.pts.windows(2) {
                    let a = pair[0];
                    let b = pair[1];
                    let len = crate::source_math::hypot2(b[0] - a[0], b[1] - a[1]);
                    let steps = (len / 0.2).ceil().max(1.) as usize;
                    for n in 0..=steps {
                        let t = n as f64 / steps as f64;
                        let x = a[0] + (b[0] - a[0]) * t;
                        let y = a[1] + (b[1] - a[1]) * t;
                        if let Some(cell) = world.base_index(x,y) {
                            if !world.fence_only.is_empty(){
                                world.fence_only[cell/64]&=!(1<<(cell%64));
                            }
                            world.cells[cell] = 1;
                        }
                    }
                    if !perimeter && i < tile.metadata.walls.len() {
                        continue;
                    }
                    let at = |p: [f64; 2]| {
                        if source_ground {
                            world.capture_height(p[0], p[1])
                        } else {
                            world.ground(p[0], p[1])
                        }
                    };
                    let z = at(a);
                    let k = at(b);
                    if let Some(c) = capture.as_deref_mut() {
                        let source = [
                            [a[0], a[1], z],
                            [b[0], b[1], k],
                            [b[0], b[1], k + h],
                            [a[0], a[1], z + h],
                        ];
                        for ids in [[0, 1, 2], [0, 2, 3], [2, 1, 0], [3, 2, 0]] {
                            c.triangle(
                                crate::physics_source::Kind::Barrier,
                                crate::physics_source::Provenance::Barrier,
                                0,
                                crate::physics_source::Role::Solid,
                                ids.map(|i| source[i]),
                            )
                            .context("R1 actual fence/barrier source")?;
                        }
                    }
                    let ps = [point(a, z), point(b, k), point(b, k + h), point(a, z + h)];
                    let c = [0.23, 0.24, 0.21];
                    for indices in [[0, 1, 2], [0, 2, 3], [2, 1, 0], [3, 2, 0]] {
                        barriers.triangle(indices.map(|i| ps[i]), c);
                    }
                }
                if i>=tile.metadata.walls.len() && barriers.vertices.len()>first_panel {
                    barriers.render_roles.push(crate::render_roles::Range{vertices:first_panel..barriers.vertices.len(),role:crate::render_roles::Role::MappedFence});
                }
            }
        }
        if let Some(props) = &mut buildings {
            physics::append(props, barriers, captured,render_profile)?;
        } else {
            physics::append(&mut world.mesh, barriers, captured,render_profile)?;
        }
        if !perimeter {
            for tile in &world.tiles {
                let mut walls = crate::steps::garden_walls_with_source(
                    &tile.metadata.walls, Some(&world.landmarks),
                    |x, y| {
                        if captured_kerbs {
                            world.capture_height(x, y)
                        } else {
                            world.ground(x, y)
                        }
                    },
                    &mut |t| {
                        if let Some(c) = capture.as_deref_mut() {
                            c.triangle(
                                crate::physics_source::Kind::Barrier,
                                crate::physics_source::Provenance::Barrier,
                                0,
                                crate::physics_source::Role::Solid,
                                t,
                            )
                            .context("R1 actual garden-wall source")?;
                        }
                        Ok(())
                    },
                )?;
                crate::masonry::dress(&mut walls, crate::masonry::Wall::Garden, &crate::masonry::Place::new(&tile.metadata));
                physics::append(buildings.as_mut().unwrap(), walls, captured,render_profile)?;
                let mut fences=Mesh::default();
                for row in tile.metadata.walls.iter().filter(|w|w.kind==crate::villa_fences::KIND) {
                    crate::villa_fences::masonry(&mut fences,row,
                        &|x,y|if captured_kerbs {world.capture_height(x,y)} else {world.ground(x,y)},
                        &mut |t| {
                            if let Some(c)=capture.as_deref_mut() {
                                c.triangle(crate::physics_source::Kind::Barrier,crate::physics_source::Provenance::Barrier,0,
                                    crate::physics_source::Role::Solid,t).context("villa fence source")?;
                            }
                            Ok(())
                        })?;
                }
                if !fences.vertices.is_empty() {
                    fences.double_sided.push(0..fences.vertices.len());
                    crate::render_roles::mark(&mut fences,crate::render_roles::Role::GardenShed)?;
                    physics::append(buildings.as_mut().unwrap(), fences, captured,render_profile)?;
                }
            }
        }
        if let Some(c) = capture.as_deref_mut() {
            if world.tiles[0].metadata.walls.is_empty() && world.tiles[0].metadata.fences.is_empty()
            {
                c.absent(crate::physics_source::Kind::Barrier)?;
            } else {
                c.complete(crate::physics_source::Kind::Barrier)?;
            }
        }
        if !perimeter&&pavement_budget.is_some(){
            let scope=stage_scope!([captured_ground.as_ref().map_or(0,|g|crate::pavement_laying::mesh_bytes(&g.road)+g.kerb_and_parts_bytes()),render_parts.as_ref().map_or(0,|p|p.retained_bytes())]);let held=scope.held()?;let available=scope.limit.checked_sub(held).context("shed actual remaining worker")?;
            let (sheds,mut stats)=crate::sheds::prepare(&world,available,capture.as_deref_mut(),&||source_cancel.is_some_and(|f|f()))?;stats.phase_bytes=stats.phase_bytes.checked_add(held).context("shed full phase")?;world.structure_triangles+=stats.triangles;stats.mask_cells=world.sheds.mask_cells;stats.mask_phase=world.sheds.mask_phase;stats.work+=world.sheds.work;world.sheds=stats;
            if !sheds.vertices.is_empty(){if let Some(parts)=render_parts.as_deref_mut(){let scope=stage_scope!([captured_ground.as_ref().map_or(0,|g|crate::pavement_laying::mesh_bytes(&g.road)+g.kerb_and_parts_bytes())]);parts.stage_visible(sheds,captured_bores.as_ref(),scope,render_profile,source_cancel)?;}else if let Some(props)=buildings.as_mut(){physics::append(props,sheds,captured,render_profile)?;}else{physics::append(&mut world.mesh,sheds,captured,render_profile)?;}}
        }else if let Some(c)=capture.as_deref_mut(){ensure!(world.tiles.iter().all(|t|t.metadata.sheds.is_empty()),"perimeter cannot certify source sheds");c.absent(crate::physics_source::Kind::Shed)?;}
        // Source road/pavement polygons retain their holes, then intersect the terrain grid.
        let mut surfaces = Vec::new();
        for tile in &world.tiles {
            for (name, ps) in &tile.metadata.roads {
                let (color, lift) = match name.as_str() {
                    "road" => ([122,121,122].map(crate::linear), 0.045),
                    "sett" => ([128,123,118].map(crate::linear), 0.045),
                    "pavement" => ([0.43,0.42,0.39],0.065),
                    "pavement_asphalt" => ([146,144,140].map(crate::linear),0.065),
                    _ => (crate::land_use::road_finish(name).map_or([0.30, 0.29, 0.26],|(_,color)|color), 0.045),
                };
                for (i, p) in ps.iter().enumerate() {
                    let lay = if name == "sett" {tile.metadata.sett_lay(i)} else {None};
                    surfaces.push((p, color, lift, name.as_str(), lay));
                }
            }
        }
        if captured_ground.is_some() {
            surfaces.clear();
        }
        let mut mesh = captured_ground
            .as_mut()
            .map_or_else(Mesh::default, |g| std::mem::take(&mut g.road));
        for (p, color, lift, style, lay) in surfaces {
            let first = mesh.vertices.len();
            let mut coords = Vec::new();
            let mut holes = Vec::new();
            for (i, ring) in p.iter().enumerate() {
                if i > 0 {
                    holes.push(coords.len() / 2);
                }
                for v in ring {
                    ensure!(
                        v.iter().all(|v| v.is_finite()),
                        "invalid surface coordinate"
                    );
                    coords.extend(v);
                }
            }
            if coords.len() < 6 {
                continue;
            }
            let indices =
                earcutr::earcut(&coords, &holes, 2).context("road polygon triangulation")?;
            for tri in indices.as_chunks::<3>().0 {
                let points = tri.map_array(|&i| [coords[2 * i], coords[2 * i + 1]]);
                if let Some(tin) = &world.tin {
                    tin.surface_triangle(&mut mesh, points, color, lift, world.index.reference())?;
                } else {
                    world.surface_triangle(&mut mesh, points, color, lift, &mut cut_index)?;
                }
            }
            crate::pavement_laying::stamp(&mut mesh.vertices[first..], lay);
            if (crate::land_use::road_finish(style).is_some()||matches!(style,"road"|"pavement"|"pavement_asphalt"|"sett")) && mesh.vertices.len() > first {
                mesh.materials.try_reserve(1)?;
                mesh.materials.push(crate::MaterialRange { vertices:first..mesh.vertices.len(), family:crate::land_use::road_finish(style).map_or(match style {"pavement"=>crate::MaterialFamily::Pavement,"sett"=>crate::MaterialFamily::Setts,_=>crate::MaterialFamily::Asphalt},|(family,_)|family) });
            }
        }
        if !perimeter && captured_ground.is_none() {
            for vertex in &mut mesh.vertices {
                vertex.normal = [0., 1., 0.];
            }
            mesh = stair_ground.as_mut().unwrap().replace(mesh)?;
        }
        drop(stair_ground);
        // Barrier/step-wall appends may have grown the building sibling since
        // area preparation. Requote its actual current capacity before laying.
        let actual_pavement_siblings=if pavement_budget.as_ref().is_some_and(|b|b.as_ref().is_ok_and(|b|b.actual_phases)){crate::streaming::checked_bytes([stage_raw_ipr,buildings.as_ref().map_or(0,crate::pavement_laying::mesh_bytes),stair_bytes,captured_bores.as_ref().map_or(0,crate::tunnel_earth::Index::retained_bytes)])?}else{0};
        if !perimeter {
            let live=crate::pavement_laying::sum_bytes([actual_pavement_siblings,world.retained_bytes()?,crate::pavement_laying::mesh_bytes(&mesh),captured_ground.as_ref().map_or(0,|g|g.kerb_and_parts_bytes()),render_parts.as_ref().map_or(0,|p|p.retained_bytes()),capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes)]).map_err(|e|anyhow::anyhow!("{e:?}"))?;
            let mut areas=std::mem::take(&mut paved_areas);let mut receipt=world.paved.unwrap_or_default();
            ensure!(!matches!(receipt.error,Some(paved::Error::Cancelled)),"paved area cancelled");
            let areas_live=crate::pavement_laying::sum_bytes([live,crate::pavement_laying::mesh_bytes(&areas)]);
            if areas.materials.iter().any(|r|r.family==crate::MaterialFamily::AreaSetts){receipt.square_laying=Some(crate::pavement_laying::prepare_optional_family(&mut areas,world.tiles[0].metadata.r#box,pavement_budget,areas_live,&||capture.as_deref().and_then(crate::physics_source::Collector::cancellation).is_some_and(|f|f()),crate::MaterialFamily::AreaSetts));crate::pavement_laying::across_pieces(&mut areas);}
            if mesh.materials.iter().any(|r|r.family==crate::MaterialFamily::PathMosaic){receipt.path_laying=Some(crate::pavement_laying::prepare_optional_family(&mut mesh,world.tiles[0].metadata.r#box,pavement_budget,areas_live,&||capture.as_deref().and_then(crate::physics_source::Collector::cancellation).is_some_and(|f|f()),crate::MaterialFamily::PathMosaic));}
            if mesh.materials.iter().any(|r|r.family==crate::MaterialFamily::Setts){receipt.road_laying=Some(crate::pavement_laying::prepare_optional_family(&mut mesh,world.tiles[0].metadata.r#box,pavement_budget,areas_live,&||capture.as_deref().and_then(crate::physics_source::Collector::cancellation).is_some_and(|f|f()),crate::MaterialFamily::Setts));}
            if receipt.road_laying.is_some_and(|l|l.error.is_none()){crate::pavement_laying::across_streets(&mut mesh,&world.tiles[0].metadata,&||capture.as_deref().and_then(crate::physics_source::Collector::cancellation).is_some_and(|f|f()))?;}
            ensure!(![receipt.path_laying,receipt.road_laying,receipt.square_laying].into_iter().flatten().any(|r|r.error==Some(crate::pavement_laying::Error::Cancelled)),"paved laying cancelled");
            world.paved=Some(receipt);
            // Areas retain separate semantic materials, so depth policy never
            // changes the legacy road/base geometry or their collider receipt.
            if captured {let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&mesh),captured_ground.as_ref().map_or(0,|g|g.kerb_and_parts_bytes())]);render_parts.as_deref_mut().context("paved render output missing")?.stage_visible(areas,captured_bores.as_ref(),scope,render_profile,source_cancel)?;}else{world.mesh.append(areas);}
        }
        if mesh.materials.iter().any(|r|r.family==crate::MaterialFamily::Pavement){
            let live=world.retained_bytes().map_err(|_|crate::pavement_laying::Error::Limit).and_then(|world_bytes|crate::pavement_laying::sum_bytes([
                actual_pavement_siblings,world_bytes,crate::pavement_laying::mesh_bytes(&mesh),crate::pavement_laying::mesh_bytes(&paved_areas),
                captured_ground.as_ref().map_or(0,|g|g.kerb_and_parts_bytes()),
                render_parts.as_ref().map_or(0,|p|p.retained_bytes()),
                capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes),
            ]));
            let receipt=crate::pavement_laying::prepare_optional(&mut mesh,world.tiles[0].metadata.r#box,pavement_budget,live,&||capture.as_deref().and_then(crate::physics_source::Collector::cancellation).is_some_and(|f|f()));
            ensure!(receipt.error!=Some(crate::pavement_laying::Error::Cancelled),"pavement preparation cancelled");
            world.pavement=Some(receipt);
        }
        let mut staged_road_triangles=0usize;
        while captured_ground.as_ref().is_some_and(|g|!g.road_parts.is_empty()){
            let mut family=captured_ground.as_mut().unwrap().road_parts.remove(0);
            let live=crate::pavement_laying::sum_bytes([actual_pavement_siblings,world.retained_bytes()?,crate::pavement_laying::mesh_bytes(&mesh),crate::pavement_laying::mesh_bytes(&family),crate::pavement_laying::mesh_bytes(&paved_areas),captured_ground.as_ref().map_or(0,|g|g.kerb_and_parts_bytes()),render_parts.as_ref().map_or(0,|p|p.retained_bytes()),capture.as_deref().map_or(0,|c|c.observed_stats().retained_bytes)]);
            if family.materials.iter().any(|r|r.family==crate::MaterialFamily::PathMosaic){
                let mut receipt=world.paved.unwrap_or_default();
                let laying=crate::pavement_laying::prepare_optional_family(&mut family,world.tiles[0].metadata.r#box,pavement_budget,live, &||source_cancel.is_some_and(|f|f()),crate::MaterialFamily::PathMosaic);
                ensure!(laying.error!=Some(crate::pavement_laying::Error::Cancelled),"road family laying cancelled");receipt.path_laying=Some(laying);world.paved=Some(receipt);
            }
            if family.materials.iter().any(|r|r.family==crate::MaterialFamily::Setts){
                let mut receipt=world.paved.unwrap_or_default();
                let laying=crate::pavement_laying::prepare_optional_family(&mut family,world.tiles[0].metadata.r#box,pavement_budget,live, &||source_cancel.is_some_and(|f|f()),crate::MaterialFamily::Setts);
                ensure!(laying.error!=Some(crate::pavement_laying::Error::Cancelled),"road family laying cancelled");receipt.road_laying=Some(laying);world.paved=Some(receipt);
                if laying.error.is_none(){crate::pavement_laying::across_streets(&mut family,&world.tiles[0].metadata,&||source_cancel.is_some_and(|c|c()))?;}
            }
            if family.materials.iter().any(|r|r.family==crate::MaterialFamily::Pavement){
                let laying=crate::pavement_laying::prepare_optional(&mut family,world.tiles[0].metadata.r#box,pavement_budget,live,&||source_cancel.is_some_and(|f|f()));
                ensure!(laying.error!=Some(crate::pavement_laying::Error::Cancelled),"road family pavement cancelled");world.pavement=Some(laying);
            }
            crate::render_roles::mark(&mut family,crate::render_roles::Role::GroundOverlay)?;
            staged_road_triangles=staged_road_triangles.checked_add(family.vertices.len()/3).context("Source staged road count")?;
            let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&mesh),crate::pavement_laying::mesh_bytes(&paved_areas),captured_ground.as_ref().map_or(0,|g|g.kerb_and_parts_bytes())]);
            render_parts.as_deref_mut().context("Source road family render output missing")?.stage_ground(family,captured_bores.as_ref(),scope,render_profile,source_cancel,world.tiles[0].metadata.r#box)?;
        }
        crate::render_roles::mark(&mut mesh, crate::render_roles::Role::GroundOverlay)?;
        world.surface_triangles = staged_road_triangles + mesh.vertices.len() / 3 + world.paved.filter(|r|r.error.is_none()).map_or(0,|r|r.stats.triangles);
        if captured {
            let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas),captured_ground.as_ref().map_or(0,|g|g.kerb_and_parts_bytes())]);render_parts.as_deref_mut().context("captured render output missing")?.stage_ground(mesh,captured_bores.as_ref(),scope,render_profile,source_cancel,world.tiles[0].metadata.r#box)?;
        } else {
            world.mesh.append(mesh);
        }
        if let Some(mut g) = captured_ground {
            crate::render_roles::mark(&mut g.kerb, crate::render_roles::Role::GroundKerb)?;
            world.surface_triangles += g.kerb.vertices.len() / 3;
            if let Some(parts) = render_parts.as_deref_mut() {
                let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas)]);parts.stage(g.kerb,scope,render_profile,source_cancel)?;
            } else {
                physics::append(&mut world.mesh, g.kerb, captured,render_profile)?;
            }
        }
        // Transmission belongs to the streamed picture only. Never feed these
        // triangles to Rapier, roof queries, parking or the standing post bank.
        if !perimeter && pavement_budget.is_some()
            && let Some(grid) = world.index.transmission.as_ref()
            && render_parts.as_ref().is_none_or(|parts| !parts.is_support_only())
        {
            let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas),render_parts.as_ref().map_or(0,|p|p.retained_bytes())]);
            let available=scope.limit.checked_sub(scope.held()?).context("transmission worker overlap")?;
            let tile=&world.tiles[0].metadata;
            let lines=grid.prepare(crate::streaming::TileId(tile.i,tile.j),world.index.reference(),
                |x,y|world.ground(x,y),available,||source_cancel.is_some_and(|f|f()))?;
            if !lines.vertices.is_empty() {
                if let Some(parts)=render_parts.as_deref_mut() {
                    let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas)]);
                    parts.stage(lines,scope,render_profile,source_cancel)?;
                } else {
                    crate::utility_covers::append_prepaid(&mut world.mesh,lines,available)?;
                }
            }
        }
        // Sports lines share Source ground/step finish; their visible paint
        // never emits collision triangles or changes the walking raster.
        let sports_physics_before=capture.as_deref().map(|c|{let s=c.observed_stats();(s.layers,s.vertices,s.triangles,s.processed_corners)});
        if !perimeter&&pavement_budget.is_some(){
            let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas),render_parts.as_ref().map_or(0,|p|p.retained_bytes())]);
            let held=scope.held()?;let available=scope.limit.checked_sub(held).context("sports actual remaining worker")?;
            let (paint,mut stats)=crate::sports_ground::prepare(&world,available,&||source_cancel.is_some_and(|f|f()))?;
            stats.phase_bytes=stats.phase_bytes.checked_add(held).context("sports whole worker phase")?;world.surface_triangles+=stats.triangles;world.sports=stats;
            if !paint.vertices.is_empty(){if let Some(parts)=render_parts.as_deref_mut(){let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas)]);parts.stage_visible(paint,captured_bores.as_ref(),scope,render_profile,source_cancel)?;}else{let peak=crate::utility_covers::append_prepaid(&mut world.mesh,paint,available)?;world.sports.phase_bytes=world.sports.phase_bytes.max(held.checked_add(peak).context("sports actual append overlap")?);}}
        }
        ensure!(sports_physics_before==capture.as_deref().map(|c|{let s=c.observed_stats();(s.layers,s.vertices,s.triangles,s.processed_corners)}),"sports decoration changed physical receipt");
        let markings_physics_before=capture.as_deref().map(|c|{let s=c.observed_stats();(s.layers,s.vertices,s.triangles,s.processed_corners)});
        if !perimeter&&pavement_budget.is_some()&&markings_requested{
            let sources=marking_sources.as_deref().context("required crossing landmark source unavailable")?;
            let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas),render_parts.as_ref().map_or(0,|p|p.retained_bytes())]);let held=scope.held()?;let available=scope.limit.checked_sub(held).context("crossing remaining worker credit")?;
            let (markings,mut stats)=crate::road_markings::prepare(&world,sources,available,&||source_cancel.is_some_and(|f|f()))?;stats.phase_bytes=stats.phase_bytes.checked_add(held).context("crossing whole held phase")?;world.surface_triangles+=stats.triangles;world.road_markings=stats;
            if !markings.vertices.is_empty(){if let Some(parts)=render_parts.as_deref_mut(){let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas)]);parts.stage_visible(markings,captured_bores.as_ref(),scope,render_profile,source_cancel)?;}else{let peak=crate::utility_covers::append_prepaid(&mut world.mesh,markings,available)?;world.road_markings.phase_bytes=world.road_markings.phase_bytes.max(held.checked_add(peak).context("crossing append whole phase")?);}}
        }
        if !perimeter&&pavement_budget.is_some()&&markings_requested{
            let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas),render_parts.as_ref().map_or(0,|p|p.retained_bytes())]);let held=scope.held()?;let available=scope.limit.checked_sub(held).context("road paint actual worker credit")?;
            let (paint,mut stats)=crate::road_markings::road::prepare(&world,marking_sources.as_deref().context("road paint source owner absent")?,available,&||source_cancel.is_some_and(|f|f()))?;stats.phase_bytes=stats.phase_bytes.checked_add(held).context("road paint whole phase")?;world.surface_triangles+=paint.vertices.len()/3;world.road_paint=stats;
            if !paint.vertices.is_empty(){if let Some(parts)=render_parts.as_deref_mut(){let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas)]);parts.stage_visible(paint,captured_bores.as_ref(),scope,render_profile,source_cancel)?;}else{let peak=crate::utility_covers::append_prepaid(&mut world.mesh,paint,available)?;world.road_paint.phase_bytes=world.road_paint.phase_bytes.max(held.checked_add(peak).context("road paint append phase")?);}}
        }
        ensure!(markings_physics_before==capture.as_deref().map(|c|{let s=c.observed_stats();(s.layers,s.vertices,s.triangles,s.processed_corners)}),"crossing paint/tactile changed physical receipt");
        // Source utility covers are decoration on actual street height. They
        // do not enter collision capture, walking cells or support classification.
        let utility_physics_before=capture.as_deref().map(|c|{let s=c.observed_stats();(s.layers,s.vertices,s.triangles,s.processed_corners)});
        if !perimeter && pavement_budget.is_some(){
            for i in 0..world.tiles.len(){
                let planned=crate::utility_covers::plan(&world.tiles[i].metadata.utility)?;
                if planned.vertices==0{world.utility.accumulate(planned);continue;}
                let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas),render_parts.as_ref().map_or(0,|p|p.retained_bytes())]);
                let held=scope.held()?;let available=scope.limit.checked_sub(held).context("utility remaining actual worker credit")?;
                let (utility,mut stats)=crate::utility_covers::prepare(&world.tiles[i].metadata,available,20_000_000u64.saturating_sub(world.utility.work),|x,y|{
                    let h=if source_ground{world.capture_height(x,y)}else{world.ground(x,y)};
                    ensure!(h.is_finite(),"utility actual ground unavailable");Ok(h)
                },&||source_cancel.is_some_and(|f|f()))?;
                stats.phase_bytes=stats.phase_bytes.checked_add(held).context("utility complete worker phase")?;
                world.utility.accumulate(stats);
                world.surface_triangles+=stats.triangles;
                if let Some(parts)=render_parts.as_deref_mut(){
                    let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas)]);
                    parts.stage_visible(utility,captured_bores.as_ref(),scope,render_profile,source_cancel)?;
                }else{let peak=crate::utility_covers::append_prepaid(&mut world.mesh,utility,available)?;world.utility.phase_bytes=world.utility.phase_bytes.max(held.checked_add(peak).context("utility append whole phase")?);}
            }
        }
        ensure!(utility_physics_before==capture.as_deref().map(|c|{let s=c.observed_stats();(s.layers,s.vertices,s.triangles,s.processed_corners)}),"utility decoration changed physical source receipt");
        if !perimeter {
            world.add_steps(capture.as_deref_mut(),render_profile,placement_queries)?;
            world.wall_cuts=Default::default();
            world.physical_wall_cuts=Default::default();
            if source_ground && pavement_budget.is_some() && world.tiles.len() == 1 {
                let scope = stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas),
                    render_parts.as_ref().map_or(0, |p| p.retained_bytes())]);
                let available = scope.limit.checked_sub(scope.held()?).context("street flood worker credit")?;
                let tile = &world.tiles[0].metadata;
                let streets = tile.drive.iter().chain(tile.walk.iter()
                    .filter(|e| !sop_core::network::no_strolling(&e.hw)));
                world.isolated = crate::tile_grid::reach::prepare(bounds,world.landmarks.garden_seed(&world.index),
                    streets.map(|e| e.pts.as_slice()),
                    |i| !world.placement_at(i),
                    available, &|| source_cancel.is_some_and(|f| f()))?;
            }
            let bores = if let Some(index)=captured_bores.take(){index}else{world.tunnel_index()?};
            world.mesh = if render_parts.as_ref().is_some_and(|p|p.bore_witness_enabled()) {
                // Ordinary Source-ground tiles retain their road in this raw
                // sibling until the final bore cut. Detach it before quoting
                // World so the same input is paid once, beside every real owner.
                let mesh=std::mem::take(&mut world.mesh);
                let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas)]);
                render_parts.as_deref_mut().context("Source bore output owner")?.split_structural_bore(mesh,&bores,scope)?
            }else if captured {
                let available=(128usize*1024*1024).checked_sub(render_parts.as_ref().map_or(0,|p|p.retained_bytes())).context("R1 structural bore phase budget")?;
                crate::tunnel_earth::split_captured(std::mem::take(&mut world.mesh), &bores,available)?
            }else{crate::tunnel_earth::split(std::mem::take(&mut world.mesh), &bores)?};
            drop(bores);
            // Same held worker, including every still-live Source/render owner.
            // The finish's guide/rail/UV scratch is prepaid before its first
            // allocation; it never becomes a permanent capture recipe pad.
            if pavement_budget.is_some() && world.index.bbox_wgs84.is_some() && world.tiles[0].metadata.structures.iter().any(|s|s.kind==crate::levels::Kind::Bridge) {
                let scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas),render_parts.as_ref().map_or(0,|p|p.retained_bytes()),crate::bridge_stone::PREPARATION_BYTES]);
                ensure!(scope.held()?<=scope.limit,"Charles finish same held Source worker envelope");
            }
            if let Some(c) = capture.as_deref_mut() {
                let mut mesh = world.bridge_mesh_with_source(&mut |level, part, triangle| {
                    use crate::physics_source::{Kind, Provenance, Role};
                    let (kind, provenance) = match part {
                        crate::bridges::Part::Deck => (Kind::BridgeDeck, Provenance::BridgeDeck),
                        crate::bridges::Part::Wall => (Kind::BridgeWall, Provenance::BridgeWall),
                    };
                    c.triangle(kind, provenance, level, Role::Solid, triangle)?;
                    Ok(())
                })?;
                world.structure_triangles = mesh.vertices.len() / 3;
                // The faces above are already captured; the role is render-only.
                crate::render_roles::mark(&mut mesh, crate::render_roles::Role::BridgeSlab)?;
                physics::append(&mut world.mesh, mesh, true,render_profile)?;
                for kind in [
                    crate::physics_source::Kind::BridgeDeck,
                    crate::physics_source::Kind::BridgeWall,
                ] {
                    if world.tiles[0].metadata.structures.is_empty() {
                        c.absent(kind)?;
                    } else {
                        c.complete(kind)?;
                    }
                }
            } else {
                world.add_bridges()?;
            }
            let tunnel_scope=if render_profile!=crate::ground_work::Profile::Shared&&render_parts.is_some(){
                let mut scope=stage_scope!([crate::pavement_laying::mesh_bytes(&paved_areas)]);
                scope.capture=capture.as_deref().map_or(0,crate::physics_source::Collector::construction_limit_bytes);
                Some(scope)
            }else{None};
            let tunnel_parts=render_parts.zip(tunnel_scope);
            world.add_tunnels(capture,render_profile,tunnel_parts,source_cancel)?;
            if let Some(span) = ipr_span {
                *span = Some(world.mesh.vertices.len());
            }
            physics::append(&mut world.mesh, buildings.unwrap(), captured,render_profile)?;
            // The source draws the surveyed treads over the underlying ground
            // sampler. Keep the same real native sampler used by gameplay; the
            // appearance of stairs does not flatten or replace collision height.
            for (arrays, color) in [
                #[cfg(not(target_arch="wasm32"))]
                (&mapped.body, [0xac, 0xa5, 0x96]),
                (&stairs.body, [0xac, 0xa5, 0x96]),
                #[cfg(not(target_arch="wasm32"))]
                (&mapped.edges, [0xbd, 0xb6, 0xa8]),
                (&stairs.edges, [0xbd, 0xb6, 0xa8]),
            ] {
                if arrays.index.is_empty(){continue;}
                let mut mesh = arrays.mesh(color)?;
                crate::render_roles::mark(&mut mesh, crate::render_roles::Role::GroundTread)?;
                world.surface_triangles += mesh.vertices.len() / 3;
                physics::append(&mut world.mesh, mesh, captured,render_profile)?;
            }
            if source_ground && let Some(fit)=world.underpass.as_deref() {
                let rails=crate::bridge_walk::rails::prepare(fit, world.index.reference(), source_cancel)?;
                world.surface_triangles+=rails.vertices.len()/3;
                physics::append(&mut world.mesh,rails,captured,render_profile)?;
            }
        }
        // Visible bounded-play perimeter, so the collision boundary isn't invisible.
        for (a, b) in if perimeter {
            vec![
                ([bounds[0], bounds[1]], [bounds[2], bounds[1]]),
                ([bounds[2], bounds[1]], [bounds[2], bounds[3]]),
                ([bounds[2], bounds[3]], [bounds[0], bounds[3]]),
                ([bounds[0], bounds[3]], [bounds[0], bounds[1]]),
            ]
        } else {
            Vec::new()
        } {
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let steps = (len / 2.).ceil() as usize;
            for n in 0..steps {
                let u = n as f64 / steps as f64;
                let v = (n + 1) as f64 / steps as f64;
                let p = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u];
                let q = [a[0] + (b[0] - a[0]) * v, a[1] + (b[1] - a[1]) * v];
                let h = world.ground(p[0], p[1]);
                let k = world.ground(q[0], q[1]);
                let c = if n % 2 == 0 {
                    [0.8, 0.40, 0.025]
                } else {
                    [0.1, 0.11, 0.12]
                };
                let points = [
                    point(p, h),
                    point(q, k),
                    point(q, k + 0.7),
                    point(p, h + 0.7),
                ];
                world.mesh.triangle([points[0], points[1], points[2]], c);
                world.mesh.triangle([points[0], points[2], points[3]], c);
                world.mesh.triangle([points[2], points[1], points[0]], c);
                world.mesh.triangle([points[3], points[2], points[0]], c);
            }
        }
        world.base_grid_digest=crate::asset_hash::sha256(&world.cells);
        Ok(world)
    }
    fn surface_triangle(
        &self,
        mesh: &mut Mesh,
        p: [[f64; 2]; 3],
        color: [f32; 3],
        lift: f64,
        cut_index: &mut Option<crate::terrain_cut::Index>,
    ) -> Result<()> {
        self.surface_source(p, lift, cut_index, &mut |t| {
            ensure!(
                mesh.vertices.len() + 3
                    <= crate::MAX_ASSET_BYTES * 4 / std::mem::size_of::<crate::Vertex>(),
                "terrain mesh exceeds byte budget"
            );
            mesh.triangle(t.map(|p| point([p[0], p[1]], p[2])), color);
            Ok(())
        })
    }
    fn surface_source(
        &self,
        mut p: [[f64; 2]; 3],
        lift: f64,
        cut_index: &mut Option<crate::terrain_cut::Index>,
        emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        if let Some(tin)=&self.tin {
            return tin.surface_source(p, lift, self.index.reference(),
                !self.tiles[0].metadata.magistrala.is_empty() || self.tiles[0].metadata.bulhar
                    || self.tram_parts.near_ramp(&p),
                |point, label, h| self.tin_profile(point, label, h), emit);
        }
        if cross(p[0], p[1], p[2]) < 0. {
            p.swap(1, 2);
        }
        let lo = [
            p.iter().map(|v| v[0]).fold(f64::INFINITY, f64::min),
            p.iter().map(|v| v[1]).fold(f64::INFINITY, f64::min),
        ];
        let hi = [
            p.iter().map(|v| v[0]).fold(f64::NEG_INFINITY, f64::max),
            p.iter().map(|v| v[1]).fold(f64::NEG_INFINITY, f64::max),
        ];
        // Intersect with displayed height-field triangles, avoiding terrain breakthrough
        // without recursively subdividing the many long, narrow road polygon ears.
        for tile in &self.tiles {
            let b = tile.metadata.r#box;
            let g = &tile.grid;
            if hi[0] < b[0] || lo[0] > b[2] || hi[1] < b[1] || lo[1] > b[3] {
                continue;
            }
            let range = |axis: usize| {
                let a = (((lo[axis] - b[axis]) / g.step).floor() as isize)
                    .clamp(0, g.n as isize - 2) as usize;
                let z = (((hi[axis] - b[axis]) / g.step).floor() as isize)
                    .clamp(0, g.n as isize - 2) as usize;
                a..=z
            };
            for j in range(1) {
                for i in range(0) {
                    let x = b[0] + i as f64 * g.step;
                    let y = b[1] + j as f64 * g.step;
                    if x >= b[2] || y >= b[3] {
                        continue;
                    }
                    let u = (x + g.step).min(b[2]);
                    let v = (y + g.step).min(b[3]);
                    for cell in [[[x, y], [u, y], [x, v]], [[u, y], [u, v], [x, v]]] {
                        let mut poly = p.to_vec();
                        for edge in 0..3 {
                            poly = clip(&poly, cell[edge], cell[(edge + 1) % 3]);
                            if poly.len() < 3 {
                                break;
                            }
                        }
                        if poly.len() < 3 {
                            continue;
                        }
                        let hs = cell.map(|[x, y]| g.sample(x - b[0], y - b[1]));
                        let area = cross(cell[0], cell[1], cell[2]);
                        let at = |q: [f64; 2]| {
                            let h = (cross(q, cell[1], cell[2]) * hs[0]
                                + cross(cell[0], q, cell[2]) * hs[1]
                                + cross(cell[0], cell[1], q) * hs[2])
                                / area;
                            [q[0], q[1], h + lift]
                        };
                        for n in 1..poly.len() - 1 {
                            if cross(poly[0], poly[n], poly[n + 1]) > 1e-9 {
                                if self.perimeter {
                                    emit([at(poly[0]), at(poly[n]), at(poly[n + 1])])?;
                                } else {
                                    self.drape_source(
                                        [poly[0], poly[n], poly[n + 1]],
                                        lift,
                                        cut_index,
                                        emit,
                                    )?;
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn lattice_mesh(&self, cut_index: &mut Option<crate::terrain_cut::Index>) -> Result<Mesh> {
        let mut mesh = Mesh::default();
        let color = [crate::linear(145), crate::linear(158), crate::linear(122)];
        self.lattice_source(cut_index, &mut |t| {
            ensure!(
                mesh.vertices.len() + 3
                    <= crate::MAX_ASSET_BYTES * 4 / std::mem::size_of::<crate::Vertex>(),
                "terrain mesh exceeds byte budget"
            );
            mesh.triangle(t.map(|p| point([p[0], p[1]], p[2])), color);
            Ok(())
        })?;
        Ok(mesh)
    }
    fn lattice_source(
        &self,
        cut_index: &mut Option<crate::terrain_cut::Index>,
        emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        for tile in &self.tiles {
            let b = tile.metadata.r#box;
            let g = &tile.grid;
            for j in 0..g.n - 1 {
                for i in 0..g.n - 1 {
                    let x = b[0] + i as f64 * g.step;
                    let y = b[1] + j as f64 * g.step;
                    if x >= b[2] || y >= b[3] {
                        continue;
                    }
                    let u = (x + g.step).min(b[2]);
                    let v = (y + g.step).min(b[3]);
                    self.drape_source([[x, y], [u, y], [x, v]], 0., cut_index, emit)?;
                    self.drape_source([[u, y], [u, v], [x, v]], 0., cut_index, emit)?;
                }
            }
        }
        Ok(())
    }
    fn drape_source(
        &self,
        triangle: [[f64; 2]; 3],
        lift: f64,
        cut_index: &mut Option<crate::terrain_cut::Index>,
        emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        let t = &self.tiles[0].metadata;
        let sides = crate::steps::Sides::new(
            t.terraces.as_deref(),
            t.areas.get("water").map_or(&[][..], Vec::as_slice),
        );
        let pieces = if let (Some(index), Some(sides)) = (cut_index.as_mut(), &sides) {
            index
                .cut(
                    triangle.map(|p| crate::terrain_cut::Vertex { p, alpha: 0. }),
                    |x, y| sides.at(x, y),
                )?
                .into_iter()
                .map(|(side, tri)| (Some(side), tri.map(|v| v.p)))
                .collect::<Vec<_>>()
        } else {
            vec![(None, triangle)]
        };
        ensure!(
            pieces.len() <= crate::MAX_ASSET_BYTES / 72,
            "terrain mesh exceeds byte budget"
        );
        for (side, tri) in pieces {
            if side.is_some_and(|s|s!=0) && let Some(base)=cut_index.as_mut().and_then(|i|i.collecting.as_mut()){
                for p in tri {base.add(p)?;}
            }
            let positions = tri.map(|p| {
                let h = crate::steps::edge_height(
                    |x, y, s| self.base_ground_on(x, y, s),
                    t.r#box,
                    2.,
                    p[0],
                    p[1],
                    side,
                );
                [p[0], p[1], h + lift]
            });
            emit(positions)?;
        }
        Ok(())
    }
    /// Same actual retained Source sampler used by captured barriers, including
    /// genuine tile-edge lattice fallback. Cold mapped-picture preparation only.
    pub(crate) fn mapped_fence_height(&self, x:f64, y:f64)->f64 {
        self.capture_height(x,y)
    }
    /// Source Boats.reachable's fence-only shoreline test. Walls/buildings are
    /// tested separately by its exact bank cell/height probes. No raster carve.
    pub fn pavement_fences_blocked(&self,x:f64,y:f64,r:f64)->bool{self.boat_fences_blocked(x,y,r,0.)}
    pub(crate) fn boat_fences_blocked(&self,x:f64,y:f64,r:f64,up:f64)->bool {
        if ![x,y,r,up].into_iter().all(f64::is_finite)||r<0.{return true;}
        if let Some(state)=self.fence_sections.get(){return state.blocks(x,y,r,up);}
        for tile in &self.tiles {
            let b=tile.metadata.r#box;let reach=r+0.4;
            if x+reach<b[0]||y+reach<b[1]||x-reach>b[2]||y-reach>b[3]{continue;}
            for fence in &tile.metadata.fences {
                let hedge=fence.kind=="hedge";
                let h=crate::mapped_fences::source_height(&fence.kind,fence.h);
                if up+0.6>=h&&!hedge{continue;}
                let reach=r+if hedge{0.4}else{0.};
                for pair in fence.pts.windows(2){let(a,b)=(pair[0],pair[1]);
                    if x+reach<a[0].min(b[0])||x-reach>a[0].max(b[0])||y+reach<a[1].min(b[1])||y-reach>a[1].max(b[1]){continue;}
                    let(dx,dy)=(b[0]-a[0],b[1]-a[1]);let den=dx*dx+dy*dy;
                    let t=(((x-a[0])*dx+(y-a[1])*dy)/if den==0.{1.}else{den}).clamp(0.,1.);
                    if (a[0]+dx*t-x).hypot(a[1]+dy*t-y)<reach{return true;}
                }
            }
        }
        false
    }
    pub fn lamp_mount(&self,x:f64,y:f64)->Option<[f64;4]> {
        self.deck_fit()?.lamp_mount(x,y,self.index.reference())
    }
    /// Source Lamps.height uses terrainAt BEFORE the kerb drop. Absence is
    /// explicit: the raw sampler's outside-zero is never a placement proof.
    pub fn lamp_terrain(&self, x: f64, y: f64) -> Option<f64> {
        if ![x,y].into_iter().all(f64::is_finite) || !self.tiles.iter().any(|t| {
            let b=t.metadata.r#box; x>=b[0]&&y>=b[1]&&x<b[2]&&y<b[3]
        }) { return None; }
        let h=self.base_ground_on(x,y,None); h.is_finite().then_some(h)
    }
    /// WeatherFx mistGround/mistWater: actual Source pre-kerb terrain, with
    /// the authenticated water side selected at a quay. Missing is explicit.
    pub fn weather_terrain(&self,x:f64,y:f64,on_water:bool)->Option<f64>{
        self.lamp_terrain(x,y)?;let h=self.base_ground_on(x,y,on_water.then_some(1));h.is_finite().then_some(h)
    }
    /// Source grass and roots only need presence, including railway spans.
    pub fn positive_deck_at(&self, x: f64, y: f64) -> Option<bool> {
        self.level_grids_ready().then(|| self.levels.iter().zip(&self.tiles[0].metadata.structures)
            .any(|(l, s)| s.level > 0 && l.mask.at(x, y)))
    }
    /// Lamps use lowestBridge and levelAt, including its pre-kerb terrain
    /// value at the fringe of a complete, sparse bridge lattice.
    pub fn lamp_deck(&self, x: f64, y: f64) -> Result<Option<f64>> {
        let terrain = self.lamp_terrain(x, y).context("lamp terrain owner missing")?;
        let tile = &self.tiles[0].metadata;
        ensure!(self.levels.len() == tile.structures.len(), "lamp declared bridge grids pending");
        let lowest = self.levels.iter().zip(&tile.structures)
            .filter(|(l, s)| s.kind == crate::levels::Kind::Bridge && s.level > 0 && l.mask.at(x, y))
            .min_by_key(|(_, s)| s.level);
        // Reject a railway before sampling. Never promote a higher crossing.
        let tracks = tile.bridge_tracks.as_deref().unwrap_or_default();
        Ok(lowest.filter(|(_, s)| !tracks.iter().any(|r| {
            r.level == s.level && r.distance(x, y) <= 5.
        })).map(|(l, s)| {
            let h = self.unmasked_level_height(l, s, x, y);
            if h.is_finite() { h } else { terrain }
        }))
    }
    /// Source Tiles.statueFixtures nearest declared positive deck, in source order.
    /// A missing tile/grid is not a substitute floor for visual fixtures.
    pub fn charles_statue_grids_ready(&self)->bool{self.level_grids_ready()}
    pub fn level_grids_ready(&self)->bool{self.tiles.len()==1&&self.levels.len()==self.tiles[0].metadata.structures.len()}
    pub fn charles_statue_deck(&self, point:[f64;2])->Result<Option<f64>> {
        ensure!(self.tiles.len()==1 && self.levels.len()==self.tiles[0].metadata.structures.len(),"Charles declared deck preparation pending");
        let b=self.bounds;
        for r in 0..=6 {for a in 0..if r==0{1}else{12} {
            let angle=f64::from(a)*std::f64::consts::PI/6.;let x=point[0]+angle.cos()*f64::from(r);let y=point[1]+angle.sin()*f64::from(r);
            if x<b[0]||y<b[1]||x>=b[2]||y>=b[3]{continue;}
            for (l,s) in self.levels.iter().zip(&self.tiles[0].metadata.structures){if s.level<=0||!l.mask.at(x,y){continue;}let h=self.unmasked_level_height(l,s,x,y);if h.is_finite(){return Ok(Some(h));}}
        }}Ok(None)
    }
    pub fn ground(&self, x: f64, y: f64) -> f64 {
        self.ground_on(x, y, None)
    }
    /// Complete canonical raw roofs, independent of fine material/Shell requests.
    /// A Ready value includes genuine empty contributors; per-point absence is
    /// still rooftop_owned == -Infinity. No allocation occurs in this query.
    pub fn source_roof_readiness(&self)->crate::roof_surface::SourceRoofReadiness {
        use crate::roof_surface::SourceRoofReadiness as R;
        if self.tiles.len()!=1||self.source_metadata_digest==[0;32]{return R::MissingInputs;}
        let tile=&self.tiles[0].metadata;
        if tile.ipr.is_some()&&self.source_ipr_digest.is_none(){return R::MissingIpr;}
        if self.source_osm_expected&&self.osm_buildings.as_ref().is_none_or(|p|!p.belongs(self)){return R::MissingOsm;}
        let Some(expected)=self.source_landmarks_expected else{return R::MissingInputs;};
        if !self.landmarks.errors.is_empty()||expected>0&&(!self.landmarks.attempted||self.landmarks.sites().count()!=expected){return R::MissingLandmark;}
        if self.source_shelters_expected&&self.shelters.as_ref().is_none_or(|p|!p.owns(self)){return R::MissingShelter;}
        R::Ready
    }
    /// Roofs belonging to this world, including faces extending into a neighbour.
    /// The streaming host combines the source 3x3 home-tile neighbourhood.
    pub fn rooftop_owned(&self, x: f64, y: f64) -> f64 {
        self.roofs.at(x,y).max(self.shelters.as_ref().map_or(f64::NEG_INFINITY,|s|s.roof_at(x,y))).max(self.landmarks.sites().map(|p|p.model.roofs.at(x,y)).fold(f64::NEG_INFINITY,f64::max))
    }
    pub fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        self.tiles.iter().zip(&self.water).find_map(|(t, w)| {
            let [a, b, c, d] = t.metadata.r#box;
            (x >= a && y >= b && x < c && y < d).then(|| w.at(x, y))
        })
    }
    /// Explicit terrain-side sampling keeps opposite banks/terraces distinct at
    /// their shared outline. This precedes the road/structure height wrappers.
    pub fn ground_on(&self, x: f64, y: f64, side: Option<u8>) -> f64 {
        let h = self.base_ground_on(x, y, side);
        let h = h - self
            .kerbs
            .as_ref()
            .map_or(0., |k| k.drop_at(x, y).unwrap_or(f64::NAN));
        if side.unwrap_or(0)!=0 || !h.is_finite(){return h}
        self.landmarks.sites().filter_map(|s|s.model.floor.as_deref()).fold(h,|h,f|f.height(x,y,h))
    }
    fn base_ground_on(&self,x:f64,y:f64,side:Option<u8>)->f64{
        let h=weather_projection::base(self.perimeter,&self.grades,||&self.tiles[0].metadata.magistrala,
            ||self.surveyed(x,y,side,||self.raw_ground_on(x,y,side)),[x,y],side,self.index.reference());
        let h=self.after_grade([x,y],side,h);
        self.landing_base(x,y,side,h)
    }
    // Shared by point samples, clipped roads and the TIN vertices used
    // both as a collision witness and as the default terrain picture.
    fn after_grade(&self,point:[f64;2],side:Option<u8>,h:f64)->f64{
        let h=crate::bridge_walk::after_grade(self.underpass.as_deref(),point,side,self.index.reference(),h);
        let h = if side.unwrap_or_default() == 0 {
            self.tram_parts.grade(point[0], point[1], h)
        } else { h };
        if self.tiles[0].metadata.bulhar && side.unwrap_or_default()==0 {
            let [x,y]=point;
            crate::bulhar::approach(x,y,h,||self.tram_depth(x,y,false))
        }else{h}
    }
    fn landing_base(&self,x:f64,y:f64,side:Option<u8>,h:f64)->f64{        if self.landings.is_empty()&&self.tram_parts.no_tips(){return h}
        // Consumers apply their own kerb term after the shared terrain sample.
        let depth=self.tram_depth(x,y,false);
        let z=crate::path_bridges::sample(&self.landings,x,y,side,h-depth);
        self.tram_parts.sample(x,y,side,z)+depth
    }
    /// Source tiles.ts tinRelief's `sample`: tinSampler over this tile's TIN,
    /// heightSampler's clamped lattice (labels, terraces, step lines) off it,
    /// before the road/kerb/grade wrappers. Read-only; the ground_relief bake.
    pub fn needs_tunnel_cut(&self,x:f64,y:f64,level:i32)->bool {
        level<0 && !self.deck_fit().is_some_and(|fit|fit.in_box_pass(x,y,level))
    }
    pub(crate) fn deck_fit(&self)->Option<&crate::terrain_fit::Fit>{self.tin.as_ref()?.fit.as_deref()}
    pub(crate) fn deck_finish(&self,d:usize,x:f64,y:f64,h:f64)->f64{
        let terrain=|u,v|self.deck_terrain(u,v);
        let height=|u,v|{
            let h=self.declared_level_sample(d,u,v).unwrap_or(f64::NAN);
            if h.is_nan(){terrain(u,v)}else{h}
        };
        let (lift,off)=self.deck_ends.get(d).map_or((1.,0.),|ends|ends.meet(x,y,&height,&terrain));
        let level=self.tiles[0].metadata.structures[d].level;
        let divided=self.tiles[0].metadata.native_paint.as_ref().is_some_and(|p|p.decks.iter().any(|r|r.level==level&&r.divided));
        let approach=if divided{0.012}else{self.deck_fit().map_or(0.12,|fit|fit.approach_lift(level,x,y))};
        h + off + approach * lift * self.tram_parts.deck_lift(x, y, level)
    }
    pub(crate) fn terrain_detail(&self,x:f64,y:f64)->Option<(bool,bool,u8)>{
        self.tin.as_ref()?.fit.as_ref()?.detail(x,y)
    }
    pub(crate) fn fit_trees(&self,trees:&mut [Vec<f64>])->Result<()>{
        if let Some(fit)=self.tin.as_ref().and_then(|t|t.fit.as_ref()){fit.trim(trees)?}
        Ok(())
    }
    pub(crate) fn relief_sample(&self, x: f64, y: f64, side: Option<u8>) -> f64 {
        if let Some(tin) = &self.tin
            && let Some(h) = tin.sample(x, y, side, self.index.reference())
        {
            return h;
        }
        let t = &self.tiles[0];
        let b = t.metadata.r#box;
        self.terrain_samplers.first().map_or_else(
            || t.grid.sample(x - b[0], y - b[1]),
            |s| {
                s.sample(
                    &t.grid,
                    t.metadata.terraces.as_deref().unwrap_or_default(),
                    [b[0], b[1]],
                    x,
                    y,
                    side,
                )
            },
        )
    }
    /// tinSampler's labelAt; None without a TIN or off its triangles.
    pub(crate) fn relief_label(&self, x: f64, y: f64) -> Option<u8> {
        self.tin.as_ref().and_then(|t| t.label_at(x, y))
    }
    /// Whether this prepared world's render relief uses genuine survey TIN data.
    pub fn relief_has_tin(&self) -> bool {
        self.tin.is_some()
    }
    fn surveyed(&self, x: f64, y: f64, side: Option<u8>, raw: impl Fn() -> f64) -> f64 {
        let raw=||crate::road_height::terrain(self.road_profile.as_ref(),[x,y],side,&raw);
        let Some(fits) = &self.survey else { return raw() };
        fits.terrain([x,y], side, &self.terrain_samplers[0],
            self.tiles[0].metadata.terraces.as_deref().unwrap_or_default(), raw)
    }
    fn raw_ground_on(&self,x:f64,y:f64,side:Option<u8>)->f64{
        weather_projection::raw(self.tin.as_ref(),self.index.reference(),&self.terrain_samplers,self.tiles.iter().map(|t|weather_projection::TileView{bounds:t.metadata.r#box,grid:&t.grid,terraces:t.metadata.terraces.as_deref().unwrap_or_default()}),[x,y],side)
    }
    fn add_steps(
        &mut self,
        mut capture: Option<&mut crate::physics_source::Collector<'_>>,
        render_profile:crate::ground_work::Profile,
        support_only: bool,
    ) -> Result<()> {
        let doors = self.door_lines();
        let record = |edges: &[crate::steps::Edge], rails: &mut Vec<[[f64;3];2]>,
                      cells: &mut [u8], placement: &mut [u64]| -> Result<()> {
            for e in edges.iter().filter(|e|e.railing){
                let at=|[x,y]:[f64;2],h|[x+0.1*e.nx,y+0.1*e.ny,h];
                rails.try_reserve(1)?;
                rails.push([at(e.a,e.ha),at(e.b,e.hb)]);
            }
            let geo = crate::raster::Geo::from_bounds(self.bounds);
            crate::steps::stamp_with_placement(edges, cells, placement, self.width, self.height, |x, y| {
                if self.source_ground { geo.south_pixel(self.height,x,y) }
                else { [(x - self.bounds[0]) * 2., (y - self.bounds[1]) * 2.] }
            })?;
            Ok(())
        };
        for tile in &self.tiles {
            let metadata = &tile.metadata;
            let water = metadata.areas.get("water").map_or(&[][..], Vec::as_slice);
            let Some(sides) = crate::steps::Sides::new(metadata.terraces.as_deref(), water) else {
                continue;
            };
            let bounds = metadata.r#box;
            let raw = |x, y, side| self.base_ground_on(x, y, side);
            let mut edges = crate::steps::landing_edges(
                &sides,
                |x, y, s| raw(x, y, Some(s)),
                bounds,
                &crate::roads::crossers(tile),
                &self.landings,
            )?;
            // The deck masking below changes only the parapet flag.
            // Occupancy and rail endpoints need the original landing edges.
            if support_only {
                record(&edges, &mut self.landing_rails, &mut self.cells, &mut self.placement)?;
                continue;
            }
            let capture_walls = capture.is_some();
            let mut source = |t| -> Result<()> {
                if let Some(c) = capture.as_deref_mut() {
                    c.triangle(
                        crate::physics_source::Kind::StepWall,
                        crate::physics_source::Provenance::StepWall,
                        0,
                        crate::physics_source::Role::Solid,
                        t,
                    )?;
                }
                Ok(())
            };
            let height = |x, y, s| crate::steps::edge_height(raw, bounds, 2., x, y, Some(s));
            let door = |x, y, ux, uy| self.door_height(&doors, x, y, ux, uy);
            let openings = doors.iter().any(|ways| !ways.is_empty());
            // The TIN may have no lattice stations at all. In that case
            // contacts still use the original two-metre fallback, even
            // when the displayed terrain has additional cut vertices.
            let mut walls = if self.display_spacing().is_some() && capture_walls {
                crate::steps::walls_with_source::<false>(
                    &sides, &self.physical_wall_cuts, height, bounds, openings, door, &mut source,
                )?;
                crate::steps::walls_with_source::<true>(
                    &sides, &self.wall_cuts, height, bounds, openings, door, &mut |_| Ok(()),
                )?
            } else {
                crate::steps::walls_with_source::<true>(
                    &sides, &self.wall_cuts, height, bounds, openings, door, &mut source,
                )?
            };
            // tileWorker.underDecks applies to the parapet geometry. The
            // original step remains in the stamping stream below.
            let mut deck_work=0usize;
            for e in edges.iter_mut().filter(|e|e.parapet){
                let x=(e.a[0]+e.b[0])/2.;
                let y=(e.a[1]+e.b[1])/2.;
                let top=e.ha.max(e.hb);
                for (s,l) in metadata.structures.iter().zip(&self.levels).filter(|(s,_)|s.level>0){
                    deck_work=deck_work.checked_add(1+s.polys.iter().flatten().map(Vec::len).sum::<usize>()).context("parapet coverage work")?;
                    ensure!(deck_work<=134_217_728,"parapet coverage bound");
                    if !s.polys.iter().any(|poly|in_polygon(poly,x,y)){continue;}
                    let h=self.unmasked_level_height(l,s,x,y);
                    if h>top-0.3&&h-top<2.5{e.parapet=false;break;}
                }
            }
            if let Some(c)=capture.as_deref_mut(){c.cold_source_work(deck_work)?;}
            let mut parapets = crate::steps::parapets_with_source(&edges, &mut |t| {
                if let Some(c)=capture.as_deref_mut(){
                    let mut work=0;
                    let covered=self.bridge_parapet_mask(t,&mut work);
                    c.cold_source_work(work)?;
                    c.triangle(crate::physics_source::Kind::StepWall,if covered{crate::physics_source::Provenance::BridgeGroundParapet}else{crate::physics_source::Provenance::StepWall},0,crate::physics_source::Role::Solid,t)?;
                }
                Ok(())
            })?;
            self.step_triangles += (walls.faces.vertices.len() + parapets.vertices.len()) / 3;
            record(&edges, &mut self.landing_rails, &mut self.cells, &mut self.placement)?;
            let place = crate::masonry::Place::new(metadata);
            crate::masonry::dress(&mut walls.faces, crate::masonry::Wall::Retaining, &place);
            crate::masonry::dress(&mut parapets, crate::masonry::Wall::Parapet, &place);
            crate::render_roles::mark(&mut walls.faces,crate::render_roles::Role::StepWall)?;
            physics::append(&mut self.mesh, walls.faces, capture.is_some(),render_profile)?;
            physics::append(&mut self.mesh, parapets, capture.is_some(),render_profile)?;
            if !walls.door_fills.vertices.is_empty() {
                walls.door_fills.visibility.push(crate::VisibilityRange {
                    vertices: 0..walls.door_fills.vertices.len(),
                    policy: crate::Visibility {
                        above_only: true,
                        ..Default::default()
                    },
                });
                physics::append(&mut self.mesh, walls.door_fills, capture.is_some(),render_profile)?;
            }
        }
        if let Some(c) = capture {
            let m = &self.tiles[0].metadata;
            if m.terraces.as_ref().is_some_and(|v| !v.is_empty())
                || m.areas.get("water").is_some_and(|v| !v.is_empty())
            {
                c.complete(crate::physics_source::Kind::StepWall)?;
            } else {
                c.absent(crate::physics_source::Kind::StepWall)?;
            }
        }
        Ok(())
    }
    pub fn standing_tree_blocked(&self,x:f64,y:f64,level:i32)->bool{level==0&&self.standing.as_ref().is_some_and(|s|s.occupancy.blocked(x,y))}
    pub fn blocked(&self,x:f64,y:f64)->bool{self.blocked_with_base(x,y,None)}
    pub fn blocked_with_base(&self,x:f64,y:f64,base:Option<bool>)->bool{base.unwrap_or_else(||self.base_blocked(x,y))||self.traffic_signs.get().is_some_and(|s|s.occupancy.blocked(x,y))||self.standing_tree_blocked(x,y,0)||self.shelters.as_ref().is_some_and(|s|s.overlay_cell(0,x,y,0)==255)}
    pub fn base_index(&self,x:f64,y:f64)->Option<usize>{
        if self.source_ground {
            return crate::raster::Geo::from_bounds(self.bounds).south_index(self.width,self.height,x,y);
        }
        let col=((x-self.bounds[0])*2.).floor();
        let row=((y-self.bounds[1])*2.).floor();
        (col>=0. && row>=0. && col<self.width as f64 && row<self.height as f64)
            .then(||row as usize*self.width+col as usize)
    }
    fn base_blocked(&self, x: f64, y: f64) -> bool {
        if !self.pristine_base_blocked(x,y){return false;}
        if !self.fence_only.is_empty() && x>=self.bounds[0] && y>=self.bounds[1] && x<self.bounds[2] && y<self.bounds[3]{
            let Some(index)=self.base_index(x,y) else{return true;};
            let col=index%self.width;
            let row=index/self.width;
            if self.fence_raster_at(index)
                && let Some(state)=self.fence_sections.get() && state.count()>0
            {
                let cx=self.bounds[0]+(col as f64+0.5)*0.5;
                let south=if self.source_ground {crate::raster::Geo::from_bounds(self.bounds).south_edge(self.height)}else{self.bounds[1]};
                let cy=south+(row as f64+0.5)*0.5;
                // The old point stroke can mark a corner up to sqrt(2)/4 m
                // from the centre. Leave unrelated cells bit-for-bit intact.
                if state.sections().iter().enumerate().any(|(i,s)|state.fall(i).is_some() && s.blocks(cx,cy,0.354,-1.)){
                    return state.blocks(x,y,0.15,0.);
                }
            }
        }
        true
    }
    fn pristine_base_blocked(&self, x: f64, y: f64) -> bool {
        let margin = if self.perimeter { 0.5 } else { 0. };
        if !x.is_finite()
            || !y.is_finite()
            || x < self.bounds[0] + margin
            || y < self.bounds[1] + margin
            || x >= self.bounds[2] - margin
            || y >= self.bounds[3] - margin
        {
            return true;
        }
        self.base_index(x,y).is_none_or(|i|self.cells[i]!=0)
    }
    pub(crate) fn sign_base_grid(&self)->(&[u8],usize,usize){(&self.cells,self.width,self.height)}
    pub fn traffic_sign_revision(&self)->u64{self.traffic_signs.get().map_or(0,|s|s.occupancy.revision())}
    pub(crate) fn source_metadata_digest(&self)->[u8;32]{self.source_metadata_digest}
    pub(crate) fn source_ipr_digest(&self)->Option<[u8;32]>{self.source_ipr_digest}
    /// Borrow the existing accepted Native base raster, before the separately
    /// owned standing-tree and shelter overlays. No Source tileGrid equivalence
    /// or extra collision authority is implied by this parking query.
    /// Source shade.sample for cold parking, including the SAME clamped edge
    /// lattice used by the actual f64 ground producer. This does not certify
    /// playable support outside a current tile/collider footprint.
    pub(crate) fn parking_source_height(&self,x:f64,y:f64)->f64{self.capture_height(x,y)}
    pub(crate) fn placement_at(&self, index: usize) -> bool {
        // The compact grid includes step walls at construction time.
        // Ordinary probes touch just one raster.
        self.placement.get(index / 64)
            .map_or_else(|| self.cells[index] != 0, |word| word & (1 << (index % 64)) != 0)
    }
    fn placement_blocked(&self, x: f64, y: f64) -> bool {
        if self.placement.is_empty() {
            return self.pristine_base_blocked(x,y);
        }
        !(x>=self.bounds[0] && y>=self.bounds[1] && x<self.bounds[2] && y<self.bounds[3])
            || self.base_index(x,y).is_none_or(|i| self.placement_at(i))
    }
    pub fn placement_raw(&self, x: f64, y: f64, furniture: u8) -> u8 {
        self.tile_cell(x,y,Some(self.placement_blocked(x,y)),true,furniture)
    }
    pub fn parking_pristine_base_blocked(&self,x:f64,y:f64)->bool{self.isolated.contains(x,y)||self.placement_blocked(x,y)||self.traffic_signs.get().is_some_and(|s|s.occupancy.pristine_blocked(x,y))}
    pub(crate) fn parking_base_blocked(&self, x: f64, y: f64) -> bool {
        self.isolated.contains(x,y)||self.placement_blocked(x,y)||self.traffic_signs.get().is_some_and(|s|s.occupancy.blocked(x,y))
    }
    pub(crate) fn landmark_base_grid(&self) -> &[u8] { &self.cells }
    pub fn landmark_base_grid_digest(&self)->[u8;32]{self.base_grid_digest}
    /// Registered fence sections have their own Source player probe. Keep the
    /// pristine constructor grid and every overlapping non-fence solid intact.
    pub fn walker_cell_with_base(&self,x:f64,y:f64,level:i32,z:f64,base:Option<bool>)->u8 {
        self.project_cell(x,y,level,z,self.tile_cell(x,y,base,true,0))
    }
    /// The tile's own grid before deck clearance or facade steps. A courtyard
    /// participates in truthy probes but is not a wall for the bridge tracker.
    pub fn tile_cell(&self, x:f64, y:f64, base:Option<bool>, separate_fences:bool, furniture:u8)->u8 {
        if !(x>=self.bounds[0] && y>=self.bounds[1] && x<self.bounds[2] && y<self.bounds[3]) {
            return 255;
        }
        let base = base.or_else(|| (separate_fences && self.fence_sections.get().is_some()
            && self.fence_raster_only(x,y)).then_some(false));
        if self.blocked_with_base(x,y,base) { 255 }
        else if furniture != 0 { furniture }
        else if self.isolated.contains(x,y) { 254 } else { 0 }
    }
    fn fence_raster_only(&self,x:f64,y:f64)->bool{
        if self.fence_only.is_empty() || !(x>=self.bounds[0]&&y>=self.bounds[1]&&x<self.bounds[2]&&y<self.bounds[3]){return false;}
        self.base_index(x,y).is_some_and(|index|self.fence_raster_at(index))
    }
    fn fence_raster_at(&self, index: usize) -> bool {
        // Step edges stamp 255 AFTER the legacy panel stroke (1). Even
        // removal of a registered section cannot open a retaining wall.
        self.cells.get(index) == Some(&1)
            && self.fence_only.get(index/64).is_some_and(|word|word&(1<<(index%64))!=0)
    }
    /// tiles.ts grid.at, for readers with no level. Standing sections are
    /// tested separately by Crowd.blocked at the actual radius and height.
    /// Never use this projection for level-aware movement or Rapier contacts.
    pub fn crowd_grid_at(&self, x: f64, y: f64, furniture: u8) -> u8 {
        let raw = self.placement_raw(x,y,furniture);
        if raw == 0 || self.levels.is_empty() || self.tiles.len() != 1 {
            return raw;
        }
        crowd_deck_cell(raw, x, y, self.levels.iter().zip(&self.tiles[0].metadata.structures)
            .map(|(level, structure)| (structure.level, &level.mask)))
    }
    pub fn cell_at_with_base(&self, x:f64,y:f64,level:i32,z:f64,base:Option<bool>)->u8 {
        self.cell_at_base(x,y,level,z,base)
    }
    pub fn level_height(&self, x: f64, y: f64, number: i32) -> f64 {
        if number == sop_core::support::ROOFTOP {
            return self.rooftop_owned(x, y);
        }
        if number == 0 {
            return self.ground(x, y);
        }
        let h = self.raw_level_height(x, y, number);
        if h.is_finite() {
            return h;
        }
        if self
            .levels
            .iter()
            .zip(&self.tiles[0].metadata.structures)
            .any(|(l, s)| s.level == number && l.mask.at(x, y))
        {
            self.ground(x, y)
        } else {
            f64::NAN
        }
    }
    /// Source land worker samples EVERY declared bridge groundAt (unmasked),
    /// then takes only its positive height above actual terrain. No guessed room.
    /// Under a deck whose height the map lacks there is no room for a tree: refusing the whole
    /// tile over one left the streets around it without furniture, and the game waiting for it.
    pub fn standing_tree_room(&self,x:f64,y:f64)->Result<crate::tree_instances::Room,crate::tree_instances::Error>{
        use crate::tree_instances::{Room,Error};
        let ground=self.ground(x,y);if !ground.is_finite()||self.levels.len()!=self.tiles[0].metadata.structures.len(){return Err(Error::Room);}
        const UNKNOWN_DECK: f64 = 0.01;
        let mut room=f64::INFINITY;
        for (l,s) in self.levels.iter().zip(&self.tiles[0].metadata.structures){if s.kind!=crate::levels::Kind::Bridge{continue;}let h=self.unmasked_level_height(l,s,x,y);if !h.is_finite(){if l.mask.at(x,y){room=UNKNOWN_DECK;}continue;}let d=h-ground;if d>0.{room=room.min(d);}}
        Ok(if room.is_finite(){Room::Clearance(room)}else{Room::NoDeck})
    }
    pub fn raw_level_height(&self, x: f64, y: f64, number: i32) -> f64 {
        if number == 0 {
            return self.ground(x, y);
        }
        let meta = &self.tiles[0].metadata;
        for (l, s) in self.levels.iter().zip(&meta.structures) {
            if s.level != number || !l.mask.at(x, y) {
                continue;
            }
            return self.unmasked_level_height(l, s, x, y);
        }
        f64::NAN
    }
    // Geometry samples the original sampler at polygon vertices, including their
    // outward edge. The collision mask applies to queries, not to mesh draping.
    fn unmasked_level_height(
        &self,
        l: &crate::levels::Level,
        s: &Structure,
        x: f64,
        y: f64,
    ) -> f64 {
        if s.level == -1 && self.tiles[0].metadata.bulhar
            && let Some(h) = crate::bulhar::floor(x,y)
        {
            return h;
        }
        let h = self.grades.sample(
            &self.tiles[0].metadata.magistrala,
            || {
                l.ramps.sample(
                    &s.ramps,
                    || l.grid.sample(x, y),
                    x,
                    y,
                    self.index.reference(),
                )
            },
            [x, y],
            s.level,
            None,
            self.index.reference(),
        );
        self.tram_parts.deck_height(x, y, s.level, h)
    }
    /// Actual declared native geometry/support inputs, without level-number
    /// aliasing or inventing a terrain fallback for a missing deck.
    pub(crate) fn declared_level(
        &self,
        index: usize,
    ) -> Option<(&crate::levels::Level, &Structure)> {
        Some((
            self.levels.get(index)?,
            self.tiles.first()?.metadata.structures.get(index)?,
        ))
    }
    pub(crate) fn declared_level_sample(&self, index: usize, x: f64, y: f64) -> Option<f64> {
        let (level, structure) = self.declared_level(index)?;
        Some(self.unmasked_level_height(level, structure, x, y))
    }
    fn add_bridges(&mut self) -> Result<()> {
        let mut mesh = self.bridge_mesh(None)?;
        self.structure_triangles = mesh.vertices.len() / 3;
        crate::render_roles::mark(&mut mesh, crate::render_roles::Role::BridgeSlab)?;
        self.mesh.append(mesh);
        Ok(())
    }
    /// Cold actual-level geometry, before Float32 upload. This does not seal a
    /// physics receipt or imply the other required World producers are ready.
    /// Source ground.ts uses the original terrain sampler where a declared
    /// level sample is NaN, including authored polygon edges. Capture uses the
    /// same producer; raw level/support queries remain separate.
    pub fn bridge_mesh_with_source(&self, emit: &mut BridgeSource<'_>) -> Result<Mesh> {
        self.bridge_mesh(Some(emit))
    }
    fn bridge_mesh(&self, mut source: Option<&mut BridgeSource<'_>>) -> Result<Mesh> {
        let tile = &self.tiles[0].metadata;
        let mut mesh = Mesh::default();
        let stone = crate::bridges::stone_levels(tile, &self.levels)?;
        let finish=crate::bridge_stone::Recipe::prepare(&self.index,tile)?;
        for (i,(l, s)) in self.levels.iter().zip(&tile.structures).enumerate() {
            if s.kind != crate::levels::Kind::Bridge {
                continue;
            }
            let terrain = |x, y| if self.source_ground {self.capture_height(x,y)}else{self.ground(x, y)};
            let height = |x, y| {
                let h = self.unmasked_level_height(l, s, x, y);
                if h.is_nan() { terrain(x, y) } else { h }
            };
            // Another bridge can share A26's level. Keep its original slab.
            let ordinary;
            let polys=if crate::rokytka::active(tile)&&s.polys.iter().any(crate::rokytka::span){
                mesh.append(crate::rokytka::layers(tile.r#box,s.level,height,source.as_deref_mut())?);
                if s.polys.len()==1{continue}
                ordinary=s.polys.iter().filter(|p|!crate::rokytka::span(p)).cloned().collect::<Vec<_>>();
                &ordinary
            }else{&s.polys};
            let geometry = if let Some(source) = source.as_deref_mut() {
                crate::bridges::slab_finished(polys,tile.r#box,&l.mask,height,terrain,stone.contains(&s.level),s.deck_surface.as_ref(),Some(&mut |part,tri|source(s.level,part,tri)),finish.as_ref(),self.deck_ends.get(i))?
            }else{
                crate::bridges::slab_finished(polys,tile.r#box,&l.mask,height,terrain,stone.contains(&s.level),s.deck_surface.as_ref(),None,finish.as_ref(),self.deck_ends.get(i))?
            };
            // Long bridges fill most of the append budget, spare capacity included.
            mesh.vertices.try_reserve_exact(geometry.vertices.len())?;
            mesh.append(geometry);
        }
        Ok(mesh)
    }
    fn level_floor(&self, l: &crate::levels::Level, s: &Structure, x: f64, y: f64) -> f64 {
        let h = self.unmasked_level_height(l, s, x, y);
        if h.is_nan() {
            if self.source_ground {self.capture_height(x,y)}else{self.ground(x,y)}
        } else { h }
    }
    fn tunnel_index(&self) -> Result<crate::tunnel_earth::Index> {
        let mut bores = Vec::new();
        for (l, s) in self.levels.iter().zip(&self.tiles[0].metadata.structures) {
            if s.kind == crate::levels::Kind::Tunnel {
                bores.extend(crate::tunnel_earth::prisms(&s.polys, |x, y| {
                    self.level_floor(l, s, x, y)
                })?);
            }
        }
        crate::tunnel_earth::Index::new(bores)
    }
    fn door_lines(&self) -> Vec<Vec<Vec<[f64; 2]>>> {
        let m = &self.tiles[0].metadata;
        m.structures
            .iter()
            .map(|s| {
                if s.kind != crate::levels::Kind::Tunnel {
                    return Vec::new();
                }
                m.drive
                    .iter()
                    .filter(|e| e.tunnel)
                    .flat_map(crate::roads::by_level)
                    .filter(|span| span.level.is_none_or(|l| l == s.level))
                    .flat_map(|span| crate::roads::clip_line(&span.pts, m.r#box))
                    .chain(m.walk.iter().filter(|e|e.tunnel&&e.pts.len()>1&&e.level.is_none_or(|v|v==s.level)).map(|e|e.pts.clone()))
                    .chain(m.station.as_ref().and_then(|s|s.bridge_tracks.as_ref()).or(m.bridge_tracks.as_ref()).into_iter().flatten().filter(|r|r.level<0&&r.level==s.level).map(|r|r.pts.clone()))
                    .chain(m.deck_rails.iter().flatten().filter(|r|r.level==s.level).map(|r|r.pts.clone()))
                    .collect()
            })
            .collect()
    }
    fn door_height(&self, ways: &[Vec<Vec<[f64; 2]>>], x: f64, y: f64, ux: f64, uy: f64) -> Option<crate::steps::Door> {
        for (k, (l, s)) in self
            .levels
            .iter()
            .zip(&self.tiles[0].metadata.structures)
            .enumerate()
        {
            if s.kind != crate::levels::Kind::Tunnel || ways[k].is_empty() || !s.polys.iter().any(|p| in_polygon(p, x, y))
            {
                continue;
            }
            let floor = self.unmasked_level_height(l, s, x, y);
            if floor.is_nan() {
                continue;
            }
            let mut best = f64::INFINITY;
            let mut direction = [0., 0.];
            for pts in &ways[k] {
                for pair in pts.windows(2) {
                    let a = pair[0];
                    let dx = pair[1][0] - a[0];
                    let dy = pair[1][1] - a[1];
                    let len2 = dx * dx + dy * dy;
                    if len2 < 1e-9 {
                        continue;
                    }
                    let u = (((x - a[0]) * dx + (y - a[1]) * dy) / len2).clamp(0., 1.);
                    let d = (x - a[0] - dx * u).powi(2) + (y - a[1] - dy * u).powi(2);
                    if d < best {
                        best = d;
                        let len = len2.sqrt();
                        direction = [dx / len, dy / len];
                    }
                }
            }
            if best.is_finite() && (ux * direction[0] + uy * direction[1]).abs() < 0.42 {
                let mut left=f64::INFINITY;
                let mut right=f64::INFINITY;
                for ring in s.polys.iter().flatten(){
                    for (i,a) in ring.iter().enumerate(){
                        let b=ring[(i+1)%ring.len()];
                        let u=(a[0]-x)*uy-(a[1]-y)*ux;
                        let v=(b[0]-x)*uy-(b[1]-y)*ux;
                        if (u>0.)==(v>0.){continue;}
                        let f=u/(u-v);
                        let d=(a[0]-x+f*(b[0]-a[0]))*ux+(a[1]-y+f*(b[1]-a[1]))*uy;
                        if d<0.{left=left.min(-d);}else{right=right.min(d);}
                    }
                }
                if left.min(right)<0.12{continue;}
                let width=(left+right)*(ux*direction[1]-uy*direction[0]).abs();
                let m=&self.tiles[0].metadata;
                let rail=m.station.as_ref().and_then(|s|s.bridge_tracks.as_ref()).or(m.bridge_tracks.as_ref()).into_iter().flatten().any(|r|r.level<0&&r.level==s.level);
                let height=4.4_f64.min(crate::tunnel_interior::clearance(width,0.)-0.12);
                return Some(crate::steps::Door{floor,direction,rail,height});
            }
        }
        None
    }
    pub fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        for (l, s) in self.levels.iter().zip(&self.tiles[0].metadata.structures) {
            if l.mask.at(x, y) {
                visit(s.level, self.level_height(x, y, s.level));
            }
        }
    }
    pub fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        self.cell_at_base(x,y,level,z,None)
    }
    fn cell_at_base(&self,x:f64,y:f64,level:i32,z:f64,base:Option<bool>)->u8 {
        self.project_cell(x,y,level,z,self.tile_cell(x,y,base,false,0))
    }
    /// tiles.ts cellAt. Every standing grid owner participates before a
    /// matching bridge or tunnel can open the query at the tracked height.
    pub fn project_cell(&self,x:f64,y:f64,level:i32,z:f64,cell:u8)->u8 {
        if level == sop_core::support::ROOFTOP {
            return if (self.rooftop_owned(x, y) - z).abs() <= sop_core::support::CLIMB {
                0
            } else {
                255
            };
        }
        if level == 0 && cell == 0 {
            return 0;
        }
        let mut open = false;
        self.each_level(x, y, &mut |_, h| {
            open |= (h - z).abs() < sop_core::support::CLIMB;
        });
        if open {
            return 0;
        }
        if level != 0 {
            if cell == 0 && (self.ground(x, y) - z).abs() < sop_core::support::CLIMB {
                0
            } else {
                255
            }
        } else {
            cell
        }
    }
    /// Actual render-producer f64 geometry, independent of physical capture and
    /// owned/pinned solely by this immutable World. Never cooking authority.
    pub fn render_ground_layers(&self)->Option<&[crate::physics_source::Layer]>{self.render_ground.as_ref().map(crate::physics_source::render_ground::Witness::layers)}
    /// Authored render-only Kerb line identity, scoped to this immutable World.
    pub(crate) fn render_ground_feature(&self,layer:usize,triangle:usize)->Option<u32>{self.render_ground.as_ref()?.feature(layer,triangle)}
    #[cfg(test)]
    pub(crate) fn render_ground_metadata_work(&self)->u64{self.render_ground.as_ref().map_or(0,crate::physics_source::render_ground::Witness::work)}
    pub fn retained_bytes(&self) -> Result<usize> {
        // Shared MapIndex is counted by the host once. Metadata's serde buffers are
        // estimated by serialised source bytes in PreparedTile, not omitted here.
        crate::streaming::checked_bytes([
            self.wall_cuts.bytes(),
            self.physical_wall_cuts.bytes(),
            self.render_ground.as_ref().map_or(0,crate::physics_source::render_ground::Witness::heap_bytes),
            self.render_bore.retained_bytes(),
            #[cfg(not(target_arch="wasm32"))]
            self.gutter_edges.capacity(),
            self.osm_buildings.as_ref().map_or(0,|p|p.retained_bytes()+2*std::mem::size_of::<usize>()),
            self.planned_furniture.capacity()*std::mem::size_of::<crate::furniture_placement::Spot>(),
            self.built_up.capacity()*std::mem::size_of::<crate::built_up::Receipt>(),
            self.landmarks.retained_bytes(),
            self.traffic_signs.get().map_or(0,|s|s.retained_bytes()),
            self.traffic_signs_error.get().map_or(0,String::capacity),
            self.shelters.as_deref().map_or(0,crate::stop_shelters::Prepared::retained_bytes),
            self.mesh.vertices.capacity() * std::mem::size_of::<crate::Vertex>(),
            self.mesh.double_sided.capacity() * std::mem::size_of::<std::ops::Range<usize>>(),
            self.mesh.visibility.capacity() * std::mem::size_of::<crate::VisibilityRange>(),
            self.mesh.materials.capacity() * std::mem::size_of::<crate::MaterialRange>(),
            self.mesh.render_roles.capacity() * std::mem::size_of::<crate::render_roles::Range>(),
            self.wall_and_rail_bytes, self.villa_fences.capacity()*size_of::<crate::villa_fences::Piece>(), self.cells.capacity(),self.placement.capacity()*size_of::<u64>(),self.isolated.bytes(),self.fence_only.capacity()*size_of::<u64>(),
            self.passages.retained_bytes(),
            self.standing.as_ref().map_or(0,crate::standing_trees::Prepared::heap_bytes),
            self.standing_error.as_ref().map_or(0,String::capacity),
            self.kerbs.as_ref().map_or(0, |k| k.retained_bytes()),
            self.carriageway_bytes(),
            self.tin.as_ref().map_or(0, crate::tin::Tin::retained_bytes),
            self.levels
                .iter()
                .map(crate::levels::Level::retained_bytes)
                .sum(),
            self.levels.capacity() * std::mem::size_of::<crate::levels::Level>(),
            self.grades.retained_bytes(),
            self.landing_rails.capacity()*48,
            self.tram_parts.bytes(),
            self.deck_ends.capacity()*size_of::<crate::bridge_ends::Ends>()+self.deck_ends.iter().map(crate::bridge_ends::Ends::bytes).sum::<usize>(),
            self.landings.capacity()*std::mem::size_of::<crate::path_bridges::Landing>(),
            self.underpass.as_deref().map_or(0,crate::bridge_walk::Fit::retained_bytes),
            self.survey.as_ref().map_or(0,crate::road_surfaces::Prepared::owned_bytes),
            self.roofs.retained_bytes(),
            self.water.capacity() * std::mem::size_of::<crate::water_surface::WaterSurface>(),
            self.water
                .iter()
                .map(crate::water_surface::WaterSurface::retained_bytes)
                .sum(),
            self.terrain_samplers
                .iter()
                .map(crate::terrain::Sampler::retained_bytes)
                .sum(),
            self.tiles
                .iter()
                .map(|t| {
                    t.grid.heights.capacity() * 8 + t.grid.labels.as_ref().map_or(0, Vec::capacity)
                })
                .sum(),
        ])
    }
    /// Cold worker installation before this World is published through Arc.
    pub(crate) fn install_carriageway(&mut self, result: Result<crate::carriageway::Mask, String>) {
        match result {
            Ok(mask) => {
                self.carriageway = Some(mask);
                self.carriageway_error = None
            }
            Err(error) => {
                self.carriageway = None;
                self.carriageway_error = Some(error)
            }
        }
    }
    pub fn carriageway_mask(&self) -> Option<&crate::carriageway::Mask> {
        self.carriageway.as_ref()
    }
    pub fn carriageway_error(&self) -> Option<&str> {
        self.carriageway_error.as_deref()
    }
    /// Heap payload only; inline owners belong to World's separately charged
    /// size. Error and ready payloads are mutually exclusive.
    pub fn carriageway_bytes(&self) -> usize {
        self.carriageway
            .as_ref()
            .map_or(0, crate::carriageway::Mask::heap_bytes)
            + self.carriageway_error.as_ref().map_or(0, String::capacity)
    }
    pub fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        if x >= self.bounds[0] && y >= self.bounds[1] && x < self.bounds[2] && y < self.bounds[3] {
            self.carriageway.as_ref().map(|m| m.at(x, y))
        } else {
            None
        }
    }
}
fn crowd_deck_cell<'a>(raw: u8, x: f64, y: f64,
    mut levels: impl Iterator<Item=(i32, &'a crate::levels::Mask)>) -> u8 {
    if levels.any(|(level, mask)| level > 0 && mask.at(x, y)) { 0 } else { raw }
}

#[cfg(test)]
#[test]
fn crowd_decks_use_only_positive_masked_cells() {
    let mask = crate::levels::Mask::new([0.,0.,8.,8.], &[vec![vec![
        [1.,1.],[6.,1.],[6.,6.],[1.,6.],[1.,1.]
    ]]]).unwrap();
    for cell in [254,255] {
        assert_eq!(crowd_deck_cell(cell, 3., 3., [(-1,&mask),(0,&mask)].into_iter()), cell);
        assert_eq!(crowd_deck_cell(cell, 3., 3., [(-1,&mask),(2,&mask)].into_iter()), 0);
        assert_eq!(crowd_deck_cell(cell, 7., 7., [(1,&mask)].into_iter()), cell);
    }
}
impl sop_core::play::Ground for World {
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        if self.lane_cells.as_ref().is_some_and(|cells| !cells.near(x, y)) {
            return None;
        }
        let tile = self.tiles.iter().find(|t| {
            let [a, b, c, d] = t.metadata.r#box;
            x >= a && x < c && y >= b && y < d
        })?;
        let rails = tile.metadata.rails.as_ref()?;
        let (_, track) = rails.iter()
            .filter_map(|r| r.track(x, y))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        (self.tram_level(x, y).unwrap_or(0) == level).then_some(track)
    }
    fn crossing_rail(&self,x:f64,y:f64,level:i32,along:[f64;2])->bool {
        if self.lane_cells.as_ref().is_some_and(|cells| !cells.near(x, y)) {
            return false;
        }
        let Some(tile)=self.tiles.iter().find(|t|{
            let [a,b,c,d]=t.metadata.r#box;
            x>=a && x<c && y>=b && y<d
        }) else {return false};
        let m=&tile.metadata;
        if !m.rails.as_ref().is_some_and(|rails|rails.iter().any(|r|r.crosses_lane(x,y,along))){
            return false;
        }
        // Only elevated/underground rails need a separate deck record.
        self.tram_level(x,y).unwrap_or(0)==level
    }
    fn tram_level(&self,x:f64,y:f64)->Option<i32> {
        let tile = self.tiles.iter().find(|t| {
            let [a,b,c,d]=t.metadata.r#box;
            x>=a && x<c && y>=b && y<d
        })?;
        let rails = tile.metadata.deck_rails.as_deref()?;
        let (mut level,mut best) = (0,2.);
        for rail in rails {
            let distance = rail.distance(x,y);
            if distance < best {
                level = rail.level;
                best = distance;
            }
        }
        Some(level)
    }
    fn tram_stop_lanes(&self,x:f64,y:f64)->&[sop_core::play::TramStopLane]{
        self.tiles.iter().find(|t|{
            let [a,b,c,d]=t.metadata.r#box;
            x>=a&&x<c&&y>=b&&y<d
        }).and_then(|t|t.metadata.native_paint.as_deref()).map_or(&[],|p|p.stops.as_slice())
    }
    fn placement_cell(&self, x: f64, y: f64) -> Option<u8> {
        Some(self.crowd_grid_at(x,y,0))
    }
    fn ready_region(&self,bounds:[[f64;2];2])->bool {
        if !bounds.iter().flatten().all(|v|v.is_finite())||(0..2).any(|a|bounds[0][a]>bounds[1][a]){return false;}
        let lo=[((bounds[0][0]+self.index.origin[0])/self.index.tile).floor(),((bounds[0][1]+self.index.origin[1])/self.index.tile).floor()];
        let hi=[((bounds[1][0]+self.index.origin[0])/self.index.tile).floor(),((bounds[1][1]+self.index.origin[1])/self.index.tile).floor()];
        if lo.into_iter().chain(hi).any(|v|v<f64::from(i32::MIN)||v>f64::from(i32::MAX))||(hi[0]-lo[0]+1.)*(hi[1]-lo[1]+1.)>16.{return false;}
        (lo[0]as i32..=hi[0]as i32).all(|i|(lo[1]as i32..=hi[1]as i32).all(|j|self.tiles.iter().any(|t|t.metadata.i==i&&t.metadata.j==j)))
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        self.road_at(x, y)
    }
    fn starter_bay_clear(&self, x: f64, y: f64) -> bool {
        self.tiles.iter().all(|tile| {
            crate::parking_inputs::offers::clear_of_crossings_and_rails(&tile.metadata, [x, y])
        })
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        self.rooftop_owned(x, y)
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        self.water_at(x, y)
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        if self.water_at(x, y) == Some(true) {
            self.ground_on(x, y, Some(1))
        } else {
            f64::NAN
        }
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        self.ground(x, y)
    }
    fn base_cell(&self, x:f64, y:f64)->u8 {
        self.placement_raw(x,y,0)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.blocked(x, y)
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.level_height(x, y, level)
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.raw_level_height(x, y, level)
    }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        self.each_level(x, y, visit)
    }
    fn has_levels(&self, _x: f64, _y: f64) -> bool {
        !self.levels.is_empty()
    }
    fn walker_cell_at(&self,x:f64,y:f64,level:i32,z:f64)->u8 {
        self.walker_cell_with_base(x,y,level,z,None)
    }
    fn walker_fence(&self,x:f64,y:f64,up:f64,ground:Option<f64>)->Result<bool,sop_core::network::NetworkError>{
        Ok(self.fence_sections.get().is_some_and(|s|s.blocks_at(x,y,0.15,up,ground)))
    }
    fn crowd_fence(&self,x:f64,y:f64,r:f64,up:f64,include:&dyn Fn(i32,i32)->bool)->Result<bool,sop_core::network::NetworkError>{
        Ok(self.fence_sections.get().is_some_and(|s|{
            let tile=&self.tiles[0].metadata;
            include(tile.i,tile.j) && s.blocks(x,y,r,up)
        }))
    }
    fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        self.cell_at(x, y, level, z)
    }
}
trait MapThree<T> {
    fn map_array(self, f: impl Fn(&usize) -> T) -> [T; 3];
}
impl<T> MapThree<T> for &[usize] {
    fn map_array(self, f: impl Fn(&usize) -> T) -> [T; 3] {
        [f(&self[0]), f(&self[1]), f(&self[2])]
    }
}

pub(crate) fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
pub(crate) fn clip(poly: &[[f64; 2]], a: [f64; 2], b: [f64; 2]) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let Some(&last) = poly.last() else {
        return out;
    };
    let mut prev = last;
    let mut d0 = cross(a, b, prev);
    for &q in poly {
        let d1 = cross(a, b, q);
        if (d0 >= 0.) != (d1 >= 0.) {
            let t = d0 / (d0 - d1);
            out.push([
                prev[0] + (q[0] - prev[0]) * t,
                prev[1] + (q[1] - prev[1]) * t,
            ]);
        }
        if d1 >= 0. {
            out.push(q);
        }
        prev = q;
        d0 = d1;
    }
    out
}
