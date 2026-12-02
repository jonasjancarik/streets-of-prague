//! Canonical Source RiverBanks atlas. One cold shared decode, no per-tile copy.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const ENCODED_BYTES: usize = 396334;
pub const SHA256_HEX: &str = "ddf3027f7b63b3b151510f25f4e591ff6f5b69ef73afb26fc1b50f6d1bdeeeef";
pub const SHA256: [u8; 32] = [
    221, 243, 2, 127, 123, 99, 179, 177, 81, 81, 15, 37, 244, 229, 145, 255, 111, 91, 105, 239,
    115, 175, 178, 111, 193, 181, 15, 109, 27, 222, 238, 239,
];
pub const WIDTH: u32 = 2048;
pub const HEIGHT: u32 = 1024;
pub const GPU_BYTES: usize = WIDTH as usize * HEIGHT as usize * 4;
pub const PREPARATION_BYTES: usize = 24 * 1024 * 1024;
pub struct Prepared {
    pixels: Vec<u8>,
}
impl Prepared {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() == ENCODED_BYTES && crate::canonical_hash::sha256(bytes) == SHA256,
            "canonical RiverBanks atlas length/hash"
        );
        let decoder = WebPDecoder::new(Cursor::new(bytes))?;
        ensure!(
            !decoder.has_animation()
                && decoder.dimensions() == (WIDTH, HEIGHT)
                && decoder.color_type() == ColorType::Rgba8,
            "RiverBanks source RGBA/extent"
        );
        ensure!(
            decoder.total_bytes() as usize == GPU_BYTES,
            "RiverBanks exact decoded count"
        );
        let mut raw = vec![0; GPU_BYTES];
        decoder.read_image(&mut raw)?;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(GPU_BYTES)?;
        for row in raw.as_chunks::<{ WIDTH as usize * 4 }>().0.iter().rev() {
            pixels.extend_from_slice(row);
        }
        ensure!(
            raw.capacity() + pixels.capacity() + bytes.len() + size_of::<Self>()
                <= PREPARATION_BYTES,
            "RiverBanks decode overlap"
        );
        Ok(Self { pixels })
    }
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.pixels.capacity()
    }
}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "canonical local atlas only; no device"]
    fn actual_river_atlas() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/vltava-banks.webp");
        let bytes = std::fs::read(path).unwrap();
        let p = super::Prepared::decode(&bytes).unwrap();
        assert_eq!(p.pixels.len(), super::GPU_BYTES);
        assert!(super::Prepared::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut corrupt = bytes;
        corrupt[100] ^= 1;
        assert!(super::Prepared::decode(&corrupt).is_err());
    }
}
