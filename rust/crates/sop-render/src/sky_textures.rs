//! Source sky texture preparation only; this does not install/enable a dome.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::io::Cursor;

pub const NOISE_R8: &[u8; 65536] = include_bytes!("../assets/noise-r8.bin");
pub const BANK_WIDTH: u32 = 2760;
pub const BANK_HEIGHT: u32 = 1610;
pub const BANK_BYTES: usize = BANK_WIDTH as usize * BANK_HEIGHT as usize * 4;
pub const MAX_ENCODED_BYTES: usize = 2 * 1024 * 1024;
pub const WGSL: &str = include_str!("../../../shaders/sky_samples.wgsl");

/// One authored base level, top row first. All four channels are linear data;
/// in particular alpha is directional lighting, never opacity/premultiplication.
pub struct PreparedSkyTextures {
    bank_rgba: Vec<u8>,
}
impl PreparedSkyTextures {
    /// Canonical authored-asset CPU checkpoint, not arbitrary-input admission.
    /// A runtime caller must authenticate the versioned canonical payload before
    /// decoding, or provide a decoder with an enforced internal scratch budget.
    pub fn decode(encoded: &[u8], max_texture_dimension_2d: u32) -> Result<Self> {
        Self::preflight(encoded, max_texture_dimension_2d)?;
        let decoder = WebPDecoder::new(Cursor::new(encoded))?;
        ensure!(
            !decoder.has_animation()
                && decoder.dimensions() == (BANK_WIDTH, BANK_HEIGHT)
                && decoder.color_type() == ColorType::Rgba8,
            "source cloud bank decoder metadata mismatch"
        );
        let mut bank_rgba = vec![0; BANK_BYTES];
        decoder.read_image(&mut bank_rgba)?;
        Ok(Self { bank_rgba })
    }
    /// Structural, allocation-free preflight before invoking the image decoder.
    /// This admits the authored VP8X/ALPH/VP8 family, not arbitrary WebP files.
    /// image0.25.8 does not expose an internal WebP scratch allocator limit:
    /// output bytes are bounded here; decoder transient bytes are separate.
    pub fn preflight(encoded: &[u8], max_texture_dimension_2d: u32) -> Result<()> {
        ensure!(
            max_texture_dimension_2d >= BANK_WIDTH.max(BANK_HEIGHT),
            "source cloud bank needs a texture dimension of at least 2760"
        );
        ensure!(
            (30..=MAX_ENCODED_BYTES).contains(&encoded.len()),
            "source cloud bank encoded size outside bound"
        );
        ensure!(
            &encoded[..4] == b"RIFF" && &encoded[8..12] == b"WEBP",
            "source cloud bank is not RIFF WEBP"
        );
        let u32le = |p: usize| u32::from_le_bytes(encoded[p..p + 4].try_into().unwrap());
        ensure!(
            u64::from(u32le(4)) + 8 == encoded.len() as u64,
            "source cloud bank RIFF length mismatch"
        );
        let u24 = |s: &[u8]| u32::from(s[0]) | u32::from(s[1]) << 8 | u32::from(s[2]) << 16;
        let mut position = 12usize;
        for expected in [b"VP8X", b"ALPH", b"VP8 "] {
            ensure!(position + 8 <= encoded.len(), "truncated cloud bank chunk");
            ensure!(
                &encoded[position..position + 4] == expected,
                "unsupported source cloud bank chunk/order"
            );
            let length = u32le(position + 4) as usize;
            let start = position + 8;
            let end = start
                .checked_add(length)
                .ok_or_else(|| anyhow::anyhow!("cloud bank chunk overflow"))?;
            ensure!(end <= encoded.len(), "cloud bank chunk exceeds input");
            let data = &encoded[start..end];
            match expected {
                b"VP8X" => {
                    ensure!(
                        data.len() == 10
                            && data[..4] == [16, 0, 0, 0]
                            && u24(&data[4..7]) + 1 == BANK_WIDTH
                            && u24(&data[7..10]) + 1 == BANK_HEIGHT,
                        "source bank must be unanimated RGBA with authored dimensions"
                    );
                }
                b"ALPH" => ensure!(
                    data.len() > 1 && data[0] == 1,
                    "unsupported source bank alpha encoding"
                ),
                _ => {
                    ensure!(data.len() >= 10, "truncated source bank VP8 header");
                    let tag = u24(&data[..3]);
                    let width = u16::from_le_bytes([data[6], data[7]]);
                    let height = u16::from_le_bytes([data[8], data[9]]);
                    ensure!(
                        tag & 1 == 0
                            && &data[3..6] == b"\x9d\x01\x2a"
                            && u32::from(width) == BANK_WIDTH
                            && u32::from(height) == BANK_HEIGHT
                            && (tag >> 5) as usize <= data.len() - 10,
                        "source bank VP8 dimensions/keyframe/partition invalid"
                    );
                }
            }
            position = end + (length & 1);
        }
        ensure!(
            position == encoded.len(),
            "unexpected source bank trailing data"
        );
        Ok(())
    }
    pub fn bank_rgba(&self) -> &[u8] {
        &self.bank_rgba
    }
    /// Retained upload pixels; immutable source noise is static, not heap.
    pub fn retained_cpu_bytes(&self) -> usize {
        self.bank_rgba.capacity()
    }
    /// Future one-level bank + NOISE textures; existing cloud R8 is shared.
    pub const fn additional_texture_bytes(&self) -> usize {
        BANK_BYTES + NOISE_R8.len()
    }
}

/// Bank and NOISE use one level and anisotropy1. No flip, color transfer or mips.
pub fn bank_sampler_descriptor() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("source cloud bank clamp linear data"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    }
}
pub fn noise_sampler_descriptor() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("source NOISE repeat linear data"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        ..bank_sampler_descriptor()
    }
}

/// CPU oracle for normalized-coordinate, explicit-LOD0 bilinear sampling of
/// one-level R8/RGBA8 data. It deliberately does not apply a color transfer.
pub fn sample_linear<const C: usize>(
    data: &[u8],
    size: [u32; 2],
    uv: [f64; 2],
    repeat: bool,
) -> Result<[f64; C]> {
    ensure!(
        matches!(C, 1 | 4)
            && size.into_iter().all(|n| n > 0)
            && uv.into_iter().all(f64::is_finite)
            && u64::from(size[0])
                .checked_mul(u64::from(size[1]))
                .and_then(|n| n.checked_mul(C as u64))
                == Some(data.len() as u64),
        "invalid source sky sample"
    );
    let coordinate = |x: f64, n: u32| {
        let x = if repeat {
            x - x.floor()
        } else {
            x.clamp(0., 1.)
        };
        let p = x * f64::from(n) - 0.5;
        let i = p.floor();
        let wrap = |i: f64| {
            if repeat {
                i.rem_euclid(f64::from(n)) as usize
            } else {
                i.clamp(0., f64::from(n - 1)) as usize
            }
        };
        (wrap(i), wrap(i + 1.), p - i)
    };
    let (x0, x1, x) = coordinate(uv[0], size[0]);
    let (y0, y1, y) = coordinate(uv[1], size[1]);
    Ok(std::array::from_fn(|c| {
        let at = |x, y| f64::from(data[(y * size[0] as usize + x) * C + c]) / 255.;
        let a = at(x0, y0) * (1. - x) + at(x1, y0) * x;
        let b = at(x0, y1) * (1. - x) + at(x1, y1) * x;
        a * (1. - y) + b * y
    }))
}
