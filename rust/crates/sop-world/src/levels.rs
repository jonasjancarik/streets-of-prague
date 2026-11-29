//! Ordered bridge/tunnel lattices and surveyed road/stair height wrappers.
//! Heights stay independent of render visibility and actor support selection.
use crate::{TerrainMetadata, bounded::Polygon};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Bridge,
    Tunnel,
}
#[derive(Debug, Deserialize)]
pub struct Ramp {
    #[serde(default)]
    pub fallback: bool,
    pub w: f64,
    pub pts: Vec<[f64; 3]>,
}
pub struct Ramps {
    boxes: Vec<[f64; 5]>,
}
impl Ramps {
    pub fn new(ramps: &[Ramp]) -> Result<Self> {
        let mut boxes = Vec::with_capacity(ramps.len());
        for r in ramps {
            ensure!(
                r.w.is_finite()
                    && r.w >= 0.
                    && r.w <= 1000.
                    && r.pts.iter().flatten().all(|x| x.is_finite()),
                "invalid structure ramp"
            );
            let pad = r.w / 2. + 0.05;
            let mut b = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
                pad,
            ];
            for &[x, y, _] in &r.pts {
                b[0] = b[0].min(x - pad);
                b[1] = b[1].min(y - pad);
                b[2] = b[2].max(x + pad);
                b[3] = b[3].max(y + pad);
            }
            boxes.push(b);
        }
        Ok(Self { boxes })
    }
    pub fn sample(
        &self,
        ramps: &[Ramp],
        base: impl Fn() -> f64,
        x: f64,
        y: f64,
        reference: f64,
    ) -> f64 {
        let find = |fallback| {
            let mut best = f64::INFINITY;
            let mut h = f64::NAN;
            for (r, b) in ramps
                .iter()
                .zip(&self.boxes)
                .filter(|(r, _)| r.fallback == fallback)
            {
                if x < b[0] || y < b[1] || x > b[2] || y > b[3] {
                    continue;
                }
                let last = r.pts.len().saturating_sub(2);
                for (i, pair) in r.pts.windows(2).enumerate() {
                    let [ax, ay, ah] = pair[0];
                    let [bx, by, bh] = pair[1];
                    let dx = bx - ax;
                    let dy = by - ay;
                    let d2 = dx * dx + dy * dy;
                    let t = ((x - ax) * dx + (y - ay) * dy) / if d2 == 0. { 1. } else { d2 };
                    if (t < 0. && i == 0) || (t > 1. && i == last) {
                        continue;
                    }
                    let u = t.clamp(0., 1.);
                    let d = (x - ax - dx * u).hypot(y - ay - dy * u);
                    if d <= b[4] && d < best {
                        best = d;
                        h = ah + (bh - ah) * u - reference;
                    }
                }
            }
            (best < f64::INFINITY).then_some(h)
        };
        let measured = find(false).unwrap_or_else(base);
        if measured.is_finite() || !ramps.iter().any(|r| r.fallback) {
            measured
        } else {
            find(true).unwrap_or(f64::NAN)
        }
    }
    fn bytes(&self) -> usize {
        self.boxes.capacity() * std::mem::size_of::<[f64; 5]>()
    }
}
pub type Grade = [f64; 10];
pub struct Grades {
    bins: BTreeMap<(i32, i64, i64), Vec<usize>>,
}
impl Grades {
    pub fn new(parts: &[Grade]) -> Result<Self> {
        let mut bins = BTreeMap::<_, Vec<_>>::new();
        let mut count = 0_usize;
        for (k, p) in parts.iter().enumerate() {
            ensure!(
                p.iter().all(|v| v.is_finite() && v.abs() <= 10_000_000.)
                    && p[0].fract() == 0.
                    && p[1] > 0.
                    && p[1] <= 1000.
                    && (p[6] - p[2]).hypot(p[7] - p[3]) > 0.,
                "invalid surveyed road grade"
            );
            let pad = p[1] + 3.;
            let lo = [
                ((p[2].min(p[6]) - pad) / 24.).floor() as i64,
                ((p[3].min(p[7]) - pad) / 24.).floor() as i64,
            ];
            let hi = [
                ((p[2].max(p[6]) + pad) / 24.).floor() as i64,
                ((p[3].max(p[7]) + pad) / 24.).floor() as i64,
            ];
            count = count.saturating_add(((hi[0] - lo[0] + 1) * (hi[1] - lo[1] + 1)) as usize);
            ensure!(count <= 1_000_000, "road grade index exceeds budget");
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    bins.entry((p[0] as i32, x, y)).or_default().push(k);
                }
            }
        }
        Ok(Self { bins })
    }
    pub fn sample(
        &self,
        parts: &[Grade],
        base: impl Fn() -> f64,
        point: [f64; 2],
        level: i32,
        side: Option<u8>,
        reference: f64,
    ) -> f64 {
        let [x, y] = point;
        let Some(list) = self
            .bins
            .get(&(level, (x / 24.).floor() as i64, (y / 24.).floor() as i64))
            .filter(|_| side != Some(1))
        else {
            return base();
        };
        let mut closest = f64::INFINITY;
        let mut height = 0.;
        let mut weight = 0.;
        for &k in list {
            let [_, half, ax, ay, az, ac, bx, by, bz, bc] = parts[k];
            let dx = bx - ax;
            let dy = by - ay;
            let length2 = dx * dx + dy * dy;
            let along = ((x - ax) * dx + (y - ay) * dy) / length2;
            let u = along.clamp(0., 1.);
            let ex = x - ax - u * dx;
            let ey = y - ay - u * dy;
            let distance2 = ex * ex + ey * ey;
            let beyond = (along - u).powi(2) * length2;
            let score = (distance2 + 16. * beyond) / (half * half);
            if score >= closest || distance2 >= (half + 3.).powi(2) {
                continue;
            }
            closest = score;
            let lateral = (dy * ex - dx * ey) / length2.sqrt();
            height =
                (az + u * (bz - az)) * 0.01 - reference + lateral * (ac + u * (bc - ac)) * 0.001;
            let w = ((half + 3. - distance2.sqrt()) / 3.).min(1.);
            weight = w * w * (3. - 2. * w);
        }
        if weight == 1. {
            return height;
        }
        let original = base();
        if weight != 0. {
            original + (height - original) * weight
        } else {
            original
        }
    }
    pub fn retained_bytes(&self) -> usize {
        self.bins
            .values()
            .map(|v| v.capacity() * std::mem::size_of::<usize>() + 96)
            .sum()
    }
}
pub struct Grid {
    pub heights: Vec<f64>,
    pub n: usize,
    pub step: f64,
    pub corner: [f64; 2],
}
impl Grid {
    pub fn sample(&self, x: f64, y: f64) -> f64 {
        if !x.is_finite() || !y.is_finite() {
            return f64::NAN;
        }
        let u = ((x - self.corner[0]) / self.step).clamp(0., self.n as f64 - 1.001);
        let v = ((y - self.corner[1]) / self.step).clamp(0., self.n as f64 - 1.001);
        let i = u.floor() as usize;
        let j = v.floor() as usize;
        let fu = u - i as f64;
        let fv = v - j as f64;
        let at = j * self.n + i;
        let h = &self.heights;
        (h[at] * (1. - fu) + h[at + 1] * fu) * (1. - fv)
            + (h[at + self.n] * (1. - fu) + h[at + self.n + 1] * fu) * fv
    }
}
pub fn decode(
    bytes: &[u8],
    meta: &TerrainMetadata,
    count: usize,
    reference: f64,
    corner: [f64; 2],
) -> Result<Vec<Grid>> {
    let samples = meta
        .n
        .checked_mul(meta.n)
        .and_then(|n| n.checked_mul(count))
        .and_then(|n| n.checked_mul(2));
    ensure!(
        (2..=1024).contains(&meta.n)
            && meta.step.is_finite()
            && meta.step > 0.
            && reference.is_finite()
            && count <= 256
            && samples == Some(bytes.len())
            && bytes.len() <= crate::MAX_ASSET_BYTES,
        "invalid level lattice count or length"
    );
    let mut grids = Vec::with_capacity(count);
    for b in bytes.chunks(meta.n * meta.n * 2) {
        let heights = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| {
                let h = u16::from_le_bytes(b);
                if h == 0 {
                    f64::NAN
                } else {
                    (h as f64 / 100. + 100. - reference) as f32 as f64
                }
            })
            .collect();
        grids.push(Grid {
            heights,
            n: meta.n,
            step: meta.step,
            corner,
        });
    }
    Ok(grids)
}
pub struct Mask {
    pub cells: Vec<u8>,
    pub width: usize,
    pub height: usize,
    pub bounds: [f64; 4],
}
impl Mask {
    pub fn new(bounds: [f64; 4], polys: &[Polygon]) -> Result<Self> {
        ensure!(
            bounds.iter().all(|x| x.is_finite()) && bounds[2] > bounds[0] && bounds[3] > bounds[1],
            "invalid structure mask bounds"
        );
        let width = ((bounds[2] - bounds[0]) * 2.).ceil() as usize;
        let height = ((bounds[3] - bounds[1]) * 2.).ceil() as usize;
        ensure!(
            width
                .checked_mul(height)
                .is_some_and(|n| n <= 16 * 1024 * 1024),
            "structure mask exceeds cell budget"
        );
        // Native coverage is integrated over each half-metre cell. Keep the
        // Canvas boundary-difference audit separate from sampler parity: its
        // analytic AA quantization is not identical to this portable raster.
        let mut mask = Self {
            cells: vec![0; width * height],
            width,
            height,
            bounds,
        };
        let mut work = 0_usize;
        for polygon in polys {
            ensure!(
                polygon
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|p| p.is_finite() && p.abs() <= 10_000_000.),
                "invalid structure mask polygon"
            );
            let rings = polygon
                .iter()
                .map(|ring| {
                    ring.iter()
                        .map(|p| {
                            [
                                ((p[0] - bounds[0]) * 2.) as f32 as f64,
                                ((bounds[3] - p[1]) * 2.) as f32 as f64,
                            ]
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let Some(outer) = rings.first().filter(|r| r.len() >= 3) else {
                continue;
            };
            let lo = [
                outer
                    .iter()
                    .map(|p| p[0])
                    .fold(f64::INFINITY, f64::min)
                    .floor()
                    .max(0.) as usize,
                outer
                    .iter()
                    .map(|p| p[1])
                    .fold(f64::INFINITY, f64::min)
                    .floor()
                    .max(0.) as usize,
            ];
            let hi = [
                outer
                    .iter()
                    .map(|p| p[0])
                    .fold(f64::NEG_INFINITY, f64::max)
                    .ceil()
                    .min(mask.width as f64)
                    .max(0.) as usize,
                outer
                    .iter()
                    .map(|p| p[1])
                    .fold(f64::NEG_INFINITY, f64::max)
                    .ceil()
                    .min(mask.height as f64)
                    .max(0.) as usize,
            ];
            for j in lo[1]..hi[1] {
                for i in lo[0]..hi[0] {
                    work = work.saturating_add(rings.iter().map(Vec::len).sum::<usize>());
                    ensure!(
                        work <= 128_000_000,
                        "structure mask exceeds build work budget"
                    );
                    let mut area = 0.;
                    for (r, ring) in rings.iter().enumerate() {
                        let x = i as f64;
                        let y = j as f64;
                        let cell = [[x, y], [x + 1., y], [x + 1., y + 1.], [x, y + 1.]];
                        let mut p = ring.clone();
                        for k in 0..4 {
                            p = crate::bounded::clip(&p, cell[k], cell[(k + 1) % 4]);
                        }
                        if p.len() < 3 {
                            continue;
                        }
                        let origin = p[0];
                        let a = (0..p.len())
                            .map(|k| crate::bounded::cross(origin, p[k], p[(k + 1) % p.len()]))
                            .sum::<f64>()
                            .abs()
                            / 2.;
                        area += if r == 0 { a } else { -a };
                    }
                    if area >= 1. / 255. {
                        mask.cells[j * mask.width + i] = 255;
                    }
                }
            }
        }
        Ok(mask)
    }
    pub fn at(&self, x: f64, y: f64) -> bool {
        let i = ((x - self.bounds[0]) * 2.).floor();
        let j = ((self.bounds[3] - y) * 2.).floor();
        i >= 0.
            && j >= 0.
            && i < self.width as f64
            && j < self.height as f64
            && self.cells[j as usize * self.width + i as usize] > 0
    }
}
pub struct Level {
    pub grid: Grid,
    pub ramps: Ramps,
    pub mask: Mask,
}
impl Level {
    pub fn new(
        grid: Grid,
        structure: &crate::bounded::Structure,
        bounds: [f64; 4],
    ) -> Result<Self> {
        Ok(Self {
            grid,
            ramps: Ramps::new(&structure.ramps)?,
            mask: Mask::new(bounds, &structure.polys)?,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        self.grid.heights.capacity() * 8 + self.ramps.bytes() + self.mask.cells.capacity()
    }
}
