//! Actual Source boat geometry, cruiser occupants and shared river ownership.
use super::{
    ModelIdentity,
    ferry_service::{Material, Page, Prepared as FerryPrepared, Ranges, Vertex},
};
use crate::{MapIndex, asset_hash::sha256};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sop_core::{
    boats::{Kind, Spec},
    river::Data,
};
use std::{collections::BTreeMap, mem::size_of, sync::Arc};
/// A borrowed view of the existing actual World provider. No map, terrain or
/// fence payload is copied or pinned by this adapter.
pub struct WaterView<F> {
    pub world: F,
}
impl<'a, F: Fn(f64, f64) -> Option<&'a crate::bounded::World>> sop_core::boats::Waters
    for WaterView<F>
{
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        (self.world)(x, y).and_then(|w| w.water_at(x, y))
    }
    fn terrain_at(&self, x: f64, y: f64, on_water: bool) -> f64 {
        use sop_core::play::Ground;
        (self.world)(x, y).map_or(f64::NAN, |w| {
            if on_water {
                w.water_height(x, y)
            } else {
                w.terrain_height(x, y)
            }
        })
    }
    fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        (self.world)(x, y).map_or(255, |w| w.cell_at(x, y, level, z))
    }
    fn fences_block(&self, x: f64, y: f64, r: f64, up: f64) -> bool {
        let reach = r + 0.4;
        let mut seen: [Option<&crate::bounded::World>; 5] = [None; 5];
        let mut len = 0;
        for p in [
            [x, y],
            [x - reach, y - reach],
            [x + reach, y - reach],
            [x + reach, y + reach],
            [x - reach, y + reach],
        ] {
            let Some(world) = (self.world)(p[0], p[1]) else {
                return true;
            };
            if seen[..len]
                .iter()
                .flatten()
                .any(|old| std::ptr::eq(*old, world))
            {
                continue;
            }
            seen[len] = Some(world);
            len += 1;
            if world.boat_fences_blocked(x, y, r, up) {
                return true;
            }
        }
        false
    }
}
mod descriptor {
    include!("boats_descriptor.rs");
}
pub const CACHE_LIMIT: usize = 4 * 1024 * 1024;
pub const CPU_CREDIT: usize = 8 * 1024 * 1024;
pub const GPU_LIMIT: u64 = 8 * 1024 * 1024;
#[derive(Deserialize)]
pub struct Definition {
    pub id: usize,
    pub kind: Kind,
    pub moored: bool,
    pub phase: f64,
    pub spec: Spec,
    pub far: usize,
    pub street: usize,
    pub wake: Option<usize>,
}
#[derive(Deserialize)]
pub struct MapStamp {
    pub area: String,
    pub bbox_wgs84: [f64; 4],
    pub origin: [f64; 2],
    pub size: [f64; 2],
    pub tile: f64,
    pub cols: u32,
    pub rows: u32,
}
#[derive(Deserialize)]
pub struct Metadata {
    pub format: String,
    pub three: String,
    pub producer_sha256: String,
    pub river_sha256: String,
    pub index_sha256: String,
    pub occupants_sha256: String,
    pub map: MapStamp,
    pub islands: Option<[f64; 2]>,
    pub models: Vec<Page>,
    pub boats: Vec<Definition>,
    pub occupants: usize,
    pub source_hashes: BTreeMap<String, String>,
    pub source_material: Material,
}
pub struct Prepared {
    identity: ModelIdentity,
    pub metadata: Metadata,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub ranges: Vec<Ranges>,
    pub data: Arc<Data>,
}
fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}
fn word(b: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(b.get(at..at + 4).context("boat header")?.try_into()?) as usize)
}
impl Prepared {
    pub fn decode(bytes: &[u8], index: &MapIndex, river: &Arc<FerryPrepared>) -> Result<Arc<Self>> {
        ensure!((64..=CACHE_LIMIT).contains(&bytes.len()), "boat bank length");
        let bank=sha256(bytes);
        let december=bank==crate::asset_hash::digest(b"213c6e9f68e188a19bc83448445135d6597dcd1e12215e5dc1fe4d95f197e2f5");
        let beta=bank==crate::asset_hash::digest(b"09fa6f8ab96bc581f8a6ced270e28969456d8b0677795e1290bd7a60b69f3593");
        let rebuilt=bank==crate::asset_hash::digest(b"531e518b50d14407b16b17668165d8375be03ef4b399b6d22b4a844f5ec64c04");
        ensure!(
            (december || rebuilt || beta || bank == descriptor::BANK_SHA)
                && bytes.get(..8) == Some(b"SOPBOAT1"),
            "canonical actual Source boat bank"
        );
        let ml = word(bytes, 12)?;
        let pl = word(bytes, 16)?;
        let count = word(bytes, 20)?;
        ensure!(
            word(bytes, 8)? == 1
                && ml <= 256 * 1024
                && 64 + ml + pl == bytes.len()
                && count <= 64
                && sha256(&bytes[64..]) == bytes[32..64],
            "boat cache bounds/authentication"
        );
        // The existing map and sealed RiverData are borrowed, not reparsed/copied.
        // Cold credit includes raw+decoded geometry, pointer-rich metadata and native
        // coordinator/row preparation allowance before any of those allocations.
        ensure!(
            bytes.len() * 2 + ml * 8 + 128 * 1024 <= CPU_CREDIT,
            "boat actual cold decode/owner overlap"
        );
        let metadata: Metadata = serde_json::from_slice(&bytes[64..64 + ml])?;
        let payload = &bytes[64 + ml..];
        ensure!(
            metadata.format == "SourceRiverBoatsV1"
                && metadata.models.len() == count
                && metadata.river_sha256 == hex(if december {super::DEC19_RIVER} else {descriptor::RIVER_SHA})
                && metadata.river_sha256 == river.metadata.river_sha256
                && metadata.index_sha256 == hex(if december {super::DEC19_INDEX} else if rebuilt {super::DEC23_INDEX} else if beta { super::BETA_INDEX } else { descriptor::INDEX_SHA }),
            "same actual boat/river/map provenance"
        );
        let m = &metadata.map;
        ensure!(
            m.area == index.area
                && Some(m.bbox_wgs84) == index.bbox_wgs84
                && m.origin == index.origin
                && m.size == index.size
                && m.tile == index.tile
                && m.cols == index.cols
                && m.rows == index.rows,
            "same active map geography owner"
        );
        let [w, s, e, n] = m.bbox_wgs84;
        let geo = [14.4135, 50.0787];
        let island = if geo[0] > w && geo[0] < e && geo[1] > s && geo[1] < n {
            Some(crate::geo::LocalProjection::new(m.bbox_wgs84)?.to_local(geo[0], geo[1])?)
        } else {
            None
        };
        ensure!(
            match (island, metadata.islands) {
                (None, None) => true,
                (Some(a), Some(b)) => (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6,
                _ => false,
            },
            "actual Source Slovansky projection"
        );
        let logical = if island.is_some() { 13 } else { 4 };
        ensure!(
            metadata.boats.len() == logical && metadata.occupants < count,
            "whole Source boat/real cabin coverage"
        );
        for (i, b) in metadata.boats.iter().enumerate() {
            let kind = if i < 4 {
                Kind::Cruise
            } else if (i - 4) % 3 == 2 {
                Kind::Swan
            } else {
                Kind::Pedal
            };
            ensure!(
                b.id == i
                    && b.kind == kind
                    && b.spec == kind.spec()
                    && b.moored == (4..7).contains(&i)
                    && b.phase.is_finite()
                    && (0. ..10.).contains(&b.phase)
                    && b.far < count
                    && b.street < count
                    && b.wake.is_some() == (kind == Kind::Cruise)
                    && b.wake.is_none_or(|p| p < count),
                "actual boat kind/spec/pages/initial phase"
            );
        }
        let total_vertices = metadata
            .models
            .iter()
            .try_fold(0usize, |sum, p| sum.checked_add(p.vertices))
            .context("boat vertex total")?;
        let total_indices = metadata
            .models
            .iter()
            .try_fold(0usize, |sum, p| sum.checked_add(p.indices))
            .context("boat index total")?;
        ensure!(
            total_vertices <= payload.len() / 48
                && total_indices <= payload.len() / 4
                && total_vertices * 48 + total_indices * 4 == payload.len(),
            "boat geometry allocation bound"
        );
        let mut vertices: Vec<Vertex> = Vec::with_capacity(total_vertices);
        let mut indices = Vec::with_capacity(total_indices);
        let mut ranges = Vec::with_capacity(count);
        let mut offset = 0;
        for page in &metadata.models {
            ensure!(
                page.vertex_offset == offset
                    && page.vertices > 0
                    && page.vertices <= 400000
                    && page.indices > 0
                    && page.indices.is_multiple_of(3)
                    && page.index_offset == offset + page.vertices * 48,
                "boat Source page ranges"
            );
            let end = page
                .index_offset
                .checked_add(page.indices * 4)
                .context("boat index range")?;
            ensure!(end <= payload.len(), "boat page payload");
            let vstart = vertices.len();
            let istart = indices.len();
            vertices.extend(
                payload[offset..page.index_offset]
                    .as_chunks::<48>()
                    .0
                    .iter()
                    .map(|p| bytemuck::pod_read_unaligned::<Vertex>(p)),
            );
            indices.extend(
                payload[page.index_offset..end]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| u32::from_le_bytes(*p)),
            );
            ensure!(
                vertices[vstart..].iter().all(|v| v
                    .position
                    .into_iter()
                    .chain(v.normal)
                    .chain(v.colour)
                    .chain([v.glow])
                    .chain(v.uv)
                    .all(f32::is_finite)
                    && v.position.into_iter().all(|x| x.abs() < 100.)
                    && v.colour.into_iter().all(|x| (0. ..=1.).contains(&x))
                    && (0. ..=2.).contains(&v.glow)
                    && {
                        let n = v.normal.iter().map(|v| v * v).sum::<f32>();
                        n == 0. || (n - 1.).abs() < 0.04
                    }),
                "boat finite colours/normals"
            );
            ensure!(
                indices[istart..]
                    .iter()
                    .all(|&i| (i as usize) < page.vertices),
                "boat local indices"
            );
            let mut covered = 0u32;
            for group in &page.groups {
                ensure!(
                    group.start == covered
                        && group.count > 0
                        && group.count.is_multiple_of(3)
                        && group.material <= 1,
                    "boat opaque/glass groups"
                );
                covered = covered
                    .checked_add(group.count)
                    .context("boat group count")?;
            }
            ensure!(
                page.groups.is_empty() || covered as usize == page.indices,
                "complete boat material draws"
            );
            // The authentic cruiser has collapsed end-cap triangles with zero
            // Source normals. Preserve those exact vertices only when every
            // incident triangle is geometrically degenerate (no shaded pixel).
            for tri in indices[istart..].as_chunks::<3>().0 {
                let points = tri.map(|i| &vertices[vstart + i as usize]);
                if points.iter().any(|v| v.normal == [0.; 3]) {
                    let [a, b, c] =
                        points.map(|v| glam::DVec3::from_array(v.position.map(f64::from)));
                    ensure!(
                        (b - a).cross(c - a).length_squared() == 0.,
                        "boat zero normal on a visible triangle"
                    );
                }
            }
            ranges.push(Ranges {
                vertices: vstart as u32..vertices.len() as u32,
                indices: istart as u32..indices.len() as u32,
            });
            offset = end;
        }
        ensure!(offset == payload.len(), "complete boat payload consumption");
        Ok(Arc::new(Self {
            identity: ModelIdentity(Arc::new(())),
            metadata,
            vertices,
            indices,
            ranges,
            data: river.data.clone(),
        }))
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.identity.same_asset(id)
    }
    pub fn geometry_bytes(&self) -> u64 {
        (self.vertices.len() * size_of::<Vertex>() + self.indices.len() * 4) as u64
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 32
            + 1024
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.indices.capacity() * 4
            + self.ranges.capacity() * size_of::<Ranges>()
            + self.metadata.models.capacity() * size_of::<Page>()
            + self
                .metadata
                .models
                .iter()
                .map(|p| {
                    p.name.capacity()
                        + p.groups.capacity() * size_of::<super::ferry_service::Group>()
                })
                .sum::<usize>()
            + self.metadata.boats.capacity() * size_of::<Definition>()
            + self
                .metadata
                .source_hashes
                .iter()
                .map(|(k, v)| k.capacity() + v.capacity() + 256)
                .sum::<usize>()
            + self.metadata.format.capacity()
            + self.metadata.three.capacity()
            + self.metadata.producer_sha256.capacity()
            + self.metadata.river_sha256.capacity()
            + self.metadata.index_sha256.capacity()
            + self.metadata.occupants_sha256.capacity()
            + self.metadata.map.area.capacity()
    }
}
