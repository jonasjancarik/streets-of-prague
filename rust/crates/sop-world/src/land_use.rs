//! Genuine ordered Source dry ground layers over the actual completed ground.
//! Immutable render data only: support/collision/IR are never rewritten.
use crate::{
    Mesh, Vertex as GeneralVertex, bounded::World, chunks::Chunk, pavement_laying,
    streaming::TileId,
};
use anyhow::{Context, Result, ensure};
pub(crate) mod depth;
#[cfg(not(target_arch="wasm32"))]
#[doc(hidden)]
pub mod record;
#[cfg(not(target_arch="wasm32"))]
pub(crate) mod trial;
/// Last in the upload stream, consumed by the overhead depth pass only.
pub const TUNNEL_DEPTH:u16=u16::MAX;
#[cfg(not(target_arch="wasm32"))]
mod shade;
#[cfg(not(target_arch="wasm32"))]
mod wood;
#[cfg(not(target_arch="wasm32"))]
mod wear;
#[cfg(not(target_arch="wasm32"))]
mod mends;
#[cfg(not(target_arch="wasm32"))]
mod kerb_row;
#[cfg(not(target_arch="wasm32"))]
mod cellar;
#[cfg(not(target_arch="wasm32"))]
pub(crate) mod grass_edge;
use std::{
    collections::{BTreeMap, HashMap},
    mem::size_of,
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    #[default]
    Unrequested,
    Requested,
}
#[derive(Clone, Copy)]
pub struct Spec {
    pub name: &'static str,
    pub pattern: u32,
    pub rgb: [u8; 3],
    pub alpha: f32,
    pub season: u32,
}
impl Spec {
    pub fn colour(self) -> [f32; 3] {
        self.rgb.map(crate::linear)
    }
    pub fn laid(self) -> bool {
        matches!(self.pattern, 4 | 9 | 27 | 28 | 29)
    }
}
macro_rules! spec {
    ($n:literal,$p:literal,$c:expr,$s:literal) => {
        Spec {
            name: $n,
            pattern: $p,
            rgb: $c,
            alpha: 1.,
            season: $s,
        }
    };
}
/// General road meshes use these finishes without duplicating land geometry.
pub const ROAD_FINISHES:[Spec;4]=[
    spec!("dirt",8,[168,154,127],0),
    spec!("path",28,[172,166,150],0),
    spec!("trambed",11,[108,98,88],0),
    spec!("bed_grass",14,[110,138,78],1),
];
pub fn road_finish(name:&str)->Option<(crate::MaterialFamily,[f32;3])>{
    use crate::MaterialFamily::*;
    let (family,index)=match name {
        "dirt"=>(Dirt,0),"path"=>(PathMosaic,1),"trambed"|"raised_gravel"|"bed_gravel"=>(TramBallast,2),"raised_grass"|"bed_grass"=>(BedLawn,3),_=>return None,
    };
    Some((family,ROAD_FINISHES[index].colour()))
}
pub const BASE: Spec = spec!("base", 1, [146, 144, 140], 0);
// Exact ground.ts LAND_USE/DTM/COVER and authored layer order. Already-qualified
// Square setts and square asphalt use the separate clipped paved producer.
pub const SPECS: &[Spec] = &[
    spec!("field", 12, [185, 178, 122], 0),
    spec!("yard", 9, [169, 166, 158], 0),
    spec!("ballast", 11, [153, 148, 138], 0),
    spec!("bare", 8, [172, 156, 130], 0),
    spec!("dtm_yard", 9, [133, 131, 126], 0),
    spec!("dtm_green", 14, [110, 138, 78], 1),
    spec!("dtm_garden", 15, [108, 140, 76], 3),
    spec!("dtm_wood", 6, [57, 74, 43], 0),
    spec!("dtm_pitch", 7, [98, 138, 80], 4),
    spec!("verge", 13, [110, 138, 78], 2),
    spec!("cover_grass", 5, [132, 160, 90], 0),
    spec!("cover_dirt", 8, [168, 149, 118], 0),
    spec!("cover_gravel", 11, [163, 157, 146], 0),
    spec!("cover_concrete", 9, [174, 170, 160], 0),
    spec!("cover_paving", 4, [183, 176, 163], 0),
    spec!("garden", 15, [108, 140, 76], 3),
    spec!("lawn", 14, [108, 140, 76], 1),
    spec!("park", 5, [110, 138, 78], 0),
    spec!("meadow", 13, [110, 138, 78], 2),
    spec!("ipr_lawn", 14, [110, 138, 78], 1),
    spec!("ipr_grove", 14, [110, 138, 78], 1),
    spec!("ipr_meadow", 13, [110, 138, 78], 2),
    spec!("ipr_shrubs", 15, [93, 107, 60], 3),
    spec!("ipr_bed", 25, [111, 91, 67], 0),
    Spec{name:"plot_dry",pattern:30,rgb:[184,168,104],alpha:0.1,season:0},
    Spec{name:"plot_lush",pattern:30,rgb:[58,92,42],alpha:0.11,season:0},
    Spec {
        name: "worn_edge",
        pattern: 8,
        rgb: [180, 159, 114],
        alpha: 0.35,
        season: 0,
    },
    Spec {
        name: "worn",
        pattern: 8,
        rgb: [180, 159, 114],
        alpha: 0.9,
        season: 0,
    },
    spec!("orchard", 5, [122, 143, 80], 0),
    spec!("wood", 6, [57, 74, 43], 0),
    spec!("wood_clearing", 13, [110, 138, 78], 2),
    spec!("pitch", 7, [98, 138, 80], 4),
    spec!("pool", 0, [98, 174, 194], 0),
    // Append-only indices: draw/prepare in Source order through source_layers().
    spec!("pitch_site", 5, [127, 161, 82], 0),
    spec!("pitch_tartan", 29, [164, 78, 62], 0),
    spec!("pitch_sand", 26, [204, 187, 148], 0),
    spec!("pitch_play", 29, [156, 143, 121], 0),
    spec!("pitch_clay", 27, [180, 98, 64], 0),
    spec!("pitch_grey", 1, [126, 127, 125], 0),
    spec!("pitch_blue", 29, [74, 111, 155], 0),
    spec!("pitch_green", 29, [74, 126, 90], 0),
    spec!("pitch_red", 29, [167, 83, 70], 0),
    spec!("pitch_turf", 7, [63, 138, 69], 4),
    spec!("cover_asphalt",1,[110,113,116],0),
    spec!("square",4,[215,211,203],0),
    spec!("square_loose",11,[191,168,126],0),
    #[cfg(not(target_arch="wasm32"))]
    Spec{name:"wood_edge",pattern:255,rgb:[0;3],alpha:0.5,season:0},
    #[cfg(not(target_arch="wasm32"))]
    spec!("funicular", 9, [110, 106, 98], 0),
    #[cfg(not(target_arch="wasm32"))]
    Spec{name:"street_wear",pattern:255,rgb:[0;3],alpha:0.42,season:0},
    // Its own shader reads the colours from the strip (land_use/grass_edge.rs).
    #[cfg(not(target_arch="wasm32"))]
    Spec{name:"grass_edge",pattern:254,rgb:[110,138,78],alpha:1.,season:0},
    #[cfg(not(target_arch="wasm32"))]
    Spec{name:"wall_shade",pattern:255,rgb:[0;3],alpha:0.5,season:0},
    #[cfg(not(target_arch="wasm32"))]
    spec!("station_bed", 11, [93,87,80], 0),
    #[cfg(not(target_arch="wasm32"))]
    spec!("station_sleepers", 9, [129,121,111], 0),
    #[cfg(not(target_arch="wasm32"))]
    spec!("station_steel", 0, [170,169,164], 0),
    #[cfg(not(target_arch="wasm32"))]
    spec!("station_platform", 9, [182,175,160], 0),
    #[cfg(not(target_arch="wasm32"))]
    spec!("station_edge", 0, [209,199,178], 0),
];
// The concrete bed and wall contact shade follow the grooved rails.
pub const EARLY_LAYERS:usize=SPECS.len()-9*cfg!(not(target_arch="wasm32")) as usize;
#[cfg(not(target_arch="wasm32"))]
pub const WOOD_EDGE:usize=EARLY_LAYERS-1;
#[cfg(not(target_arch="wasm32"))]
pub const FUNICULAR:usize=EARLY_LAYERS;
#[cfg(not(target_arch="wasm32"))]
pub const STREET_WEAR:usize=FUNICULAR+1;
#[cfg(not(target_arch="wasm32"))]
pub const GRASS_EDGE:usize=STREET_WEAR+1;
#[cfg(not(target_arch="wasm32"))]
pub const WALL_SHADE:usize=GRASS_EDGE+1;
pub const STATION:usize=EARLY_LAYERS+4*cfg!(not(target_arch="wasm32")) as usize;
/// Original layer IDs stay unchanged; the Source's ten court looks precede pitch.
pub fn source_layers()->impl Iterator<Item=(usize,&'static Spec)>{
 let pitch=SPECS.iter().position(|s|s.name=="pitch").expect("Source pitch layer");
 let cover=EARLY_LAYERS-3-usize::from(cfg!(not(target_arch="wasm32")));
 let courts=cover-10;
 let garden=SPECS.iter().position(|s|s.name=="garden").expect("Source garden layer");
 (0..garden).chain([cover]).chain(garden..pitch).chain(cover+3..EARLY_LAYERS).chain(courts..cover)
     .chain([pitch,cover+1,cover+2]).chain(pitch+1..courts).map(|i|(i,&SPECS[i]))
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub lay: f32,
}
const _: () = assert!(size_of::<Vertex>() == 16);
pub struct Part {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub bounds: [[f32; 3]; 2],
    pub visibility: crate::Visibility,
    pub layer: u16,
}
impl Part {
    pub fn gpu_bytes(&self) -> usize {
        self.vertices.len() * 16 + self.indices.len() * 4
    }
    pub fn retained_bytes(&self) -> usize {
        self.vertices.capacity() * 16 + self.indices.capacity() * 4
    }
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Stats {
    pub authored_polygons: usize,
    pub triangles: usize,
    pub parts: usize,
    pub bytes: usize,
    pub work: u64,
    pub prior_work: u64,
    pub laying_work: u64,
    pub laying_peak: usize,
    pub preparation_peak: usize,
    pub preparation_limit: usize,
}
pub struct Prepared {
    pub world: std::sync::Weak<World>,
    pub tile: TileId,
    pub source_digest: [u8; 32],
    pub parts: Vec<Part>,
    pub stats: Stats,
}
impl Prepared {
    pub fn heap_bytes(&self) -> usize {
        size_of::<World>()
            + 2 * size_of::<usize>()
            + self.parts.capacity() * size_of::<Part>()
            + self.parts.iter().map(Part::retained_bytes).sum::<usize>()
    }
    pub fn gpu_bytes(&self) -> usize {
        self.parts.iter().map(Part::gpu_bytes).sum()
    }
}
#[derive(serde::Deserialize, Default)]
struct Extra {
    #[serde(default)]
    plots: Option<Vec<serde::de::IgnoredAny>>,
    #[serde(default)]
    patches: Option<std::collections::BTreeMap<String, Option<Vec<serde::de::IgnoredAny>>>>,
}
pub fn validate_extra(raw: &[u8], budget: usize) -> Result<usize> {
    let peak = raw
        .len()
        .checked_mul(12)
        .and_then(|n| n.checked_add(64 * 1024))
        .context("land extra ownership bound")?;
    ensure!(peak <= budget, "land extra preparation budget");
    ensure!(raw.len() <= 16 * 1024 * 1024, "land raw input cap");
    let e: Extra = serde_json::from_slice(raw)?;
    ensure!(
        e.plots.as_ref().is_none_or(Vec::is_empty)
            && e.patches
                .as_ref()
                .is_none_or(|p| p.values().all(|v| v.as_ref().is_none_or(Vec::is_empty))),
        "land Source plot/patio/patch producer unavailable"
    );
    Ok(peak)
}
// A ceiling, never a reservation. The tile job lends only the remaining
// worker bytes after live geometry, captures and sibling buffers.
pub const PREPARATION_BYTES: usize = (if cfg!(target_arch="wasm32"){64}else{192}) * 1024 * 1024;
// Whole-worker ground/paved preparation is carried into this bound. Actual
// Ujezd1_2 consumes79.6M before its requested dry land layers even start;
// the former100M total could permanently refuse ordinary walking residency.
// Keep a finite shared bound for the complete candidate, with every prior
// and land operation still billed. Actual complete55_54 needs220,719,776
// after its125,994,280 prior Source operations. This is not a frame-time
// qualification; packet/phase/cancellation bounds are unchanged.
pub const WORK: u64 = 250_000_000;
const MAX_PARTS: usize = 2048;
#[derive(Clone, Copy)]
pub struct Budget {
    pub preparation_bytes: usize,
    pub retained_bytes: usize,
    pub prior_work: u64,
}
struct Meter<'a> {
    work_limit: u64,
    limit: usize,
    retained: usize,
    stats: Stats,
    cancel: &'a dyn Fn() -> bool,
}
impl Meter<'_> {
    fn phase(&mut self, n: usize) -> Result<()> {
        ensure!(!(self.cancel)(), "land preparation cancelled");
        self.stats.preparation_peak = self.stats.preparation_peak.max(n);
        ensure!(n <= self.limit, "land preparation bytes {n}/{}",self.limit);
        Ok(())
    }
    fn work(&mut self, n: u64) -> Result<()> {
        self.stats.work = self
            .stats
            .work
            .checked_add(n)
            .context("land work overflow")?;
        ensure!(
            self.stats.work + self.stats.prior_work <= self.work_limit,
            "land shared work limit"
        );
        Ok(())
    }
    fn left(&self) -> u64 {
        self.work_limit - self.stats.prior_work - self.stats.work
    }
}
fn bounds(p: impl Iterator<Item = [f64; 2]>) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for q in p {
        b = [
            b[0].min(q[0]),
            b[1].min(q[1]),
            b[2].max(q[0]),
            b[3].max(q[1]),
        ];
    }
    b
}
// Validate every component before clipping. Ordering no longer depends
// on disjoint extent boxes, including at a shared Float32 edge.
fn validate_cover(areas:&BTreeMap<String,Vec<crate::bounded::Polygon>>,meter:&mut Meter<'_>)->Result<()> {
    for key in ["cover_asphalt","worn_edge","worn"] {
        let Some(polys)=areas.get(key).filter(|p|!p.is_empty()) else {continue};
        let mut any=false;
        for poly in polys {
            ensure!(!(meter.cancel)(),"land preparation cancelled");
            meter.work(1)?;
            for ring in poly {
                meter.work(1)?;
                for batch in ring.chunks(256){
                    ensure!(!(meter.cancel)(),"land preparation cancelled");
                    meter.work(batch.len() as u64)?;
                    ensure!(batch.iter().flatten().all(|&x|(x as f32).is_finite()),"land cover coordinate");
                    any=true;
                }
            }
        }
        ensure!(any,"empty land cover");
    }
    Ok(())
}

#[cfg(test)]
mod cover_tests {
    use super::*;

    #[test]
    fn overlapping_cover_is_ordered_before_translucent_paths() {
        let order=source_layers().map(|(_,s)|s.name).collect::<Vec<_>>();
        assert_eq!(order.len(),EARLY_LAYERS);
        for sequence in [["cover_paving","cover_asphalt","garden"],["plot_lush","worn_edge","worn"],["pitch","square","square_loose"]] {
            assert!(order.windows(3).any(|s|s==sequence));
        }
        let run = |x: f64, cancelled, prior_work| {
            let square = |x| vec![vec![[x, 0.0], [x + 1.0, 0.0], [x + 1.0, 1.0], [x, 1.0]]];
            let areas = BTreeMap::from([
                ("cover_asphalt".into(), vec![square(0.0), square(2.0)]),
                ("worn".into(), vec![square(7.0)]),
                ("worn_edge".into(), vec![square(x)]),
            ]);
            let mut meter = Meter {
                work_limit: WORK,
                limit: PREPARATION_BYTES,
                retained: PREPARATION_BYTES,
                stats: Stats { prior_work, ..Default::default() },
                cancel: &|| cancelled,
            };
            validate_cover(&areas, &mut meter)?;
            Ok::<_, anyhow::Error>(meter.stats.work)
        };
        let work = run(4.0, false, 0).unwrap();
        assert_eq!(work, 24);
        for x in [2.5, 3.0, 3.0 + 1e-10] {
            assert_eq!(run(x,false,0).unwrap(),work);
        }
        assert!(run(f64::NAN, false, 0).is_err());
        assert!(run(4.0, true, 0).unwrap_err().to_string().contains("cancelled"));
        assert_eq!(run(4.0, false, WORK - work).unwrap(), work);
        assert!(run(4.0, false, WORK - work + 1).is_err());
    }
}

fn mesh_bytes(m: &Mesh) -> usize {
    pavement_laying::mesh_bytes(m)
}
// Only surfaces requiring connected-component laying need whole-layer
// topology. Other layers pack complete triangles as soon as a batch fills.
const BATCH_CORNERS:usize=8*3*crate::chunks::MAX_CHUNK_TRIANGLES;
const LAID_CORNERS:usize=262_144;
fn append(out:&mut Mesh,t:[[f64;3];3],policy:crate::Visibility,meter:&mut Meter<'_>,live:usize)->Result<()> {
    let first=out.vertices.len();
    let extend=out.visibility.last().is_some_and(|r|r.policy==policy && r.vertices.end==first);
    if !extend && out.visibility.len()==out.visibility.capacity(){
        let n=out.visibility.capacity().max(4)*2;
        meter.phase(live+mesh_bytes(out)+n*size_of::<crate::VisibilityRange>())?;
        out.visibility.try_reserve_exact(n-out.visibility.len())?;
    }
    if out.vertices.capacity()<first+3 {
        let n=(out.vertices.capacity().max(64)*2).min(BATCH_CORNERS.max(LAID_CORNERS));
        ensure!(n>=first+3,"land connected laying topology exceeds corner budget");
        meter.phase(live+mesh_bytes(out)+n*size_of::<GeneralVertex>())?;
        out.vertices.try_reserve_exact(n-first)?;
    }
    meter.phase(live+mesh_bytes(out))?;
    if extend {
        out.visibility.last_mut().unwrap().vertices.end=first+3;
    }else{
        out.visibility.push(crate::VisibilityRange{vertices:first..first+3,policy});
    }
    // Land is always shaded facing up. Avoid computing and then
    // discarding a normalized cross product for every clipped triangle.
    out.vertices.extend(t.map(|p| GeneralVertex {
        position: sop_core::render_position(p[0], p[1], p[2]),
        normal: [0., 1., 0.],
        color: [1.; 3],
        uv: [0.; 2],
    }));
    Ok(())
}
// All changes are to unpublished owned output. Any error drops the whole family.
pub fn prepare(
    world: &std::sync::Arc<World>,
    chunks: &[Chunk],
    digest: [u8; 32],
    budget: Budget,
    cancel: &dyn Fn() -> bool,
) -> Result<Prepared> {
    // Carry only the actual extra operations already admitted by the
    // separate ground passes. They cannot buy more land-use operations.
    let detail = world.paved.as_ref().map_or(0, |p| p.stats.detail_work);
    let work_limit = WORK.checked_add(detail).context("land detail work overflow")?;
    ensure!(
        world.tiles.len() == 1
            && budget.prior_work >= detail
            && budget.preparation_bytes <= PREPARATION_BYTES
            && budget.prior_work < work_limit,
        "land actual tile/budget"
    );
    let mut meter = Meter {
        work_limit,
        limit: budget.preparation_bytes,
        retained: budget.retained_bytes,
        stats: Stats {
            prior_work: budget.prior_work,
            preparation_limit: budget.preparation_bytes,
            ..Default::default()
        },
        cancel,
    };
    let mut meshes = Vec::<Mesh>::new();
    let mut policies = Vec::new();
    let mut copies = 0;
    let n = chunks
        .iter()
        .filter(|c| c.role == crate::render_roles::Role::GroundBase)
        .count();
    ensure!(n > 0 && n <= 256, "land actual ground cohort");
    meshes.try_reserve_exact(n)?;
    policies.try_reserve_exact(n)?;
    for c in chunks
        .iter()
        .filter(|c| c.role == crate::render_roles::Role::GroundBase)
    {
        ensure!(
            c.indices.len() / 3 <= crate::chunks::MAX_CHUNK_TRIANGLES,
            "land ground chunk bound"
        );
        meter.phase(copies + c.indices.len() * size_of::<GeneralVertex>() + 1024 * 1024)?;
        let mut mesh = Mesh::default();
        mesh.vertices.try_reserve_exact(c.indices.len())?;
        for &i in &c.indices {
            let v = *c
                .vertices
                .get(i as usize)
                .context("land actual ground index")?;
            ensure!(
                v.position.iter().all(|p| p.is_finite()) && v.normal == [0., 1., 0.],
                "land actual ground coordinates/normal"
            );
            mesh.vertices.push(v);
        }
        copies += mesh_bytes(&mesh);
        meshes.push(mesh);
        policies.push(c.visibility);
    }
    let mut indices = Vec::new();
    indices.try_reserve_exact(n)?;
    let mut index_bytes = 0;
    for mesh in &meshes {
        let mut work = 0;
        meter.phase(copies + index_bytes + 2 * 1024 * 1024)?;
        let idx =
            crate::bounded::paved::index::Index::prepare(mesh, &mut work, meter.left(), cancel)?;
        meter.work(work)?;
        index_bytes += idx.bytes();
        indices.push(idx);
    }
    let fixed = copies
        + index_bytes
        + meshes.capacity() * size_of::<Mesh>()
        + policies.capacity() * size_of::<crate::Visibility>()
        + indices.capacity() * size_of::<crate::bounded::paved::index::Index<'_>>();
    let tile = &world.tiles[0].metadata;
    validate_cover(&tile.areas, &mut meter)?;
    let mut prepared = Prepared {
        world: std::sync::Arc::downgrade(world),
        tile: TileId(tile.i, tile.j),
        source_digest: digest,
        parts: Vec::new(),
        stats: Stats::default(),
    };
    for (layer, spec) in source_layers() {
        if spec.pattern==255 {continue;}
        let polys = tile.areas.get(spec.name).map_or(&[][..], Vec::as_slice);
        if polys.is_empty() {
            continue;
        }
        meter.work(polys.len() as u64)?;
        meter.stats.authored_polygons += polys.len();
        let mut output = Mesh::default();
        for (ordinal, ((ground, index), &policy)) in meshes.iter().zip(&indices).zip(&policies).enumerate() {
            let mut nearby = Vec::new();
            for p in polys {
                ensure!(
                    p.iter().map(Vec::len).sum::<usize>() <= 8192,
                    "land authored corners"
                );
                meter.phase(
                    fixed + prepared.heap_bytes() + mesh_bytes(&output) + 12 * 1024 * 1024,
                )?;
                let b = bounds(p.iter().flatten().copied());
                let mut work = 0;
                index.query(b, &mut nearby, &mut work, cancel)?;
                meter.work(work)?;
                // Validate every polygon on the first ground chunk, even
                // outside the tile. On subsequent chunks the same polygon
                // cannot emit triangles without a ground candidate. Keep
                // the original chunk/polygon order for every intersection.
                if ordinal != 0 && nearby.is_empty() {
                    continue;
                }
                let (mut authored, scans) = crate::bounded::physics::coverage(
                    std::iter::once(p),
                    &[],
                    Some(cancel),
                    meter.left().min(crate::stair_ground::Limits::default().work),
                    Some(b),
                ).with_context(||format!("land {} coverage, remaining work {}",spec.name,meter.left()))?;
                meter.work(scans)?;
                let scratch=fixed+nearby.capacity()*size_of::<u32>()+9*1024*1024;
                meter.phase(scratch+prepared.heap_bytes()+mesh_bytes(&output)+nearby.len()*size_of::<[[f64;3];3]>())?;
                let mut candidates = Vec::new();
                candidates.try_reserve_exact(nearby.len())?;
                for &id in &nearby {
                    let t: &[GeneralVertex; 3] = ground.vertices
                        [id as usize * 3..id as usize * 3 + 3]
                        .try_into()
                        .unwrap();
                    candidates.push(t.map(|v| {
                        [
                            f64::from(v.position[0]),
                            -f64::from(v.position[2]),
                            f64::from(v.position[1]),
                        ]
                    }));
                }
                let active=scratch+candidates.capacity()*size_of::<[[f64;3];3]>();
                let mut live=active+prepared.heap_bytes();
                authored.intersect_source_cancellable(&candidates, Some(cancel), |t| {
                    if !spec.laid() && output.vertices.len()>=BATCH_CORNERS {
                        compact(&output,layer as u16,&mut prepared,&mut meter,active)?;
                        output.vertices.clear();
                        output.visibility.clear();
                        live=active+prepared.heap_bytes();
                    }
                    meter.work(9)?;
                    append(&mut output,t,policy,&mut meter,live)
                }).with_context(||format!("land {} ground intersection, {} candidates, remaining work {}, fixed {}, retained {}, output {}",spec.name,candidates.len(),meter.left(),fixed,prepared.heap_bytes(),mesh_bytes(&output)))?;
                meter.work(authored.work())?;
            }
        }
        if output.vertices.is_empty() {
            continue;
        }
        finish_layer(output,layer,tile.r#box,&mut prepared,&mut meter,fixed)?;
    }
    #[cfg(not(target_arch="wasm32"))]
    if let Some(output)=funicular_bed(world,&mut meter,fixed+prepared.heap_bytes())? {
        finish_layer(output,FUNICULAR,tile.r#box,&mut prepared,&mut meter,fixed)?;
    }
    #[cfg(not(target_arch="wasm32"))]
    if let Some(station)=tile.station.as_ref() {
        let start=fixed+prepared.heap_bytes();
        let stats=crate::static_tram::station_ground(station,meter.limit,start,cancel,|layer,g,live| {
            let prior=fixed+prepared.heap_bytes()+live;
            if !g.indices.is_empty(){
                meter.phase(prior+g.retained_bytes()+1024*1024)?;
                meter.work((g.positions.len()+g.indices.len()+world.tiles[0].grid.labels.as_ref().map_or(0,Vec::len)) as u64)?;
                let limits=crate::ground_subdivision::Limits{
                    vertices:131072,indices:786432,bytes:meter.limit-prior,work:meter.left().min(100_000_000),
                };
                let a=crate::mapped_water::drape(g,world,true,false,crate::mapped_water::Depth::Kerbs,limits,cancel)?;
                if let Some(mesh)=dry_ground_mesh(a,&mut meter,prior)?{
                    finish_layer(mesh,STATION+layer,tile.r#box,&mut prepared,&mut meter,fixed+live)?;
                }
            }
            Ok(fixed+prepared.heap_bytes())
        })?;
        meter.work(stats.work)?;
        meter.phase(stats.preparation_peak)?;
    }
    drop(indices);
    drop(meshes);
    drop(policies);
    #[cfg(not(target_arch="wasm32"))]
    {
        wood::prepare(world,&mut prepared,&mut meter)?;
        if world.source_ground{
            wear::prepare(world,&mut prepared,&mut meter)?;
            grass_edge::prepare(world,&mut prepared,&mut meter)?;
        }
        shade::walls(world,&mut prepared,&mut meter)?;
    }
    prepared.parts.sort_unstable_by_key(|p|p.layer);
    depth::prepare(world,&mut prepared,&mut meter)?;
    meter.stats.parts = prepared.parts.len();
    meter.stats.bytes = prepared.heap_bytes();
    ensure!(
        meter.stats.bytes <= meter.retained,
        "land remaining packet budget"
    );
    prepared.stats = meter.stats;
    Ok(prepared)
}
fn finish_layer(mut output:Mesh,layer:usize,bounds:[f64;4],prepared:&mut Prepared,meter:&mut Meter<'_>,fixed:usize)->Result<()> {
    if SPECS[layer].laid() {
        output.materials.push(crate::MaterialRange {
            vertices: 0..output.vertices.len(),
            family: crate::MaterialFamily::Pavement,
        });
        let live = fixed + prepared.heap_bytes() + mesh_bytes(&output);
        let left = meter
            .limit
            .checked_sub(live)
            .context("land laying phase")?
            .min(pavement_laying::Limits::default().bytes);
        let laid = pavement_laying::apply(
            &mut output,
            bounds,
            pavement_laying::Limits {
                bytes: left,
                work: meter.left().min(10_000_000),
                ..Default::default()
            },
            meter.cancel,
        )
        .map_err(|e| anyhow::anyhow!("land Source laying: {e:?}"))?;
        meter.phase(live + laid.scratch_peak)?;
        meter.work(laid.work)?;
        meter.stats.laying_work += laid.work;
        meter.stats.laying_peak = meter.stats.laying_peak.max(laid.scratch_peak);
    }
    compact(&output, layer as u16, prepared, meter, fixed)
}

// ground.ts adds strips(rails.filter(funicular), 3) on ordinary terrain,
// not the street profile. The concrete joints follow the final draped faces.
#[cfg(not(target_arch="wasm32"))]
fn funicular_bed(world:&World,meter:&mut Meter<'_>,prior:usize)->Result<Option<Mesh>>{
    let Some(rails)=world.tiles[0].metadata.rails.as_ref() else{return Ok(None)};
    let beds=||rails.iter().filter(|r|r.kind=="funicular" && r.pts.len()>=2);
    let count=beds().count();
    if count==0{return Ok(None);}
    let segments=beds().map(|r|r.pts.len()-1).sum::<usize>();
    ensure!(count<=4096 && segments<=32768,"funicular strip bounds");
    ensure!(beds().flat_map(|r|&r.pts).flatten().all(|v|v.is_finite() && v.abs()<=1e6),"funicular coordinates");
    let fixed=prior+count*size_of::<&[[f64;2]]>();
    // Two growing buffers for quad positions and indices including old capacity.
    meter.phase(fixed+segments*512+1024*1024)?;
    let mut lines=Vec::new();
    lines.try_reserve_exact(count)?;
    lines.extend(beds().map(|r|r.pts.as_slice()));
    meter.work((segments*10+world.tiles[0].grid.labels.as_ref().map_or(0,Vec::len)) as u64)?;
    let limits=crate::ground_subdivision::Limits{
        vertices:131072,indices:262143,bytes:meter.limit-fixed,work:meter.left().min(100_000_000),
    };
    let a=crate::mapped_water::drape_strips(world,&lines,3.,limits,meter.cancel)?;
    dry_ground_mesh(a,meter,fixed)
}

#[cfg(not(target_arch="wasm32"))]
fn dry_ground_mesh(a:crate::ground_subdivision::Arrays,meter:&mut Meter<'_>,fixed:usize)->Result<Option<Mesh>>{
    meter.work(a.work)?;
    meter.phase(fixed+a.peak_bytes)?;
    ensure!(a.alpha.is_none() && a.indices.len().is_multiple_of(3) && a.positions.iter().flatten().all(|v|v.is_finite()),"dry ground draped geometry");
    meter.phase(fixed+a.positions.capacity()*12+a.normals.capacity()*12+a.indices.capacity()*4+a.indices.len()*size_of::<GeneralVertex>())?;
    meter.work(a.indices.len() as u64)?;
    let mut output=Mesh::default();
    output.vertices.try_reserve_exact(a.indices.len())?;
    for index in a.indices {
        output.vertices.push(GeneralVertex{
            position:*a.positions.get(index as usize).context("dry ground strip index")?,
            normal:[0.,1.,0.],color:[1.;3],uv:[0.;2],
        });
    }
    Ok((!output.vertices.is_empty()).then_some(output))
}

fn compact(
    input: &Mesh,
    layer: u16,
    out: &mut Prepared,
    meter: &mut Meter<'_>,
    fixed: usize,
) -> Result<()> {
    let groups_bound = 2048 * 256 + input.vertices.len() / 3 * size_of::<usize>() * 4;
    meter.phase(fixed + out.heap_bytes() + mesh_bytes(input) + groups_bound)?;
    let mut groups = BTreeMap::<(u8, i32, i32), Vec<usize>>::new();
    let mut range = 0;
    for (i, t) in input.vertices.as_chunks::<3>().0.iter().enumerate() {
        while range < input.visibility.len() && input.visibility[range].vertices.end <= i * 3 {
            range += 1;
        }
        let p = input
            .visibility
            .get(range)
            .map_or(Default::default(), |r| r.policy);
        let v =
            u8::from(p.earth_bore) | (u8::from(p.above_only) * 2) | (u8::from(p.street_only) * 4);
        let x = ((t[0].position[0] + t[1].position[0] + t[2].position[0]) / 192.).floor() as i32;
        let y = ((t[0].position[2] + t[1].position[2] + t[2].position[2]) / 192.).floor() as i32;
        ensure!(
            groups.contains_key(&(v, x, y)) || groups.len() < 2048,
            "land spatial groups"
        );
        groups.entry((v, x, y)).or_default().push(i * 3);
    }

    for ((v, _, _), triangles) in groups {
        for batch in triangles.chunks(crate::chunks::MAX_CHUNK_TRIANGLES) {
            let corners = batch.len() * 3;
            meter.phase(
                fixed
                    + out.heap_bytes()
                    + mesh_bytes(input)
                    + groups_bound
                    + corners * (32 + 16 * 2 + 4)
                    + 256,
            )?;
            let mut lookup = HashMap::<[u32; 4], u32>::new();
            lookup.try_reserve(corners)?;
            let mut vertices = Vec::new();
            vertices.try_reserve_exact(corners)?;
            let mut indices = Vec::new();
            indices.try_reserve_exact(corners)?;
            let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for &first in batch {
                for p in &input.vertices[first..first + 3] {
                    let key = [
                        p.position[0].to_bits(),
                        p.position[1].to_bits(),
                        p.position[2].to_bits(),
                        p.uv[0].to_bits(),
                    ];
                    let id = *lookup.entry(key).or_insert_with(|| {
                        let id = vertices.len() as u32;
                        vertices.push(Vertex {
                            position: p.position,
                            lay: p.uv[0],
                        });
                        for a in 0..3 {
                            bounds[0][a] = bounds[0][a].min(p.position[a]);
                            bounds[1][a] = bounds[1][a].max(p.position[a]);
                        }
                        id
                    });
                    indices.push(id);
                }
            }
            let mut exact = Vec::new();
            exact.try_reserve_exact(vertices.len())?;
            exact.extend_from_slice(&vertices);
            drop(vertices);
            drop(lookup);
            ensure!(out.parts.len() < MAX_PARTS, "land retained part cap");
            if out.parts.len() == out.parts.capacity() {
                let next = (out.parts.capacity().max(4) * 2).min(MAX_PARTS);
                meter.phase(fixed+out.heap_bytes()+mesh_bytes(input)+groups_bound
                    +next*size_of::<Part>()+exact.capacity()*size_of::<Vertex>()+indices.capacity()*size_of::<u32>())?;
                out.parts.try_reserve_exact(next - out.parts.len())?;
            }
            meter.stats.triangles += indices.len() / 3;
            out.parts.push(Part {
                vertices: exact,
                indices,
                bounds,
                visibility: crate::Visibility {
                    earth_bore: v & 1 != 0,
                    above_only: v & 2 != 0,
                    street_only: v & 4 != 0,
                },
                layer,
            });
            ensure!(
                out.heap_bytes() <= meter.retained,
                "land retained packet bytes"
            );
            meter.phase(fixed+out.heap_bytes()+mesh_bytes(input)+groups_bound)?;
            meter.work(corners as u64)?;
        }
    }
    Ok(())
}
