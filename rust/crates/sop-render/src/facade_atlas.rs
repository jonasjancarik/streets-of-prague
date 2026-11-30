//! Canonical desktop colour+mask into144 independent source array layers.
use crate::canonical_hash::{digest, sha256};
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const WIDTH: u32 = 256;
pub const HEIGHT: u32 = 512;
pub const LAYERS: u32 = 144;
pub const LEVELS: u32 = 10;
pub const BASE_BYTES: usize = 75_497_472;
pub const GPU_BYTES: u64 = 100_663_488;
pub const PREPARATION_BYTES: usize = 256 * 1024 * 1024;
/// Worst explicitly owned output+unpacked source buffers and borrowed files.
/// Decoder internals additionally have a measured canonical regression cap.
pub const LOGICAL_BUFFER_BYTES: usize = BASE_BYTES + 1536 * 12288 * 4 + 1_859_822;
const COLOR_HASH: [u8; 32] =
    digest(b"66a388272034afe49c6630e191a00061d0600a883c3948991beb5ce1bffb0a6e");
const MASK_HASH: [u8; 32] =
    digest(b"9fb52455b2b78ae7f1e1f64bcb12d7086496a8af01af2521df7638a1978420bb");
pub struct CanonicalFacadeAtlas {
    rgba: Vec<u8>,
}
impl CanonicalFacadeAtlas {
    /// Allocation-free success; only these exact payloads reach the decoder.
    pub fn validate_encoded(color: &[u8], mask: &[u8]) -> Result<()> {
        for (bytes, len, hash) in [(color, 1_537_888, COLOR_HASH), (mask, 321_934, MASK_HASH)] {
            ensure!(
                bytes.len() == len && sha256(bytes) == hash,
                "canonical facade atlas length/SHA256"
            );
            ensure!(
                &bytes[..4] == b"RIFF"
                    && &bytes[8..12] == b"WEBP"
                    && u32::from_le_bytes(bytes[4..8].try_into()?) as usize + 8 == len,
                "canonical atlas RIFF"
            );
        }
        Ok(())
    }
    pub fn decode(color: &[u8], mask: &[u8]) -> Result<Self> {
        Self::validate_encoded(color, mask)?;
        ensure!(
            LOGICAL_BUFFER_BYTES <= PREPARATION_BYTES,
            "canonical atlas owned preparation bound"
        );
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(BASE_BYTES)?;
        rgba.resize(BASE_BYTES, 0);
        // Colour RGB is gone before mask decode. Source Canvas2D top-left
        // rows become six columns by24 rows; DataArrayTexture.flipY isfalse.
        for (encoded, alpha) in [(color, false), (mask, true)] {
            let decoder = WebPDecoder::new(Cursor::new(encoded))?;
            ensure!(
                !decoder.has_animation() && decoder.dimensions() == (1536, 12288),
                "canonical facade atlas dimensions"
            );
            let stride = match decoder.color_type() {
                ColorType::Rgb8 => 3,
                ColorType::Rgba8 => 4,
                _ => anyhow::bail!("canonical facade atlas channels"),
            };
            let mut pixels = Vec::new();
            pixels.try_reserve_exact(1536 * 12288 * stride)?;
            pixels.resize(1536 * 12288 * stride, 0);
            decoder.read_image(&mut pixels)?;
            for layer in 0..144 {
                let row = layer / 6;
                let col = layer % 6;
                for y in 0..512 {
                    for x in 0..256 {
                        let src = ((row * 512 + y) * 1536 + col * 256 + x) * stride;
                        let dst = ((layer * 512 + y) * 256 + x) * 4;
                        if alpha {
                            rgba[dst + 3] = pixels[src];
                        } else {
                            rgba[dst..dst + 3].copy_from_slice(&pixels[src..src + 3]);
                        }
                    }
                }
            }
        }
        ensure!(
            rgba.capacity() + size_of::<Self>() <= 128 * 1024 * 1024,
            "canonical atlas retained bound"
        );
        Ok(Self { rgba })
    }
    pub fn rgba_layers(&self) -> &[u8] {
        &self.rgba
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() + self.rgba.capacity()
    }
}
