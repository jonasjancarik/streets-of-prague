//! Canonical Source ferry/pontoon geometry plus the matching whole river data.
//! The caller holds CPU_CREDIT until raw JSON/bank/decoder staging is dropped.
use super::ModelIdentity;
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sop_core::{
    network::GraphBudget,
    river::{Data, FerryLine, Reach},
};
use std::{collections::BTreeMap, mem::size_of, sync::Arc};
mod descriptor {
    include!("ferry_descriptor.rs");
}
pub const CACHE_LIMIT: usize = 4 * 1024 * 1024;
pub const CPU_CREDIT: usize = 8 * 1024 * 1024;
pub const GPU_LIMIT: u64 = 4 * 1024 * 1024;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
    pub glow: f32,
    pub uv: [f32; 2],
}
#[derive(Deserialize)]
pub struct Group {
    pub start: u32,
    pub count: u32,
    #[serde(rename = "materialIndex")]
    pub material: usize,
}
#[derive(Deserialize)]
pub struct Page {
    pub name: String,
    pub vertex_offset: usize,
    pub vertices: usize,
    pub index_offset: usize,
    pub indices: usize,
    pub groups: Vec<Group>,
    pub bounds: [[f64; 3]; 2],
}
#[derive(Deserialize)]
pub struct Line {
    pub r#ref: String,
    pub far: usize,
    pub street: usize,
    pub piers: Vec<usize>,
    pub wake: usize,
    pub deck: f64,
    pub standing: [f64; 3],
    pub standing_ceiling: f64,
}
#[derive(Deserialize)]
pub struct Glass {
    pub colour_linear: [f32; 3],
    pub opacity: f32,
    pub specular_linear: [f32; 3],
    pub shininess: f32,
    pub depth_write: bool,
    pub double_side: bool,
}
#[derive(Deserialize)]
pub struct Wear {
    pub foot: f32,
    pub grime: f32,
    pub streaks: f32,
    pub dust: f32,
    pub mottle: f32,
    pub glass: bool,
}
#[derive(Deserialize)]
pub struct Material {
    pub glass: Glass,
    pub wear: Wear,
}
#[derive(Deserialize)]
pub struct Metadata {
    pub format: String,
    pub three: String,
    pub river_sha256: String,
    pub payload_sha256: String,
    pub source_hashes: BTreeMap<String, String>,
    pub models: Vec<Page>,
    pub lines: Vec<Line>,
    pub source_material: Material,
}
pub struct Ranges {
    pub vertices: std::ops::Range<u32>,
    pub indices: std::ops::Range<u32>,
}
pub struct Prepared {
    identity: ModelIdentity,
    pub metadata: Metadata,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub ranges: Vec<Ranges>,
    pub data: Arc<Data>,
    clear_decks: [bool; 64],
}
fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}
fn word(bytes: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(bytes.get(at..at + 4).context("ferry header")?.try_into()?) as usize)
}
pub fn decode_river(bytes: &[u8]) -> Result<Data> {
    ensure!(
        bytes.len() <= sop_core::river::MAX_BYTES,
        "bounded river JSON"
    );
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    let list = |name: &str| {
        value
            .get(name)
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
    };
    let mut fairway = Vec::new();
    let mut locks = Vec::new();
    let mut ferries = Vec::new();
    for value in list("fairway") {
        if let Ok(reach) = serde_json::from_value::<Reach>(value.clone())
            && reach.pts.len() > 1
            && reach.pts.iter().flatten().all(|v| v.is_finite())
        {
            fairway.push(reach);
        }
    }
    for value in list("locks") {
        if let Ok(points) = serde_json::from_value::<Vec<[f64; 2]>>(value.clone())
            && points.len() > 1
            && points.iter().flatten().all(|v| v.is_finite())
        {
            locks.push(points);
        }
    }
    for value in list("ferries") {
        if let Ok(line) = serde_json::from_value::<FerryLine>(value.clone())
            && line.stops.len() > 1
            && line.legs.len() == line.stops.len() - 1
            && line
                .stops
                .iter()
                .all(|s| s.berth.into_iter().chain(s.gate).all(f64::is_finite))
            && line
                .legs
                .iter()
                .all(|leg| leg.len() > 1 && leg.iter().flatten().all(|v| v.is_finite()))
            && line
                .hours
                .into_iter()
                .chain([line.every])
                .all(f64::is_finite)
        {
            ferries.push(line);
        }
    }
    Data::from_parts(fairway, locks, ferries).map_err(|e| anyhow::anyhow!("river bounds: {e:?}"))
}
impl Prepared {
    pub fn decode(bytes: &[u8], river: &[u8], budget: &GraphBudget) -> Result<Arc<Self>> {
        let december = sha256(bytes) == crate::asset_hash::digest(b"d7c0638682efb1cef9133baf8082fda9701bd1bd91eae92b411934bcdedd551d");
        let expected_river = if december {super::DEC19_RIVER} else {descriptor::RIVER_SHA};
        ensure!(
            (64..=CACHE_LIMIT).contains(&bytes.len())
                && bytes.get(..8) == Some(b"SOPFER01")
                && (december || [descriptor::BANK_SHA,crate::asset_hash::digest(b"8d98b9ae3785ee617073e0a7096dc08ec5554d37bae4fe42f6b4473ab42f84a1")].contains(&sha256(bytes))),
            "canonical actual Source ferry bank"
        );
        ensure!(
            river.len() <= sop_core::river::MAX_BYTES && sha256(river) == expected_river,
            "same actual river data"
        );
        let ml = word(bytes, 12)?;
        let pl = word(bytes, 16)?;
        let count = word(bytes, 20)?;
        ensure!(
            word(bytes, 8)? == 1
                && ml <= 1024 * 1024
                && 64 + ml + pl == bytes.len()
                && count <= 256
                && sha256(&bytes[64..]) == bytes[32..64],
            "ferry cache bounds/authentication"
        );
        ensure!(
            bytes.len() * 2 + river.len() * 8 + ml * 8 + 64 * 1024 <= CPU_CREDIT,
            "ferry actual raw/decode overlap"
        );
        let metadata: Metadata = serde_json::from_slice(&bytes[64..64 + ml])?;
        let payload = &bytes[64 + ml..];
        ensure!(
            metadata.format == "sop-ferry-service-v1"
                && metadata.models.len() == count
                && metadata.river_sha256 == hex(expected_river)
                && metadata.payload_sha256 == hex(sha256(payload)),
            "ferry Source metadata identity"
        );
        let data = decode_river(river)?;
        ensure!(
            metadata.lines.len() == data.ferries().len()
                && count
                    == data.ferries().len() * 3
                        + data.ferries().iter().map(|f| f.stops.len()).sum::<usize>(),
            "whole Source ferry/landing coverage"
        );
        let total_vertices = metadata
            .models
            .iter()
            .try_fold(0usize, |sum, p| sum.checked_add(p.vertices))
            .context("ferry vertex total")?;
        let total_indices = metadata
            .models
            .iter()
            .try_fold(0usize, |sum, p| sum.checked_add(p.indices))
            .context("ferry index total")?;
        ensure!(
            total_vertices <= payload.len() / 48
                && total_indices <= payload.len() / 4
                && total_vertices * 48 + total_indices * 4 == payload.len(),
            "ferry geometry allocation bound"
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
                "ferry Source page ranges"
            );
            let end = page
                .index_offset
                .checked_add(page.indices * 4)
                .context("ferry index range")?;
            ensure!(end <= payload.len(), "ferry page payload");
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
                    && (v.normal.iter().map(|v| v * v).sum::<f32>() - 1.).abs() < 0.04),
                "ferry finite colours/normals"
            );
            ensure!(
                indices[istart..]
                    .iter()
                    .all(|&i| (i as usize) < page.vertices),
                "ferry local indices"
            );
            let mut covered = 0u32;
            for group in &page.groups {
                ensure!(
                    group.start == covered
                        && group.count > 0
                        && group.count.is_multiple_of(3)
                        && group.material <= 1,
                    "ferry opaque/glass groups"
                );
                covered = covered
                    .checked_add(group.count)
                    .context("ferry group count")?;
            }
            ensure!(
                page.groups.is_empty() || covered as usize == page.indices,
                "complete ferry material draws"
            );
            ranges.push(Ranges {
                vertices: vstart as u32..vertices.len() as u32,
                indices: istart as u32..indices.len() as u32,
            });
            offset = end;
        }
        ensure!(
            offset == payload.len(),
            "complete ferry payload consumption"
        );
        for (i, line) in metadata.lines.iter().enumerate() {
            ensure!(
                line.r#ref == data.ferries()[i].r#ref
                    && line.far < count
                    && line.street < count
                    && line.far != line.street
                    && line.wake < count
                    && line.piers.len() == data.ferries()[i].stops.len()
                    && line.piers.iter().all(|&p| p < count),
                "actual line/body/landing links"
            );
            ensure!(
                line.deck == sop_core::ferries::DECK
                    && line.standing == [0., line.deck, 0.]
                    && line.standing_ceiling == 2.98
                    && line.deck + 1.72 < line.standing_ceiling,
                "authored ferry standing clearance"
            );
        }
        // Geometry is immutable. Certify the authored standing room once,
        // retaining only a fixed scalar witness for the per-step floor query.
        let mut clear_decks = [false; 64];
        for (id, line) in metadata.lines.iter().enumerate() {
            let range = &ranges[line.street];
            let lo = [-0.3, line.deck + 0.02, -0.3];
            let hi = [0.3, line.deck + super::funicular::STANDING_HEIGHT, 0.3];
            let mut clear = true;
            for tri in indices[range.indices.start as usize..range.indices.end as usize]
                .as_chunks::<3>()
                .0
            {
                let p = std::array::from_fn::<_, 3, _>(|n| {
                    vertices[range.vertices.start as usize + tri[n] as usize]
                        .position
                        .map(f64::from)
                });
                if (0..3).all(|a| {
                    p.iter().map(|p| p[a]).fold(f64::INFINITY, f64::min) < hi[a] - 1e-6
                        && p.iter().map(|p| p[a]).fold(f64::NEG_INFINITY, f64::max) > lo[a] + 1e-6
                }) {
                    clear = false;
                    break;
                }
            }
            clear_decks[id] = clear;
        }
        let data = data.seal(budget)?;
        Ok(Arc::new(Self {
            identity: ModelIdentity(Arc::new(())),
            metadata,
            vertices,
            indices,
            ranges,
            data,
            clear_decks,
        }))
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.identity.same_asset(id)
    }
    /// River payload has its one Graph credit, shared with every logical rider.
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
                .map(|p| p.name.capacity() + p.groups.capacity() * size_of::<Group>())
                .sum::<usize>()
            + self.metadata.lines.capacity() * size_of::<Line>()
            + self
                .metadata
                .lines
                .iter()
                .map(|l| l.r#ref.capacity() + l.piers.capacity() * size_of::<usize>())
                .sum::<usize>()
            + self
                .metadata
                .source_hashes
                .iter()
                .map(|(k, v)| k.capacity() + v.capacity() + 256)
                .sum::<usize>()
            + self.metadata.format.capacity()
            + self.metadata.three.capacity()
            + self.metadata.river_sha256.capacity()
            + self.metadata.payload_sha256.capacity()
    }
    pub fn geometry_bytes(&self) -> u64 {
        (self.vertices.len() * size_of::<Vertex>() + self.indices.len() * 4) as u64
    }
    /// Same temporary standing-plane interface as the genuine funicular. The
    /// ferry has an authored flat1.1m deck, with no independent floor mover.
    pub fn standing(
        &self,
        id: sop_core::ferries::Id,
        pose: &sop_core::ferries::Pose,
        world: &impl sop_core::play::Ground,
    ) -> Option<super::funicular::Standing> {
        let line = self.metadata.lines.get(id.0)?;
        let z = pose.z?;
        let region = [[pose.x - 8., pose.y - 8.], [pose.x + 8., pose.y + 8.]];
        if !world.ready_region(region) {
            return None;
        }
        if !self.clear_decks[id.0] {
            return None;
        }
        let model = glam::DMat4::from_translation(glam::DVec3::new(pose.x, z, -pose.y))
            * glam::DMat4::from_rotation_y(pose.h);
        let corners = [
            [-0.45, line.deck, -0.45],
            [0.45, line.deck, -0.45],
            [0.45, line.deck, 0.45],
            [-0.45, line.deck, 0.45],
        ]
        .map(|p| {
            model
                .transform_point3(glam::DVec3::from_array(p))
                .to_array()
        });
        let floor = super::funicular::Standing {
            floor: line.street,
            shift: [0., 0.],
            point: [pose.x, pose.y],
            height: z + line.deck,
            headroom: line.standing_ceiling - line.deck,
            corners,
        };
        for dx in [-0.3, 0., 0.3] {
            for dy in [-0.3, 0., 0.3] {
                let x = pose.x + dx;
                let y = pose.y + dy;
                let terrain = world.terrain_height(x, y);
                let roof = world.rooftop_at(x, y);
                if !terrain.is_finite()
                    || terrain > floor.height + 1e-5
                    || roof > floor.height + 1e-5
                        && roof < floor.height + super::funicular::STANDING_HEIGHT
                {
                    return None;
                }
            }
        }
        Some(floor)
    }
}
