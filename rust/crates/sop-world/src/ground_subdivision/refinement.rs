//! Source finish/cutAtSteps refinement before arrangement cuts and final draping.
use super::{
    BendSettings, BendSource, Budget, Entry, Error, Geometry, Limits, Midpoints, Prepared,
    bending::Bender, prepare_state,
};
use crate::road_height::Side;
use std::mem::size_of;

/// Ready source coverage bytes, in north-to-south row order. Preparation does not
/// rasterize polygons or infer whether an unavailable raster is absent.
#[derive(Clone, Copy)]
pub struct Raster<'a> {
    pub box_: [f64; 4],
    pub width: usize,
    pub height: usize,
    pub cells: &'a [u8],
}
#[derive(Clone, Copy)]
pub struct RefinementSettings<'a> {
    pub bend: BendSettings<'a>,
    pub afloat: bool,
    pub raster: Option<Raster<'a>>,
}
pub trait RefinementSource: BendSource {
    /// Only the final drape of a surface interrupted by an at-grade track.
    fn crosses_track_edge(&self, _a: [f64; 2], _b: [f64; 2]) -> bool { false }
    /// Fitted terminal, abutment and steep-cell class at the edge midpoint.
    fn terrain_detail(&self, _x: f64, _y: f64) -> Option<(bool, bool, u8)> {
        None
    }
    /// Unlike bender, raster refinement forwards an omitted side when sideOf is
    /// absent. Certified NaN/Infinity remain numeric and are cached like JS ??=.
    fn height(&mut self, x: f64, y: f64, side: Option<Side>) -> Result<f64, Self::Error>;
}
#[derive(Clone, Copy, Default)]
struct Sample {
    side: Option<u8>,
    height: Option<f64>,
}
struct Refinement<'a, P> {
    bend: Bender<'a, P>,
    settings: RefinementSettings<'a>,
    step_sides: Vec<Option<u8>>,
    raster_samples: Vec<Sample>,
    decisions: Midpoints,
    sums: Vec<u32>,
}
impl<P: RefinementSource> Refinement<'_, P> {
    fn init(&mut self, b: &mut Budget) -> Result<(), Error<P::Error>> {
        if let Some(r) = self.settings.raster {
            let stride = r.width + 1;
            let n = stride * (r.height + 1);
            b.reserve(&mut self.sums, n, 4_198_401)?;
            b.take(n)?;
            self.sums.resize(n, 0);
            for y in 0..r.height {
                let mut row = 0;
                for x in 0..r.width {
                    b.take(1)?;
                    row += u32::from(r.cells[y * r.width + x] != 0);
                    self.sums[(y + 1) * stride + x + 1] = self.sums[y * stride + x + 1] + row;
                }
            }
        }
        Ok(())
    }
    fn side(
        &mut self,
        p: &[[f64; 3]],
        i: usize,
        step: bool,
        b: &mut Budget,
    ) -> Result<u8, Error<P::Error>> {
        if step {
            if i >= self.step_sides.len() {
                b.reserve(&mut self.step_sides, i + 1, b.limits.vertices)?;
                b.take(i + 1 - self.step_sides.len())?;
                self.step_sides.resize(i + 1, None);
            }
            if let Some(v) = self.step_sides[i] {
                return Ok(v);
            }
        } else {
            self.sample_capacity(i, b)?;
            if let Some(v) = self.raster_samples[i].side {
                return Ok(v);
            }
        }
        b.take(1)?;
        let v = self
            .bend
            .source
            .side(p[i][0], -p[i][2])
            .map_err(Error::Refine)?;
        if step {
            self.step_sides[i] = Some(v);
        } else {
            self.raster_samples[i].side = Some(v);
        }
        Ok(v)
    }
    fn sample_capacity(&mut self, i: usize, b: &mut Budget) -> Result<(), Error<P::Error>> {
        if i >= self.raster_samples.len() {
            b.reserve(&mut self.raster_samples, i + 1, b.limits.vertices)?;
            b.take(i + 1 - self.raster_samples.len())?;
            self.raster_samples.resize(i + 1, Sample::default());
        }
        Ok(())
    }
    fn height(
        &mut self,
        p: &[[f64; 3]],
        i: usize,
        side: Option<Side>,
        b: &mut Budget,
    ) -> Result<f64, Error<P::Error>> {
        self.sample_capacity(i, b)?;
        if let Some(v) = self.raster_samples[i].height {
            return Ok(v);
        }
        b.take(1)?;
        let v = self
            .bend
            .source
            .height(p[i][0], -p[i][2], side)
            .map_err(Error::Refine)?;
        self.raster_samples[i].height = Some(v);
        Ok(v)
    }
    fn covered(&self, p: &[[f64; 3]], a: usize, z: usize) -> bool {
        let r = self.settings.raster.expect("raster path");
        let [west, north, _, _] = r.box_;
        let (ax, ay, bx, by) = (p[a][0], -p[a][2], p[z][0], -p[z][2]);
        let lo = (((ax.min(bx) - west) * 2.).floor() - 1.).max(0.);
        let hi = (((ax.max(bx) - west) * 2.).ceil() + 1.).min(r.width as f64 - 1.);
        let top = (((north - ay.max(by)) * 2.).floor() - 1.).max(0.);
        let bottom = (((north - ay.min(by)) * 2.).ceil() + 1.).min(r.height as f64 - 1.);
        if lo > hi || top > bottom {
            return false;
        }
        let stride = r.width + 1;
        let (first, last, lo, hi) = (
            top as usize * stride,
            (bottom as usize + 1) * stride,
            lo as usize,
            hi as usize,
        );
        self.sums[last + hi + 1] + self.sums[first + lo]
            > self.sums[first + hi + 1] + self.sums[last + lo]
    }
    fn raster(
        &mut self,
        p: &[[f64; 3]],
        a: usize,
        z: usize,
        d2: f64,
        b: &mut Budget,
    ) -> Result<bool, Error<P::Error>> {
        if self.settings.raster.is_none() || d2 <= 2.25 {
            return Ok(false);
        }
        let key = a.min(z) as u64 * 4_194_304 + a.max(z) as u64;
        if !self.decisions.entries.is_empty() {
            let at = self.decisions.slot(key, b)?;
            if self.decisions.entries[at].key == key {
                return Ok(self.decisions.entries[at].vertex != 0);
            }
        }
        b.take(1)?;
        let mut split = false;
        if self.covered(p, a, z) {
            let side = if self.settings.bend.has_sides {
                Some(Side::Label(self.side(p, a, false, b)?))
            } else {
                None
            };
            let same = !self.settings.bend.has_sides
                || side == Some(Side::Label(self.side(p, z, false, b)?));
            if same {
                let ha = self.height(p, a, side, b)?;
                let hz = self.height(p, z, side, b)?;
                let (ax, ay, bx, by) = (p[a][0], -p[a][2], p[z][0], -p[z][2]);
                for t in [0.25, 0.5, 0.75] {
                    b.take(1)?;
                    let (x, y) = (ax + (bx - ax) * t, ay + (by - ay) * t);
                    let here = if self.settings.bend.has_sides {
                        b.take(1)?;
                        Some(Side::Label(
                            self.bend.source.side(x, y).map_err(Error::Refine)?,
                        ))
                    } else {
                        None
                    };
                    if side != here {
                        continue;
                    }
                    b.take(1)?;
                    let h = self.bend.source.height(x, y, side).map_err(Error::Refine)?;
                    if (h - (ha + (hz - ha) * t)).abs() > 0.08 {
                        split = true;
                        break;
                    }
                }
            }
        }
        if self.decisions.len * 2 >= self.decisions.entries.len() {
            // Keyed by edge, and a mesh has about three times as many edges as points.
            self.decisions.grow(b.limits.indices, b)?;
        }
        let at = self.decisions.slot(key, b)?;
        self.decisions.entries[at] = Entry {
            key,
            vertex: usize::from(split),
        };
        self.decisions.len += 1;
        Ok(split)
    }
    fn road(
        &mut self,
        p: &[[f64; 3]],
        a: usize,
        z: usize,
        d2: f64,
        b: &mut Budget,
    ) -> Result<bool, Error<P::Error>> {
        if self.settings.afloat {
            return Ok(false);
        }
        Ok(self.bend.road(p, a, z, d2, b)? || self.raster(p, a, z, d2, b)?)
    }
    fn refine(
        &mut self,
        p: &[[f64; 3]],
        a: usize,
        z: usize,
        d2: f64,
        b: &mut Budget,
    ) -> Result<bool, Error<P::Error>> {
        if self.settings.bend.has_sides
            && !self.settings.afloat
            && d2 > 4.
            && self.side(p, a, true, b)? != self.side(p, z, true, b)?
        {
            return Ok(true);
        }
        if d2 > 0.25 && !self.settings.afloat && self.bend.source.crosses_track_edge(
            [p[a][0], -p[a][2]], [p[z][0], -p[z][2]]) {
            return Ok(true);
        }
        use super::bending::Probe;
        let fine = self.settings.bend.fine;
        let detail = if self.settings.afloat {
            None
        } else {
            self.bend
                .source
                .terrain_detail((p[a][0] + p[z][0]) / 2., -(p[a][2] + p[z][2]) / 2.)
        };
        if let Some((point, join, steep)) = detail {
            if point && d2 > 0.25 {
                return Ok(true);
            }
            if steep >= 2 && d2 <= fine * fine && d2 > 0.25 {
                return self.bend.probe(p, a, z, b, Probe::Bank(0.04));
            }
            if d2 > fine * fine || self.road(p, a, z, d2, b)? {
                return self.bend.bent(p, a, z, b);
            }
            if d2 > 0.25
                && self.bend.road(p, a, z, f64::INFINITY, b)?
                && self.bend.probe(p, a, z, b, Probe::Shoulder)?
            {
                return Ok(true);
            }
            let threshold = if fine > 2. { 1. } else { 0.25 };
            if d2 > threshold && (join || steep > 0) {
                return self.bend.probe(
                    p,
                    a,
                    z,
                    b,
                    Probe::Bank(if !join && d2 <= 1. { 0.3 } else { 0.12 }),
                );
            }
            return Ok(false);
        }
        if self.settings.bend.flat > self.settings.bend.fine {
            Ok((d2 > self.settings.bend.fine * self.settings.bend.fine
                || self.road(p, a, z, d2, b)?)
                && self.bend.bent(p, a, z, b)?)
        } else {
            self.road(p, a, z, d2, b)
        }
    }
}
/// All source subdivision predicates in their original short-circuit order.
/// The result still requires exact arrangement cuts, edge conformity and draping;
/// it is not a native ground-layer readiness receipt.
pub fn prepare_refined<P: RefinementSource>(
    g: Geometry,
    settings: RefinementSettings<'_>,
    source: &mut P,
    limits: Limits,
) -> Result<Prepared, Error<P::Error>> {
    prepare_refined_mode(g, settings, source, limits, false)
}
/// Render-only adapter over the same Source kernel. Memoizes only all-false
/// faces whose endpoint/provider caches are immutable; cut/conform are separate
/// and must still process every face. Default/physical callers keep their path.
#[doc(hidden)]
pub fn prepare_refined_render<P: RefinementSource>(
    g: Geometry,
    settings: RefinementSettings<'_>,
    source: &mut P,
    limits: Limits,
) -> Result<Prepared, Error<P::Error>> {
    prepare_refined_mode(g, settings, source, limits, true)
}
fn prepare_refined_mode<P: RefinementSource>(
    g: Geometry,
    settings: RefinementSettings<'_>,
    source: &mut P,
    limits: Limits,
    cache_settled: bool,
) -> Result<Prepared, Error<P::Error>> {
    let s = settings.bend;
    if !s.fine.is_finite()
        || s.fine <= 0.
        || s.fine > 1e6
        || !s.flat.is_finite()
        || s.flat < 0.
        || s.flat > 1e6
    {
        return Err(Error::Invalid);
    }
    let boxes = s.road_boxes.unwrap_or(&[]);
    if boxes.len() > 65_536 {
        return Err(Error::Limit);
    }
    if !boxes
        .iter()
        .all(|v| v.iter().all(|x| x.is_finite() && x.abs() <= 1e6) && v[0] <= v[2] && v[1] <= v[3])
    {
        return Err(Error::Invalid);
    }
    let mut extra_bytes = size_of::<Refinement<'_, P>>() + std::mem::size_of_val(boxes);
    if let Some(r) = settings.raster {
        if r.width > 2048 || r.height > 2048 {
            return Err(Error::Limit);
        }
        if r.width == 0
            || r.height == 0
            || r.width * r.height != r.cells.len()
            || !r.box_.iter().all(|v| v.is_finite() && v.abs() <= 1e6)
        {
            return Err(Error::Invalid);
        }
        extra_bytes += r.cells.len();
    }
    let mut state = Refinement {
        bend: Bender::new(source, s),
        settings,
        step_sides: Vec::new(),
        raster_samples: Vec::new(),
        decisions: Midpoints {
            entries: Vec::new(),
            len: 0,
        },
        sums: Vec::new(),
    };
    prepare_state(
        g,
        if s.flat > s.fine { s.flat } else { s.fine },
        &mut state,
        |s, b| s.init(b),
        Some(
            |s: &mut Refinement<'_, P>, p: &[[f64; 3]], a, z, d2, b: &mut Budget| {
                s.refine(p, a, z, d2, b)
            },
        ),
        limits,
        extra_bytes,
        boxes.len() + 1,
        cache_settled,
        |_| Ok(()),
    )
}

/// ground.ts kerbSamples. Keep the parent segment for the contact witness,
/// even when a bend introduces several new cap and face pairs.
pub(crate) struct KerbSamples {
    pub points: Vec<[f64; 2]>,
    pub parents: Vec<usize>,
    pub work: u64,
}
pub(crate) fn kerb_samples<P: RefinementSource>(
    line: &[[f64; 2]],
    s: BendSettings<'_>,
    source: &mut P,
    limits: Limits,
) -> Result<KerbSamples, Error<P::Error>> {
    if line.len() < 2 || line.len() > limits.vertices {
        return Err(Error::Invalid);
    }
    let mut budget = Budget {
        limits,
        bytes: 0,
        peak: 0,
        work: 0,
        cancel: None,
    };
    let mut state = Refinement {
        bend: Bender::new(source, s),
        settings: RefinementSettings {
            bend: s,
            afloat: false,
            raster: None,
        },
        step_sides: Vec::new(),
        raster_samples: Vec::new(),
        decisions: Midpoints {
            entries: Vec::new(),
            len: 0,
        },
        sums: Vec::new(),
    };
    let mut xyz = Vec::new();
    let mut points = Vec::new();
    let mut parents = Vec::new();
    budget.reserve(&mut xyz, line.len(), limits.vertices)?;
    xyz.extend(line.iter().map(|&[x, y]| [x, 0., -y]));
    budget.reserve(&mut points, line.len(), limits.vertices)?;
    points.push(line[0]);
    let max2 = s.fine.max(s.flat).powi(2);
    for j in 1..line.len() {
        let mut stack = [(0usize, 0usize, 0u8); 13];
        stack[0] = (j - 1, j, 0);
        let mut n = 1;
        while n > 0 {
            budget.take(1)?;
            n -= 1;
            let (a, b, pass) = stack[n];
            let [x, _, z] = xyz[a];
            let [u, _, v] = xyz[b];
            let d2 = (u - x).powi(2) + (v - z).powi(2);
            if pass < 12 && (d2 > max2 || state.refine(&xyz, a, b, d2, &mut budget)?) {
                let mid = xyz.len();
                budget.reserve(&mut xyz, mid + 1, limits.vertices)?;
                xyz.push([(x + u) / 2., 0., (z + v) / 2.]);
                stack[n] = (mid, b, pass + 1);
                stack[n + 1] = (a, mid, pass + 1);
                n += 2;
            } else {
                let next = points.len();
                budget.reserve(&mut points, next + 1, limits.vertices)?;
                budget.reserve(&mut parents, next, limits.vertices)?;
                points.push([u, -v]);
                parents.push(j - 1);
            }
        }
    }
    Ok(KerbSamples {
        points,
        parents,
        work: budget.work,
    })
}
