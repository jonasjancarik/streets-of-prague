//! Authenticated unchanged GLTF picture and genuine TextureLoader lights.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const CPU_COLD_BYTES: usize = 40 * 1024 * 1024;
pub const BASE_BYTES: usize = 10_485_760;
pub const GPU_BYTES: u64 = 13_981_016;
pub struct Prepared {
    pub geometry: sop_world::castle_horizon::Geometry,
    pub(super) tower: super::tower::Asset,
    pixels: [Vec<u8>; 2],
}
impl Prepared {
    pub fn decode(glb: &[u8], lights: &[u8], tower: &[u8]) -> Result<Self> {
        ensure!(
            lights.len() == 68_978
                && crate::canonical_hash::sha256(lights)
                    == crate::canonical_hash::digest(
                        b"e75eb2bcaa7df7168f2ad5bfc23bfb6213e5053fc45c59fdb2b665783d9cbf15"
                    ),
            "authentic Hradcany night photograph length/SHA"
        );
        let (geometry, day) = sop_world::castle_horizon::Geometry::decode(glb)?;
        let mut pixels = [Vec::new(), Vec::new()];
        for (i, (raw, size)) in [day, lights]
            .into_iter()
            .zip([[2048, 1024], [1024, 512]])
            .enumerate()
        {
            let decoder = WebPDecoder::new(Cursor::new(raw))?;
            ensure!(
                !decoder.has_animation()
                    && decoder.dimensions() == (size[0], size[1])
                    && matches!(decoder.color_type(), ColorType::Rgb8 | ColorType::Rgba8),
                "castle genuine full photograph dimensions/profile"
            );
            pixels[i] = image::DynamicImage::from_decoder(decoder)?
                .into_rgba8()
                .into_raw();
            ensure!(
                pixels[i].len() == size[0] as usize * size[1] as usize * 4,
                "castle full canonical pixels"
            );
        }
        Ok(Self { geometry, pixels, tower: super::tower::Asset::decode(tower)? })
    }
    pub fn pixels(&self, i: usize) -> &[u8] {
        &self.pixels[i]
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.geometry.retained_bytes()
            - size_of::<sop_world::castle_horizon::Geometry>()
            + self.tower.heap() + self.pixels.iter().map(Vec::capacity).sum::<usize>()
    }
}
