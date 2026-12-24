//! Tree meshes: the original trunks, branches and far shrubs, and the native game's own crowns,
//! conifers and near bushes (assets/trees/crowns.py, evergreens.py). No placements or GPU state.
pub mod wood;
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of, sync::Arc};
const ENCODED: &[u8] = include_bytes!("../../../../assets/standing-trees-v3.bin.gz");
pub const RAW_BYTES: usize = 3355892;
/// Vertices and indices, as uploaded.
pub const GPU_BYTES: usize = 3352104;
const HASH: &str = "5b0615e3875e9106dc97af4f43f8c2b10aaef0e288947bc8f5f1b8cdbc3602d0";
/// The parts, in order: 0, 1 broadleaf crowns seen from above and from afar, small and big;
/// 2 shrubs from above; 3 far spruce; 4, 5 broadleaf trees near by; 6, 7 the leaves that dress
/// 0 and 1 from above; 8 far shrubs; 9 near spruce; 10 near and 11 far pine; near bushes:
/// 12 arching, 13 dense, 14 creeping juniper.
pub const PARTS: usize = 15;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub tuft: [f32; 3],
    pub across: [f32; 3],
    pub along: [f32; 3],
    pub uv: [f32; 2],
    pub part: [f32; 4],
    pub anchor: [f32; 3],
}
const _: () = assert!(size_of::<Vertex>() == 108);
#[derive(Clone, Copy, Deserialize)]
pub struct Part {
    pub kind: usize,
    pub first: u32,
    pub count: u32,
    pub vertices: usize,
    pub simple: Option<[u32; 2]>,
    /// The first leaves only: enough for a shadow.
    pub shadow: Option<[u32; 2]>,
    pub bounds: [[f32; 3]; 2],
}
#[derive(Deserialize)]
struct Metadata {
    format: String,
    three: String,
    vertex_stride: usize,
    vertices: usize,
    indices: usize,
    parts: Vec<Part>,
}
pub struct PreparedTrees {
    identity: super::ModelIdentity,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    parts: [Part; PARTS],
}
impl PreparedTrees {
    pub fn prepare() -> Result<Self> {
        let mut raw = Vec::new();
        raw.try_reserve_exact(RAW_BYTES + 1)?;
        flate2::read::GzDecoder::new(ENCODED)
            .take((RAW_BYTES + 1) as u64)
            .read_to_end(&mut raw)?;
        ensure!(
            raw.len() == RAW_BYTES
                && crate::asset_hash::sha256(&raw)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
                    == HASH,
            "standing Source geometry SHA/size"
        );
        ensure!(&raw[..8] == b"SOPTREE1", "standing cache format");
        let n = |at| u32::from_le_bytes(raw[at..at + 4].try_into().unwrap()) as usize;
        ensure!(
            n(8) == 1 && n(12) <= 65536 && n(16) == 29024 && n(20) == 54378,
            "standing cache counts"
        );
        let head = 64 + n(12);
        let meta: Metadata = serde_json::from_slice(&raw[64..head])?;
        ensure!(
            meta.format == "SourceStandingTrees1"
                && meta.three == "187"
                && meta.vertex_stride == 108
                && meta.vertices == n(16)
                && meta.indices == n(20)
                && meta.parts.len() == PARTS,
            "standing descriptor"
        );
        ensure!(
            head + meta.vertices * 108 + meta.indices * 4 == raw.len(),
            "standing complete payload"
        );
        let mut vertices = Vec::new();
        vertices.try_reserve_exact(meta.vertices)?;
        for b in raw[head..head + meta.vertices * 108].as_chunks::<108>().0 {
            let v = bytemuck::pod_read_unaligned::<Vertex>(b);
            ensure!(
                bytemuck::cast_slice::<Vertex, f32>(std::slice::from_ref(&v))
                    .iter()
                    .all(|v| v.is_finite()),
                "standing finite vertex"
            );
            vertices.push(v);
        }
        let mut indices = Vec::new();
        indices.try_reserve_exact(meta.indices)?;
        for b in raw[head + meta.vertices * 108..].as_chunks::<4>().0 {
            let i = u32::from_le_bytes(*b);
            ensure!((i as usize) < vertices.len(), "standing index range");
            indices.push(i);
        }
        for (i, p) in meta.parts.iter().enumerate() {
            ensure!(
                [p.simple, p.shadow]
                    .into_iter()
                    .flatten()
                    .all(|r| r[0] as usize + r[1] as usize <= indices.len() && r[1] % 3 == 0)
                    && p.kind == i
                    && p.first as usize + p.count as usize <= indices.len()
                    && p.count % 3 == 0
                    && p.bounds.iter().flatten().all(|v| v.is_finite()),
                "standing source part range"
            );
        }
        Ok(Self {
            identity: super::ModelIdentity(Arc::new(())),
            vertices,
            indices,
            parts: meta
                .parts
                .try_into()
                .map_err(|_| anyhow::anyhow!("standing parts"))?,
        })
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
    pub fn parts(&self) -> &[Part; PARTS] {
        &self.parts
    }
    pub fn identity(&self) -> super::ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, id: &super::ModelIdentity) -> bool {
        self.identity.same_asset(id)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * 108
            + self.indices.capacity() * 4
            + 2 * size_of::<usize>()
    }
}

#[cfg(test)]
mod tests {
    /// Trunks and branches are what cars hit: new leaves must not move them. The hash is
    /// that of the original bank, standing-trees-v2.
    #[test]
    fn new_leaves_keep_the_original_wood() -> anyhow::Result<()> {
        let bank = super::PreparedTrees::prepare()?;
        assert_eq!(
            bank.vertices().len() * 108 + bank.indices().len() * 4,
            super::GPU_BYTES
        );
        let mut wood = Vec::new();
        for part in &bank.parts()[4..6] {
            let first = part.first as usize;
            for t in bank.indices()[first..first + part.count as usize].as_chunks::<3>().0 {
                if bank.vertices()[t[0] as usize].part[0] > 0.5 {
                    for &i in t {
                        wood.extend_from_slice(bytemuck::cast_slice(&bank.vertices()[i as usize].position));
                    }
                }
            }
        }
        assert_eq!(wood.len() / 36, 2488);
        let hash: String = crate::asset_hash::sha256(&wood).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hash, "3dc240c7a630d60681ae516ac554d0227cb9fcc80210e38f89bfd66880cac0ab");
        Ok(())
    }
}
