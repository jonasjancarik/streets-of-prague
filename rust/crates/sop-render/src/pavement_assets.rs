//! Actual Source pavement layout/relief scans and Source stonesData far bank.
use crate::canonical_hash::{digest, sha256};
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const CLOSE_WIDTH: u32 = 1024;
pub const RELIEF_WIDTH: u32 = 768;
pub const CLOSE_ENCODED: usize = 384938;
pub const RELIEF_ENCODED: usize = 188226;
pub const CLOSE_SHA256: [u8; 32] =
    digest(b"10961ff0009cd0632833d29fca02b53afa05367aa02cbc659d440c3392f71632");
pub const RELIEF_SHA256: [u8; 32] =
    digest(b"003bbc69e59fe159b0732faf09bca929d01f5e253b747d5c2b19ebe52daab1b5");
pub const BASE_BYTES: usize = 10_747_904;
pub const GPU_BYTES: u64 = 14_330_528;
pub const PREPARATION_BYTES: usize = 16 * 1024 * 1024;
pub struct Prepared {
    close: Vec<u8>,
    relief: Vec<u8>,
    far: sop_world::models::pavement_stones::Prepared,
}
fn scan(bytes: &[u8], width: u32) -> Result<Vec<u8>> {
    let d = WebPDecoder::new(Cursor::new(bytes))?;
    ensure!(
        !d.has_animation() && d.dimensions() == (width, width) && d.color_type() == ColorType::Rgb8,
        "canonical pavement RGB profile"
    );
    let mut rgb = vec![0; width as usize * width as usize * 3];
    d.read_image(&mut rgb)?;
    let mut rgba = Vec::new();
    rgba.try_reserve_exact(width as usize * width as usize * 4)?;
    // Source TextureLoader flipY=true; its NoColorSpace channels are unconverted.
    for row in rgb.chunks_exact(width as usize * 3).rev() {
        for p in row.as_chunks::<3>().0 {
            rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
    }
    Ok(rgba)
}
impl Prepared {
    pub fn validate_encoded(close: &[u8], relief: &[u8]) -> Result<()> {
        ensure!(
            close.len() == CLOSE_ENCODED
                && sha256(close) == CLOSE_SHA256
                && relief.len() == RELIEF_ENCODED
                && sha256(relief) == RELIEF_SHA256,
            "canonical pavement scan length/SHA"
        );
        Ok(())
    }
    pub fn decode(close: &[u8], relief: &[u8]) -> Result<Self> {
        Self::validate_encoded(close, relief)?;
        let far = sop_world::models::pavement_stones::Prepared::embedded()?;
        let close = scan(close, CLOSE_WIDTH)?;
        let relief = scan(relief, RELIEF_WIDTH)?;
        Ok(Self { close, relief, far })
    }
    pub fn close(&self) -> &[u8] {
        &self.close
    }
    pub fn relief(&self) -> &[u8] {
        &self.relief
    }
    pub fn far(&self) -> &[u8] {
        self.far.rgba()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.close.capacity()
            + self.relief.capacity()
            + self.far.retained_bytes()
            - size_of::<sop_world::models::pavement_stones::Prepared>()
    }
}
