//! Genuine Source TextureLoader photographs. Immutable full canonical CPU data.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const FILES: [(&str, usize, &str, [u32; 2]); 2] = [
    (
        "ironwork.webp",
        108776,
        "6690101f2a1af45e968c7daa6b370d434b2568153b1388ab6a50ca6d0f075c76",
        [768, 768],
    ),
    (
        "ironwork-normal.webp",
        83962,
        "0d05ea4611d175b4dbe4befcaa3194b33772a13764b7ee8b3087e5c023e2520f",
        [512, 512],
    ),
];
pub const CPU_COLD_BYTES: usize = 12 * 1024 * 1024;
pub const BASE_BYTES: usize = 3_407_872;
pub const GPU_BYTES: u64 = 4_543_820;
pub struct Prepared {
    pixels: [Vec<u8>; 2],
}
impl Prepared {
    pub fn decode(files: [&[u8]; 2]) -> Result<Self> {
        let mut pixels = [Vec::new(), Vec::new()];
        for (i, (raw, (_, len, sha, size))) in files.into_iter().zip(FILES).enumerate() {
            ensure!(
                raw.len() == len
                    && crate::canonical_hash::sha256(raw)
                        == crate::canonical_hash::digest(
                            sha.as_bytes().try_into().expect("fixed Source SHA64")
                        ),
                "authentic ironwork photograph length/SHA"
            );
            let d = WebPDecoder::new(Cursor::new(raw))?;
            ensure!(
                !d.has_animation()
                    && d.dimensions() == (size[0], size[1])
                    && matches!(d.color_type(), ColorType::Rgb8 | ColorType::Rgba8),
                "authentic ironwork image profile"
            );
            let mut image = image::DynamicImage::from_decoder(d)?.into_rgba8();
            image::imageops::flip_vertical_in_place(&mut image);
            pixels[i] = image.into_raw();
            ensure!(
                pixels[i].len() == size[0] as usize * size[1] as usize * 4,
                "full ironwork canonical image size"
            );
        }
        Ok(Self { pixels })
    }
    pub fn pixels(&self, i: usize) -> &[u8] {
        &self.pixels[i]
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.pixels.iter().map(Vec::capacity).sum::<usize>()
    }
}
