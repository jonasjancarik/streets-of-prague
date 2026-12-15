//! CPU preparation for validated sRGB textures. Three's WebGPU mip pass
//! samples at destination texel centres, including the final odd levels.
pub(crate) struct Filter([f64; 256]);

impl Filter {
    pub(crate) fn new() -> Self {
        Self(std::array::from_fn(|i| srgb_to_linear(i as f64 / 255.)))
    }
    pub(crate) fn downsample(&self, src: &[u8], w: u32, h: u32) -> Vec<u8> {
        let (w, h) = (w as usize, h as usize);
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let (pixels, tail) = src.as_chunks::<4>();
        debug_assert!(tail.is_empty() && pixels.len() == w * h);
        let mut out = vec![0; 4 * nw * nh];
        for (y, row) in out.chunks_exact_mut(4 * nw).enumerate() {
            let (y0, y1, fy) = axis(y, h, nh);
            let top = &pixels[y0 * w..][..w];
            let bottom = &pixels[y1 * w..][..w];
            for (x, dst) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x0, x1, fx) = axis(x, w, nw);
                let (a, b, c, d) = (top[x0], top[x1], bottom[x0], bottom[x1]);
                if a == b && a == c && a == d {
                    dst.copy_from_slice(&a);
                    continue;
                }
                for i in 0..4 {
                    let read = |v: u8| {
                        if i == 3 {
                            f64::from(v) / 255.
                        } else {
                            self.0[v as usize]
                        }
                    };
                    let upper = read(a[i]) * (1. - fx) + read(b[i]) * fx;
                    let lower = read(c[i]) * (1. - fx) + read(d[i]) * fx;
                    let v = upper * (1. - fy) + lower * fy;
                    let v = if i == 3 { v } else { linear_to_srgb(v) };
                    dst[i] = (v * 255.).round().clamp(0., 255.) as u8;
                }
            }
        }
        out
    }
}
fn axis(index: usize, src: usize, dst: usize) -> (usize, usize, f64) {
    if src.is_multiple_of(2) {
        return (index * 2, index * 2 + 1, 0.5);
    }
    let point = (index as f64 + 0.5) * src as f64 / dst as f64 - 0.5;
    let left = point.floor() as usize;
    (left, (left + 1).min(src - 1), point.fract())
}
fn srgb_to_linear(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}
fn linear_to_srgb(value: f64) -> f64 {
    if value <= 0.0031308 {
        value * 12.92
    } else {
        1.055 * value.powf(1. / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tunnel_materials::MipLevel;
    fn scalar(source: &MipLevel) -> Vec<u8> {
        let width = (source.width / 2).max(1);
        let height = (source.height / 2).max(1);
        let mut rgba = vec![0; width as usize * height as usize * 4];
        for y in 0..height {
            for x in 0..width {
                // Three WebGPUTexturePassUtils generates each mip with a
                // linear textureSample at destination texel centers. Odd
                // source dimensions therefore are not area-box resampled.
                let sx = (f64::from(x) + 0.5) * f64::from(source.width) / f64::from(width) - 0.5;
                let sy = (f64::from(y) + 0.5) * f64::from(source.height) / f64::from(height) - 0.5;
                let x0 = sx.floor() as u32;
                let y0 = sy.floor() as u32;
                let x1 = (x0 + 1).min(source.width - 1);
                let y1 = (y0 + 1).min(source.height - 1);
                let (fx, fy) = (sx.fract(), sy.fract());
                for channel in 0..4 {
                    let read = |x, y| {
                        let v =
                            f64::from(source.rgba[(y * source.width + x) as usize * 4 + channel])
                                / 255.;
                        if channel < 3 { srgb_to_linear(v) } else { v }
                    };
                    let top = read(x0, y0) * (1. - fx) + read(x1, y0) * fx;
                    let bottom = read(x0, y1) * (1. - fx) + read(x1, y1) * fx;
                    let v = top * (1. - fy) + bottom * fy;
                    let v = if channel < 3 { linear_to_srgb(v) } else { v };
                    rgba[(y * width + x) as usize * 4 + channel] =
                        (v * 255.).round().clamp(0., 255.) as u8;
                }
            }
        }

        rgba
    }
    #[test]
    fn fleet_and_wall_chains_match_scalar_sampler() {
        let filter = Filter::new();
        for (width, height) in [(448, 72), (1, 9), (7, 1), (255, 169), (128, 128)] {
            let mut source = MipLevel {
                width,
                height,
                rgba: (0..width * height * 4)
                    .map(|i| ((i * 47) ^ (i / 17)) as u8)
                    .collect(),
            };
            while source.width > 1 || source.height > 1 {
                let next = filter.downsample(&source.rgba, source.width, source.height);
                assert_eq!(next, scalar(&source));
                source = MipLevel {
                    width: (source.width / 2).max(1),
                    height: (source.height / 2).max(1),
                    rgba: next,
                };
            }
        }
    }
    #[test]
    fn odd_tail_selects_middle_and_alpha_stays_linear() {
        let filter = Filter::new();
        let line = [0, 0, 0, 0, 7, 9, 10, 63, 255, 255, 255, 255];
        assert_eq!(filter.downsample(&line, 3, 1), [7, 9, 10, 63]);
        assert_eq!(filter.downsample(&line, 1, 3), [7, 9, 10, 63]);
        assert_eq!(
            filter.downsample(&[0, 0, 0, 0, 255, 255, 255, 255], 2, 1),
            [188, 188, 188, 128]
        );
        for v in 0..=255 {
            assert_eq!(filter.downsample(&[v; 16], 2, 2), [v; 4]);
        }
    }
}
