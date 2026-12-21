//! Exact tinSampler over an immutable constrained mesh. This independently
//! prepares source flat cell lists; legacy mesh/render lookup stays unchanged.
use super::Tin;
use crate::{road_height::Side, source_math::hypot2};
use anyhow::{Result, ensure};
use std::{mem::size_of, sync::Arc};
#[derive(Clone, Copy)]
pub struct SourceLimits {
    pub vertices: usize,
    pub triangles: usize,
    pub segments: usize,
    pub cells: usize,
    pub references: usize,
    pub bytes: usize,
    pub work: u64,
}
impl Default for SourceLimits {
    fn default() -> Self {
        Self {
            vertices: 2_000_000,
            triangles: 4_000_000,
            segments: 2_000_000,
            cells: 1_048_576,
            references: 8_000_000,
            bytes: 128 * 1024 * 1024,
            work: 100_000_000,
        }
    }
}
#[derive(Debug, PartialEq)]
pub enum QueryError<E> {
    Invalid,
    Base(E),
}
struct Lists {
    start: Vec<u32>,
    flat: Vec<u32>,
}
struct Budget {
    limits: SourceLimits,
    bytes: usize,
    work: u64,
    references: usize,
}
impl Budget {
    fn bytes(&mut self, n: usize) -> Result<()> {
        self.bytes = self
            .bytes
            .checked_add(n)
            .filter(|&v| v <= self.limits.bytes)
            .ok_or_else(|| anyhow::anyhow!("source TIN preparation byte budget"))?;
        Ok(())
    }
    fn take(&mut self, n: usize) -> Result<()> {
        self.work = self
            .work
            .checked_add(n as u64)
            .filter(|&v| v <= self.limits.work)
            .ok_or_else(|| anyhow::anyhow!("source TIN preparation work budget"))?;
        Ok(())
    }
    fn zeros(&mut self, n: usize) -> Result<Vec<u32>> {
        self.bytes(
            n.checked_mul(4)
                .ok_or_else(|| anyhow::anyhow!("source TIN buffer overflow"))?,
        )?;
        self.take(n)?;
        let mut out = Vec::new();
        out.try_reserve_exact(n)?;
        out.resize(n, 0);
        Ok(out)
    }
}
pub struct SourceSampler {
    tin: Arc<Tin>,
    reference: f64,
    nc: usize,
    nr: usize,
    triangles: Lists,
    steps: Lists,
    pub work: u64,
}
fn bounds(tin: &Tin, k: usize, steps: bool, nc: usize, nr: usize) -> Option<[usize; 4]> {
    let (x0, y0, x1, y1) = if steps {
        let [a, b, l, r] = tin.file.segs[k];
        if l == r {
            return None;
        }
        let a = tin.file.xy[a as usize];
        let b = tin.file.xy[b as usize];
        (
            (a[0].min(b[0]) - 0.3).max(0.),
            (a[1].min(b[1]) - 0.3).max(0.),
            a[0].max(b[0]) + 0.3,
            a[1].max(b[1]) + 0.3,
        )
    } else {
        let p = tin.triangles[k].map(|v| tin.file.xy[v as usize]);
        (
            p.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
            p.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
            p.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max),
            p.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max),
        )
    };
    Some([
        (x0 / 4.).floor() as usize,
        (y0 / 4.).floor() as usize,
        ((x1 / 4.).floor() as usize).min(nc - 1),
        ((y1 / 4.).floor() as usize).min(nr - 1),
    ])
}
fn lists(
    tin: &Tin,
    steps: bool,
    nc: usize,
    nr: usize,
    cursor: &mut [u32],
    b: &mut Budget,
) -> Result<Lists> {
    let cells = nc * nr;
    let mut start = b.zeros(cells + 1)?;
    let count = if steps {
        tin.file.segs.len()
    } else {
        tin.triangles.len()
    };
    for k in 0..count {
        b.take(1)?;
        if let Some([x0, y0, x1, y1]) = bounds(tin, k, steps, nc, nr) {
            for j in y0..=y1 {
                for i in x0..=x1 {
                    b.take(1)?;
                    b.references = b
                        .references
                        .checked_add(1)
                        .filter(|&v| v <= b.limits.references)
                        .ok_or_else(|| anyhow::anyhow!("source TIN index-reference budget"))?;
                    start[j * nc + i] = start[j * nc + i]
                        .checked_add(1)
                        .ok_or_else(|| anyhow::anyhow!("source TIN cell overflow"))?;
                }
            }
        }
    }
    let mut total = 0u32;
    for c in 0..cells {
        b.take(1)?;
        let n = start[c];
        start[c] = total;
        cursor[c] = total;
        total = total
            .checked_add(n)
            .ok_or_else(|| anyhow::anyhow!("source TIN index overflow"))?;
    }
    start[cells] = total;
    let mut flat = b.zeros(total as usize)?;
    for k in 0..count {
        b.take(1)?;
        if let Some([x0, y0, x1, y1]) = bounds(tin, k, steps, nc, nr) {
            for j in y0..=y1 {
                for i in x0..=x1 {
                    b.take(1)?;
                    let c = j * nc + i;
                    flat[cursor[c] as usize] = k as u32;
                    cursor[c] += 1;
                }
            }
        }
    }
    Ok(Lists { start, flat })
}
impl SourceSampler {
    pub fn reference(&self) -> f64 {
        self.reference
    }
    pub fn bounds(&self) -> [f64; 4] {
        self.tin.file.r#box
    }
    pub fn new(tin: Arc<Tin>, reference: f64, limits: SourceLimits) -> Result<Self> {
        let hard = SourceLimits::default();
        ensure!(
            limits.vertices <= hard.vertices
                && limits.triangles <= hard.triangles
                && limits.segments <= hard.segments
                && limits.cells <= hard.cells
                && limits.references <= hard.references
                && limits.bytes <= hard.bytes
                && limits.work <= hard.work,
            "source TIN limits exceed admitted profile"
        );
        ensure!(
            reference.is_finite() && reference.abs() <= 1e6,
            "source TIN reference bounds"
        );
        let [x0, y0, x1, y1] = tin.file.r#box;
        let w = x1 - x0;
        let h = y1 - y0;
        ensure!(
            tin.file
                .r#box
                .into_iter()
                .all(|v| v.is_finite() && v.abs() <= 1e6)
                && w > 0.
                && h > 0.
                && w <= 4096.
                && h <= 4096.,
            "source TIN box bounds"
        );
        let nc = (w / 4.).ceil() as usize + 1;
        let nr = (h / 4.).ceil() as usize + 1;
        ensure!(
            nc * nr <= limits.cells
                && tin.file.xy.len() <= limits.vertices
                && tin.triangles.len() <= limits.triangles
                && tin.file.segs.len() <= limits.segments,
            "source TIN count budget"
        );
        let mut b = Budget {
            limits,
            bytes: 0,
            work: 0,
            references: 0,
        };
        // Include the actual retained legacy owner, even though its old lookup maps
        // are unused by this source sampler. Map-node allowance is conservative.
        b.bytes(
            tin.retained_bytes()
                + size_of::<Tin>()
                + 32
                + (tin.cells.map_nodes() + tin.step_cells.len()) * 960
                + size_of::<Self>(),
        )?;
        ensure!(
            tin.file.h.len() == tin.file.xy.len() && tin.labels.len() == tin.triangles.len(),
            "source TIN shape"
        );
        for p in &tin.file.xy {
            b.take(1)?;
            ensure!(
                p.iter().all(|v| v.is_finite())
                    && p[0] >= 0.
                    && p[0] <= w
                    && p[1] >= 0.
                    && p[1] <= h,
                "source TIN point outside its grid"
            );
        }
        for heights in &tin.file.h {
            ensure!(!heights.is_empty(), "source TIN missing per-point heights");
            b.take(heights.len())?;
            ensure!(
                heights
                    .iter()
                    .all(|(_, v)| v.is_nan() || (*v as f32 as f64).to_bits() == v.to_bits()),
                "source TIN height is not source Float32 data"
            );
        }
        for t in &tin.triangles {
            b.take(3)?;
            ensure!(
                t.iter().all(|&v| (v as usize) < tin.file.xy.len()),
                "source TIN triangle reference"
            );
        }
        for s in &tin.file.segs {
            b.take(4)?;
            ensure!(
                (s[0] as usize) < tin.file.xy.len()
                    && (s[1] as usize) < tin.file.xy.len()
                    && s[2] <= 255
                    && s[3] <= 255,
                "source TIN step reference"
            );
        }
        let mut cursor = b.zeros(nc * nr)?;
        let triangles = lists(&tin, false, nc, nr, &mut cursor, &mut b)?;
        let steps = lists(&tin, true, nc, nr, &mut cursor, &mut b)?;
        Ok(Self {
            tin,
            reference,
            nc,
            nr,
            triangles,
            steps,
            work: b.work,
        })
    }
    pub fn retained_index_bytes(&self) -> usize {
        size_of::<Self>()
            + (self.triangles.start.capacity()
                + self.triangles.flat.capacity()
                + self.steps.start.capacity()
                + self.steps.flat.capacity())
                * 4
    }
    /// Counts the canonical retained mesh once for this complete sampler owner.
    /// Hosts sharing it elsewhere must deduplicate the same Arc allocation.
    pub fn retained_bytes(&self) -> usize {
        self.retained_index_bytes()
            + self.tin.retained_bytes()
            + size_of::<Tin>()
            + 32
            + (self.tin.cells.map_nodes() + self.tin.step_cells.len()) * 960
    }
    fn cell<'a>(&self, lists: &'a Lists, c: i64) -> &'a [u32] {
        if c < 0 || c as usize >= self.nc * self.nr {
            return &[];
        }
        let c = c as usize;
        &lists.flat[lists.start[c] as usize..lists.start[c + 1] as usize]
    }
    fn find(&self, lx: f64, ly: f64, want: Option<u8>) -> Option<(usize, [f64; 3])> {
        let ci = (lx / 4.).floor() as i64;
        let cj = (ly / 4.).floor() as i64;
        let mut best = None;
        let mut best_d = 0.5;
        let mut visit = |c: i64| {
            for &q in self.cell(&self.triangles, c) {
                let t = q as usize;
                let [a, b, c] = self.tin.triangles[t].map(|v| self.tin.file.xy[v as usize]);
                let det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
                if det.abs() < 1e-12 {
                    continue;
                }
                let l1 = ((b[1] - c[1]) * (lx - c[0]) + (c[0] - b[0]) * (ly - c[1])) / det;
                let l2 = ((c[1] - a[1]) * (lx - c[0]) + (a[0] - c[0]) * (ly - c[1])) / det;
                let l3 = 1. - l1 - l2;
                if want.is_none_or(|w| self.tin.labels[t] == w) {
                    if l1 >= -1e-7 && l2 >= -1e-7 && l3 >= -1e-7 {
                        return Some((t, [l1, l2, l3]));
                    }
                    if want.is_none() {
                        continue;
                    }
                    let positive = |v: f64| if v <= 0. { 0. } else { v };
                    let k1 = positive(l1);
                    let k2 = positive(l2);
                    let k3 = positive(l3);
                    let ks = k1 + k2 + k3;
                    let px = (k1 * a[0] + k2 * b[0] + k3 * c[0]) / ks;
                    let py = (k1 * a[1] + k2 * b[1] + k3 * c[1]) / ks;
                    let dd = hypot2(px - lx, py - ly);
                    if dd < best_d {
                        best_d = dd;
                        best = Some((t, [k1 / ks, k2 / ks, k3 / ks]));
                    }
                }
            }
            None
        };
        if let Some(f) = visit(cj * self.nc as i64 + ci) {
            return Some(f);
        }
        if want.is_some() {
            for dj in -1..=1 {
                for di in -1..=1 {
                    if (di != 0 || dj != 0)
                        && ci + di >= 0
                        && ci + di < self.nc as i64
                        && cj + dj >= 0
                        && cj + dj < self.nr as i64
                        && let Some(f) = visit((cj + dj) * self.nc as i64 + ci + di)
                    {
                        return Some(f);
                    }
                }
            }
        }
        best.or_else(|| {
            if want.is_some() {
                self.find(lx, ly, None)
            } else {
                None
            }
        })
    }
    fn on_step(&self, lx: f64, ly: f64, want: u8) -> f64 {
        let c = (ly / 4.).floor() as i64 * self.nc as i64 + (lx / 4.).floor() as i64;
        let mut best = f64::NAN;
        let mut distance = 0.3;
        for &q in self.cell(&self.steps, c) {
            let [a, b, l, r] = self.tin.file.segs[q as usize];
            if l != u32::from(want) && r != u32::from(want) {
                continue;
            }
            let p = self.tin.file.xy[a as usize];
            let q = self.tin.file.xy[b as usize];
            let dx = q[0] - p[0];
            let dy = q[1] - p[1];
            let len = dx * dx + dy * dy;
            let u = ((lx - p[0]) * dx + (ly - p[1]) * dy) / if len == 0. { 1. } else { len };
            let u = if u <= 0. { 0. } else { u.min(1.) };
            let d = hypot2(p[0] + dx * u - lx, p[1] + dy * u - ly);
            if d < distance {
                distance = d;
                best =
                    self.tin.height(a, want, want) * (1. - u) + self.tin.height(b, want, want) * u;
            }
        }
        best
    }
    pub fn sample<E>(
        &self,
        x: f64,
        y: f64,
        side: Option<Side>,
        mut fallback: impl FnMut(f64, f64, Option<Side>) -> std::result::Result<f64, E>,
    ) -> std::result::Result<f64, QueryError<E>> {
        if ![x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
            return Err(QueryError::Invalid);
        }
        let side = side.unwrap_or(Side::False);
        let [x0, y0, x1, y1] = self.tin.file.r#box;
        let lx = x - x0;
        let ly = y - y0;
        if !(lx >= 0. && lx <= x1 - x0 && ly >= 0. && ly <= y1 - y0) {
            return fallback(x, y, Some(side)).map_err(QueryError::Base);
        }
        let want = match side {
            Side::False => None,
            Side::True => Some(1),
            Side::Label(v) => Some(v),
        };
        if let Some(w) = want {
            let h = self.on_step(lx, ly, w);
            if h.is_finite() {
                return Ok(h - self.reference);
            }
        }
        let Some((t, [l1, l2, l3])) = self.find(lx, ly, want) else {
            return fallback(x, y, Some(side)).map_err(QueryError::Base);
        };
        let own = self.tin.labels[t];
        let s = want.unwrap_or(own);
        let [a, b, c] = self.tin.triangles[t];
        Ok(l1 * self.tin.height(a, s, own)
            + l2 * self.tin.height(b, s, own)
            + l3 * self.tin.height(c, s, own)
            - self.reference)
    }
    pub fn label_at(
        &self,
        x: f64,
        y: f64,
    ) -> std::result::Result<Option<u8>, QueryError<std::convert::Infallible>> {
        if ![x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
            return Err(QueryError::Invalid);
        }
        Ok(self
            .find(x - self.tin.file.r#box[0], y - self.tin.file.r#box[1], None)
            .map(|(t, _)| self.tin.labels[t]))
    }
}
