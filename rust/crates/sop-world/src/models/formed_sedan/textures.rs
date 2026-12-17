//! Genuine source Canvas pixels. Cold CPU admission only, never GPU readiness.
use super::{ModelIdentity, hash, word};
use crate::asset_hash::sha256;
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{io::Read, mem::size_of, sync::Arc};

pub const WIDTH: u32 = 512;
pub const HEIGHT: u32 = 256;
pub const BASE_BYTES: usize = WIDTH as usize * HEIGHT as usize * 4;
pub const MIP_LEVELS: u32 = 10;
pub const GPU_MIP_BYTES: usize = 699052;
pub const MAX_CACHE_BYTES: usize = 1024 * 1024;
pub const MAX_RETAINED_BYTES: usize = 2 * 1024 * 1024;
const MAX_METADATA: usize = 64 * 1024;
const CACHE_HASH: &str = "44b31818f16a4bc75458abeca0ce8842ee1d3cdbd5bdf8dd93e7b0a5fff6f68d";
const PIXEL_HASH: &str = "8eac0d6850bbca4f8dce7a35e6e426ce79420f7f67cac8ee28aa62774a58dd45";
const EMBEDDED: &[u8] = include_bytes!("../../../../../assets/sedan-instruments-v1.bin.gz");

/// Source Canvas RGBA is top-left, opaque, unpremultiplied sRGB. To keep the
/// source UVs/flipY semantics, flip rows exactly once before native upload to
/// RGBA8UnormSrgb. Prepare the actual mip chain before material admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstrumentContract {
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
    pub gpu_mip_bytes: usize,
    pub srgb: bool,
    pub clamp_s_and_t: bool,
    pub linear_min_mag_and_mips: bool,
    pub anisotropy: u16,
    pub flip_y: bool,
    pub premultiplied: bool,
}
pub const CONTRACT: InstrumentContract = InstrumentContract {
    width: WIDTH,
    height: HEIGHT,
    mip_levels: MIP_LEVELS,
    gpu_mip_bytes: GPU_MIP_BYTES,
    srgb: true,
    clamp_s_and_t: true,
    linear_min_mag_and_mips: true,
    anisotropy: 4,
    flip_y: true,
    premultiplied: false,
};
pub struct InstrumentTexture {
    rgba: Vec<u8>,
    provenance: Value,
    metadata_reservation: usize,
    owner: ModelIdentity,
}
impl InstrumentTexture {
    /// Bounded decompression of the committed public-derived source asset.
    /// Scratch capacity is at most 1 MiB+1; no font/browser work at runtime.
    pub fn from_embedded() -> Result<Self> {
        ensure!(
            EMBEDDED.len() <= 256 * 1024,
            "instrument compressed input cap"
        );
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(MAX_CACHE_BYTES + 1)?;
        flate2::read::GzDecoder::new(EMBEDDED)
            .take((MAX_CACHE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= MAX_CACHE_BYTES, "instrument inflate cap");
        Self::decode(&bytes)
    }
    /// Accept only the captured canonical source Canvas, not arbitrary bitmap
    /// replacements. Limits and exact provenance/pixels precede output storage.
    pub fn decode(cache: &[u8]) -> Result<Self> {
        ensure!(
            cache.len() >= 64
                && cache.len() <= MAX_CACHE_BYTES
                && &cache[..8] == b"SOPSDI01"
                && word(cache, 8) == 1,
            "instrument cache header/budget"
        );
        let metadata_len = word(cache, 12);
        ensure!(
            metadata_len <= MAX_METADATA
                && word(cache, 16) == WIDTH as usize
                && word(cache, 20) == HEIGHT as usize
                && word(cache, 24) == 4
                && word(cache, 28) == BASE_BYTES
                && 64usize
                    .checked_add(metadata_len)
                    .and_then(|n| n.checked_add(BASE_BYTES))
                    == Some(cache.len()),
            "instrument layout/complete length"
        );
        ensure!(
            sha256(cache) == hash(CACHE_HASH)?,
            "canonical instrument provenance changed"
        );
        let pixels = &cache[64 + metadata_len..];
        ensure!(
            sha256(pixels) == hash(PIXEL_HASH)? && cache[32..64] == hash(PIXEL_HASH)?,
            "canonical source instrument pixels changed"
        );
        let provenance: Value = serde_json::from_slice(&cache[64..64 + metadata_len])?;
        ensure!(
            provenance["source"] == "src/sedanFinish.ts::sedanInstruments"
                && provenance["three_revision"] == "187"
                && provenance["rows"] == "canvas_top_left"
                && provenance["rgba_sha256"] == PIXEL_HASH
                && provenance["mip_levels"] == MIP_LEVELS
                && provenance["gpu_rgba8_mip_bytes"] == GPU_MIP_BYTES,
            "instrument source contract"
        );
        ensure!(
            provenance["state"]
                == json!({"color_space":"srgb","wrap_s":1001,"wrap_t":1001,"min_filter":1008,"mag_filter":1006,"anisotropy":4,"generate_mipmaps":true,"flip_y":true,"premultiply_alpha":false,"format":1023,"type":1009}),
            "instrument sampler/color contract"
        );
        let metadata_reservation = metadata_len * 8;
        ensure!(
            BASE_BYTES + metadata_reservation + size_of::<Self>() <= MAX_RETAINED_BYTES,
            "instrument retained CPU cap"
        );
        Ok(Self {
            rgba: pixels.to_vec(),
            provenance,
            metadata_reservation,
            owner: ModelIdentity(Arc::new(())),
        })
    }
    pub fn rgba_top_left(&self) -> &[u8] {
        &self.rgba
    }
    pub fn contract(&self) -> InstrumentContract {
        CONTRACT
    }
    pub fn provenance(&self) -> &Value {
        &self.provenance
    }
    pub fn identity(&self) -> ModelIdentity {
        self.owner.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.owner.same_asset(id)
    }
    pub fn matches_source(&self, sha: &str) -> bool {
        self.provenance["source_sha256"]
            .as_array()
            .is_some_and(|v| v.iter().any(|x| x.as_str() == Some(sha)))
    }
    /// Report each immutable shared owner once; metadata uses a conservative
    /// eight-times-input reservation. Static gzip bytes are separate, not heap.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.rgba.capacity() + self.metadata_reservation
    }
    pub const fn embedded_bytes() -> usize {
        EMBEDDED.len()
    }
    pub fn mip_extent(level: u32) -> Option<(u32, u32)> {
        (level < MIP_LEVELS).then(|| ((WIDTH >> level).max(1), (HEIGHT >> level).max(1)))
    }
    /// Caller-provided cold upload scratch; invalid output leaves it unchanged.
    pub fn write_flipped_base(&self, output: &mut [u8]) -> Result<()> {
        ensure!(output.len() == BASE_BYTES, "instrument upload output size");
        let row = WIDTH as usize * 4;
        for y in 0..HEIGHT as usize {
            output[y * row..(y + 1) * row].copy_from_slice(
                &self.rgba[(HEIGHT as usize - 1 - y) * row..(HEIGHT as usize - y) * row],
            );
        }
        Ok(())
    }
}
