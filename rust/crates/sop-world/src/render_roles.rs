//! Render-only provenance, independent of material, collision and support.
use crate::Mesh;
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    #[default]
    Opaque,
    GroundBase,
    GroundOverlay,
    GroundKerb,
    GroundTread,
    MappedFence,
    /// Source ground.ts deckSlab layers (`slab: true`: the deck, its fascia,
    /// parapets or stone balustrade, and the lightwell steel), which
    /// surface.ts puts on RIVER_MODEL_LAYER. Minted only on the actual
    /// bridges::slab output appended by the World; never a ground level, and
    /// collision/support keep their own source faces.
    BridgeSlab,
    /// Surveyed flat cast-iron covers/drains; existing ground overlay pipeline.
    GroundUtility,
    /// Genuine Source sports markings, render-only and held at overhead zoom.
    GroundCourtPaint,
    GroundRoadPaint,
    GroundTactile,
    RoadLanePaint,
    RoadParkingPaint,
    RoadArrowPaint,
    GardenShed,
    OsmBuilding,
    StationGlass,
    /// Surveyed power lines receive light but cast no sun shadow.
    Transmission,
    /// Terrace and quay faces, separate from parapets and overhead door fills.
    StepWall,
    /// Double-sided sandstone garden walls and parapets, including coping.
    StonePanel,
}
const _:()=assert!(std::mem::size_of::<Role>()==1&&Role::Opaque as u8==0&&Role::BridgeSlab as u8==6&&Role::GroundUtility as u8==7&&Role::GroundCourtPaint as u8==8&&Role::GroundRoadPaint as u8==9&&Role::GroundTactile as u8==10);
const _:()=assert!(Role::RoadLanePaint as u8==11&&Role::RoadParkingPaint as u8==12&&Role::RoadArrowPaint as u8==13);
const _:()=assert!(Role::GardenShed as u8==14&&Role::OsmBuilding as u8==15);
impl Role {
    /// Only actual level-zero ground producers mint these roles.
    pub fn ground_level(self) -> Option<i32> {
        matches!(self,Self::GroundBase|Self::GroundOverlay|Self::GroundKerb|Self::GroundTread|Self::GroundUtility|Self::GroundCourtPaint|Self::GroundRoadPaint|Self::GroundTactile).then_some(0)
    }
}
#[derive(Debug)]
pub struct Range {
    pub vertices: std::ops::Range<usize>,
    pub role: Role,
}
/// Caller validates once before scanning; gaps remain unqualified opaque input.
pub fn at(ranges: &[Range], first_vertex: usize) -> Role {
    let i = ranges.partition_point(|r| r.vertices.end <= first_vertex);
    ranges
        .get(i)
        .filter(|r| r.vertices.start <= first_vertex)
        .map_or(Role::Opaque, |r| r.role)
}
pub fn validate(ranges: &[Range], vertices: usize) -> Result<()> {
    let mut end = 0;
    for r in ranges {
        ensure!(
            r.vertices.start >= end
                && r.vertices.start < r.vertices.end
                && r.vertices.end <= vertices
                && r.vertices.start.is_multiple_of(3)
                && r.vertices.end.is_multiple_of(3),
            "invalid render role range"
        );
        end = r.vertices.end;
    }
    Ok(())
}
/// A completed genuine producer mesh, after its cuts and before append.
/// Untagged legacy geometry remains Opaque, never assumed to be ground.
pub(crate) fn mark(mesh: &mut Mesh, role: Role) -> Result<()> {
    ensure!(
        mesh.render_roles.is_empty(),
        "ground producer already has render roles"
    );
    ensure!(
        mesh.vertices.len().is_multiple_of(3),
        "render role triangle alignment"
    );
    if !mesh.vertices.is_empty() {
        mesh.render_roles.try_reserve_exact(1)?;
        mesh.render_roles.push(Range {
            vertices: 0..mesh.vertices.len(),
            role,
        });
    }
    Ok(())
}
