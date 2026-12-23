//! Actual Source procedural cars and prepared global rail paths, fixed at3 cars.
use super::ModelIdentity;
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sop_core::funicular::{Car, Line};
use std::{mem::size_of, sync::Arc};
mod descriptor {
    include!("funicular_descriptor.rs");
}
mod floors;
pub use floors::{Standing,STANDING_HEIGHT};
pub const CACHE_LIMIT: usize = 4 * 1024 * 1024;
pub const CPU_CREDIT: usize = 16 * 1024 * 1024;
pub const GPU_LIMIT: u64 = 4 * 1024 * 1024;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
    pub glow: f32,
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
    pub car: usize,
    pub kind: String,
    pub close: bool,
    pub vertex_offset: usize,
    pub vertices: usize,
    pub index_offset: usize,
    pub indices: usize,
    pub groups: Vec<Group>,
    pub bounds: [[f64; 3]; 2],
}
#[derive(Deserialize)]
pub struct ModelCar {
    #[serde(flatten)]
    pub source: Car,
    pub simple: usize,
    pub close: usize,
    pub frame: Option<usize>,
    pub body_scale: [f64; 3],
}
#[derive(Deserialize)]
pub struct Metadata {
    pub format: String,
    pub map: String,
    pub three: String,
    pub index_sha256: String,
    pub vertex_bytes: usize,
    pub index_bytes: usize,
    pub pages: Vec<Page>,
    pub cars: Vec<ModelCar>,
    pub lines: Vec<Line>,
}
pub struct Prepared {
    identity: ModelIdentity,
    floors:floors::Floors,
    pub metadata: Metadata,
    pub cars: Vec<Car>,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
impl Prepared {
    pub fn decode(bytes: &[u8], index_sha: [u8; 32]) -> Result<Arc<Self>> {
        let expected = if index_sha == super::DEC19_INDEX {
            crate::asset_hash::digest(b"be734c4be9c13237c723e99fbf5e4c95449e7b1e3d081266f5970d94d44c9c73")
        } else if index_sha == super::DEC23_INDEX {
            crate::asset_hash::digest(b"f07062b206e521d009f5ae0c3a195f5a7f9848fb0d3241ba298f71905e4157c1")
        } else if index_sha == super::BETA_INDEX {
            crate::asset_hash::digest(b"5ddd87ef682502cbb7219c4c2cdac344bbf10ae16be29ef26a07921ebb93cdcc")
        } else {
            ensure!(index_sha == descriptor::INDEX_SHA, "unknown funicular map");
            descriptor::BANK_SHA
        };
        ensure!(
            bytes.len() <= CACHE_LIMIT
                && sha256(bytes) == expected
                && bytes.get(..8) == Some(b"SOPFUNI1"),
            "actual funicular bank/index source"
        );
        let n =
            u32::from_le_bytes(bytes.get(8..12).context("funicular header")?.try_into()?) as usize;
        ensure!(
            n <= 128 * 1024 && 12 + n <= bytes.len(),
            "bounded funicular metadata"
        );
        let m: Metadata = serde_json::from_slice(&bytes[12..12 + n])?;
        ensure!(
            m.format == "source_funicular_v1"
                && m.map == "praha_now"
                && m.three == "187"
                && m.index_sha256
                    == index_sha
                        .iter()
                        .map(|v| format!("{v:02x}"))
                        .collect::<String>()
                && m.pages.len() == 7
                && m.cars.len() == 3
                && m.vertex_bytes.is_multiple_of(40)
                && m.index_bytes.is_multiple_of(4)
                && m.vertex_bytes + m.index_bytes == bytes.len() - 12 - n,
            "complete actual funicular model pages"
        );
        let cars = m.cars.iter().map(|c| c.source.clone()).collect::<Vec<_>>();
        ensure!(
            sop_core::funicular::validate(&m.lines, &cars),
            "actual funicular route bounds"
        );
        let payload = &bytes[12 + n..];
        let vertices = payload[..m.vertex_bytes]
            .as_chunks::<40>()
            .0
            .iter()
            .map(|p| bytemuck::pod_read_unaligned::<Vertex>(p))
            .collect::<Vec<_>>();
        let indices = payload[m.vertex_bytes..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p))
            .collect::<Vec<_>>();
        ensure!(
            vertices.len() == 28656 && indices.len() == 68868,
            "actual Source geometry counts"
        );
        for v in &vertices {
            ensure!(
                v.position
                    .into_iter()
                    .chain(v.normal)
                    .chain(v.colour)
                    .chain([v.glow])
                    .all(f32::is_finite)
                    && v.position.into_iter().all(|n| n.abs() < 20.)
                    && v.colour.into_iter().all(|n| (0. ..=1.).contains(&n))
                    && (0. ..=2.2).contains(&v.glow),
                "finite Source funicular vertex"
            );
            let norm = v.normal.iter().map(|n| n * n).sum::<f32>();
            ensure!((norm - 1.).abs() < 0.01, "Source funicular normals");
        }
        let (mut vp, mut ip) = (0, 0);
        for p in &m.pages {
            ensure!(
                p.car < 3
                    && matches!(p.kind.as_str(), "body" | "frame")
                    && p.vertex_offset == vp
                    && p.index_offset == ip
                    && p.vertices > 0
                    && p.vertices <= 12000
                    && p.indices > 0
                    && p.indices.is_multiple_of(3)
                    && vp + p.vertices <= vertices.len()
                    && ip + p.indices <= indices.len()
                    && p.bounds
                        .iter()
                        .flatten()
                        .all(|n| n.is_finite() && n.abs() < 20.),
                "bounded Source funicular draw"
            );
            ensure!(
                indices[ip..ip + p.indices]
                    .iter()
                    .all(|n| (*n as usize) < p.vertices),
                "funicular local index integrity"
            );
            let mut covered = 0;
            for g in &p.groups {
                ensure!(
                    g.start == covered
                        && g.count > 0
                        && g.count.is_multiple_of(3)
                        && g.material <= 1,
                    "actual opaque/glass draw groups"
                );
                covered += g.count;
            }
            ensure!(
                p.groups.is_empty() || covered as usize == p.indices,
                "complete Source group coverage"
            );
            vp += p.vertices;
            ip += p.indices;
        }
        ensure!(
            vp == vertices.len() && ip == indices.len(),
            "complete funicular geometry coverage"
        );
        for c in &m.cars {
            let id = c.source.id;
            ensure!(
                m.pages
                    .get(c.simple)
                    .is_some_and(|p| p.car == id && !p.close && p.kind == "body")
                    && m.pages
                        .get(c.close)
                        .is_some_and(|p| p.car == id && p.close && p.kind == "body")
                    && c.frame.is_none_or(|f| m
                        .pages
                        .get(f)
                        .is_some_and(|p| p.car == id && p.kind == "frame"))
                    && c.body_scale
                        .into_iter()
                        .all(|s| s.is_finite() && s > 0. && s <= 1.),
                "actual car/LOD/frame association"
            );
        }
        let floors=floors::Floors::prepare(&m,&vertices,&indices)?;
        let result = Arc::new(Self {
            floors,
            identity: ModelIdentity(Arc::new(())),
            metadata: m,
            cars,
            vertices,
            indices,
        });
        ensure!(
            result.retained_bytes() + bytes.len() + 128 * 1024 <= CPU_CREDIT,
            "funicular CPU credit"
        );
        Ok(result)
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.identity.same_asset(id)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.indices.capacity() * 4
            + self.floors.bytes()
            + 128 * 1024
    }
    pub fn canonical_hash() -> [u8; 32] {
        descriptor::BANK_SHA
    }
}
