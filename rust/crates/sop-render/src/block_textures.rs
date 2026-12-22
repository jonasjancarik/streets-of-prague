//! Packs pictures into BC3 blocks as they are loaded: a quarter of the memory for cards that
//! read them. Colour takes the line through a block's colours, alpha its own eight steps.

/// One level of an RGBA picture as BC3, 16 bytes to each block of 4 by 4. `weight` says how
/// much each colour channel matters where they hold unlike things.
pub(crate) fn bc3(rgba: &[u8], width: u32, height: u32, weight: [f32; 3]) -> Vec<u8> {
    assert_eq!(rgba.len(), (width * height * 4) as usize);
    let across = width.div_ceil(4) as usize;
    let mut out = vec![0; across * height.div_ceil(4) as usize * 16];
    share_out(&mut out, across * 16, &|row, line| {
        for (x, block) in line.as_chunks_mut::<16>().0.iter_mut().enumerate() {
            let texels = std::array::from_fn(|i| {
                let u = (x * 4 + i % 4).min(width as usize - 1);
                let v = (row * 4 + i / 4).min(height as usize - 1);
                let at = (v * width as usize + u) * 4;
                [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
            });
            block[..8].copy_from_slice(&alpha(&texels));
            block[8..].copy_from_slice(&colour(&texels, weight));
        }
    });
    out
}
/// What a sheet takes on the card, packed or plain.
pub(crate) fn bytes(texture: &wgpu::Texture) -> u64 {
    let plain = crate::texture_resolution::rgba_texture_bytes(texture);
    if texture.format() == wgpu::TextureFormat::Bc3RgbaUnormSrgb { plain / 4 } else { plain }
}
/// Shares out the lines of blocks among a few threads.
fn share_out(out: &mut [u8], line: usize, work: &(dyn Fn(usize, &mut [u8]) + Sync)) {
    let threads = if cfg!(target_arch = "wasm32") {
        1
    } else {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(6))
    };
    let rows = out.len() / line;
    let share = rows.div_ceil(threads).max(8);
    let run = |first: usize, part: &mut [u8]| {
        for (i, l) in part.chunks_mut(line).enumerate() {
            work(first + i, l);
        }
    };
    if rows <= share {
        return run(0, out);
    }
    std::thread::scope(|s| {
        for (i, part) in out.chunks_mut(share * line).enumerate() {
            let run = &run;
            s.spawn(move || run(i * share, part));
        }
    });
}
fn alpha(texels: &[[u8; 4]; 16]) -> [u8; 8] {
    let lo = texels.iter().map(|t| t[3]).min().unwrap();
    let hi = texels.iter().map(|t| t[3]).max().unwrap();
    let mut out = [hi, lo, 0, 0, 0, 0, 0, 0];
    if hi == lo {
        return out;
    }
    let mut bits = 0u64;
    for (i, t) in texels.iter().enumerate() {
        // Steps down from the higher end; codes 0 and 1 are the ends themselves.
        let step = (u32::from(hi - t[3]) * 14 + u32::from(hi - lo)) / (u32::from(hi - lo) * 2);
        let code = match step {
            0 => 0,
            7 => 1,
            n => u64::from(n) + 1,
        };
        bits |= code << (i * 3);
    }
    out[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    out
}
type C = [f32; 3];
fn pack(c: C) -> u16 {
    let part = |v: f32, top: f32| (v.clamp(0., 255.) * top / 255. + 0.5) as u16;
    part(c[0], 31.) << 11 | part(c[1], 63.) << 5 | part(c[2], 31.)
}
fn open(c: u16) -> C {
    let (r, g, b) = (c >> 11, c >> 5 & 63, c & 31);
    [r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2].map(f32::from)
}
fn dot(a: C, b: C) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn times(a: C, b: C) -> C {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}
/// How much of the first end each of the four codes holds.
const SHARES: [f32; 4] = [1., 0., 2. / 3., 1. / 3.];
fn colour(texels: &[[u8; 4]; 16], weight: C) -> [u8; 8] {
    // Everything is worked out in weighted colours and turned back for the ends.
    let back = weight.map(|w| 1. / w);
    let c = texels.map(|t| times([t[0], t[1], t[2]].map(f32::from), weight));
    let mean: C = std::array::from_fn(|k| c.iter().map(|p| p[k]).sum::<f32>() / 16.);
    let away = c.map(|p| [p[0] - mean[0], p[1] - mean[1], p[2] - mean[2]]);
    // The direction the colours spread in, by a few turns of the power method.
    let mut spread = [[0f32; 3]; 3];
    for p in &away {
        for (i, row) in spread.iter_mut().enumerate() {
            for (k, v) in row.iter_mut().enumerate() {
                *v += p[i] * p[k];
            }
        }
    }
    let mut axis = [0.9, 1., 0.7];
    for _ in 0..4 {
        let next = spread.map(|row| dot(row, axis));
        let top = next.iter().fold(0f32, |a, v| a.max(v.abs()));
        if top < 1e-3 {
            break;
        }
        axis = next.map(|v| v / top);
    }
    let long = dot(axis, axis);
    let (lo, hi) = away.iter().map(|&p| dot(p, axis) / long).fold((0f32, 0f32), |(l, h), v| (l.min(v), h.max(v)));
    let ends = [hi, lo].map(|t| std::array::from_fn(|k| mean[k] + axis[k] * t));
    let mut best = fit(&c, ends, weight, back);
    // Once more with the ends that suit the steps chosen.
    let (mut aa, mut ab, mut bb, mut ax, mut bx) = (0f32, 0f32, 0f32, [0f32; 3], [0f32; 3]);
    for (i, p) in c.iter().enumerate() {
        let a = SHARES[(best.1 >> (i * 2) & 3) as usize];
        let b = 1. - a;
        (aa, ab, bb) = (aa + a * a, ab + a * b, bb + b * b);
        for k in 0..3 {
            ax[k] += a * p[k];
            bx[k] += b * p[k];
        }
    }
    let det = aa * bb - ab * ab;
    if det.abs() > 1e-3 {
        let ends = [
            std::array::from_fn(|k| (ax[k] * bb - bx[k] * ab) / det),
            std::array::from_fn(|k| (bx[k] * aa - ax[k] * ab) / det),
        ];
        let again = fit(&c, ends, weight, back);
        if again.2 < best.2 {
            best = again;
        }
    }
    let mut out = [0; 8];
    out[..2].copy_from_slice(&best.0[0].to_le_bytes());
    out[2..4].copy_from_slice(&best.0[1].to_le_bytes());
    out[4..].copy_from_slice(&best.1.to_le_bytes());
    out
}
/// The two ends as stored, each texel's step between them, and the error that leaves.
fn fit(c: &[C; 16], ends: [C; 2], weight: C, back: C) -> ([u16; 2], u32, f32) {
    let ends = ends.map(|e| pack(times(e, back)));
    let [a, b] = ends.map(|e| times(open(e), weight));
    let steps = SHARES.map(|s| std::array::from_fn(|k| a[k] * s + b[k] * (1. - s)));
    let (mut codes, mut error) = (0, 0.);
    for (i, p) in c.iter().enumerate() {
        let off = steps.map(|s: C| {
            let d = [p[0] - s[0], p[1] - s[1], p[2] - s[2]];
            dot(d, d)
        });
        let best = (1..4).fold(0, |n, k| if off[k] < off[n] { k } else { n });
        codes |= (best as u32) << (i * 2);
        error += off[best];
    }
    (ends, codes, error)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn unpack(block: &[u8; 16]) -> [[u8; 4]; 16] {
        let (hi, lo) = (f32::from(block[0]), f32::from(block[1]));
        let bits = u64::from_le_bytes(std::array::from_fn(|i| if i < 6 { block[2 + i] } else { 0 }));
        let ends = [0, 1].map(|i| open(u16::from_le_bytes([block[8 + i * 2], block[9 + i * 2]])));
        let codes = u32::from_le_bytes(block[12..].try_into().unwrap());
        std::array::from_fn(|i| {
            let share = SHARES[(codes >> (i * 2) & 3) as usize];
            let c = [0, 1, 2].map(|k| ends[0][k] * share + ends[1][k] * (1. - share));
            let a = match bits >> (i * 3) & 7 {
                0 => hi,
                1 => lo,
                n => (hi * (8 - n) as f32 + lo * (n - 1) as f32) / 7.,
            };
            [c[0], c[1], c[2], a].map(|v| (v + 0.5) as u8)
        })
    }
    #[test]
    fn blocks_keep_the_picture() {
        let (w, h) = (32u32, 80u32);
        let picture = (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                let v = 40 + x * 4 + y;
                [v, v * 3 / 4, v / 2 + 10, 255 - x * 7].map(|v| v as u8)
            })
            .collect::<Vec<_>>();
        let blocks = bc3(&picture, w, h, [1.; 3]);
        assert_eq!(blocks.len(), (w / 4 * h / 4 * 16) as usize);
        let mut most = [0; 4];
        for (n, block) in blocks.as_chunks::<16>().0.iter().enumerate() {
            for (i, t) in unpack(block).iter().enumerate() {
                let (x, y) = (n % 8 * 4 + i % 4, n / 8 * 4 + i / 4);
                let at = (y * w as usize + x) * 4;
                for k in 0..4 {
                    most[k] = most[k].max(t[k].abs_diff(picture[at + k]));
                }
            }
        }
        assert!(most[..3].iter().all(|&v| v < 12) && most[3] < 3, "off by {most:?}");
        // Plain and two-toned blocks come back as they were, near enough.
        for (a, b) in [([90, 90, 90, 255], [90, 90, 90, 255]), ([0, 0, 0, 0], [255, 255, 255, 255])] {
            let picture = (0..16).flat_map(|i| if i % 3 == 0 { a } else { b }).collect::<Vec<u8>>();
            let block = bc3(&picture, 4, 4, [1.; 3]);
            for (i, t) in unpack(block[..].try_into().unwrap()).iter().enumerate() {
                assert!((0..4).all(|k| t[k].abs_diff(picture[i * 4 + k]) < 5), "{t:?}");
            }
        }
    }
    #[test]
    fn the_channel_that_matters_keeps_its_relief() {
        // Green and red go their own ways, as relief and wear do.
        let picture = (0..16u32).flat_map(|i| [(i * 97 % 160) as u8, (i * 53 % 200) as u8, 0, 255]).collect::<Vec<_>>();
        let miss = |weight| {
            let block = bc3(&picture, 4, 4, weight);
            let out = unpack(block[..].try_into().unwrap());
            out.iter().enumerate().map(|(i, t)| u32::from(t[1].abs_diff(picture[i * 4 + 1])).pow(2)).sum::<u32>()
        };
        assert!(miss([0.35, 1., 0.35]) < miss([1.; 3]));
    }
}
