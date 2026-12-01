//! Canonical Source scan decode on existing Render image dependency, cold worker only.
use crate::canonical_hash::sha256;
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
pub use sop_world::models::ground_asphalt::{
    GPU_BYTES, GRIT_BYTES, GRIT_SHA256, LEVELS, PREPARATION_BYTES, PRODUCER_SHA256, SCAN_BYTES,
    SCAN_ENCODED_BYTES, SCAN_SHA256, SOURCE_SHA256, WIDTH,
};
use std::{io::Cursor, mem::size_of};
pub struct Prepared {
    scan: Vec<u8>,
    grit: sop_world::models::ground_asphalt::Prepared,
}
impl Prepared {
    pub fn validate_encoded(bytes: &[u8]) -> Result<()> {
        ensure!(
            bytes.len() == SCAN_ENCODED_BYTES && sha256(bytes) == SCAN_SHA256,
            "canonical asphalt scan length/SHA"
        );
        Ok(())
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        Self::validate_encoded(bytes)?;
        let grit = sop_world::models::ground_asphalt::Prepared::embedded()?;
        let decoder = WebPDecoder::new(Cursor::new(bytes))?;
        ensure!(
            !decoder.has_animation()
                && decoder.dimensions() == (WIDTH, WIDTH)
                && decoder.color_type() == ColorType::Rgb8,
            "asphalt scan RGB profile"
        );
        let mut rgb = vec![0; WIDTH as usize * WIDTH as usize * 3];
        decoder.read_image(&mut rgb)?;
        let mut scan = Vec::new();
        scan.try_reserve_exact(SCAN_BYTES)?;
        // TextureLoader flipY=true; GRIT DataTexture flipY=false; no color conversion.
        for row in rgb.as_chunks::<{ WIDTH as usize * 3 }>().0.iter().rev() {
            for p in row.as_chunks::<3>().0 {
                scan.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
        Ok(Self { scan, grit })
    }
    pub fn scan(&self) -> &[u8] {
        &self.scan
    }
    pub fn grit(&self) -> &[u8] {
        self.grit.grit()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.scan.capacity() + self.grit.retained_bytes()
            - size_of::<sop_world::models::ground_asphalt::Prepared>()
    }
}
