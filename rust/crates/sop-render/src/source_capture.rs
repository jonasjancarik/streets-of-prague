//! Capture-only bounded summaries of existing resolved HDR and bloom textures.
//! No scene draw, recurring scan, new target or extra Queue submission.
use anyhow::{Result, ensure};
pub const COUNT: usize = 4;
pub const DECODE_WORKSPACE_BYTES: usize = std::mem::size_of::<Snapshot>()
    + std::mem::size_of::<Summary>()
    + std::mem::size_of::<[Sample; COUNT]>()
    + std::mem::size_of::<BadPixel>()
    + std::mem::size_of::<Plan>();
pub const ROW_BYTES: usize = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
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
    pub half_bits: [u16; 4],
    pub finite: [bool; 4],
    pub rgba: [Option<f32>; 4],
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct BadPixel {
    pub pixel: [u32; 2],
    pub half_bits: [u16; 4],
    pub finite: [bool; 4],
    pub rgba: [Option<f32>; 4],
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Summary {
    pub extent: [u32; 2],
    pub pixels: u64,
    pub nonfinite_pixels: u64,
    pub nonfinite_channels: u64,
    pub negative_pixels: u64,
    pub finite_min_max: [Option<[f32; 2]>; 4],
    pub first_nonfinite: Option<BadPixel>,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct BloomSummary {
    pub bright: Summary,
    pub completed_glow: Summary,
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
    pub primary: Summary,
    pub bloom: Option<BloomSummary>,
    pub readback_bytes: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    pub extent: [u32; 2],
    pub offset: usize,
    pub stride: u32,
    pub bytes: usize,
}
impl Layout {
    fn new(extent: [u32; 2], offset: usize) -> Result<Self> {
        ensure!(
            extent.into_iter().all(|n| n > 0),
            "HDR capture nonzero image extent"
        );
        let row = usize::try_from(extent[0])?
            .checked_mul(8)
            .ok_or_else(|| anyhow::anyhow!("HDR row overflow"))?;
        let stride = row
            .checked_add(ROW_BYTES - 1)
            .ok_or_else(|| anyhow::anyhow!("HDR aligned row overflow"))?
            / ROW_BYTES
            * ROW_BYTES;
        let bytes = stride
            .checked_mul(usize::try_from(extent[1])?)
            .ok_or_else(|| anyhow::anyhow!("HDR image byte overflow"))?;
        offset
            .checked_add(bytes)
            .ok_or_else(|| anyhow::anyhow!("HDR total byte overflow"))?;
        Ok(Self {
            extent,
            offset,
            stride: u32::try_from(stride)?,
            bytes,
        })
    }
    fn bits(&self, bytes: &[u8], [x, y]: [u32; 2]) -> [u16; 4] {
        let at = self.offset + y as usize * self.stride as usize + x as usize * 8;
        std::array::from_fn(|c| u16::from_le_bytes([bytes[at + c * 2], bytes[at + c * 2 + 1]]))
    }
    fn summary(&self, bytes: &[u8]) -> Summary {
        let mut out = Summary {
            extent: self.extent,
            pixels: u64::from(self.extent[0]) * u64::from(self.extent[1]),
            nonfinite_pixels: 0,
            nonfinite_channels: 0,
            negative_pixels: 0,
            finite_min_max: [None; 4],
            first_nonfinite: None,
        };
        for y in 0..self.extent[1] {
            for x in 0..self.extent[0] {
                let half_bits = self.bits(bytes, [x, y]);
                let values = half_bits.map(sop_world::ground_relief::math::half_value);
                let finite = values.map(f32::is_finite);
                let bad = finite.into_iter().filter(|v| !*v).count() as u64;
                if bad > 0 {
                    out.nonfinite_pixels += 1;
                    out.nonfinite_channels += bad;
                    if out.first_nonfinite.is_none() {
                        out.first_nonfinite = Some(BadPixel {
                            pixel: [x, y],
                            half_bits,
                            finite,
                            rgba: values.map(|v| v.is_finite().then_some(v)),
                        });
                    }
                }
                if values.into_iter().any(|v| v.is_finite() && v < 0.) {
                    out.negative_pixels += 1;
                }
                for (c, v) in values.into_iter().enumerate() {
                    if v.is_finite() {
                        out.finite_min_max[c] = Some(
                            out.finite_min_max[c].map_or([v, v], |[a, b]| [a.min(v), b.max(v)]),
                        );
                    }
                }
            }
        }
        out
    }
}
/// Built before credit/allocation, then authenticated again against the same target.
#[derive(Debug)]
pub struct Plan {
    pub(crate) source_generation: u64,
    pub(crate) samples_per_pixel: u32,
    pub(crate) output_extent: [u32; 2],
    pub(crate) primary: Layout,
    pub(crate) bloom: Option<[Layout; 2]>,
    bytes: usize,
}
impl Plan {
    pub(crate) fn new(
        source_generation: u64,
        samples_per_pixel: u32,
        world_extent: [u32; 2],
        output_extent: [u32; 2],
        bloom_extent: Option<[u32; 2]>,
    ) -> Result<Self> {
        points(output_extent)?;
        let primary = Layout::new(world_extent, 0)?;
        let mut bytes = primary.bytes;
        let bloom = if let Some(e) = bloom_extent {
            let a = Layout::new(e, bytes)?;
            bytes += a.bytes;
            let b = Layout::new(e, bytes)?;
            bytes = bytes
                .checked_add(b.bytes)
                .ok_or_else(|| anyhow::anyhow!("HDR bloom byte overflow"))?;
            Some([a, b])
        } else {
            None
        };
        Ok(Self {
            source_generation,
            samples_per_pixel,
            output_extent,
            primary,
            bloom,
            bytes,
        })
    }
    pub fn readback_bytes(&self) -> usize {
        self.bytes
    }
    pub fn decode(&self, bytes: &[u8]) -> Result<Snapshot> {
        ensure!(bytes.len() == self.bytes, "HDR capture mapped byte extent");
        let pixels = points(self.primary.extent)?;
        let output = points(self.output_extent)?;
        let samples = std::array::from_fn(|i| {
            let half_bits = self.primary.bits(bytes, pixels[i]);
            let values = half_bits.map(sop_world::ground_relief::math::half_value);
            Sample {
                world_pixel: pixels[i],
                output_pixel: output[i],
                half_bits,
                finite: values.map(f32::is_finite),
                rgba: values.map(|v| v.is_finite().then_some(v)),
            }
        });
        Ok(Snapshot {
            format: "Rgba16Float",
            phase: "resolved primary HDR and current-frame bright/completed glow before display; same capture frame/camera/scene/body record",
            source_generation: self.source_generation,
            samples_per_pixel: self.samples_per_pixel,
            world_extent: self.primary.extent,
            output_extent: self.output_extent,
            samples,
            primary: self.primary.summary(bytes),
            bloom: self.bloom.map(|[a, b]| BloomSummary {
                bright: a.summary(bytes),
                completed_glow: b.summary(bytes),
            }),
            readback_bytes: self.bytes,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primary_hdr_capture_preserves_coordinates_and_nonfinite_bits() {
        assert_eq!(
            points([960, 640]).unwrap(),
            [[240, 160], [480, 160], [720, 160], [480, 213]]
        );
        assert_eq!(points([1, 1]).unwrap(), [[0, 0]; COUNT]);
        assert!(points([0, 640]).is_err());
        let plan = Plan::new(7, 4, [4, 4], [8, 8], Some([2, 2])).unwrap();
        let mut bytes = vec![0; plan.readback_bytes()];
        // Padding is deliberately nonfinite; it must never be scanned as a texel.
        for layer in std::iter::once(plan.primary).chain(plan.bloom.into_iter().flatten()) {
            for y in 0..layer.extent[1] {
                let start = layer.offset + y as usize * layer.stride as usize;
                for n in
                    (start + layer.extent[0] as usize * 8..start + layer.stride as usize).step_by(2)
                {
                    bytes[n..n + 2].copy_from_slice(&0x7e01u16.to_le_bytes());
                }
            }
        }
        for (c, h) in [0x3c00u16, 0x7c00, 0x7e01, 0x0001].into_iter().enumerate() {
            let at = plan.primary.offset + plan.primary.stride as usize + 8 + c * 2;
            bytes[at..at + 2].copy_from_slice(&h.to_le_bytes());
        }
        let glow = plan.bloom.unwrap()[1];
        bytes[glow.offset..glow.offset + 2].copy_from_slice(&0xfc00u16.to_le_bytes());
        let value = plan.decode(&bytes).unwrap();
        assert_eq!(
            value.samples[0].rgba,
            [Some(1.), None, None, Some(2f32.powi(-24))]
        );
        assert_eq!(value.samples[0].half_bits, [0x3c00, 0x7c00, 0x7e01, 0x0001]);
        assert_eq!(value.primary.pixels, 16);
        assert_eq!(value.primary.nonfinite_channels, 2);
        assert_eq!(value.primary.first_nonfinite.unwrap().pixel, [1, 1]);
        assert_eq!(value.primary.finite_min_max[0], Some([0., 1.]));
        assert_eq!(value.bloom.unwrap().bright.nonfinite_pixels, 0);
        assert_eq!(
            value
                .bloom
                .unwrap()
                .completed_glow
                .first_nonfinite
                .unwrap()
                .half_bits[0],
            0xfc00
        );
        let json = serde_json::to_value(value).unwrap();
        assert!(json["samples"][0]["rgba"][1].is_null());
        assert_eq!(json["samples"][0]["half_bits"][2], 0x7e01);
        assert!(plan.decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(Layout::new([u32::MAX, u32::MAX], usize::MAX).is_err());
    }
}
