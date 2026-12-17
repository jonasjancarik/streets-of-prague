//! Canonical genuine Source lampmodels.ts constructor bank. No placements or lights.
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{collections::BTreeMap, io::Read, mem::size_of, sync::Arc};
#[path = "street_lamps_descriptor.rs"]
mod descriptor;
pub use descriptor::CLOSE_PARTS;
const ENCODED: &[u8] = include_bytes!("../../../../assets/street-lamps-v1.bin.gz");
pub const PREPARATION_BYTES: usize = 8 * 1024 * 1024;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CloseVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
    pub uv: [f32; 2],
}
const _: () = assert!(size_of::<Vertex>() == 36 && size_of::<CloseVertex>() == 44);
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub start: u32,
    pub count: u32,
    pub material: u8,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeshInfo {
    pub name: String,
    pub model: u8,
    pub close: bool,
    pub vertices: usize,
    pub stride: usize,
    pub offset: usize,
    pub bytes: usize,
    pub bounds: [[f32; 3]; 2],
    pub groups: Vec<Group>,
    pub sha256: String,
    pub glows: Vec<[f64; 3]>,
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    pub head: f64,
    pub pole: bool,
    pub r: f64,
    pub i: f64,
    pub raise: f64,
    pub glow: f64,
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pool {
    pub height: f64,
    pub peak: f64,
    pub along: f64,
    pub across: f64,
    pub arm: [f64; 2],
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub format: u32,
    pub source: BTreeMap<String, String>,
    pub three: String,
    pub parapet: f64,
    pub kinds: [Kind; 9],
    pub pool: Pool,
    pub palette: BTreeMap<String, [f64; 3]>,
    pub standard: serde_json::Value,
    pub panes: serde_json::Value,
    pub wear: serde_json::Value,
    pub parts: Vec<MeshInfo>,
}
pub enum Geometry {
    Overview(Vec<Vertex>),
    Close(Vec<CloseVertex>),
}
pub struct Mesh {
    pub info: MeshInfo,
    geometry: Geometry,
}
impl Mesh {
    pub fn bytes(&self) -> &[u8] {
        match &self.geometry {
            Geometry::Overview(v) => bytemuck::cast_slice(v),
            Geometry::Close(v) => bytemuck::cast_slice(v),
        }
    }
    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }
    fn retained_bytes(&self) -> usize {
        match &self.geometry {
            Geometry::Overview(v) => v.capacity() * 36,
            Geometry::Close(v) => v.capacity() * 44,
        }
    }
}
#[derive(Clone)]
pub struct Identity(Arc<()>);
impl Identity {
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
pub struct Prepared {
    identity: Identity,
    metadata: Metadata,
    meshes: Vec<Mesh>,
}
fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}
fn check_vertex(p: [f32; 3], n: [f32; 3], c: [f32; 3]) -> Result<()> {
    ensure!(
        p.into_iter().chain(n).chain(c).all(f32::is_finite),
        "lamp finite attributes"
    );
    ensure!(
        (n.iter().map(|v| v * v).sum::<f32>() - 1.).abs() < 1e-4
            && c.into_iter().all(|v| (0. ..=1.).contains(&v)),
        "lamp source normals/linear colours"
    );
    Ok(())
}
impl Prepared {
    pub fn encoded_sha256() -> &'static str {
        descriptor::ENCODED_HASH
    }
    pub fn prepare() -> Result<Self> {
        Self::decode(ENCODED)
    }
    pub fn identity(&self) -> Identity {
        self.identity.clone()
    }
    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }
    pub fn meshes(&self) -> &[Mesh] {
        &self.meshes
    }
    pub fn mesh(&self, model: u8, close: bool) -> Option<&Mesh> {
        self.meshes
            .iter()
            .find(|m| m.info.model == model && m.info.close == close)
    }
    pub fn gpu_bytes(&self) -> usize {
        self.meshes.iter().map(|m| m.bytes().len()).sum()
    }
    /// Validated fixed canonical metadata has a conservative16KiB reservation.
    /// Both copies of part metadata (decoded provenance and mesh descriptors)
    /// fit it; model capacities and owner/header are counted separately.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 32
            + self.meshes.capacity() * size_of::<Mesh>()
            + self.meshes.iter().map(Mesh::retained_bytes).sum::<usize>()
            + 16384
    }
    pub fn decode(encoded: &[u8]) -> Result<Self> {
        ensure!(
            encoded.len() == descriptor::ENCODED_BYTES
                && encoded.len() <= 512 * 1024
                && hex(sha256(encoded)) == descriptor::ENCODED_HASH,
            "lamp canonical encoded source identity"
        );
        ensure!(
            descriptor::RAW_BYTES <= 3 * 1024 * 1024
                && descriptor::RAW_BYTES * 2 + 65536 + encoded.len() <= PREPARATION_BYTES,
            "lamp cold decode overlap"
        );
        let mut raw = Vec::new();
        raw.try_reserve_exact(descriptor::RAW_BYTES + 1)?;
        flate2::read::GzDecoder::new(encoded)
            .take((descriptor::RAW_BYTES + 1) as u64)
            .read_to_end(&mut raw)?;
        ensure!(
            raw.len() == descriptor::RAW_BYTES
                && hex(sha256(&raw)) == descriptor::RAW_HASH
                && raw.get(..8) == Some(b"SOPLAMP1"),
            "lamp canonical decoded source identity"
        );
        let n = u32::from_le_bytes(raw.get(8..12).context("lamp header")?.try_into()?) as usize;
        ensure!(n <= 65536 && 12 + n <= raw.len(), "lamp metadata bound");
        let metadata: Metadata = serde_json::from_slice(&raw[12..12 + n])?;
        ensure!(
            metadata.format == 1
                && metadata.three == "187"
                && metadata.parts.len() == CLOSE_PARTS.len()
                && metadata.source.len() == 8
                && metadata.palette.len() == 5
                && metadata.parapet == 1.,
            "lamp actual source profile"
        );
        ensure!(
            metadata.standard["roughness"] == 0.52
                && metadata.standard["metalness"] == 0.18
                && metadata.panes["opacity"] == 0.18
                && metadata.panes["shininess"] == 72
                && metadata.panes["depthWrite"] == false,
            "lamp actual close materials"
        );
        let mut meshes = Vec::new();
        meshes.try_reserve_exact(CLOSE_PARTS.len())?;
        let mut offset = 0;
        let mut seen = [[false; 2]; 8];
        for (part_index, info) in metadata.parts.iter().enumerate() {
            ensure!(
                info.close == CLOSE_PARTS[part_index]
                    && info.model < 8
                    && info.vertices > 0
                    && info.vertices <= 16384
                    && info.vertices.is_multiple_of(3)
                    && info.stride == if info.close { 44 } else { 36 }
                    && info.offset == offset
                    && info.bytes == info.vertices * info.stride,
                "lamp complete stream layout"
            );
            ensure!(
                !seen[info.model as usize][usize::from(info.close)],
                "lamp duplicate model"
            );
            seen[info.model as usize][usize::from(info.close)] = true;
            let end = offset
                .checked_add(info.bytes)
                .context("lamp stream overflow")?;
            let bytes = raw
                .get(12 + n + offset..12 + n + end)
                .context("lamp complete geometry")?;
            ensure!(
                hex(sha256(bytes)) == info.sha256,
                "lamp part source identity"
            );
            let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            let mut examine = |p, n, c| -> Result<()> {
                check_vertex(p, n, c)?;
                for (j, v) in p.into_iter().enumerate() {
                    bounds[0][j] = bounds[0][j].min(v);
                    bounds[1][j] = bounds[1][j].max(v);
                }
                Ok(())
            };
            let geometry = if info.close {
                let mut out = Vec::new();
                out.try_reserve_exact(info.vertices)?;
                for b in bytes.as_chunks::<44>().0 {
                    let v: CloseVertex = bytemuck::pod_read_unaligned(b);
                    examine(v.position, v.normal, v.colour)?;
                    ensure!(
                        v.uv.into_iter().all(f32::is_finite),
                        "lamp actual mantle UV"
                    );
                    out.push(v);
                }
                Geometry::Close(out)
            } else {
                let mut out = Vec::new();
                out.try_reserve_exact(info.vertices)?;
                for b in bytes.as_chunks::<36>().0 {
                    let v: Vertex = bytemuck::pod_read_unaligned(b);
                    examine(v.position, v.normal, v.colour)?;
                    out.push(v);
                }
                Geometry::Overview(out)
            };
            ensure!(
                bounds == info.bounds
                    && info.glows.len() <= 2
                    && info.glows.iter().flatten().all(|v| v.is_finite()),
                "lamp actual bounds/glows"
            );
            if info.close && matches!(info.model, 0 | 4 | 5 | 7) {
                ensure!(info.groups.len() == 1 && info.groups[0].start == 0
                    && info.groups[0].material == 0 && info.groups[0].count as usize == info.vertices,
                    "lamp complete electric housing and optics");
            } else if info.close {
                ensure!(
                    info.groups.len() == 2
                        && info.groups[0].start == 0
                        && info.groups[0].material == 0
                        && info.groups[1].material == 1
                        && info.groups[1].start == info.groups[0].count
                        && (info.groups[1].start + info.groups[1].count) as usize == info.vertices
                        && info.groups.iter().all(|g| g.count.is_multiple_of(3)),
                    "lamp full body/pane groups"
                );
            } else {
                ensure!(info.groups.is_empty(), "lamp original overview material");
            }
            meshes.push(Mesh {
                info: info.clone(),
                geometry,
            });
            offset = end;
        }
        ensure!(
            12 + n + offset == raw.len()
                && seen
                    .iter()
                    .enumerate()
                    .all(|(m, s)| s[0] == (m < 7) && s[1]),
            "lamp complete canonical inventory"
        );
        Ok(Self {
            identity: Identity(Arc::new(())),
            metadata,
            meshes,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_source_inventory_materials_and_tamper() -> Result<()> {
        let p = Prepared::prepare()?;
        assert_eq!(p.gpu_bytes(), 2253120);
        assert!(p.retained_bytes() < 3 * 1024 * 1024);
        assert_eq!(p.mesh(1, true).unwrap().info.groups[1].count, 72);
        assert_eq!(p.mesh(0, true).unwrap().info.vertices, 4344);
        assert_eq!(p.mesh(7, true).unwrap().info.vertices, 3528);
        let id = p.identity();
        assert!(id.same(&p.identity()));
        assert!(!id.same(&Prepared::prepare()?.identity()));
        let mut bad = ENCODED.to_vec();
        let n = bad.len() / 2;
        bad[n] ^= 1;
        assert!(Prepared::decode(&bad).is_err());
        assert!(Prepared::decode(&ENCODED[..ENCODED.len() - 1]).is_err());
        Ok(())
    }
}
