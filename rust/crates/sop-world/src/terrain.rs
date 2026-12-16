//! Reference terrain.ts default sampler: labelled corners, flat terraces and
//! surveyed step lines. The experimental side-plane mode is not enabled.
use crate::{
    HeightGrid,
    bounded::{Polygon, in_polygon},
    source_math::hypot2,
};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::collections::BTreeMap;
mod source_sampler;
pub use source_sampler::{QueryError, SourceSampler};

#[derive(Debug, Deserialize)]
pub struct Terrace {
    pub label: u8,
    pub polys: Vec<Polygon>,
    pub h: Option<f64>,
}
#[derive(Debug, Deserialize)]
pub struct StepLine {
    pub l: u8,
    pub r: u8,
    pub pts: Vec<(f64, f64, Option<f64>, Option<f64>)>,
}
#[derive(Clone, Copy)]
struct Segment {
    line: usize,
    a: [f64; 2],
    b: [f64; 2],
    heights: [f64; 4],
    labels: [u8; 2],
}
#[derive(Clone, Copy)]
struct Nearest {
    distance: f64,
    height: f64,
    facing: f64,
    opposite: f64,
    other: u8,
}
pub struct Sampler {
    has_labels: bool,
    order: Vec<usize>,
    flats: BTreeMap<u8, f64>,
    segments: Vec<Segment>,
    cells: BTreeMap<i64, Vec<usize>>,
    reach: f64,
    checked: bool,
}
fn smooth(x: f64) -> f64 {
    x * x * (3. - 2. * x)
}
impl Sampler {
    pub fn new(
        grid: &HeightGrid,
        terraces: &[Terrace],
        lines: &[StepLine],
        reference: f64,
        unit: f64,
    ) -> Result<Self> {
        ensure!(
            grid.n >= 2
                && grid.n <= 1024
                && grid.step.is_finite()
                && grid.step > 0.
                && grid.step <= 1e6
                && grid.heights.len() == grid.n * grid.n
                && grid
                    .labels
                    .as_ref()
                    .is_none_or(|l| l.len() == grid.heights.len()),
            "invalid sampler lattice"
        );
        ensure!(
            reference.is_finite()
                && reference.abs() <= 1e6
                && unit.is_finite()
                && unit > 0.
                && unit <= 1e6,
            "invalid sampler height units"
        );
        ensure!(
            terraces.len() <= 4096 && lines.len() <= 65_536,
            "terrain record budget"
        );
        let mut admission = std::mem::size_of::<Self>()
            + std::mem::size_of::<HeightGrid>()
            + grid.heights.capacity() * 8
            + grid.labels.as_ref().map_or(0, Vec::capacity)
            + std::mem::size_of_val(terraces)
            + std::mem::size_of_val(lines)
            + terraces.len() * 1048;
        let (mut polygons, mut contours, mut vertices, mut segments_count) =
            (0usize, 0usize, 0usize, 0usize);
        let add = |n: &mut usize, v: usize| -> Result<()> {
            *n = n
                .checked_add(v)
                .filter(|&n| n <= 128 * 1024 * 1024)
                .ok_or_else(|| anyhow::anyhow!("terrain preparation byte budget"))?;
            Ok(())
        };
        add(&mut admission, 0)?;
        for t in terraces {
            polygons += t.polys.len();
            add(
                &mut admission,
                t.polys.capacity() * std::mem::size_of::<Polygon>(),
            )?;
            for p in &t.polys {
                contours += p.len();
                add(
                    &mut admission,
                    p.capacity() * std::mem::size_of::<Vec<[f64; 2]>>(),
                )?;
                for r in p {
                    vertices += r.len();
                    add(&mut admission, r.capacity() * 16)?;
                }
            }
        }
        for l in lines {
            vertices += l.pts.len();
            segments_count += l.pts.len().saturating_sub(1);
            add(
                &mut admission,
                l.pts.capacity() * std::mem::size_of::<(f64, f64, Option<f64>, Option<f64>)>(),
            )?;
        }
        ensure!(
            polygons <= 4096
                && contours <= 16_384
                && vertices <= 131_072
                && segments_count <= 131_072,
            "terrain geometry budget"
        );
        add(
            &mut admission,
            segments_count * 3 * std::mem::size_of::<Segment>(),
        )?;
        let mut order = Vec::new();
        order.try_reserve_exact(terraces.len())?;
        let mut flats = BTreeMap::new();
        for (i, t) in terraces.iter().enumerate() {
            ensure!(
                t.h.is_none_or(|h| h.is_finite()),
                "nonfinite flat terrace height"
            );
            ensure!(
                t.polys
                    .iter()
                    .all(|p| p.first().is_some_and(|r| r.len() >= 3)
                        && p.iter().flatten().flatten().all(|v| v.is_finite())),
                "invalid terrace polygon"
            );
            if t.label != 1 {
                order.push(i);
            }
            if let Some(h) = t.h {
                flats.insert(t.label, h - reference);
            }
        }
        order.sort_by_key(|&i| terraces[i].h.is_none());
        let reach = (grid.step * 1.5).max(3.);
        let mut segments = Vec::new();
        let mut cells = BTreeMap::<_, Vec<_>>::new();
        let mut entries = 0usize;
        for (line, ln) in lines.iter().enumerate() {
            for pair in ln.pts.windows(2) {
                let (a, b) = (&pair[0], &pair[1]);
                ensure!(
                    [a.0, a.1, b.0, b.1]
                        .iter()
                        .all(|v| v.is_finite() && v.abs() <= 10_000_000.),
                    "invalid step-line coordinate"
                );
                ensure!(
                    [a.2, a.3, b.2, b.3]
                        .iter()
                        .all(|h| h.is_none_or(|v| v.is_finite())),
                    "invalid step-line height"
                );
                let lo = [
                    ((a.0.min(b.0) - reach) / reach).floor() as i64,
                    ((a.1.min(b.1) - reach) / reach).floor() as i64,
                ];
                let hi = [
                    ((a.0.max(b.0) + reach) / reach).floor() as i64,
                    ((a.1.max(b.1) + reach) / reach).floor() as i64,
                ];
                let count = (hi[0] - lo[0] + 1)
                    .checked_mul(hi[1] - lo[1] + 1)
                    .unwrap_or(i64::MAX);
                ensure!(
                    count <= 4096 && entries.saturating_add(count as usize) <= 1_000_000,
                    "step-line index exceeds cell budget"
                );
                entries += count as usize;
                let id = segments.len();
                segments.push(Segment {
                    line,
                    a: [a.0, a.1],
                    b: [b.0, b.1],
                    heights: [a.2, b.2, a.3, b.3].map(|h| h.map_or(f64::NAN, |h| h - reference)),
                    labels: [ln.l, ln.r],
                });
                for x in lo[0]..=hi[0] {
                    for y in lo[1]..=hi[1] {
                        let key = x * 65536 + y;
                        add(
                            &mut admission,
                            if cells.contains_key(&key) { 24 } else { 1048 },
                        )?;
                        cells.entry(key).or_default().push(id);
                    }
                }
            }
        }
        Ok(Self {
            has_labels: grid.labels.is_some(),
            order,
            flats,
            segments,
            cells,
            reach,
            checked: unit >= 0.1,
        })
    }
    pub(crate) fn side(&self, terraces: &[Terrace], x: f64, y: f64, side: Option<u8>) -> u8 {
        side.unwrap_or_else(|| {
            self.order
                .iter()
                .find_map(|&i| {
                    terraces[i]
                        .polys
                        .iter()
                        .any(|p| in_polygon(p, x, y))
                        .then_some(terraces[i].label)
                })
                .unwrap_or(0)
        })
    }
    fn coordinates(
        grid: &HeightGrid,
        corner: [f64; 2],
        x: f64,
        y: f64,
    ) -> (usize, usize, f64, f64, f64, f64) {
        let u = ((x - corner[0]) / grid.step).clamp(0., grid.n as f64 - 1.001);
        let v = ((y - corner[1]) / grid.step).clamp(0., grid.n as f64 - 1.001);
        let (i, j) = (u.floor() as usize, v.floor() as usize);
        (i, j, u - i as f64, v - j as f64, u, v)
    }
    fn lattice(
        &self,
        grid: &HeightGrid,
        corner: [f64; 2],
        x: f64,
        y: f64,
        want: u8,
        explicit: bool,
    ) -> f64 {
        if let Some(h) = self.flats.get(&want) {
            return *h;
        }
        let (i, j, fu, fv, u, v) = Self::coordinates(grid, corner, x, y);
        let o = j * grid.n + i;
        let hs = [o, o + 1, o + grid.n, o + grid.n + 1].map(|k| grid.heights[k] as f32 as f64);
        let weights = [
            (1. - fu) * (1. - fv),
            fu * (1. - fv),
            (1. - fu) * fv,
            fu * fv,
        ];
        if self.has_labels {
            let labels = grid.labels.as_ref().unwrap();
            let ls = [o, o + 1, o + grid.n, o + grid.n + 1].map(|k| labels[k]);
            let mixed = ls.iter().any(|&l| l != ls[0]);
            if mixed || (explicit && ls[0] != want) {
                let mut on = ls.map(|l| if l == want { 1. } else { 0. });
                if on.iter().sum::<f64>() == 0. {
                    let (mut sum, mut total) = (0., 0.);
                    for q in j.saturating_sub(1)..=(j + 2).min(grid.n - 1) {
                        for p in i.saturating_sub(1)..=(i + 2).min(grid.n - 1) {
                            if labels[q * grid.n + p] != want {
                                continue;
                            }
                            let w = 1. / ((p as f64 - u).powi(2) + (q as f64 - v).powi(2) + 0.01);
                            sum += (grid.heights[q * grid.n + p] as f32 as f64) * w;
                            total += w;
                        }
                    }
                    if total > 0. {
                        return sum / total;
                    }
                    if want != 1 {
                        on = ls.map(|l| if l != 1 { 1. } else { 0. });
                    }
                }
                let count = on.iter().sum::<f64>();
                if count > 0. && mixed {
                    let weight = (0..4).map(|k| on[k] * weights[k]).sum::<f64>();
                    return if weight > 1e-4 {
                        (0..4).map(|k| hs[k] * on[k] * weights[k]).sum::<f64>() / weight
                    } else {
                        (0..4).map(|k| hs[k] * on[k]).sum::<f64>() / count
                    };
                }
            }
        }
        // Keep the source's arithmetic grouping for repeatable rounding.
        (hs[0] * (1. - fu) + hs[1] * fu) * (1. - fv) + (hs[2] * (1. - fu) + hs[3] * fu) * fv
    }
    fn nearest(&self, s: Segment, x: f64, y: f64, want: u8) -> Option<Nearest> {
        if !s.labels.contains(&want) {
            return None;
        }
        let (dx, dy) = (s.b[0] - s.a[0], s.b[1] - s.a[1]);
        let len2 = dx * dx + dy * dy;
        let t = ((x - s.a[0]) * dx + (y - s.a[1]) * dy) / if len2 == 0. { 1. } else { len2 };
        let t = if t <= 0. { 0. } else { t.min(1.) };
        let (ex, ey) = (x - s.a[0] - dx * t, y - s.a[1] - dy * t);
        let d = hypot2(ex, ey);
        if d >= self.reach {
            return None;
        }
        let side = usize::from(s.labels[0] != want);
        let c = if d > 1e-6 {
            let length = hypot2(dx, dy);
            (if side == 1 { -1. } else { 1. }) * (dx * ey - dy * ex)
                / (if length == 0. { 1. } else { length } * d)
        } else {
            1.
        };
        let on = (1. - d / 0.3).max(0.);
        let g = ((c + (1. - c) * on + 0.3) / 0.6).clamp(0., 1.);
        let facing = smooth(g);
        let h = s.heights[side * 2] * (1. - t) + s.heights[side * 2 + 1] * t;
        if facing == 0. || h.is_nan() {
            return None;
        }
        Some(Nearest {
            distance: d,
            height: h,
            facing,
            opposite: s.heights[(1 - side) * 2] * (1. - t) + s.heights[(1 - side) * 2 + 1] * t,
            other: s.labels[1 - side],
        })
    }
    fn contribution(
        &self,
        b: Nearest,
        ground: f64,
        loose: f64,
        other: impl Fn(u8) -> f64,
    ) -> (f64, f64) {
        let f = b.distance / self.reach;
        let hold = 1. - smooth(b.distance.min(1.));
        let mut agree = 1.;
        if self.checked {
            let off = (2. * b.distance / 0.3 - 1.).clamp(0., 1.);
            let tol = 1.5 * (1. + (1. - off) / 3.);
            let a = ((b.height - ground).abs() / tol - 1.).clamp(0., 1.);
            if a > 0. {
                let go = other(b.other);
                let step = b.height - if b.opposite.is_nan() { go } else { b.opposite };
                let b = if step.abs() >= 1. {
                    ((ground - go) / step - 0.2) / 0.3
                } else {
                    0.
                }
                .clamp(0., 1.);
                agree = (1. - smooth(a)).max(if b.is_nan() { 0. } else { smooth(b) });
            }
        }
        let w = (1. - smooth(f)) * b.facing * hold.max(loose) * agree;
        (w * b.height, w)
    }
    /// `side=None` is automatic dry/terrace ground; Some(1) explicitly reads water.
    pub fn sample(
        &self,
        grid: &HeightGrid,
        terraces: &[Terrace],
        corner: [f64; 2],
        x: f64,
        y: f64,
        side: Option<u8>,
    ) -> f64 {
        if !x.is_finite() || !y.is_finite() {
            return f64::NAN;
        }
        let want = self.side(terraces, x, y, side);
        let ground = self.lattice(grid, corner, x, y, want, side.is_some());
        if !self.has_labels || self.flats.contains_key(&want) {
            return ground;
        }
        let Some(key) = ((x / self.reach).floor() as i64)
            .checked_mul(65536)
            .and_then(|i| i.checked_add((y / self.reach).floor() as i64))
        else {
            return ground;
        };
        let Some(pieces) = self.cells.get(&key) else {
            return ground;
        };
        let (i, j, fu, fv, _, _) = Self::coordinates(grid, corner, x, y);
        let o = j * grid.n + i;
        let labels = grid.labels.as_ref().unwrap();
        let ls = [o, o + 1, o + grid.n, o + grid.n + 1];
        let ws = [
            (1. - fu) * (1. - fv),
            fu * (1. - fv),
            (1. - fu) * fv,
            fu * fv,
        ];
        let loose = 1.
            - (0..4)
                .filter(|&k| labels[ls[k]] == want)
                .map(|k| ws[k])
                .sum::<f64>();
        let (mut sum, mut weight) = (0., 0.);
        let mut line = None;
        let mut best: Option<Nearest> = None;
        let contribution = |b| {
            self.contribution(b, ground, loose, |label| {
                if label == want {
                    ground
                } else {
                    self.lattice(grid, corner, x, y, label, true)
                }
            })
        };
        // Cell lists were appended in source line/segment order. Keep nearest per
        // source line without a mutable shared Map or per-query allocation.
        for &k in pieces {
            let s = self.segments[k];
            if line != Some(s.line) {
                if let Some(b) = best.take() {
                    let (h, w) = contribution(b);
                    sum += h;
                    weight += w;
                }
                line = Some(s.line);
            }
            if let Some(b) = self.nearest(s, x, y, want)
                && best.is_none_or(|old| {
                    b.distance < old.distance - 1e-6
                        || (b.distance < old.distance + 1e-6 && b.facing > old.facing)
                })
            {
                best = Some(b);
            }
        }
        if let Some(b) = best {
            let (h, w) = contribution(b);
            sum += h;
            weight += w;
        }
        if weight == 0. {
            ground
        } else if weight >= 1. {
            sum / weight
        } else {
            sum + (1. - weight) * ground
        }
    }
    pub fn retained_bytes(&self) -> usize {
        self.order.capacity() * std::mem::size_of::<usize>()
            + self.segments.capacity() * std::mem::size_of::<Segment>()
            + self
                .cells
                .values()
                .map(|v| v.capacity() * std::mem::size_of::<usize>() + 1024)
                .sum::<usize>()
            + self.flats.len() * 1024
    }
}
