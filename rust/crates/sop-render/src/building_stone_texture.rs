//! Canonical CPU plaster candidate. This type deliberately has NO GPU-ready
//! conversion: actual HTMLImage external-copy/mip bytes must qualify first.
use super::canonical_hash::{digest, sha256};
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::{io::Cursor, mem::size_of};
pub const WIDTH: u32 = 640;
pub const ENCODED_BYTES: usize = 120_538;
pub const CHAIN_BYTES: usize = 2_184_520;
pub const CANONICAL_PEAK_BUDGET: usize = 64 * 1024 * 1024;
pub const ORIGINAL_SHA256: [u8; 32] =
    digest(b"ac9af9b27af08c251e93ccf90122a7e3cb8465b2cd8b968a593f5eb536491138");
/// The actual loader's Three defaults + explicit changes. Linear data channels,
/// including GB slopes; never use the sRGB tunnel mip conversion here.
pub const SOURCE_SAMPLING: Sampling = Sampling {
    repeat_s: true,
    repeat_t: true,
    flip_y: true,
    anisotropy: 4,
    linear_mag: true,
    linear_mip_min: true,
    no_color_space: true,
    premultiply_alpha: false,
    generate_mipmaps: true,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampling {
    pub repeat_s: bool,
    pub repeat_t: bool,
    pub flip_y: bool,
    pub anisotropy: u16,
    pub linear_mag: bool,
    pub linear_mip_min: bool,
    pub no_color_space: bool,
    pub premultiply_alpha: bool,
    pub generate_mipmaps: bool,
}
pub struct Mip {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}
impl Mip {
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}
pub struct CpuPlaster {
    levels: Vec<Mip>,
    base_sha256: [u8; 32],
}
impl CpuPlaster {
    /// Success allocates nothing; only this exact versioned payload reaches
    /// image0.25.8. No general/untrusted replacement scratch-bound claim.
    pub fn validate_encoded(encoded: &[u8], max_dimension: u32) -> Result<()> {
        ensure!(
            encoded.len() == ENCODED_BYTES,
            "canonical plaster encoded length"
        );
        ensure!(
            max_dimension >= WIDTH,
            "canonical plaster requires 640 texture dimension"
        );
        ensure!(
            sha256(encoded) == ORIGINAL_SHA256,
            "canonical plaster encoded SHA256"
        );
        ensure!(
            &encoded[..4] == b"RIFF" && &encoded[8..12] == b"WEBP" && &encoded[12..16] == b"VP8 ",
            "canonical plaster container"
        );
        let le = |at| u32::from_le_bytes(encoded[at..at + 4].try_into().unwrap()) as usize;
        ensure!(
            le(4) + 8 == encoded.len() && le(16) + 20 + (le(16) & 1) == encoded.len(),
            "canonical plaster chunk length"
        );
        let data = &encoded[20..];
        let w = u16::from_le_bytes([data[6], data[7]]);
        let h = u16::from_le_bytes([data[8], data[9]]);
        ensure!(
            data[0] & 1 == 0
                && &data[3..6] == b"\x9d\x01\x2a"
                && u32::from(w) == WIDTH
                && u32::from(h) == WIDTH,
            "canonical plaster VP8 dimensions/keyframe"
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
        rgba.try_reserve_exact(WIDTH as usize * WIDTH as usize * 4)?;
        for p in rgb.as_chunks::<3>().0 {
            rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
        drop(rgb);
        let base_sha256 = sha256(&rgba);
        let mut levels = Vec::new();
        levels.try_reserve_exact(10)?;
        levels.push(Mip {
            width: WIDTH,
            height: WIDTH,
            rgba,
        });
        while levels.last().unwrap().width > 1 {
            let source = levels.last().unwrap();
            let width = (source.width / 2).max(1);
            let height = (source.height / 2).max(1);
            let rgba = linear_mip(source.width, source.height, &source.rgba, width, height)?;
            levels.push(Mip {
                width,
                height,
                rgba,
            });
        }
        let out = Self {
            levels,
            base_sha256,
        };
        ensure!(
            out.pixel_bytes() == CHAIN_BYTES,
            "canonical plaster chain byte count"
        );
        Ok(out)
    }
    pub fn levels(&self) -> &[Mip] {
        &self.levels
    }
    pub fn base_sha256(&self) -> [u8; 32] {
        self.base_sha256
    }
    pub fn pixel_bytes(&self) -> usize {
        self.levels.iter().map(|m| m.rgba.len()).sum()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        self.levels.iter().map(|m| m.rgba.capacity()).sum::<usize>()
            + self.levels.capacity() * size_of::<Mip>()
            + size_of::<Self>()
    }
    /// Future logical GPU payload only, not a resource or driver-memory claim.
    pub fn planned_gpu_bytes(&self) -> usize {
        CHAIN_BYTES + 65_536 + 32
    }
}
/// Three WebGPUTexturePassUtils samples each previous mip at destination texel
/// centers using linear filtering. NoColorSpace means no transfer conversion.
/// CPU round-to-nearest candidate; actual GPU UNORM tie behavior remains a gate.
pub fn linear_mip(sw: u32, sh: u32, source: &[u8], dw: u32, dh: u32) -> Result<Vec<u8>> {
    ensure!(
        sw > 0
            && sh > 0
            && sw <= WIDTH
            && sh <= WIDTH
            && dw == (sw / 2).max(1)
            && dh == (sh / 2).max(1)
            && source.len() == sw as usize * sh as usize * 4,
        "plaster mip dimensions"
    );
    let mut out = vec![0; dw as usize * dh as usize * 4];
    for y in 0..dh {
        for x in 0..dw {
            let sx = (f64::from(x) + 0.5) * f64::from(sw) / f64::from(dw) - 0.5;
            let sy = (f64::from(y) + 0.5) * f64::from(sh) / f64::from(dh) - 0.5;
            let x0 = sx.floor() as u32;
            let y0 = sy.floor() as u32;
            let x1 = (x0 + 1).min(sw - 1);
            let y1 = (y0 + 1).min(sh - 1);
            let (fx, fy) = (sx.fract(), sy.fract());
            for c in 0..4 {
                let read = |xx, yy| f64::from(source[(yy * sw + xx) as usize * 4 + c]);
                let top = read(x0, y0) * (1. - fx) + read(x1, y0) * fx;
                let bottom = read(x0, y1) * (1. - fx) + read(x1, y1) * fx;
                out[(y * dw + x) as usize * 4 + c] = (top * (1. - fy) + bottom * fy).round() as u8;
            }
        }
    }
    Ok(out)
}
