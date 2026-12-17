//! Actual source sRGB furniture atlas; canonical decode only, cold and retained.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of, sync::Arc};
pub const GPU_BYTES: u64 = 5_592_404;
pub const BASE_BYTES: usize = 1024 * 1024 * 4;
pub struct CanonicalBinAtlas {
    pub(super) owner: Arc<()>,
    pub(super) upload: Vec<u8>,
}
impl CanonicalBinAtlas {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() == 219260
                && sop_world::asset_hash::sha256(bytes)
                    == crate::canonical_hash::digest(
                        b"03b8952d22b833c5c9849d8efb785f93d2d62232f4e6d0c788d86b79feaa070b"
                    ),
            "canonical furniture atlas length/hash"
        );
        let decoder = WebPDecoder::new(Cursor::new(bytes))?;
        ensure!(
            !decoder.has_animation() && decoder.dimensions() == (1024, 1024),
            "canonical bin atlas dimensions/animation"
        );
        let channels = match decoder.color_type() {
            ColorType::Rgb8 => 3,
            ColorType::Rgba8 => 4,
            _ => anyhow::bail!("bin atlas channel type"),
        };
        let mut pixels = vec![0; 1024 * 1024 * channels];
        decoder.read_image(&mut pixels)?;
        let mut upload = Vec::with_capacity(BASE_BYTES);
        for row in pixels.chunks_exact(1024 * channels).rev() {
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
