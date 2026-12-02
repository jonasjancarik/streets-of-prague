//! Authenticated Source sRGB leaf/twig/needle atlas and bark; TextureLoader flipY.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::io::Cursor;
pub const GPU_BYTES: u64 = 5_592_404;
pub struct Prepared {
    pub leaves: Vec<u8>,
    pub bark: Vec<u8>,
}
fn decode(raw: &[u8], size: (u32, u32), hash: &str, bytes: usize) -> Result<Vec<u8>> {
    ensure!(
        raw.len() == bytes
            && crate::canonical_hash::sha256(raw)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
                == hash,
        "standing canonical image length/SHA"
    );
    let d = WebPDecoder::new(Cursor::new(raw))?;
    ensure!(
        !d.has_animation()
            && d.dimensions() == size
            && matches!(d.color_type(), ColorType::Rgb8 | ColorType::Rgba8),
        "standing image profile"
    );
    let channels = if d.color_type() == ColorType::Rgb8 {
        3
    } else {
        4
    };
    let mut source = vec![0; size.0 as usize * size.1 as usize * channels];
    d.read_image(&mut source)?;
    let mut result = Vec::new();
    result.try_reserve_exact(size.0 as usize * size.1 as usize * 4)?;
    for row in source.chunks_exact(size.0 as usize * channels).rev() {
        for p in row.chunks_exact(channels) {
            result.extend_from_slice(&[p[0], p[1], p[2], if channels == 4 { p[3] } else { 255 }]);
        }
    }
    Ok(result)
}
impl Prepared {
    pub fn decode(leaves: &[u8], bark: &[u8]) -> Result<Self> {
        let leaves = decode(
            leaves,
            (1536, 512),
            "25c31b704bd847e1c5beaa9ad5509e0fdb884892159aeba6a31213958d718e84",
            370190,
        )?;
        let bark = decode(
            bark,
            (512, 512),
            "c9f90abc22992040e8648b4a9e8c47aaf76074b808f6a07a43cb42482399e8ed",
            113642,
        )?;
        Ok(Self { leaves, bark })
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.leaves.capacity() + self.bark.capacity()
    }
}
