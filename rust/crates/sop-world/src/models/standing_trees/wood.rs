//! Additional Source streetTreeGeometry tessellations. Never used by physics.
use super::{Part, Vertex};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of};

const ENCODED: &[u8] = include_bytes!("../../../../../assets/standing-tree-wood-v3.bin.gz");
pub const RAW_BYTES: usize = 1118058;
pub const GPU_BYTES: usize = 1116672;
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
            ENCODED_BYTES == 348948 && ENCODED[..4] == [31, 139, 8, 0],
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
                        0xef,0xd6,0x17,0xa4,0xdb,0x63,0xb4,0x8c,0xbf,0x40,0x4f,0x10,0x36,0xeb,0x4a,0xe7,0xa8,0x04,0x2b,0x1c,0xb4,0xf6,0xba,0xbd,0x40,0xb7,0xe0,0x1c,0x51,0x87,0x72,0xce],
            "Source wood complete SHA/size"
        );
        ensure!(&raw[..8] == b"SOPTWD01", "Source wood format");
        let n = |at| u32::from_le_bytes(raw[at..at + 4].try_into().unwrap()) as usize;
        ensure!(
            n(8) == 1 && n(12) == 1322 && n(16) == 9572 && n(20) == 20724,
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
                    && p.first == first
                    && p.count % 3 == 0
                    && p.simple.is_none()
                    && p.bounds.iter().flatten().all(|v| v.is_finite()),
                "Source wood ordered ranges"
            );
            first = first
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
            shadow: None,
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
            (13929, 28515, 10)
        );
        assert_eq!(
            wood.vertices().len() * 108 + wood.indices().len() * 4,
            super::GPU_BYTES
        );
        for (detail, counts) in [(0.5, [2856, 3441]), (0.75, [6291, 8136])] {
            for (kind, count) in (4..=5).zip(counts) {
                assert_eq!(wood.part(detail, kind).unwrap().count, count);
            }
        }
        assert!(wood.part(1., 4).is_none());
        assert!(wood.retained_bytes() < super::COLD_BYTES);
        Ok(())
    }
}
