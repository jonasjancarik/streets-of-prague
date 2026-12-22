//! Whole authored landmark replacement over authenticated original IPR parents.
//! Preparation alone never removes the current page; the ordinary Source
//! World/cook/page transaction admits the complete replacement together.
use crate::{
    MapIndex, TileMetadata, asset_hash,
    bounded::{Polygon, in_polygon},
    models::landmarks::Prepared,
    streaming::TileId,
    tile_sources::LandmarkEntry,
};
use anyhow::{Context, Result, ensure};
use std::{mem::size_of, sync::Arc};
mod inputs;
mod neighbors;
mod raster;
mod render;
pub use neighbors::NeighborGrid;
#[cfg(all(test, feature = "landmark-assets"))]
mod tests;
pub use inputs::{Inputs, Outcome};
pub const MAX_REPLACEMENTS: usize = 19;
/// Two authored and three survey Source homes share the exact single-home
/// collision/render plus authenticated neighboring base-grid contract.
pub const COUPLED_HOMES: usize = 64;
/// Complete the existing authored two-tile owners after joining repeated actor
/// interests. A demand row is not a resident: player, prediction and camera
/// footprints intentionally repeat the same tile before Cache reconciliation.
pub fn source_demands<'a>(
    entries: impl Iterator<Item = &'a LandmarkEntry>,
    demand: &mut Vec<crate::streaming::Demand>,
    tile_limit: usize,
    supported: impl Fn(&LandmarkEntry) -> Result<bool>,
) -> Result<()> {
    let mut add = source_demand_writer(demand, tile_limit);
    for entry in entries.filter(|e| e.shared()) {
        add(entry, supported(entry)?)?;
    }
    Ok(())
}

/// Prepare the sorted base once. Accept support results in manifest order
/// even when physics checks several bounds in one pass over the bodies.
pub fn source_demand_writer(
    demand: &mut Vec<crate::streaming::Demand>,
    tile_limit: usize,
) -> impl FnMut(&LandmarkEntry, bool) -> Result<()> + '_ {
    demand.sort_unstable_by_key(|row| row.tile);
    demand.dedup_by(|next, kept| {
        if next.tile != kept.tile { return false; }
        kept.required |= next.required;
        kept.cpu_required |= next.cpu_required;
        kept.gpu_requested |= next.gpu_requested;
        kept.priority = kept.priority.min(next.priority);
        true
    });
    // Donors added below never recursively create another family's interest.
    // Only the suffix is appended below. Updates to existing rows are
    // visible to later families, exactly as with the original base set.
    let base = demand.len();
    move |entry, support| {
        let (mut viewed, mut cpu) = (false, false);
        for tile in &entry.tiles {
            if let Ok(i) = demand[..base].binary_search_by_key(tile, |row| row.tile) {
                let d = &demand[i];
                viewed |= d.gpu_requested || d.required;
                cpu |= d.cpu_required || d.required;
            }
        }
        if !cpu && !viewed && !support { return Ok(()); }
        // An optional camera request is not a committed image. In FullCity
        // the protected render pass joins visible families and ranks the
        // speculative ring after all CPU and independent image owners.
        let protected_image = support || demand.iter().any(|d| d.required && entry.tiles.contains(&d.tile));
        for &tile in &entry.tiles {
            if let Some(row) = demand.iter_mut().find(|d| d.tile == tile) {
                row.required |= support;
                row.cpu_required |= cpu;
                row.gpu_requested |= viewed;
                row.priority = row.priority.min(if support { 0 } else { 100 });
            } else {
                let direct = crate::streaming::Demand::donor_fits(demand,tile_limit,support || viewed);
                let provisional = tile_limit == crate::streaming::NATIVE_CPU_WORLDS
                    && demand.len() < tile_limit
                    && demand.iter().filter(|d| d.required).count() + usize::from(protected_image) <= 49;
                ensure!(direct || provisional,
                    "whole authored Source family residency limit for {} at {:?} ({} rows, {} required, {} requested, limit {})",
                    entry.name, tile, demand.len(), demand.iter().filter(|d| d.required).count(),
                    demand.iter().filter(|d| d.gpu_requested).count(), tile_limit);
                demand.try_reserve(1)?;
                demand.push(crate::streaming::Demand {
                    tile, priority: if support { 0 } else { 100 }, required: support,
                    cpu_required: cpu, gpu_requested: viewed,
                });
            }
        }
        Ok(())
    }
}
// Name, home, donor. The manifest lists each pair in tile order, which
// puts Ludmila's donor first. Keep the query filter and identity check tied.
const COUPLED: [(&str, TileId, TileId); 5] = [
    ("tyn", TileId(56, 64), TileId(57, 64)),
    ("fantova", TileId(60, 62), TileId(60, 63)),
    ("rudolfinum", TileId(54, 65), TileId(55, 65)),
    ("muzeum", TileId(59, 60), TileId(59, 61)),
    ("ludmila", TileId(61, 59), TileId(60, 59)),
];
pub fn coupled_neighbor(entry: &LandmarkEntry) -> Option<TileId> {
    if entry.placed{return None}
    let home = entry.home?;
    let [a, b] = entry.tiles.as_slice() else { return None };
    COUPLED.iter().find_map(|&(name, owner, donor)| {
        (home == owner && *a == owner.min(donor) && *b == owner.max(donor)
            && entry.name == name).then_some(donor)
    })
}

/// Only a non-home tile can read an authored patch from another World.
/// A positive result still requires the live manifest, ticket and digest.
#[inline]
pub fn may_receive_patch(tile: TileId) -> bool {
    COUPLED.iter().any(|&(_, _, donor)| donor == tile)
}
/// A larger encoded read is reserved for an exact declared and validated map
/// asset, never an extension-derived exemption for ordinary tile inputs.
pub fn authenticated_data_asset(
    context: &crate::tile_sources::TileSources,
    path: &str,
) -> Result<bool> {
    if !path.starts_with("landmarks/") || !path.ends_with(".glb") {
        return Ok(false);
    }
    crate::validate_path(path)?;
    Ok(context
        .all_landmark_entries()?
        .any(|e| e.home.is_some() && e.file.as_deref() == Some(path)))
}
/// Existing cache pays the retained renderer-side handles/weak stamps before
/// uploading the matching immutable geometry and atlas.
pub const PAGE_ALLOWANCE: usize = 1024 + crate::models::landmarks::UPLOAD_SCRATCH_BYTES;
pub struct Replacement {
    pub tile: TileId,
    pub home: TileId,
    pub model: Arc<Prepared>,
    pub parents: Vec<u32>,
    pub solids: Vec<u32>,
    pub partial_solids: Vec<u32>,
    pub footprints: Vec<Polygon>,
    pub houses: Vec<u32>,
    pub ipr_digest: [u8; 32],
    pub digest: [u8; 32],
    pub neighbors: Vec<NeighborGrid>,
}
impl Replacement {
    pub fn prepare(
        index: &Arc<MapIndex>,
        entry: &LandmarkEntry,
        tile: &TileMetadata,
        raw: &[u8],
        metadata: &[u8],
        model: Arc<Prepared>,
    ) -> Result<Self> {
        let id = TileId(tile.i, tile.j);
        ensure!(
            model.owns(index) && model.name.as_ref() == entry.name && entry.tiles.contains(&id),
            "actual landmark model/map/home ownership"
        );
        let home = entry.home.context("actual landmark Source home")?;
        ensure!(
            entry.tiles.as_slice() == [id] || entry.shared(),
            "complete multi-tile landmark ownership not yet prepared"
        );
        let bounds = entry.tiles.iter().fold(
            [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            |mut b, t| {
                let x = f64::from(t.0) * index.tile - index.origin[0];
                let y = f64::from(t.1) * index.tile - index.origin[1];
                b[0] = b[0].min(x);
                b[1] = b[1].min(y);
                b[2] = b[2].max(x + index.tile);
                b[3] = b[3].max(y + index.tile);
                b
            },
        );
        ensure!(
            model.bounds[0][0] >= bounds[0]
                && model.bounds[1][0] <= bounds[2]
                && -model.bounds[1][2] >= bounds[1]
                && -model.bounds[0][2] <= bounds[3],
            "whole landmark inside authenticated Source tile family"
        );
        ensure!(
            model.atlases_ready(),
            "complete landmark atlas bank required before replacement"
        );
        let count=if let Some(counts)=&tile.ipr{
        let validated = crate::Mesh::ipr(raw, [tile.r#box[0], tile.r#box[1]], counts)?;
        ensure!(counts.triangles <= 32768, "landmark parent envelope");
        drop(validated);
        counts.triangles as usize
        }else{ensure!(entry.placed&&raw.is_empty(),"landmark original IPR ownership required");0};
        #[derive(serde::Deserialize)]
        struct House {
            #[serde(default)]
            id: Option<String>,
            rings: Polygon,
        }
        #[derive(serde::Deserialize)]
        struct Houses {
            buildings: Vec<House>,
        }
        ensure!(
            metadata.len() <= crate::tile_job::physics_budget::METADATA,
            "landmark actual metadata decode bound"
        );
        let identities = if entry.name == "divadlo" {
            Some(serde_json::from_slice::<Houses>(metadata)?)
        } else {
            None
        };
        if let Some(houses) = &identities {
            ensure!(
                houses.buildings.len() == tile.buildings.len()
                    && houses
                        .buildings
                        .iter()
                        .zip(&tile.buildings)
                        .all(|(a, b)| a.rings == b.rings),
                "landmark porch original metadata order"
            );
        }
        let porch = identities
            .as_ref()
            .map(|houses| {
                houses
                    .buildings
                    .iter()
                    .find(|b| b.id.as_deref() == Some("way/379386266"))
                    .map(|b| &b.rings)
                    .context("actual Theatre carriage porch")
            })
            .transpose()?;
        let hide = |p: [f64; 2]| {
            entry.polygons.iter().any(|r| in_polygon(r, p[0], p[1]))
                || porch.is_some_and(|r| in_polygon(r, p[0], p[1]))
        };
        let owns_parent = |parent: usize| {
            // Same Source integer-centroid expression, with original IDs.
            let word = |v: usize, o: usize| {
                i16::from_le_bytes(
                    raw[8 + parent * 18 + v * 6 + o..10 + parent * 18 + v * 6 + o]
                        .try_into()
                        .unwrap(),
                ) as i32
            };
            let p = [
                tile.r#box[0] + f64::from(word(0, 0) + word(1, 0) + word(2, 0)) / 300.,
                tile.r#box[1] + f64::from(word(0, 4) + word(1, 4) + word(2, 4)) / 300.,
            ];
            hide(p)
        };
        // Keep only actual original IDs, including zero allocation for models
        // owning no IPR faces. The bounded second pass reads immutable bytes.
        let owned = (0..count)
            .filter(|&p| owns_parent(p))
            .count();
        let mut parents = Vec::new();
        parents.try_reserve_exact(owned)?;
        parents.extend(
            (0..count)
                .filter(|&p| owns_parent(p))
                .map(|p| p as u32),
        );
        let mut solids = Vec::new();
        let mut partial_solids = Vec::new();
        let mut houses = Vec::new();
        let mut edge_work = 0usize;
        for (row, rings) in tile.solid.iter().enumerate() {
            let mut crossing = false;
            for ring in rings {
                for boundary in entry
                    .polygons
                    .iter()
                    .flat_map(|p| p.iter())
                    .chain(porch.into_iter().flat_map(|p| p.iter()))
                {
                    edge_work = edge_work
                        .checked_add(
                            ring.len()
                                .checked_mul(boundary.len())
                                .context("landmark ownership edge work overflow")?,
                        )
                        .context("landmark ownership edge work overflow")?;
                    ensure!(
                        edge_work <= 4_194_304,
                        "landmark solid ownership work bound"
                    );
                    crossing |= ring
                        .iter()
                        .zip(ring.iter().cycle().skip(1))
                        .any(|(&a, &b)| {
                            boundary
                                .iter()
                                .zip(boundary.iter().cycle().skip(1))
                                .any(|(&c, &d)| proper_cross(a, b, c, d))
                        });
                }
            }
            let touched = rings.iter().flatten().any(|&p| hide(p))
                || crossing
                || entry
                    .polygons
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|p| in_polygon(rings, p[0], p[1]));
            if touched {
                if !crossing && rings.iter().flatten().all(|&p| hide(p)) {
                    solids.push(row as u32);
                } else {
                    partial_solids.push(row as u32);
                }
            }
        }
        for (row, b) in tile.buildings.iter().enumerate() {
            let ring = b.rings.first().context("landmark building ring")?;
            ensure!(!ring.is_empty(), "landmark building centroid");
            let p = ring
                .iter()
                .fold([0., 0.], |a, p| [a[0] + p[0], a[1] + p[1]])
                .map(|v| v / ring.len() as f64);
            if hide(p) || (entry.name=="prg-terminal-1"
                && matches!(b.id.as_str(),"way/893795901"|"way/900798517")) {
                houses.push(row as u32);
            }
        }
        let footprints = if partial_solids.is_empty() {
            Vec::new()
        } else {
            let mut p = entry.polygons.clone();
            if let Some(porch) = porch {
                p.push(porch.clone());
            }
            p
        };
        let mut identity = Vec::new();
        identity.try_reserve_exact(
            128 + parents.len() * 4
                + solids.len() * 4
                + houses.len() * 4
                + partial_solids.len() * 4
                + footprint_preparation_bytes(entry)?,
        )?;
        identity.extend(model.digest);
        let ipr_digest = asset_hash::sha256(raw);
        identity.extend(ipr_digest);
        for &v in parents.iter().chain(&solids).chain(&houses) {
            identity.extend(v.to_le_bytes());
        }
        identity.extend((partial_solids.len() as u64).to_le_bytes());
        for &row in &partial_solids {
            identity.extend(row.to_le_bytes());
        }
        for polygon in &footprints {
            identity.extend((polygon.len() as u64).to_le_bytes());
            for ring in polygon {
                identity.extend((ring.len() as u64).to_le_bytes());
                for point in ring {
                    for v in point {
                        identity.extend(v.to_bits().to_le_bytes());
                    }
                }
            }
        }
        Ok(Self {
            tile: id,
            home,
            model,
            parents,
            solids,
            partial_solids,
            footprints,
            houses,
            ipr_digest,
            digest: asset_hash::sha256(&identity),
            neighbors: Vec::new(),
        })
    }
    pub fn excludes(&self, parent: u32) -> bool {
        self.parents.binary_search(&parent).is_ok()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.parents.capacity() * 4
            + self.solids.capacity() * 4
            + self.partial_solids.capacity() * 4
            + self.footprints.capacity() * size_of::<Polygon>()
            + self
                .footprints
                .iter()
                .map(|p| {
                    p.capacity() * size_of::<Vec<[f64; 2]>>()
                        + p.iter().map(|r| r.capacity() * 16).sum::<usize>()
                })
                .sum::<usize>()
            + self.houses.capacity() * 4
            + self.model.retained_bytes()
            + self.neighbors.capacity() * size_of::<NeighborGrid>()
            + self
                .neighbors
                .iter()
                .map(NeighborGrid::heap_bytes)
                .sum::<usize>()
            + 2 * size_of::<usize>()
    }
}
pub(crate) fn footprint_preparation_bytes(entry: &LandmarkEntry) -> Result<usize> {
    let points = entry
        .polygons
        .iter()
        .flat_map(|p| p.iter())
        .map(Vec::len)
        .sum::<usize>();
    ensure!(points <= 262_144, "landmark footprint vertex bound");
    points
        .checked_mul(48)
        .and_then(|n| {
            n.checked_add(
                entry
                    .polygons
                    .iter()
                    .map(|p| p.len() * 72 + 72)
                    .sum::<usize>(),
            )
        })
        .and_then(|n| n.checked_add(1024))
        .context("landmark footprint clone/identity envelope")
}
fn proper_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let turn = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let (ab_c, ab_d, cd_a, cd_b) = (turn(a, b, c), turn(a, b, d), turn(c, d, a), turn(c, d, b));
    ((ab_c < 0. && ab_d > 0.) || (ab_c > 0. && ab_d < 0.))
        && ((cd_a < 0. && cd_b > 0.) || (cd_a > 0. && cd_b < 0.))
}
