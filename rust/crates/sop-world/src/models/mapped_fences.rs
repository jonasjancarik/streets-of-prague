//! Immutable original Source fence/hedge/barrier/ironwork Canvas pixels.
//! No map placement, collision, renderer or runtime Canvas dependency.
use super::ModelIdentity;
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of, ops::Range, sync::Arc};
#[path = "mapped_fences_descriptor.rs"]
mod descriptor;
const ENCODED: &[u8] = include_bytes!("../../../../assets/mapped-fences-v1.bin");
const MAX_ENCODED: usize = 160 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Atlas {
    Fence,
    Hedge,
    GuardRail,
    Railing,
    Chain,
}
pub const ATLASES: [Atlas; 5] = [
    Atlas::Fence,
    Atlas::Hedge,
    Atlas::GuardRail,
    Atlas::Railing,
    Atlas::Chain,
];
#[derive(Clone, Debug)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub repeat_s: bool,
    pub repeat_t: bool,
    pub anisotropy: u16,
    pub flip_y: bool,
    bytes: Range<usize>,
}
#[derive(Deserialize)]
struct Part {
    index: usize,
    width: u32,
    height: u32,
    offset: usize,
    bytes: usize,
    colour_space: String,
    flip_y: bool,
    premultiply: bool,
    wrap_s: u32,
    wrap_t: u32,
    anisotropy: u16,
    three: String,
}
#[derive(Deserialize)]
struct Metadata {
    format: String,
    version: u32,
    parts: Vec<Part>,
    raw_bytes: usize,
}
pub struct PreparedAtlases {
    identity: ModelIdentity,
    rgba: Vec<u8>,
    pictures: [Picture; 5],
}
impl PreparedAtlases {
    pub fn prepare() -> Result<Self> {
        Self::decode(ENCODED)
    }
    pub fn decode(encoded: &[u8]) -> Result<Self> {
        ensure!(
            encoded.len() >= 44 && encoded.len() <= MAX_ENCODED && &encoded[..8] == b"SOPFENC1",
            "mapped fence atlas header/cap"
        );
        ensure!(
            crate::asset_hash::sha256(encoded) == descriptor::CACHE_SHA256,
            "mapped fence canonical atlas identity"
        );
        let end = encoded.len() - 32;
        ensure!(
            crate::asset_hash::sha256(&encoded[..end]).as_slice() == &encoded[end..],
            "mapped fence atlas checksum"
        );
        let n = u32::from_le_bytes(encoded[8..12].try_into().unwrap()) as usize;
        ensure!(n <= 16384 && 12 + n < end, "mapped fence metadata bounds");
        let metadata: Metadata = serde_json::from_slice(&encoded[12..12 + n])?;
        ensure!(
            metadata.format == "SourceMappedFenceAtlases"
                && metadata.version == 1
                && metadata.parts.len() == 5
                && metadata.raw_bytes == descriptor::RAW_BYTES,
            "mapped fence atlas version/count"
        );
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(descriptor::RAW_BYTES + 1)?;
        flate2::read::ZlibDecoder::new(&encoded[12 + n..end])
            .take((descriptor::RAW_BYTES + 1) as u64)
            .read_to_end(&mut rgba)?;
        ensure!(
            rgba.len() == descriptor::RAW_BYTES
                && crate::asset_hash::sha256(&rgba) == descriptor::RAW_SHA256,
            "mapped fence complete canonical pixels"
        );
        let dims = [(128, 256), (64, 64), (128, 32), (128, 64), (128, 64)];
        let mut offset = 0;
        let mut pictures = Vec::with_capacity(5);
        for (i, p) in metadata.parts.into_iter().enumerate() {
            ensure!(
                p.index == i
                    && (p.width, p.height) == dims[i]
                    && p.offset == offset
                    && p.bytes == p.width as usize * p.height as usize * 4,
                "mapped fence atlas part bounds/order"
            );
            ensure!(
                p.colour_space == "srgb"
                    && p.flip_y
                    && !p.premultiply
                    && p.three == "187"
                    && p.wrap_s == 1000
                    && p.wrap_t == if i == 1 { 1000 } else { 1001 }
                    && p.anisotropy == if i == 1 { 1 } else { 4 },
                "mapped fence actual Source sampler"
            );
            let end = offset + p.bytes;
            ensure!(end <= rgba.len(), "mapped fence pixel range");
            pictures.push(Picture {
                width: p.width,
                height: p.height,
                repeat_s: p.wrap_s == 1000,
                repeat_t: p.wrap_t == 1000,
                anisotropy: p.anisotropy,
                flip_y: p.flip_y,
                bytes: offset..end,
            });
            offset = end;
        }
        ensure!(offset == rgba.len(), "mapped fence atlas complete payload");
        let pictures = pictures
            .try_into()
            .map_err(|_| anyhow::anyhow!("mapped fence picture count"))?;
        Ok(Self {
            identity: ModelIdentity(Arc::new(())),
            rgba,
            pictures,
        })
    }
    pub fn picture(&self, atlas: Atlas) -> &Picture {
        &self.pictures[atlas as usize]
    }
    pub fn rgba(&self, atlas: Atlas) -> &[u8] {
        &self.rgba[self.picture(atlas).bytes.clone()]
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.identity.same_asset(id)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.rgba.capacity() + 2 * size_of::<usize>()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_source_atlases_are_complete_and_sampler_qualified() {
        let p = PreparedAtlases::prepare().unwrap();
        let id = p.identity();
        assert!(p.owns(&id));
        assert!(!PreparedAtlases::prepare().unwrap().owns(&id));
        assert_eq!(
            ATLASES.iter().map(|&a| p.rgba(a).len()).sum::<usize>(),
            229376
        );
        assert!(p.retained_bytes() < 240 * 1024);
        let fence = p.rgba(Atlas::Fence);
        assert!(fence.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
        assert!(fence.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
        assert!(p.rgba(Atlas::Hedge).as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        let mut wrong = ENCODED.to_vec();
        let n = wrong.len();
        wrong[n - 1] ^= 1;
        assert!(PreparedAtlases::decode(&wrong).is_err());
        assert!(PreparedAtlases::decode(&ENCODED[..n - 1]).is_err());
    }
}
