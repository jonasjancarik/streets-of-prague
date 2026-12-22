//! Actual packed Source street scan, no network/placeholder or colour conversion.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const WIDTH: u32 = 1024;
pub const ENCODED: usize = 337744;
pub const BASE_BYTES: usize = 1024 * 1024 * 4;
pub const GPU_BYTES: u64 = 5_592_404;
pub const SHA256: [u8; 32] = [
    0xab, 0x6b, 0x4b, 0x18, 0x7a, 0xa9, 0x77, 0x77, 0xa5, 0x8e, 0x89, 0x11, 0x9c, 0x66, 0x4f, 0xa6,
    0x20, 0xaa, 0xfe, 0x62, 0xfb, 0xeb, 0x43, 0x2c, 0xc3, 0xa4, 0x8a, 0xe8, 0x38, 0x97, 0x64, 0x07,
];
pub struct Prepared {
    pixels: Vec<u8>,
}
impl Prepared {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() == ENCODED && crate::canonical_hash::sha256(bytes) == SHA256,
            "canonical setts scan length/SHA"
        );
        let d = WebPDecoder::new(Cursor::new(bytes))?;
        ensure!(
            !d.has_animation()
                && d.dimensions() == (WIDTH, WIDTH)
                && d.color_type() == ColorType::Rgba8,
            "setts RGBA profile"
        );
        // Alpha encodes the stone identity and recessed joints.
        let mut pixels = vec![0; BASE_BYTES];
        d.read_image(&mut pixels)?;
        let (top, bottom) = pixels.split_at_mut(BASE_BYTES / 2);
        for (a, b) in top
            .chunks_exact_mut(WIDTH as usize * 4)
            .zip(bottom.rchunks_exact_mut(WIDTH as usize * 4))
        {
            a.swap_with_slice(b);
        }
        Ok(Self { pixels })
    }
    pub fn close(&self) -> &[u8] {
        &self.pixels
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.pixels.capacity()
    }
}
