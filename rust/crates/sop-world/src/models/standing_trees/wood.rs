//! Additional Source streetTreeGeometry tessellations. Never used by physics.
use super::{Part, Vertex};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of};

const ENCODED: &[u8] = include_bytes!("../../../../../assets/standing-tree-wood-v3.bin.gz");
pub const RAW_BYTES: usize = 2120846;
pub const GPU_BYTES: usize = 2119440;
pub const ENCODED_BYTES: usize = ENCODED.len();
// Pinned flate2 1.1.5/miniz_oxide 0.8.9 has one boxed InflateState (32 KiB
// dictionary plus bounded Huffman tables). No gzip optional header is present.
// This codec-work bound includes that allocation and its inline decoder/header.
const CODEC_WORK_BYTES: usize = 64 * 1024;
pub const COLD_BYTES: usize = ENCODED_BYTES
    + RAW_BYTES
    + 1
    + GPU_BYTES
    + size_of::<PreparedWood>()
    + size_of::<Metadata<'static>>()
    + size_of::<Vec<u8>>()
    + size_of::<flate2::bufread::GzDecoder<&'static [u8]>>()
    + CODEC_WORK_BYTES;

#[derive(Clone, Copy, Deserialize)]
pub struct WoodPart {
    pub detail: f32,
    pub kind: usize,
    pub first: u32,
    pub count: u32,
    pub vertices: usize,
    pub simple: Option<[u32; 2]>,
    /// What the shadow is cast by: larger sprays that are drawn in no picture, and the wood.
    /// Only the .5 parts have it. It begins before `first`.
    pub shadow: Option<[u32; 2]>,
    pub bounds: [[f32; 3]; 2],
}
#[derive(Deserialize)]
struct Metadata<'a> {
    format: &'a str,
    three: &'a str,
    vertex_stride: usize,
    vertices: usize,
    indices: usize,
    parts: [WoodPart; 4],
}
pub struct PreparedWood {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    parts: [WoodPart; 4],
}
impl PreparedWood {
    pub fn prepare() -> Result<Self> {
        ensure!(
            ENCODED_BYTES == 701492 && ENCODED[..4] == [31, 139, 8, 0],
            "Source wood gzip origin/header"
        );
        let mut raw = Vec::new();
        raw.try_reserve_exact(RAW_BYTES + 1)?;
        flate2::bufread::GzDecoder::new(ENCODED)
            .take((RAW_BYTES + 1) as u64)
            .read_to_end(&mut raw)?;
        ensure!(
            raw.len() == RAW_BYTES
                && crate::asset_hash::sha256(&raw)
                    == [
                        0xd8,0x97,0x8e,0xf9,0xb1,0x6e,0xf1,0xc7,0x6a,0xc1,0x3e,0x2d,0x6a,0x91,0xd2,0x9a,0xaa,0xae,0xb2,0x33,0xd9,0xba,0x34,0x0d,0x70,0x2e,0xec,0xfd,0xd3,0x2b,0x3f,0x48],
            "Source wood complete SHA/size"
        );
        ensure!(&raw[..8] == b"SOPTWD01", "Source wood format");
        let n = |at| u32::from_le_bytes(raw[at..at + 4].try_into().unwrap()) as usize;
        ensure!(
            n(8) == 1 && n(12) == 1342 && n(16) == 18331 && n(20) == 34923,
            "Source wood counts"
        );
        let head = 64 + n(12);
        let meta: Metadata<'_> = serde_json::from_slice(&raw[64..head])?;
        ensure!(
            meta.format == "SourceStandingTreeWood1"
                && meta.three == "187"
                && meta.vertex_stride == 108
                && meta.vertices == n(16)
                && meta.indices == n(20)
                && head + GPU_BYTES == raw.len(),
            "Source wood authenticated descriptor"
        );
        let mut vertices = Vec::new();
        vertices.try_reserve_exact(meta.vertices)?;
        for b in raw[head..head + meta.vertices * 108].as_chunks::<108>().0 {
            let v = bytemuck::pod_read_unaligned::<Vertex>(b);
            ensure!(
                bytemuck::cast_slice::<Vertex, f32>(std::slice::from_ref(&v))
                    .iter()
                    .all(|v| v.is_finite()),
                "Source wood finite attributes"
            );
            vertices.push(v);
        }
        let mut indices = Vec::new();
        indices.try_reserve_exact(meta.indices)?;
        for b in raw[head + meta.vertices * 108..].as_chunks::<4>().0 {
            let i = u32::from_le_bytes(*b);
            ensure!((i as usize) < vertices.len(), "Source wood index");
            indices.push(i);
        }
        let mut first = 0u32;
        for (i, p) in meta.parts.iter().enumerate() {
            ensure!(
                p.detail == if i < 2 { 0.5 } else { 0.75 }
                    && p.kind == 4 + i % 2
                    && p.shadow.is_some() == (i < 2)
                    && p.shadow.map_or(first, |s| s[0]) == first
                    && p.first >= first
                    && p.shadow.is_none_or(|s| s[1] % 3 == 0 && s[0] + s[1] <= p.first + p.count)
                    && p.count % 3 == 0
                    && p.simple.is_none()
                    && p.bounds.iter().flatten().all(|v| v.is_finite()),
                "Source wood ordered ranges"
            );
            first = p
                .first
                .checked_add(p.count)
                .ok_or_else(|| anyhow::anyhow!("Source wood range overflow"))?;
        }
        ensure!(
            first as usize == indices.len()
                && vertices.capacity() == meta.vertices
                && indices.capacity() == meta.indices,
            "Source wood complete exact allocation"
        );
        Ok(Self {
            vertices,
            indices,
            parts: meta.parts,
        })
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
    pub fn part(&self, detail: f32, kind: usize) -> Option<Part> {
        if !(4..=5).contains(&kind) {
            return None;
        }
        let base = if detail == 0.5 {
            0
        } else if detail == 0.75 {
            2
        } else {
            return None;
        };
        let p = &self.parts[base + kind - 4];
        Some(Part {
            kind: p.kind,
            first: p.first,
            count: p.count,
            vertices: p.vertices,
            simple: p.simple,
            shadow: p.shadow,
            bounds: p.bounds,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.indices.capacity() * size_of::<u32>()
            + ENCODED_BYTES
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn authenticated_source_wood_preserves_original_physical_bank() -> anyhow::Result<()> {
        let old = super::super::PreparedTrees::prepare()?;
        let wood = super::PreparedWood::prepare()?;
        assert_eq!(
            (old.vertices().len(), old.indices().len(), old.parts().len()),
            (20118, 38706, 10)
        );
        assert_eq!(
            wood.vertices().len() * 108 + wood.indices().len() * 4,
            super::GPU_BYTES
        );
        for (detail, counts) in [(0.5, [4557, 5493]), (0.75, [10056, 12927])] {
            for (kind, count) in (4..=5).zip(counts) {
                assert_eq!(wood.part(detail, kind).unwrap().count, count);
            }
        }
        assert!(wood.part(1., 4).is_none());
        assert!(wood.retained_bytes() < super::COLD_BYTES);
        Ok(())
    }
}
