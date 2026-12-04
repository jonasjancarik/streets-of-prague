//! Actual Source helicopter GLB, rotor trails/blur, cockpit and canopy pages.
//! Immutable shared data only: no flight, actor, roof or GPU authority.
use super::ModelIdentity;
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use bytemuck::Zeroable;
use serde::Deserialize;
use std::{io::Read, mem::size_of, sync::Arc};
#[path = "police_air_body.rs"]
mod body;
pub use body::{BodySource, PREPARATION_BYTES as BODY_PREPARATION_BYTES};

const ENCODED: &[u8] = include_bytes!("../../../../assets/police-air-v1.bin.gz");
const DECODED: usize = 3_817_640;
const CANONICAL: &str = "7552ea4ed51b91862629bd1e2cfdf2d069f00298e3569ccb82e3298c311a93c6";
pub const CACHE_LIMIT: usize = 4 * 1024 * 1024;
pub const PREPARATION_BYTES: usize = 16 * 1024 * 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
    pub alpha: f32,
    ///0 fixed body/cabin/blur,1 actual main-rotor pivot,2 actual tail pivot.
    pub part: f32,
    ///0 fixed Source colour,1 body paint,2 band,3 stripe.
    pub painted: f32,
}
const _: () = assert!(size_of::<Vertex>() == 48);

#[derive(Deserialize)]
pub struct Group {
    pub start: usize,
    pub vertices: usize,
    pub part: u8,
    pub painted: u8,
    pub wear: Option<Wear>,
    pub transparent: bool,
    pub depth_write: bool,
    pub double_side: bool,
    pub basic: bool,
    pub phong: bool,
    pub shininess: f32,
    pub specular: [f32; 3],
}
#[derive(Deserialize)]
pub struct Wear {
    #[serde(default)]
    pub foot: f32,
    #[serde(default)]
    pub grime: f32,
    #[serde(default)]
    pub streaks: f32,
    #[serde(default)]
    pub dust: f32,
    pub mottle: f32,
}
#[derive(Deserialize)]
pub struct Page {
    pub street: bool,
    pub offset: usize,
    pub vertices: usize,
    pub groups: Vec<Group>,
    pub bounds: [[f64; 3]; 2],
    pub rotor_vertices: usize,
    pub tail_vertices: usize,
    pub cockpit_vertices: usize,
    pub rotor_hub: [f64; 3],
    pub tail_hub: [f64; 3],
}
#[derive(Deserialize)]
struct Metadata {
    format: String,
    stride: usize,
    pages: Vec<Page>,
    glb: Input,
    payload_sha256: String,
}
#[derive(Deserialize)]
struct Input {
    path: String,
    bytes: usize,
    sha256: String,
}
pub struct PreparedPoliceAir {
    identity: ModelIdentity,
    glb_digest: [u8; 32],
    vertices: Vec<Vertex>,
    pages: [Page; 2],
}
fn hex(bytes: &[u8]) -> String {
    sha256(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
fn word(bytes: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(
        bytes
            .get(at..at + 4)
            .context("police air header")?
            .try_into()?,
    ) as usize)
}
impl PreparedPoliceAir {
    /// Caller prepays PREPARATION_BYTES before decode. The original GLB is
    /// authenticated even though the pre-expanded bank has no runtime JS loader.
    pub fn prepare(glb: &[u8]) -> Result<Self> {
        ensure!(glb.len() <= 1024 * 1024, "bounded actual helicopter GLB");
        const _: () = assert!(DECODED < CACHE_LIMIT);
        let mut raw = Vec::new();
        raw.try_reserve_exact(DECODED + 1)?;
        flate2::read::GzDecoder::new(ENCODED)
            .take((DECODED + 1) as u64)
            .read_to_end(&mut raw)?;
        ensure!(
            raw.len() == DECODED && hex(&raw) == CANONICAL,
            "canonical complete police air bank"
        );
        ensure!(
            raw.get(..8) == Some(b"SOPAIR01") && word(&raw, 8)? == 1 && word(&raw, 20)? == 2,
            "police air bank format"
        );
        let json = word(&raw, 12)?;
        let payload = word(&raw, 16)?;
        ensure!(
            json <= 64 * 1024 && 64 + json + payload == raw.len(),
            "bounded police air sections"
        );
        ensure!(
            sha256(&raw[64..]) == raw[32..64],
            "police air sealed sections"
        );
        let meta: Metadata = serde_json::from_slice(&raw[64..64 + json])?;
        let data = &raw[64 + json..];
        ensure!(
            meta.format == "sop-police-air-v1"
                && meta.stride == size_of::<Vertex>()
                && meta.pages.len() == 2
                && data.len().is_multiple_of(size_of::<Vertex>())
                && meta.payload_sha256 == hex(data),
            "complete police air schema/payload"
        );
        ensure!(
            meta.glb.path == "helicopters.glb"
                && meta.glb.bytes == glb.len()
                && meta.glb.sha256 == hex(glb),
            "actual helicopter GLB owner mismatch"
        );
        let mut offset = 0usize;
        for (i, page) in meta.pages.iter().enumerate() {
            ensure!(
                page.street == (i == 1)
                    && page.offset == offset
                    && page.vertices > 0
                    && page.vertices <= 50_000
                    && page.vertices.is_multiple_of(3)
                    && page.groups.len() <= 32
                    && page.rotor_vertices > 0
                    && page.tail_vertices > 0
                    && (page.cockpit_vertices > 0) == page.street,
                "whole police air page"
            );
            ensure!(
                page.bounds
                    .iter()
                    .flatten()
                    .chain(&page.rotor_hub)
                    .chain(&page.tail_hub)
                    .all(|n| n.is_finite() && n.abs() < 32.)
                    && (0..3).all(|a| page.bounds[0][a] < page.bounds[1][a]),
                "actual police air bounds/pivots"
            );
            let mut end = 0usize;
            for group in &page.groups {
                ensure!(
                    group.start == end
                        && group.vertices > 0
                        && group.vertices.is_multiple_of(3)
                        && group.part <= 2
                        && group.painted <= 3
                        && group.shininess.is_finite()
                        && group.shininess >= 0.
                        && group.wear.as_ref().is_none_or(|w| [
                            w.foot, w.grime, w.streaks, w.dust, w.mottle
                        ]
                        .into_iter()
                        .all(|n| n.is_finite() && (0. ..=10.).contains(&n)))
                        && group
                            .specular
                            .into_iter()
                            .all(|n| n.is_finite() && (0. ..=1.).contains(&n)),
                    "actual police air material group"
                );
                end = end
                    .checked_add(group.vertices)
                    .context("police air group overflow")?;
            }
            ensure!(end == page.vertices, "police air page omitted a material");
            offset = offset
                .checked_add(page.vertices * size_of::<Vertex>())
                .context("police air page overflow")?;
        }
        ensure!(
            offset == data.len()
                && offset + size_of::<Self>() + 64 * size_of::<Group>() <= CACHE_LIMIT,
            "police air retained reservation"
        );
        let mut vertices = Vec::new();
        vertices.try_reserve_exact(data.len() / size_of::<Vertex>())?;
        vertices.resize(data.len() / size_of::<Vertex>(), Vertex::zeroed());
        bytemuck::cast_slice_mut(&mut vertices).copy_from_slice(data);
        for page in &meta.pages {
            let first = page.offset / size_of::<Vertex>();
            for group in &page.groups {
                for v in &vertices[first + group.start..first + group.start + group.vertices] {
                    let norm = v.normal.into_iter().map(|n| n * n).sum::<f32>();
                    ensure!(
                        v.position
                            .into_iter()
                            .chain(v.normal)
                            .chain(v.colour)
                            .chain([v.alpha, v.part, v.painted])
                            .all(f32::is_finite)
                            && v.colour.into_iter().all(|n| (0. ..=1.).contains(&n))
                            && (0. ..=1.).contains(&v.alpha)
                            && (0.5..1.5).contains(&norm)
                            && v.part == f32::from(group.part)
                            && v.painted == f32::from(group.painted),
                        "finite complete police air vertex"
                    );
                }
            }
        }
        let pages = meta
            .pages
            .try_into()
            .ok()
            .context("actual police air pages")?;
        let value = Self {
            identity: ModelIdentity(Arc::new(())),
            glb_digest: sha256(glb),
            vertices,
            pages,
        };
        ensure!(
            value.retained_bytes() <= CACHE_LIMIT,
            "actual police air allocation"
        );
        Ok(value)
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, owner: &ModelIdentity) -> bool {
        self.identity.same_asset(owner)
    }
    /// The caller prepays BODY_PREPARATION_BYTES, then retains the actual
    /// descriptor capacity while the Native Scene borrows its original points.
    pub fn body_source(&self, glb: &[u8]) -> Result<BodySource> {
        BodySource::prepare(self.identity(), self.glb_digest, glb)
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn page(&self, street: bool) -> &Page {
        &self.pages[usize::from(street)]
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + self.vertices.capacity() * size_of::<Vertex>()
            + self
                .pages
                .iter()
                .map(|p| p.groups.capacity() * size_of::<Group>())
                .sum::<usize>()
    }
}
