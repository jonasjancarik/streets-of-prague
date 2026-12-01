//! Canonical authored upholstery and genuine instrument base uploads.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use sop_world::{asset_hash::sha256, models::formed_sedan::PreparedFormedSedan};
use std::io::Cursor;
pub const GPU_BYTES: u64 = 2_097_152;
pub const UPHOLSTERY_BASE_BYTES: usize = 512 * 512 * 4;
pub const INSTRUMENT_BASE_BYTES: usize = 512 * 256 * 4;
pub const CANONICAL_DECODE_REGRESSION_BYTES: usize = 8 * 1024 * 1024;
pub struct Bases {
    pub instruments: Vec<u8>,
    pub upholstery: Vec<u8>,
}
pub fn decode(source: &PreparedFormedSedan) -> Result<Bases> {
    let instrument = source
        .instruments()
        .ok_or_else(|| anyhow::anyhow!("formed Sedan genuine instrument pixels missing"))?;
    ensure!(
        instrument.matches_source(
            source
                .provenance
                .source_hashes
                .get("src/sedanFinish.ts")
                .ok_or_else(|| anyhow::anyhow!("instrument source missing"))?
        ),
        "instrument/form source mismatch"
    );
    let bytes = source
        .upholstery_source()
        .ok_or_else(|| anyhow::anyhow!("formed Sedan actual upholstery missing"))?;
    let upholstery = decode_upholstery(bytes)?;
    let mut instruments = vec![0; INSTRUMENT_BASE_BYTES];
    instrument.write_flipped_base(&mut instruments)?;
    Ok(Bases {
        instruments,
        upholstery,
    })
}
/// Hash/length before the decoder: this is a bounded canonical asset route,
/// not a generic replacement-image scratch guarantee.
pub fn decode_upholstery(bytes: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        bytes.len() == 146220
            && sha256(bytes)
                == crate::canonical_hash::digest(
                    b"fc66e4b7b4d69fd614fc06fce9faf4d610aecf23a38580a84455803ea0528125"
                ),
        "canonical Sedan upholstery length/SHA256"
    );
    let decoder = WebPDecoder::new(Cursor::new(bytes))?;
    ensure!(
        !decoder.has_animation() && decoder.dimensions() == (512, 512),
        "canonical upholstery dimensions/animation"
    );
    let channels = match decoder.color_type() {
        ColorType::Rgb8 => 3,
        ColorType::Rgba8 => 4,
        _ => anyhow::bail!("upholstery channel type"),
    };
    let mut pixels = vec![0; 512 * 512 * channels];
    decoder.read_image(&mut pixels)?;
    let mut upload = Vec::with_capacity(UPHOLSTERY_BASE_BYTES);
    for row in pixels.chunks_exact(512 * channels).rev() {
        for p in row.chunks_exact(channels) {
            upload.extend_from_slice(&[p[0], p[1], p[2], if channels == 4 { p[3] } else { 255 }]);
        }
    }
    // Source NoColorSpace: preserve numeric RGB, never apply EOTF/gamma.
    Ok(upload)
}
pub fn sampler(instruments: bool) -> wgpu::SamplerDescriptor<'static> {
    let wrap = if instruments {
        wgpu::AddressMode::ClampToEdge
    } else {
        wgpu::AddressMode::Repeat
    };
    wgpu::SamplerDescriptor {
        label: Some("source Sedan instrument/weave anisotropy4"),
        address_mode_u: wrap,
        address_mode_v: wrap,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    }
}
pub fn mip_bytes(width: u32, height: u32) -> u64 {
    (0..10)
        .map(|i| u64::from((width >> i).max(1)) * u64::from((height >> i).max(1)) * 4)
        .sum()
}
