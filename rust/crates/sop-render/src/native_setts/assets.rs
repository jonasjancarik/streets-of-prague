//! Actual packed Source street scan, no network/placeholder or colour conversion.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const WIDTH: u32 = 1024;
pub const ENCODED: usize = 413190;
pub const BASE_BYTES: usize = 1024 * 1024 * 4;
pub const GPU_BYTES: u64 = 5_592_404;
pub const SHA256: [u8; 32] = [
    0xae, 0x76, 0xdb, 0xf4, 0x0a, 0x13, 0x18, 0x4e, 0xe7, 0xbd, 0xe2, 0xc5, 0x6c, 0x9d, 0x5c, 0x14,
    0x22, 0xed, 0xc6, 0x3d, 0xae, 0xb9, 0xf6, 0x15, 0xf9, 0xef, 0x7c, 0x5f, 0x2f, 0xac, 0x53, 0x2d,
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
                && d.color_type() == ColorType::Rgb8,
            "setts RGB profile"
        );
        let mut rgb = vec![0; WIDTH as usize * WIDTH as usize * 3];
        d.read_image(&mut rgb)?;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(BASE_BYTES)?;
        for row in rgb.as_chunks::<3072>().0.iter().rev() {
            for p in row.as_chunks::<3>().0 {
                pixels.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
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
