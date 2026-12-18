//! Ordered bridge/tunnel lattices and surveyed road/stair height wrappers.
//! Heights stay independent of render visibility and actor support selection.
use crate::{TerrainMetadata, bounded::Polygon, source_math::hypot2};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod height_wrappers;
pub use height_wrappers::{HeightQueryError, SourceGrades, SourceRamps};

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
    pub feather: Option<f64>,
    pub bounds: Option<[f64; 4]>,
    pub w: f64,
    pub pts: Vec<[f64; 3]>,
}
pub struct Ramps {
    boxes: Vec<[f64; 5]>,
}
impl Ramps {
    pub fn new(ramps: &[Ramp]) -> Result<Self> {
        ensure!(ramps.len() <= 65_536, "ramp count budget");
        let mut vertices = 0usize;
        let mut bytes = std::mem::size_of_val(ramps) + ramps.len() * 40;
        for r in ramps {
            vertices = vertices
                .checked_add(r.pts.len())
                .ok_or_else(|| anyhow::anyhow!("ramp vertex overflow"))?;
            bytes = bytes
                .checked_add(r.pts.capacity() * 24)
                .ok_or_else(|| anyhow::anyhow!("ramp byte overflow"))?;
            ensure!(
                vertices <= 131_072 && bytes <= 64 * 1024 * 1024,
                "ramp preparation budget"
            );
            ensure!(
                r.feather.is_none_or(|v| v.is_finite() && v >= 0.)
                    && r.bounds.is_none_or(|b| b.into_iter().all(f64::is_finite)
                        && b[0] <= b[2]
                        && b[1] <= b[3])
                    && r.w.is_finite()
                    && r.w >= 0.
                    && r.w <= 1000.
                    && r.pts
                        .iter()
                        .flatten()
                        .all(|x| x.is_finite() && x.abs() <= 1e6),
                "invalid structure ramp"
            );
        }
        let mut boxes = Vec::new();
        boxes.try_reserve_exact(ramps.len())?;
        for r in ramps {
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
        self.sample_fallible(
            ramps,
            || Ok::<_, std::convert::Infallible>(base()),
            x,
            y,
            reference,
        )
        .unwrap()
    }
    fn sample_fallible<E>(
        &self,
        ramps: &[Ramp],
        mut base: impl FnMut() -> std::result::Result<f64, E>,
        x: f64,
        y: f64,
        reference: f64,
    ) -> std::result::Result<f64, E> {
        let find = |fallback: bool| {
            let mut best = f64::INFINITY;
            let mut h = f64::NAN;
            let mut weight = 1.;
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
                    let u = if t <= 0. { 0. } else { t.min(1.) };
                    let d = hypot2(x - ax - dx * u, y - ay - dy * u);
                    if d <= b[4] && d < best {
                        best = d;
                        h = ah + (bh - ah) * u - reference;
                        weight = 1.;
                        if !fallback && let Some(f) = r.feather.filter(|v| *v > 0.) {
                            let len = hypot2(dx, dy);
                            let end = if r.bounds.is_some() { 4. } else { f };
                            weight = 1_f64.min((b[4] - d) / f);
                            if i == 0 {
                                weight = weight.min(t * len / end)
                            }
                            if i == last {
                                weight = weight.min((1. - t) * len / end)
                            }
                            if let Some([a, b, c, d]) = r.bounds {
                                weight *= (x - a).min(y - b).min(c - x).min(d - y).clamp(0., 1.);
                            }
                        }
                    }
                }
            }
            (best < f64::INFINITY).then_some((h, weight))
        };
        let measured = match find(false) {
            Some((h, weight)) if weight < 1. => {
                let z = base()?;
                if z.is_finite() {
                    z + weight * (h - z)
                } else {
                    h
                }
            }
            Some((h, _)) => h,
            None => base()?,
        };
        if measured.is_finite() || !ramps.iter().any(|r| r.fallback) {
            Ok(measured)
        } else {
            Ok(find(true).map_or(f64::NAN, |(h, _)| h))
        }
    }
    fn bytes(&self) -> usize {
        self.boxes.capacity() * std::mem::size_of::<[f64; 5]>()
    }
}
/// Source magistrala.ts uses distinct sampling rules for surveyed and fitted streets.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Grade {
    Survey([f64; 10]),
    Fitted([f64; 12]),
}
impl std::ops::Deref for Grade {
    type Target = [f64];
    fn deref(&self) -> &[f64] {
        match self {
            Self::Survey(row) => row,
            Self::Fitted(row) => row,
        }
    }
}
pub struct Grades {
    bins: BTreeMap<(i32, i64), Vec<usize>>,
}
impl Grades {
    pub fn new(parts: &[Grade]) -> Result<Self> {
        let mut bins = BTreeMap::<_, Vec<_>>::new();
        let mut count = 0_usize;
        ensure!(parts.len() <= 65_536, "road grade count budget");
        let mut admission = std::mem::size_of_val(parts);
        for (k, p) in parts.iter().enumerate() {
            ensure!(
                p.iter().all(|v| v.is_finite() && v.abs() <= 10_000_000.)
                    && p[0].fract() == 0.
                    && p[1] > 0.
                    && p[1] <= 1000.,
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
                    let key = (p[0] as i32, x * 65536 + y);
                    // Conservatively include map nodes and Vec growth overlap.
                    admission += if bins.contains_key(&key) { 24 } else { 1048 };
                    ensure!(admission <= 64 * 1024 * 1024, "road grade byte budget");
                    bins.entry(key).or_default().push(k);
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
        self.sample_fallible(
            parts,
            || Ok::<_, std::convert::Infallible>(base()),
            point,
            level,
            side,
            reference,
        )
        .unwrap()
    }
    fn sample_fallible<E>(
        &self,
        parts: &[Grade],
        mut base: impl FnMut() -> std::result::Result<f64, E>,
        point: [f64; 2],
        level: i32,
        side: Option<u8>,
        reference: f64,
    ) -> std::result::Result<f64, E> {
        let [x, y] = point;
        if !x.is_finite() || !y.is_finite() {
            return base();
        }
        let Some(key) = ((x / 24.).floor() as i64)
            .checked_mul(65536)
            .and_then(|i| i.checked_add((y / 24.).floor() as i64))
        else {
            return base();
        };
        let Some(list) = self.bins.get(&(level, key)).filter(|_| side != Some(1)) else {
            return base();
        };
        let mut closest = f64::INFINITY;
        let mut height = 0.;
        let mut weight = 0.;
        let (mut sum, mut total, mut peak) = (0., 0., 0_f64);
        let (mut guard, mut inside) = (10_f64, -10_f64);
        for &k in list {
            let row = &parts[k];
            let [_, half, ax, ay, az, ac, bx, by, bz, bc] = row.first_chunk::<10>().copied().unwrap();
            let dx = bx - ax;
            let dy = by - ay;
            let length2 = dx * dx + dy * dy;
            let along = ((x - ax) * dx + (y - ay) * dy) / length2;
            let u = if along.is_nan() {
                f64::NAN
            } else if along <= 0. {
                0.
            } else {
                along.min(1.)
            };
            let ex = x - ax - u * dx;
            let ey = y - ay - u * dy;
            let distance2 = ex * ex + ey * ey;
            let beyond = (along - u).powi(2) * length2;
            if let Grade::Fitted([.., start, end]) = *row {
                let d = distance2.sqrt();
                if start < 0. {
                    guard = guard.min(d - half);
                    continue;
                }
                // Extend past the wheel line to the kerb, then ease into the bank.
                let shoulder = d - half - (0.75 - 0.12);
                if shoulder >= 1.65 {
                    continue;
                }
                let w = 1. - shoulder.max(0.) / 1.65;
                inside = inside.max(half - d);
                let influence = w * w * (3. - 2. * w) * (start + u * (end - start)) * 0.01;
                let factor = influence * (-0.4 * distance2 - beyond).exp();
                let lateral = (dy * ex - dx * ey) / length2.sqrt();
                // Extrapolate height along the plane. Clamp only bank and weight.
                sum += factor * ((az + along * (bz - az)) * 0.01 - reference
                    + lateral * (ac + u * (bc - ac)) * 0.001);
                total += factor;
                peak = peak.max(influence);
                continue;
            }
            let score = (distance2 + 16. * beyond) / (half * half);
            if score >= closest || distance2 >= (half + 3.).powi(2) {
                continue;
            }
            closest = score;
            let lateral = (dy * ex - dx * ey) / length2.sqrt();
            height =
                (az + u * (bz - az)) * 0.01 - reference + lateral * (ac + u * (bc - ac)) * 0.001;
            let w = (half + 3. - distance2.sqrt()) / 3.;
            let w = if w.is_nan() { f64::NAN } else { w.min(1.) };
            weight = w * w * (3. - 2. * w);
        }
        if weight == 1. {
            return Ok(height);
        }
        let original = base()?;
        let share = (0.5 + (inside + guard + 0.25) / 2.5).clamp(0., 1.);
        let original = if total != 0. && !total.is_nan() {
            original + share * peak * (sum / total - original)
        } else {
            original
        };
        if weight != 0. && !weight.is_nan() {
            Ok(original + (height - original) * weight)
        } else {
            Ok(original)
        }
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self
                .bins
                .values()
                .map(|v| v.capacity() * std::mem::size_of::<usize>() + 1024)
                .sum::<usize>()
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
        use crate::canvas_lines::{self, Limits};
        let limits = Limits::default();
        ensure!(
            bounds.iter().all(|x| x.is_finite()) && bounds[2] > bounds[0] && bounds[3] > bounds[1],
            "invalid structure mask bounds"
        );
        let width = ((bounds[2] - bounds[0]) * 2.).ceil() as usize;
        let height = ((bounds[3] - bounds[1]) * 2.).ceil() as usize;
        ensure!(
            width <= limits.dimension
                && height <= limits.dimension
                && width.checked_mul(height).is_some_and(|n| n <= limits.cells),
            "structure mask exceeds cell/dimension budget"
        );
        ensure!(
            polys.len() <= limits.polygons,
            "structure mask exceeds polygon budget"
        );
        let mut contours = 0usize;
        let mut vertices = 0usize;
        // Validate/count before making any device-coordinate copies. This memory
        // is separate from the raster's six bounded output/scratch buffers.
        for polygon in polys {
            contours = contours
                .checked_add(polygon.len())
                .ok_or_else(|| anyhow::anyhow!("structure mask contour count overflow"))?;
            ensure!(
                contours <= limits.contours,
                "structure mask exceeds contour budget"
            );
            for ring in polygon {
                vertices = vertices
                    .checked_add(ring.len())
                    .ok_or_else(|| anyhow::anyhow!("structure mask vertex count overflow"))?;
                ensure!(
                    vertices <= limits.vertices
                        && vertices
                            .checked_mul(3)
                            .and_then(|n| n.checked_add(2))
                            .is_some_and(|n| n <= limits.edges),
                    "structure mask exceeds vertex/edge budget"
                );
                for p in ring {
                    ensure!(
                        p.iter().all(|v| v.is_finite() && v.abs() <= 10_000_000.),
                        "invalid structure mask polygon"
                    );
                    let device = [
                        ((p[0] - bounds[0]) * 2.) as f32,
                        ((bounds[3] - p[1]) * 2.) as f32,
                    ];
                    ensure!(
                        device
                            .iter()
                            .all(|v| v.is_finite() && v.abs() <= limits.coordinate),
                        "structure mask exceeds device coordinate budget"
                    );
                }
            }
        }
        // Source Geo transform stays Double until Canvas stores a SkScalar.
        // Rings share even-odd fill; each polygon is a separate white fill.
        let device: Vec<canvas_lines::Polygon> = polys
            .iter()
            .map(|polygon| {
                polygon
                    .iter()
                    .map(|ring| {
                        ring.iter()
                            .map(|p| {
                                [
                                    ((p[0] - bounds[0]) * 2.) as f32,
                                    ((bounds[3] - p[1]) * 2.) as f32,
                                ]
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect();
        let mask = canvas_lines::rasterize(width, height, &device, limits)?;
        Ok(Self {
            cells: mask.cells,
            width,
            height,
            bounds,
        })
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
