// Copyright 2006 The Android Open Source Project.
// Literal bounded SkGeometry conic conversion, configured as Chrome158's
// SK_SUPPORT_LEGACY_CONIC_CHOP. BSD: rust/third_party/skia/LICENSE.
// Private checkpoint only; no Draw/scan admission yet.
use super::{Error, Point};

pub(super) const MAX_QUADS: usize = 32;
pub(super) const MAX_POINTS: usize = MAX_QUADS * 2 + 1;

#[derive(Clone, Copy, Debug)]
pub(super) struct Conic {
    pub points: [Point; 3],
    pub weight: f32,
}

fn finite(points: &[Point]) -> bool {
    points.iter().flatten().all(|v| v.is_finite())
}

pub(super) fn power(conic: Conic) -> u32 {
    let a = conic.weight - 1.0;
    let k = a / (4.0 * (2.0 + a));
    let x = k * (conic.points[0][0] - 2.0 * conic.points[1][0] + conic.points[2][0]);
    let y = k * (conic.points[0][1] - 2.0 * conic.points[1][1] + conic.points[2][1]);
    let mut error = (x * x + y * y).sqrt();
    let mut pow = 0;
    while pow < 5 {
        if error <= 0.25 {
            break;
        }
        error *= 0.25;
        pow += 1;
    }
    pow
}

pub(super) fn chop(conic: Conic) -> [Conic; 2] {
    let w = conic.weight;
    let scale = 1.0 / (1.0 + w);
    let next_w = (0.5 + w * 0.5).sqrt();
    let mut middle = [0.0; 2];
    let mut first = [0.0; 2];
    let mut last = [0.0; 2];
    for axis in 0..2 {
        let p0 = conic.points[0][axis];
        let p1 = conic.points[1][axis];
        let p2 = conic.points[2][axis];
        let wp1 = w * p1;
        middle[axis] = ((p0 + 2.0 * wp1 + p2) * scale) * 0.5;
        first[axis] = (p0 + wp1) * scale;
        last[axis] = (wp1 + p2) * scale;
    }
    // Preserve the source double fallback. Bounded production inputs must
    // already be finite, but source intermediates are not silently reordered.
    if !finite(&[middle]) {
        let wd = f64::from(w);
        let w2 = wd * 2.0;
        let half = 1.0 / (1.0 + wd) * 0.5;
        for (axis, value) in middle.iter_mut().enumerate() {
            *value = ((f64::from(conic.points[0][axis])
                + w2 * f64::from(conic.points[1][axis])
                + f64::from(conic.points[2][axis]))
                * half) as f32;
        }
    }
    [
        Conic {
            points: [conic.points[0], first, middle],
            weight: next_w,
        },
        Conic {
            points: [middle, last, conic.points[2]],
            weight: next_w,
        },
    ]
}

fn between(a: f32, b: f32, c: f32) -> bool {
    (a - b) * (c - b) <= 0.0
}

fn subdivide(
    conic: Conic,
    out: &mut [Point],
    level: u32,
    work: &mut impl FnMut(usize) -> Result<(), Error>,
) -> Result<(), Error> {
    work(1)?;
    if level == 0 {
        out[..2].copy_from_slice(&conic.points[1..]);
        return Ok(());
    }
    let mut dst = chop(conic);
    let start_y = conic.points[0][1];
    let end_y = conic.points[2][1];
    if between(start_y, conic.points[1][1], end_y) {
        let mid_y = dst[0].points[2][1];
        if !between(start_y, mid_y, end_y) {
            let closer_y = if (mid_y - start_y).abs() < (mid_y - end_y).abs() {
                start_y
            } else {
                end_y
            };
            dst[0].points[2][1] = closer_y;
            dst[1].points[0][1] = closer_y;
        }
        if !between(start_y, dst[0].points[1][1], dst[0].points[2][1]) {
            dst[0].points[1][1] = start_y;
        }
        if !between(dst[1].points[0][1], dst[1].points[1][1], end_y) {
            dst[1].points[1][1] = end_y;
        }
    }
    let half = 1 << level;
    let (left, right) = out.split_at_mut(half);
    subdivide(dst[0], left, level - 1, work)?;
    subdivide(dst[1], right, level - 1, work)
}

fn equal_within_source_tolerance(a: Point, b: Point) -> bool {
    // The two-argument SkPointPriv overload is !CanNormalize, not the separate
    // three-argument nearly-zero tolerance overload.
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    !(dx.is_finite() && dy.is_finite() && (dx != 0.0 || dy != 0.0))
}

/// Fixed stack storage, positive finite conics and source tolerance 0.25 only.
/// Caller owns input coordinates/admission and charges all shared work here.
pub(super) fn quads(
    conic: Conic,
    out: &mut [Point; MAX_POINTS],
    quad_limit: usize,
    work: &mut impl FnMut(usize) -> Result<(), Error>,
) -> Result<usize, Error> {
    work(6)?; // admission + the bounded five-iteration source power selection
    if !finite(&conic.points) || !conic.weight.is_finite() || conic.weight <= 0.0 {
        return Err(Error::Invalid);
    }
    let pow = power(conic);
    let mut count = 1 << pow;
    out[0] = conic.points[0];
    let mut pair_lines = false;
    if pow == 5 {
        work(1)?;
        let dst = chop(conic);
        if equal_within_source_tolerance(dst[0].points[1], dst[0].points[2])
            && equal_within_source_tolerance(dst[1].points[0], dst[1].points[1])
        {
            out[1] = dst[0].points[1];
            out[2] = out[1];
            out[3] = out[1];
            out[4] = dst[1].points[2];
            count = 2;
            pair_lines = true;
        }
    }
    if count > quad_limit {
        return Err(Error::Limit);
    }
    if !pair_lines {
        subdivide(conic, &mut out[1..count * 2 + 1], pow, work)?;
    }
    work(count * 2 + 1)?;
    if !finite(&out[..count * 2 + 1]) {
        for p in &mut out[1..count * 2] {
            *p = conic.points[1];
        }
    }
    Ok(count)
}
