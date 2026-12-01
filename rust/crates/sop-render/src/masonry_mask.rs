//! Actual source street-facade-masks.webp, including independent RED/GREEN.
//! Source NoColorSpace / flipY=false; never reuse facades-mask.webp alpha.
use crate::canonical_hash::{digest, sha256};
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const WIDTH: u32 = 384;
pub const HEIGHT: u32 = 3072;
pub const LEVELS: u32 = 12;
pub const ENCODED_BYTES: usize = 137_560;
pub const BASE_BYTES: usize = WIDTH as usize * HEIGHT as usize * 4;
pub const GPU_BYTES: u64 = 6_291_448;
/// Known authenticated payload: measured8,257,536 requested heap +137,560 input.
/// Separate regression envelope, not an arbitrary WebP/process-RSS guarantee.
pub const PREPARATION_BYTES: usize = 10 * 1024 * 1024;
pub const ENCODED_SHA256: [u8; 32] =
    digest(b"3f46f289c279adb554ddcb06f527f7ce706a0d9b7f29fe01565d1539254abbf8");
pub struct CanonicalMasonryMask {
    rgba: Vec<u8>,
}
impl CanonicalMasonryMask {
    pub fn validate_encoded(bytes: &[u8]) -> Result<()> {
        ensure!(
            bytes.len() == ENCODED_BYTES && sha256(bytes) == ENCODED_SHA256,
            "canonical masonry mask length/SHA256"
        );
        Ok(())
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        Self::validate_encoded(bytes)?;
        ensure!(
            BASE_BYTES + WIDTH as usize * HEIGHT as usize * 3 + bytes.len() <= PREPARATION_BYTES,
            "masonry owned decode buffers"
        );
        let decoder = WebPDecoder::new(Cursor::new(bytes))?;
        ensure!(
            !decoder.has_animation()
                && decoder.dimensions() == (WIDTH, HEIGHT)
                && decoder.color_type() == ColorType::Rgb8,
            "canonical masonry mask dimensions/channels"
        );
        let mut rgb = vec![0; WIDTH as usize * HEIGHT as usize * 3];
        decoder.read_image(&mut rgb)?;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(BASE_BYTES)?;
        for pixel in rgb.as_chunks::<3>().0 {
            rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
        Ok(Self { rgba })
    }
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() + self.rgba.capacity()
    }
}
