// Copyright 2006, 2009 The Android Open Source Project.
// Bounded literal quad geometry/SkEdgeClipper, BSD: rust/third_party/skia/LICENSE.
// Private checkpoint. No Draw, Edge or scan activation.
use super::{Error, Point};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) enum Verb {
    #[default]
    Line,
    Quad,
}
pub(super) struct Clipped {
    pub points: [Point; 54],
    pub verbs: [Verb; 18],
    pub point_count: usize,
    pub verb_count: usize,
}
impl Default for Clipped {
    fn default() -> Self {
        Self {
            points: [[0.0; 2]; 54],
            verbs: [Verb::Line; 18],
            point_count: 0,
            verb_count: 0,
        }
    }
}
fn unit_divide(mut numer: f32, mut denom: f32) -> Option<f32> {
    if numer < 0.0 {
        numer = -numer;
        denom = -denom;
    }
    if denom == 0.0 || numer == 0.0 || numer >= denom {
        return None;
    }
    let r = numer / denom;
    if r.is_nan() || r == 0.0 {
        None
    } else {
        Some(r)
    }
}
fn roots(a: f32, b: f32, c: f32) -> ([f32; 2], usize) {
    let mut out = [0.0; 2];
    if a == 0.0 {
        if let Some(r) = unit_divide(-c, b) {
            out[0] = r;
            return (out, 1);
        }
        return (out, 0);
    }
    let dr = f64::from(b) * f64::from(b) - 4.0 * f64::from(a) * f64::from(c);
    if dr < 0.0 {
        return (out, 0);
    }
    let r = dr.sqrt() as f32;
    if !r.is_finite() {
        return (out, 0);
    }
    let q = if b < 0.0 {
        -(b - r) / 2.0
    } else {
        -(b + r) / 2.0
    };
    let mut n = 0;
    if let Some(r) = unit_divide(q, a) {
        out[n] = r;
        n += 1;
    }
    if let Some(r) = unit_divide(c, q) {
        out[n] = r;
        n += 1;
    }
    if n == 2 {
        if out[0] > out[1] {
            out.swap(0, 1);
        } else if out[0] == out[1] {
            n -= 1;
        }
    }
    (out, n)
}
fn chop(src: [Point; 3], t: f32) -> [Point; 5] {
    let mut a = [0.0; 2];
    let mut b = [0.0; 2];
    let mut middle = [0.0; 2];
    for axis in 0..2 {
        a[axis] = src[0][axis] + (src[1][axis] - src[0][axis]) * t;
        b[axis] = src[1][axis] + (src[2][axis] - src[1][axis]) * t;
        middle[axis] = a[axis] + (b[axis] - a[axis]) * t;
    }
    [src[0], a, middle, b, src[2]]
}
pub(super) fn extrema(src: [Point; 3], axis: usize) -> ([Point; 5], usize) {
    let a = src[0][axis];
    let mut b = src[1][axis];
    let c = src[2][axis];
    let ab = a - b;
    let mut bc = b - c;
    if ab < 0.0 {
        bc = -bc;
    }
    if ab == 0.0 || bc < 0.0 {
        if let Some(t) = unit_divide(a - b, a - b - b + c) {
            let mut out = chop(src, t);
            out[1][axis] = out[2][axis];
            out[3][axis] = out[2][axis];
            return (out, 1);
        }
        b = if (a - b).abs() < (b - c).abs() { a } else { c };
    }
    let mut out = [[0.0; 2]; 5];
    out[..3].copy_from_slice(&src);
    out[1][axis] = b;
    (out, 0)
}
fn mono_chop(src: &[Point; 3], axis: usize, target: f32) -> Option<f32> {
    let c0 = src[0][axis];
    let c1 = src[1][axis];
    let c2 = src[2][axis];
    let (r, n) = roots(c0 - c1 - c1 + c2, 2.0 * (c1 - c0), c0 - target);
    if n > 0 { Some(r[0]) } else { None }
}
fn ge(v: f32, min: f32) -> f32 {
    if v < min { min } else { v }
}
fn le(v: f32, max: f32) -> f32 {
    if v > max { max } else { v }
}
fn clip_y(
    pts: &mut [Point; 3],
    bounds: [f32; 4],
    work: &mut impl FnMut(usize) -> Result<(), Error>,
) -> Result<(), Error> {
    if pts[0][1] < bounds[1] {
        work(1)?;
        if let Some(t) = mono_chop(pts, 1, bounds[1]) {
            let mut tmp = chop(*pts, t);
            tmp[2][1] = bounds[1];
            tmp[3][1] = ge(tmp[3][1], bounds[1]);
            pts[0] = tmp[2];
            pts[1] = tmp[3];
        } else {
            for p in pts.iter_mut() {
                p[1] = ge(p[1], bounds[1]);
            }
        }
    }
    if pts[2][1] > bounds[3] {
        work(1)?;
        if let Some(t) = mono_chop(pts, 1, bounds[3]) {
            let mut tmp = chop(*pts, t);
            tmp[1][1] = le(tmp[1][1], bounds[3]);
            tmp[2][1] = bounds[3];
            pts[1] = tmp[1];
            pts[2] = tmp[2];
        } else {
            for p in pts.iter_mut() {
                p[1] = le(p[1], bounds[3]);
            }
        }
    }
    Ok(())
}
impl Clipped {
    fn append(
        &mut self,
        src: &[Point],
        verb: Verb,
        reverse: bool,
        max_verbs: usize,
        work: &mut impl FnMut(usize) -> Result<(), Error>,
    ) -> Result<(), Error> {
        work(src.len() + 1)?;
        if self.verb_count >= 18
            || self.verb_count >= max_verbs
            || self.point_count + src.len() > 54
        {
            return Err(Error::Limit);
        }
        self.verbs[self.verb_count] = verb;
        self.verb_count += 1;
        for i in 0..src.len() {
            self.points[self.point_count + i] = src[if reverse { src.len() - 1 - i } else { i }];
        }
        self.point_count += src.len();
        Ok(())
    }
    fn line(
        &mut self,
        x: f32,
        y0: f32,
        y1: f32,
        reverse: bool,
        max_verbs: usize,
        work: &mut impl FnMut(usize) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.append(&[[x, y0], [x, y1]], Verb::Line, reverse, max_verbs, work)
    }
    fn mono(
        &mut self,
        src: [Point; 3],
        bounds: [f32; 4],
        can_cull: bool,
        max_verbs: usize,
        work: &mut impl FnMut(usize) -> Result<(), Error>,
    ) -> Result<(), Error> {
        work(1)?;
        let mut pts = src;
        let mut reverse = false;
        if src[0][1] > src[2][1] {
            pts.reverse();
            reverse = true;
        }
        if pts[2][1] <= bounds[1] || pts[0][1] >= bounds[3] {
            return Ok(());
        }
        clip_y(&mut pts, bounds, work)?;
        if pts[0][0] > pts[2][0] {
            pts.swap(0, 2);
            reverse = !reverse;
        }
        if pts[2][0] <= bounds[0] {
            return self.line(bounds[0], pts[0][1], pts[2][1], reverse, max_verbs, work);
        }
        if pts[0][0] >= bounds[2] {
            if !can_cull {
                self.line(bounds[2], pts[0][1], pts[2][1], reverse, max_verbs, work)?;
            }
            return Ok(());
        }
        if pts[0][0] < bounds[0] {
            work(1)?;
            if let Some(t) = mono_chop(&pts, 0, bounds[0]) {
                let mut tmp = chop(pts, t);
                self.line(bounds[0], tmp[0][1], tmp[2][1], reverse, max_verbs, work)?;
                tmp[2][0] = bounds[0];
                tmp[3][0] = ge(tmp[3][0], bounds[0]);
                pts[0] = tmp[2];
                pts[1] = tmp[3];
            } else {
                return self.line(bounds[0], pts[0][1], pts[2][1], reverse, max_verbs, work);
            }
        }
        if pts[2][0] > bounds[2] {
            work(1)?;
            if let Some(t) = mono_chop(&pts, 0, bounds[2]) {
                let mut tmp = chop(pts, t);
                tmp[1][0] = le(tmp[1][0], bounds[2]);
                tmp[2][0] = bounds[2];
                self.append(&tmp[..3], Verb::Quad, reverse, max_verbs, work)?;
                self.line(bounds[2], tmp[2][1], tmp[4][1], reverse, max_verbs, work)?;
            } else {
                pts[1][0] = le(pts[1][0], bounds[2]);
                pts[2][0] = le(pts[2][0], bounds[2]);
                self.append(&pts, Verb::Quad, reverse, max_verbs, work)?;
            }
        } else {
            self.append(&pts, Verb::Quad, reverse, max_verbs, work)?;
        }
        Ok(())
    }
}

pub(super) fn quad(
    src: [Point; 3],
    bounds: [f32; 4],
    can_cull: bool,
    out: &mut Clipped,
    max_verbs: usize,
    work: &mut impl FnMut(usize) -> Result<(), Error>,
) -> Result<(), Error> {
    out.point_count = 0;
    out.verb_count = 0;
    work(1)?;
    if src
        .iter()
        .flatten()
        .chain(bounds.iter())
        .any(|v| !v.is_finite())
    {
        return Err(Error::Invalid);
    }
    if src.iter().flatten().any(|v| v.abs() > 16384.0) {
        return Err(Error::Limit);
    }
    if bounds[0] < 0.0
        || bounds[1] < 0.0
        || bounds[2] > 4096.0
        || bounds[3] > 4096.0
        || bounds[0] >= bounds[2]
        || bounds[1] >= bounds[3]
    {
        return Err(Error::Invalid);
    }
    let min_y = src.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
    let max_y = src.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
    if min_y >= bounds[3] || max_y <= bounds[1] {
        return Ok(());
    }
    let (ys, ny) = extrema(src, 1);
    for y in 0..=ny {
        work(1)?;
        let (xs, nx) = extrema([ys[y * 2], ys[y * 2 + 1], ys[y * 2 + 2]], 0);
        for x in 0..=nx {
            out.mono(
                [xs[x * 2], xs[x * 2 + 1], xs[x * 2 + 2]],
                bounds,
                can_cull,
                max_verbs,
                work,
            )?;
        }
    }
    Ok(())
}
