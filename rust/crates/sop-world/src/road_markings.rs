//! Complete Source level-zero zebra paint and its warning/guide tactile paving.
//! Runtime inputs are the real tile/manifest, never collision-raster substitutes.
use crate::{
    MaterialFamily, Mesh,
    bounded::{Polygon, World},
    ground_footprints,
    ground_subdivision as g,
    render_roles::Role,
    sports_ground::{self, Layer},
    tile_sources::TileSources,
};
use anyhow::{Context, Result, ensure};
#[cfg(not(target_arch = "wasm32"))]
pub mod offline;
pub(crate) mod zebra;
pub(crate) mod paint;
pub(crate) mod road;
pub use road::Stats as RoadStats;
/// Source street survey output. Lines are already clipped and dashed. All
/// heights, subdivision, finish and GPU lifetime belong to the loaded tile.
#[derive(Debug,serde::Deserialize)]
pub(crate) struct TactileEnd {
    at: [f64;2],
    skip: bool,
    stone: bool,
}
#[derive(Debug,serde::Deserialize)]
pub struct StreetPaint{
    #[serde(default)] pub(crate) lowered: Vec<crate::kerb_height::Lowered>,
    #[serde(default)] pub(crate) tactile: Vec<TactileEnd>,
    #[serde(default)] pub(crate) decks:Vec<crate::static_tram::streets::Streets>,
    #[serde(default)] pub(crate) islands:Vec<[f64;3]>,
    #[serde(default)] pub(crate) stops:Vec<sop_core::play::TramStopLane>,
    hatching:Vec<Vec<[f64;2]>>,
    bars:Vec<Vec<[f64;2]>>,
    lines:Vec<Vec<[f64;2]>>,
    symbols:Vec<Vec<[f64;2]>>,
    red:Vec<Polygon>,
    arrows:Vec<Polygon>,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub requested: bool,
    pub crossings: usize,
    pub bars: usize,
    pub ends: usize,
    pub classed_ends: usize,
    pub studs: usize,
    pub ribs: usize,
    pub triangles: usize,
    pub vertices: usize,
    pub bytes: usize,
    pub work: u64,
    pub phase_bytes: usize,
    pub scratch_bound: usize,
}
const OUTPUT: usize = 4 * 1024 * 1024;
const WORK: u64 = 20_000_000;
fn charge(work:&mut u64,limit:u64,n:usize)->Result<()>{
    *work=work.checked_add(n as u64).context("tactile footprint work")?;
    ensure!(*work<=limit,"tactile footprint work bound");
    Ok(())
}
fn input_bytes(t: &crate::TileMetadata) -> Result<(usize, usize)> {
    let points = t.drive.iter().try_fold(0usize, |sum, e| {
        sum.checked_add(e.pts.len() + e.levels.as_ref().map_or(0, |l| l.len() * 4) + 8)
            .context("crossing street count")
    })?;
    ensure!(points <= 65536, "crossing clipped-street count bound");
    let bytes = points
        .checked_mul(256)
        .and_then(|b| b.checked_add(65536 + zebra::SCRATCH))
        .context("crossing source input scratch")?;
    Ok((points, bytes))
}
fn polygons(input: &[Polygon]) -> Result<g::Geometry> {
    let p = crate::drape::Geometry::polygons(input)?;
    Ok(g::Geometry {
        positions: p.points.into_iter().map(|p| [p[0], 0., -p[1]]).collect(),
        indices: p.indices,
        extra: None,
    })
}
fn laying_limits(bytes:usize,remaining_work:u64)->crate::pavement_laying::Limits{
 let max=crate::pavement_laying::Limits::default();
 crate::pavement_laying::Limits{bytes:bytes.min(max.bytes),work:remaining_work.min(max.work),..max}
}
struct Finish<'a> {
    world: &'a World,
    available: usize,
    base: usize,
    cancel: &'a dyn Fn() -> bool,
    stats: &'a mut Stats,
    mesh: Mesh,
}
impl Finish<'_> {
    fn check_input(&self, bytes: usize) -> Result<()> {
        ensure!(
            self.base + crate::pavement_laying::mesh_bytes(&self.mesh) + bytes <= self.available,
            "crossing input geometry before allocation"
        );
        Ok(())
    }
    fn layer(
        &mut self,
        geometry: g::Geometry,
        counts: sports_ground::Stats,
        hold: Option<(&[Vec<[f64; 2]>], f64)>,
        family: MaterialFamily,
        stone: bool,
    ) -> Result<()> {
        if geometry.indices.is_empty() {
            return Ok(());
        }
        let prior = crate::pavement_laying::mesh_bytes(&self.mesh);
        let available = self
            .available
            .checked_sub(self.base + prior)
            .context("crossing existing source/output phase")?;
        let output = OUTPUT
            .checked_sub(prior)
            .context("crossing remaining output")?;
        let role = if family == MaterialFamily::ZebraPaint {
            Role::GroundRoadPaint
        } else {
            Role::GroundTactile
        };
        let (mut mesh, info) = sports_ground::finish(
            self.world,
            geometry,
            Layer {
                stats: counts,
                work_limit: WORK - self.stats.work,
                hold,
                street: family == MaterialFamily::ZebraPaint,
                level:None,
                family,
                role,
            },
            available,
            output,
            self.cancel,
        )?;
        self.stats.work = self
            .stats
            .work
            .checked_add(info.work)
            .context("crossing finish work")?;
        ensure!(self.stats.work <= WORK, "crossing complete finish work");
        self.stats.phase_bytes = self
            .stats
            .phase_bytes
            .max(self.base + prior + info.phase_bytes);
        if family != MaterialFamily::ZebraPaint {
            let live = self.base + prior + crate::pavement_laying::mesh_bytes(&mesh);
            let left = self
                .available
                .checked_sub(live)
                .context("tactile actual laying overlap")?;
            let info = crate::pavement_laying::apply_family(
                &mut mesh,
                self.world.tiles[0].metadata.r#box,
                laying_limits(left,WORK-self.stats.work),
                self.cancel,
                family,
            )
            .map_err(|e| anyhow::anyhow!("tactile Source laying: {e:?}"))?;
            self.stats.work += info.work;
            self.stats.phase_bytes = self.stats.phase_bytes.max(live + info.scratch_peak);
        }
        let color = if family == MaterialFamily::ZebraPaint {
            [239, 237, 228]
        } else if stone {
            [169,164,154]
        } else {
            [134, 72, 60]
        }
        .map(crate::linear);
        for v in &mut mesh.vertices {
            v.color = color;
        }
        self.stats.triangles += mesh.vertices.len() / 3;
        self.stats.vertices += mesh.vertices.len();
        let peak = crate::utility_covers::append_prepaid(
            &mut self.mesh,
            mesh,
            self.available - self.base - prior,
        )?;
        self.stats.phase_bytes = self.stats.phase_bytes.max(self.base + prior + peak);
        ensure!(
            crate::pavement_laying::mesh_bytes(&self.mesh) <= OUTPUT,
            "crossing actual complete primary output"
        );
        Ok(())
    }
}
pub(crate) struct Approaches<'a> {
    pub points: usize,
    pub base: usize,
    pub edges: Vec<zebra::Edge<'a>>,
    pub road: Vec<&'a Polygon>,
}
/// Ground layers request lower edges. tileWorker's streetRailings gets
/// the complete clipped list and crossingHits itself skips bridges/tunnels.
pub(crate) fn approaches<'a>(t: &'a crate::TileMetadata, lower_only: bool,
    available: usize, cancel: &dyn Fn() -> bool) -> Result<Approaches<'a>> {
    let (points, base) = input_bytes(t)?;
    ensure!(
        base <= available,
        "crossing source scratch before allocation"
    );
    let mut edges = Vec::new();
    edges.try_reserve_exact(points)?;
    for e in &t.drive {
        ensure!(!cancel(), "crossing cancelled");
        for span in crate::roads::by_level(e) {
            if lower_only && !crate::roads::lower_ground(e,span.level){continue;}
            for pts in crate::roads::clip_line(&span.pts, t.r#box) {
                ensure!(edges.len() < points, "crossing street span bound");
                edges.push(zebra::Edge {
                    pts,
                    width: e.width.context("crossing actual width absent")?,
                    hw: &e.hw,
                    bridge: e.bridge,
                    tunnel: e.tunnel,
                });
            }
        }
    }
    let n = t.roads.get("road").map_or(0, Vec::len) + t.roads.get("sett").map_or(0, Vec::len);
    ensure!(
        n <= 65536,
        "crossing road polygon references before allocation"
    );
    let mut road = Vec::new();
    road.try_reserve_exact(n)?;
    ensure!(road.capacity() == n, "crossing road reference capacity");
    road.extend(
        t.roads
            .get("road")
            .into_iter()
            .flatten()
            .chain(t.roads.get("sett").into_iter().flatten()),
    );
    Ok(Approaches { points, base, edges, road })
}

pub(crate) fn prepare(
    world: &World,
    sources: &TileSources,
    available: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<(Mesh, Stats)> {
    ensure!(!cancel(), "crossing cancelled before preparation");
    ensure!(
        world.tiles.len() == 1 && sources.known(),
        "crossing actual source owner/manifest"
    );
    let t = &world.tiles[0].metadata;
    let mut stats = Stats {
        requested: true,
        crossings: t.crossings.len(),
        ..Default::default()
    };
    if t.crossings.is_empty() {
        return Ok((Mesh::default(), stats));
    }
    let Approaches { points, base, edges, road } = approaches(t, true, available, cancel)?;
    stats.scratch_bound = base;
    let mut edge_work = (points as u64) * 8;
    let footprints=ground_footprints::prepare(t,true,available-base,|n|{
        ensure!(!cancel(),"crossing cancelled");
        charge(&mut edge_work,WORK,n)
    })?;
    stats.scratch_bound+=footprints.capacity()*size_of::<ground_footprints::Block>();
    stats.phase_bytes=stats.phase_bytes.max(stats.scratch_bound);
    ensure!(edge_work <= WORK, "crossing clipping work bound");
    let out = zebra::prepare(
        t.native_paint.as_deref().map_or(&[][..],|p|p.tactile.as_slice()),
        zebra::Input {
            crossings: &t.crossings,
            edges: &edges,
            road: &road,
            box_: t.r#box,
        },
        WORK - edge_work,
        cancel,
        |point, limit, work| ground_footprints::blocked(&footprints,point,|n|charge(work,limit,n)),
    )?;
    drop(footprints);
    stats.work = out
        .work
        .checked_add(edge_work)
        .context("crossing complete source work")?;
    ensure!(
        stats.work <= WORK,
        "crossing complete source preparation work"
    );
    stats.bars = out.bars.len();
    stats.ends = out.ends.len();
    stats.classed_ends = out.ends.iter().filter(|e| !e.hw.is_empty()).count();
    stats.studs = out.studs.len() + out.stone_studs.len();
    stats.ribs = out.ribs.len() + out.stone_ribs.len();
    let mut finish = Finish {
        world,
        available,
        base,
        cancel,
        stats: &mut stats,
        mesh: Mesh::default(),
    };
    if !out.bars.is_empty() {
        finish.check_input(out.bars.len() * (4 * 24 + 6 * std::mem::size_of::<usize>()) + 1024)?;
        finish.layer(
            sports_ground::geometry_width(&out.bars, 0.5)?,
            sports_ground::Stats {
                requested: true,
                lines: out.bars.len(),
                source_points: out.bars.len() * 2,
                segments: out.bars.len(),
                ..Default::default()
            },
            Some((&out.bars, 0.5)),
            MaterialFamily::ZebraPaint, false,
        )?;
    }
    for (shapes, family, stone) in [
        (&out.studs, MaterialFamily::TactileStuds, false),
        (&out.ribs, MaterialFamily::TactileRibs, false),
        (&out.stone_studs, MaterialFamily::TactileStuds, true),
        (&out.stone_ribs, MaterialFamily::TactileRibs, true),
    ] {
        if !shapes.is_empty() {
            let corners = shapes
                .iter()
                .flat_map(|p| p.iter())
                .map(Vec::len)
                .sum::<usize>();
            finish.check_input(corners * 128 + 65536)?;
            finish.layer(
                polygons(shapes)?,
                sports_ground::Stats {
                    requested: true,
                    lines: shapes.len(),
                    source_points: shapes.iter().flat_map(|p| p.iter()).map(Vec::len).sum(),
                    ..Default::default()
                },
                None,
                family, stone,
            )?;
        }
    }
    let mesh = finish.mesh;
    stats.bytes = crate::pavement_laying::mesh_bytes(&mesh);
    Ok((mesh, stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tactile_laying_admits_only_remaining_whole_and_existing_operation_credit()->Result<()>{
        let mut mesh=Mesh::default();mesh.triangle([[-0.2,0.,-1.5],[0.2,0.,-1.5],[0.2,0.,1.5]],[1.;3]);mesh.triangle([[-0.2,0.,-1.5],[0.2,0.,1.5],[-0.2,0.,1.5]],[1.;3]);mesh.materials.push(crate::MaterialRange{vertices:0..6,family:MaterialFamily::TactileStuds});
        let max=crate::pavement_laying::Limits::default();let limits=laying_limits(usize::MAX,WORK);assert_eq!((limits.bytes,limits.work),(max.bytes,max.work));
        let stats=crate::pavement_laying::apply_family(&mut mesh,[-10.,-10.,10.,10.],limits,&||false,MaterialFamily::TactileStuds).map_err(|e|anyhow::anyhow!("{e:?}"))?;assert!(stats.work>0&&stats.work<=max.work&&stats.scratch_peak<=max.bytes);assert!(mesh.vertices.iter().all(|v|v.uv[0].is_finite()));
        let before=mesh.vertices.iter().map(|v|v.uv).collect::<Vec<_>>();let short=laying_limits(max.bytes,0);assert_eq!(short.work,0);assert_eq!(crate::pavement_laying::apply_family(&mut mesh,[-10.,-10.,10.,10.],short,&||false,MaterialFamily::TactileStuds).unwrap_err(),crate::pavement_laying::Error::Limit);assert_eq!(before,mesh.vertices.iter().map(|v|v.uv).collect::<Vec<_>>());Ok(())
    }
    #[test]
    fn actual_presence_and_no_ipr_are_not_guessed() -> Result<()> {
        let index=crate::MapIndex::decode(br#"{"format":2,"built":"test","area":"fixture","size":[10,10],"origin":[0,0],"tile":10,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":10}}"#)?;
        let mut raw = serde_json::json!({"i":0,"j":0,"box":[0,0,10,10],"buildings":[{"rings":[[[0,0],[1,0],[1,1]]],"noIpr":true}]});
        let absent = crate::TileMetadata::decode(&serde_json::to_vec(&raw)?, &index, 0, 0)?;
        assert!(!absent.source_solid_present);
        assert!(absent.buildings[0].no_ipr);
        raw["solid"] = serde_json::json!([]);
        let empty = crate::TileMetadata::decode(&serde_json::to_vec(&raw)?, &index, 0, 0)?;
        assert!(empty.source_solid_present);
        assert!(empty.solid.is_empty());
        Ok(())
    }
}
