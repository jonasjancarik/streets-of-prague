//! Actual source display/reflection images, authenticated before decode.
//! Retains base pixels for device recreation; mipmaps are prepared on the GPU.
use crate::canonical_hash::{digest, sha256};
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const SHOP_HASH: [u8; 32] =
    digest(b"10293731d905842c31ec8da0f7ee0416a4379e93325e44e78bf6e357fd7ad3d2");
pub const STRIP_HASH: [u8; 32] =
    digest(b"bc23f79c3c729c86b23a6bd97946431707273b316b2925e2bc0654e401d0b6e2");
pub const GPU_TEXTURE_BYTES: u64 = 32_855_372;
pub const BASE_BYTES: usize = 24_641_536;
pub const CANONICAL_DECODE_REGRESSION_BYTES: usize = 64 * 1024 * 1024;
pub struct CanonicalDisplayTextures {
    shops: Vec<u8>,
    strips: Vec<u8>,
}
impl CanonicalDisplayTextures {
    pub fn validate_encoded(shops: &[u8], strips: &[u8], max_dimension: u32) -> Result<()> {
        ensure!(
            max_dimension >= 5120,
            "source display textures need 5120 dimension"
        );
        for (bytes, len, hash) in [(shops, 896386, SHOP_HASH), (strips, 199752, STRIP_HASH)] {
            ensure!(
                bytes.len() == len && sha256(bytes) == hash,
                "canonical display texture length/SHA256"
            );
            ensure!(
                &bytes[..4] == b"RIFF"
                    && &bytes[8..12] == b"WEBP"
                    && u32::from_le_bytes(bytes[4..8].try_into()?) as usize + 8 == bytes.len(),
                "canonical display RIFF"
            );
        }
        Ok(())
    }
    pub fn decode(shops: &[u8], strips: &[u8], max_dimension: u32) -> Result<Self> {
        Self::validate_encoded(shops, strips, max_dimension)?;
        Ok(Self {
            shops: decode(shops, 1024, 5120)?,
            strips: decode(strips, 1024, 896)?,
        })
    }
    pub fn shops(&self) -> &[u8] {
        &self.shops
    }
    pub fn strips(&self) -> &[u8] {
        &self.strips
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() + self.shops.capacity() + self.strips.capacity()
    }
}
fn decode(bytes: &[u8], w: u32, h: u32) -> Result<Vec<u8>> {
    let decoder = WebPDecoder::new(Cursor::new(bytes))?;
    ensure!(
        !decoder.has_animation() && decoder.dimensions() == (w, h),
        "canonical display decoder metadata"
    );
    let channels = match decoder.color_type() {
        ColorType::Rgb8 => 3,
        ColorType::Rgba8 => 4,
        _ => anyhow::bail!("canonical display channel format"),
    };
    let mut source = Vec::new();
    source.try_reserve_exact(w as usize * h as usize * channels)?;
    source.resize(w as usize * h as usize * channels, 0);
    decoder.read_image(&mut source)?;
    let mut out = Vec::new();
    out.try_reserve_exact(w as usize * h as usize * 4)?;
    // Source TextureLoader flipY=true, premultiplyAlpha=false. RGB remains
    // encoded sRGB here; the sRGB GPU texture performs EOTF exactly once.
    for row in source.chunks_exact(w as usize * channels).rev() {
        for p in row.chunks_exact(channels) {
            out.extend_from_slice(&[p[0], p[1], p[2], if channels == 4 { p[3] } else { 255 }]);
        }
    }
    Ok(out)
}
