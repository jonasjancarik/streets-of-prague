//! Four capture-only samples of the resolved primary HDR image, before post.
//! No scene draw, simulation step, extra target, callback or recurring work.
use anyhow::{Result, ensure};

pub const COUNT: usize = 4;
pub const ROW_BYTES: usize = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
pub const READBACK_BYTES: usize = COUNT * ROW_BYTES;

/// Normalized points avoid the existing bottom dialog and top-right minimap.
/// World/render and final/display extents can differ under Sharpness.
pub fn points(extent: [u32; 2]) -> Result<[[u32; 2]; COUNT]> {
    ensure!(extent.into_iter().all(|n| n > 0), "HDR capture extent");
    Ok(
        [[1, 1, 4, 4], [2, 1, 4, 4], [3, 1, 4, 4], [2, 1, 4, 3]].map(|[x, y, dx, dy]| {
            [
                (u64::from(extent[0]) * x / dx).min(u64::from(extent[0] - 1)) as u32,
                (u64::from(extent[1]) * y / dy).min(u64::from(extent[1] - 1)) as u32,
            ]
        }),
    )
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Sample {
    pub world_pixel: [u32; 2],
    pub output_pixel: [u32; 2],
    /// Exact f16 storage remains available even for infinity or NaN.
    pub half_bits: [u16; 4],
    pub finite: [bool; 4],
    pub rgba: [Option<f32>; 4],
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Snapshot {
    pub format: &'static str,
    pub phase: &'static str,
    pub source_generation: u64,
    pub samples_per_pixel: u32,
    pub world_extent: [u32; 2],
    pub output_extent: [u32; 2],
    pub samples: [Sample; COUNT],
}

/// Produced only after the actual Renderer/Source target owner checks.
pub struct Plan {
    pub(crate) source_generation: u64,
    pub(crate) samples_per_pixel: u32,
    pub(crate) world_extent: [u32; 2],
    pub(crate) output_extent: [u32; 2],
    pub(crate) pixels: [[u32; 2]; COUNT],
}
impl Plan {
    pub fn decode(&self, bytes: &[u8]) -> Result<Snapshot> {
        ensure!(
            bytes.len() == READBACK_BYTES,
            "HDR capture mapped byte extent"
        );
        let output = points(self.output_extent)?;
        let samples = std::array::from_fn(|i| {
            let half_bits = std::array::from_fn(|c| {
                let at = i * ROW_BYTES + c * 2;
                u16::from_le_bytes([bytes[at], bytes[at + 1]])
            });
            let values = half_bits.map(sop_world::ground_relief::math::half_value);
            Sample {
                world_pixel: self.pixels[i],
                output_pixel: output[i],
                half_bits,
                finite: values.map(f32::is_finite),
                rgba: values.map(|v| v.is_finite().then_some(v)),
            }
        });
        Ok(Snapshot {
            format: "Rgba16Float",
            phase: "resolved primary HDR before post; same capture frame/camera/scene/body record",
            source_generation: self.source_generation,
            samples_per_pixel: self.samples_per_pixel,
            world_extent: self.world_extent,
            output_extent: self.output_extent,
            samples,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_hdr_capture_preserves_coordinates_and_nonfinite_bits() {
        let pixels = points([960, 640]).unwrap();
        assert_eq!(pixels, [[240, 160], [480, 160], [720, 160], [480, 213]]);
        assert_eq!(points([1, 1]).unwrap(), [[0, 0]; COUNT]);
        assert!(points([0, 640]).is_err());
        let plan = Plan {
            source_generation: 7,
            samples_per_pixel: 4,
            world_extent: [960, 640],
            output_extent: [1920, 1280],
            pixels,
        };
        let mut bytes = [0; READBACK_BYTES];
        for i in 0..COUNT {
            for (c, h) in [0x3c00u16, 0x7c00, 0x7e01, 0x0001].into_iter().enumerate() {
                bytes[i * ROW_BYTES + c * 2..i * ROW_BYTES + c * 2 + 2]
                    .copy_from_slice(&h.to_le_bytes());
            }
        }
        let value = plan.decode(&bytes).unwrap();
        assert_eq!(
            value.samples[0].rgba,
            [Some(1.), None, None, Some(2f32.powi(-24))]
        );
        assert_eq!(value.samples[0].finite, [true, false, false, true]);
        assert_eq!(value.samples[0].half_bits, [0x3c00, 0x7c00, 0x7e01, 0x0001]);
        assert_eq!(value.samples[3].output_pixel, [960, 426]);
        let json = serde_json::to_value(value).unwrap();
        assert!(json["samples"][0]["rgba"][1].is_null());
        assert_eq!(json["samples"][0]["half_bits"][2], 0x7e01);
        assert!(plan.decode(&bytes[..READBACK_BYTES - 1]).is_err());
    }
}
