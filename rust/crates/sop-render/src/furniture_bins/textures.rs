//! Actual source sRGB furniture atlas; canonical decode only, cold and retained.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of, sync::Arc};
pub const GPU_BYTES: u64 = 1_398_100;
pub const BASE_BYTES: usize = 512 * 512 * 4;
pub struct CanonicalBinAtlas {
    pub(super) owner: Arc<()>,
    pub(super) upload: Vec<u8>,
}
impl CanonicalBinAtlas {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() == 62696
                && sop_world::asset_hash::sha256(bytes)
                    == crate::canonical_hash::digest(
                        b"5ea2d14823dd29ff120d522bff84bedfa94191d1a983493034c44307a89fd28c"
                    ),
            "canonical furniture atlas length/hash"
        );
        let decoder = WebPDecoder::new(Cursor::new(bytes))?;
        ensure!(
            !decoder.has_animation() && decoder.dimensions() == (512, 512),
            "canonical bin atlas dimensions/animation"
        );
        let channels = match decoder.color_type() {
            ColorType::Rgb8 => 3,
            ColorType::Rgba8 => 4,
            _ => anyhow::bail!("bin atlas channel type"),
        };
        let mut pixels = vec![0; 512 * 512 * channels];
        decoder.read_image(&mut pixels)?;
        let mut upload = Vec::with_capacity(BASE_BYTES);
        for row in pixels.chunks_exact(512 * channels).rev() {
            for p in row.chunks_exact(channels) {
                upload.extend_from_slice(&[
                    p[0],
                    p[1],
                    p[2],
                    if channels == 4 { p[3] } else { 255 },
                ]);
            }
        }
        Ok(Self {
            owner: Arc::new(()),
            upload,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.upload.capacity() + 2 * size_of::<usize>()
    }
}
