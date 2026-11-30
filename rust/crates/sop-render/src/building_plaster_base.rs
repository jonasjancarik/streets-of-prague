//! Authenticated base pixels only. CPU mip candidates/rounding remain separate.
use super::canonical_hash::{digest, sha256};
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const WIDTH: u32 = 640;
pub const LEVELS: u32 = 10;
pub const ENCODED_BYTES: usize = 120_538;
pub const BASE_BYTES: usize = WIDTH as usize * WIDTH as usize * 4;
pub const MIP_BYTES: u64 = 2_184_520;
pub const CANONICAL_DECODE_REGRESSION_BUDGET: usize = 64 * 1024 * 1024;
pub const ENCODED_SHA256: [u8; 32] =
    digest(b"ac9af9b27af08c251e93ccf90122a7e3cb8465b2cd8b968a593f5eb536491138");
pub const UPLOAD_SHA256: [u8; 32] =
    digest(b"659a2788b820282afcd0a8cac6791cb25a1314ed364cd1d5b01772f8574a21c4");
pub const SOURCE_VERSION: &str = "three187-chrome158-plaster-htmlimage-base-v1";
/// Exact private canonical output, in source GPU upload orientation (flipY=true).
/// No caller-created versions, public fields, generic image or CPU mip conversion.
pub struct CanonicalPlasterBase {
    rgba: Vec<u8>,
}
impl CanonicalPlasterBase {
    /// Allocation-free success. Authenticate before invoking any decoder.
    pub fn validate_encoded(encoded: &[u8], max_dimension: u32) -> Result<()> {
        ensure!(
            encoded.len() == ENCODED_BYTES,
            "canonical plaster encoded byte length"
        );
        ensure!(
            max_dimension >= WIDTH,
            "canonical plaster needs640 texture dimension"
        );
        ensure!(
            sha256(encoded) == ENCODED_SHA256,
            "canonical plaster encoded SHA256"
        );
        ensure!(
            &encoded[..4] == b"RIFF" && &encoded[8..12] == b"WEBP" && &encoded[12..16] == b"VP8 ",
            "canonical plaster RIFF/VP8"
        );
        let le = |at| u32::from_le_bytes(encoded[at..at + 4].try_into().unwrap()) as usize;
        ensure!(
            le(4) + 8 == encoded.len() && le(16) + 20 + (le(16) & 1) == encoded.len(),
            "canonical plaster chunk length"
        );
        let p = &encoded[20..];
        ensure!(
            p[0] & 1 == 0
                && &p[3..6] == b"\x9d\x01\x2a"
                && u32::from(u16::from_le_bytes([p[6], p[7]])) == WIDTH
                && u32::from(u16::from_le_bytes([p[8], p[9]])) == WIDTH,
            "canonical plaster VP8 keyframe/dimensions"
        );
        Ok(())
    }
    pub fn decode(encoded: &[u8], max_dimension: u32) -> Result<Self> {
        Self::validate_encoded(encoded, max_dimension)?;
        let decoder = WebPDecoder::new(Cursor::new(encoded))?;
        ensure!(
            !decoder.has_animation()
                && decoder.dimensions() == (WIDTH, WIDTH)
                && decoder.color_type() == ColorType::Rgb8,
            "canonical plaster decoder metadata"
        );
        let mut rgb = vec![0; WIDTH as usize * WIDTH as usize * 3];
        decoder.read_image(&mut rgb)?;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(BASE_BYTES)?;
        // Convert directly into the source upload orientation: no second RGBA
        // allocation/flip, premultiplication or transfer conversion.
        for row in rgb.as_chunks::<{ WIDTH as usize * 3 }>().0.iter().rev() {
            for p in row.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
        drop(rgb);
        ensure!(
            rgba.len() == BASE_BYTES && sha256(&rgba) == UPLOAD_SHA256,
            "canonical plaster differs from actual source HTMLImage GPU copy"
        );
        Ok(Self { rgba })
    }
    pub fn rgba_upload(&self) -> &[u8] {
        &self.rgba
    }
    pub const fn source_version(&self) -> &'static str {
        SOURCE_VERSION
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        self.rgba.capacity() + size_of::<Self>()
    }
}
