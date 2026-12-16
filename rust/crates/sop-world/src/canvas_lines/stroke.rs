// Copyright 2006, 2008 The Android Open Source Project.
// Copyright 2015 Google Inc. (SkPathBuilder bounds/move handling).
// Copyright 2025 The Chromium Authors (exact whole-path zero-bounds admission).
// Pinned line-only SkPathStroker, MiterJoiner, Butt/Square cappers and SkPoint.
// BSD license: rust/third_party/skia/LICENSE.
// Chromium admission: rust/third_party/chromium/LICENSE.
use super::{Cap, Draw, Error, Image, Limits, Paint, Point, Polygon, Ring, Rule, Work};
fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn neg(a: Point) -> Point {
    [-a[0], -a[1]]
}
fn scale(a: Point, s: f32) -> Point {
    [a[0] * s, a[1] * s]
}
fn length(v: Point, len: f32) -> Option<Point> {
    // Exact pinned SkPoint::setLength: double sqrt/divide, then each compound
    // multiplication rounds back to float. No f32 normalize approximation.
    let x = v[0] as f64;
    let y = v[1] as f64;
    let factor = len as f64 / (x * x + y * y).sqrt();
    let p = [(x * factor) as f32, (y * factor) as f32];
    (p.iter().all(|x| x.is_finite()) && p != [0., 0.]).then_some(p)
}
fn push(r: &mut Ring, p: Point, work: &mut Work) -> Result<(), Error> {
    work.take(1)?;
    if !p.iter().all(|x| x.is_finite()) {
        return Err(Error::Invalid);
    }
    if r.len() == r.capacity() {
        return Err(Error::Limit);
    }
    r.push(p);
    Ok(())
}
fn replace(r: &mut Ring, p: Point, work: &mut Work) -> Result<(), Error> {
    work.take(1)?;
    *r.last_mut().ok_or(Error::Invalid)? = p;
    Ok(())
}
fn cap(
    outer: &mut Ring,
    pivot: Point,
    normal: Point,
    stop: Point,
    cap: Cap,
    extend: bool,
    work: &mut Work,
) -> Result<(), Error> {
    if cap == Cap::Butt {
        return push(outer, stop, work);
    }
    let parallel = [-normal[1], normal[0]];
    let first = add(add(pivot, normal), parallel);
    let second = add(sub(pivot, normal), parallel);
    if extend {
        replace(outer, first, work)?;
        push(outer, second, work)?;
    } else {
        push(outer, first, work)?;
        push(outer, second, work)?;
        push(outer, stop, work)?;
    }
    Ok(())
}
fn join<'a>(
    mut outer: &'a mut Ring,
    mut inner: &'a mut Ring,
    before: Point,
    pivot: Point,
    after: Point,
    radius: f32,
    work: &mut Work,
) -> Result<(), Error> {
    work.take(1)?;
    let dot = before[0] * after[0] + before[1] * after[1];
    let nearly = 1. / 4096.;
    if dot >= 0. && (1. - dot).abs() <= nearly {
        return Ok(());
    }
    let mut after = after;
    if dot < 0. && (1. + dot).abs() <= nearly {
        after = scale(after, radius);
        push(outer, add(pivot, after), work)?;
    } else {
        let clockwise = before[0] * after[1] > before[1] * after[0];
        let ccw = !clockwise;
        let mut before = before;
        if ccw {
            std::mem::swap(&mut outer, &mut inner);
            before = neg(before);
            after = neg(after);
        }
        let mut blunt = false;
        let mid = if dot == 0. {
            scale(add(before, after), radius)
        } else {
            let sin_half = ((1. + dot) / 2.).sqrt();
            if sin_half < 0.1 {
                blunt = true;
                [0., 0.]
            } else {
                let mut mid = if dot < 0. {
                    [after[1] - before[1], before[0] - after[0]]
                } else {
                    add(before, after)
                };
                if dot < 0. && ccw {
                    mid = neg(mid);
                }
                // Source ignores setLength's bool result, whose failure sets0.
                length(mid, radius / sin_half).unwrap_or([0., 0.])
            }
        };
        if !blunt {
            replace(outer, add(pivot, mid), work)?;
        }
        after = scale(after, radius);
        if blunt {
            push(outer, add(pivot, after), work)?;
        }
    }
    push(inner, pivot, work)?;
    push(inner, sub(pivot, after), work)
}
pub(super) fn point_bound(lines: &[Ring], closed: bool) -> Result<usize, Error> {
    let n = lines
        .iter()
        .try_fold(0usize, |a, r| a.checked_add(r.len()).ok_or(Error::Limit))?;
    n.checked_mul(6)
        .and_then(|v| v.checked_add(lines.len().checked_mul(if closed { 14 } else { 8 })?))
        .ok_or(Error::Limit)
}
pub(super) fn prepare(
    lines: &[Ring],
    width: f32,
    cap_kind: Cap,
    closed: bool,
    limits: Limits,
    work: &mut Work,
) -> Result<Polygon, Error> {
    if !width.is_finite() || width <= 0. {
        return Err(Error::Invalid);
    }
    if width <= 1. || width > if closed { 32. } else { 64. } {
        return Err(Error::Unsupported);
    }
    // Tagged Chromium Canvas2DRecorderContext::DrawPathInternal prunes the
    // whole stroke exactly when all path bounds have zero width AND height.
    // SkPathBuilder replaces consecutive moves and TrimmedBounds ignores the
    // final move; move-only contours therefore do not contribute here. This
    // does not prune individual zero segments in a nondegenerate path.
    let mut points = lines
        .iter()
        .filter(|r| if closed { !r.is_empty() } else { r.len() > 1 })
        .flatten();
    let Some(first) = points.next() else {
        return Ok(Vec::new());
    };
    let mut coincident = true;
    for p in points {
        work.take(1)?;
        if p != first {
            coincident = false;
            break;
        }
    }
    if coincident {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    result
        .try_reserve_exact(
            lines
                .len()
                .checked_mul(if closed { 2 } else { 1 })
                .ok_or(Error::Limit)?,
        )
        .map_err(|_| Error::Allocation)?;
    let last = lines.iter().rposition(|r| !r.is_empty());
    let radius = width / 2.;
    // SkStroke::strokePath detects an explicitly closed single rectangle before
    // constructing the general stroker. For a thin rectangle no inner contour
    // is emitted at all; constructing two overlapping outlines is not equal.
    if closed && let Some(rect) = super::path::rectangle(lines, work)? {
        let line = lines.iter().find(|r| !r.is_empty()).ok_or(Error::Invalid)?;
        let first = line[0];
        let mut before: Option<Point> = None;
        let mut clockwise = true;
        for p in line.iter().skip(1).chain(std::iter::once(&first)) {
            work.take(1)?;
            let delta = sub(*p, first);
            if delta == [0., 0.] {
                continue;
            }
            if let Some(prev) = before {
                let cross = prev[0] * delta[1] - prev[1] * delta[0];
                if cross != 0. {
                    clockwise = cross > 0.;
                    break;
                }
            } else {
                before = Some(delta);
            }
        }
        let mut make_rect = |r: [f32; 4], cw: bool| -> Result<Ring, Error> {
            let mut ring = Vec::new();
            ring.try_reserve_exact(4).map_err(|_| Error::Allocation)?;
            let points = if cw {
                [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]]
            } else {
                [[r[0], r[1]], [r[0], r[3]], [r[2], r[3]], [r[2], r[1]]]
            };
            for point in points {
                push(&mut ring, point, work)?;
            }
            Ok(ring)
        };
        result.push(make_rect(
            [
                rect[0] - radius,
                rect[1] - radius,
                rect[2] + radius,
                rect[3] + radius,
            ],
            clockwise,
        )?);
        if width < (rect[2] - rect[0]).min(rect[3] - rect[1]) {
            result.push(make_rect(
                [
                    rect[0] + radius,
                    rect[1] + radius,
                    rect[2] - radius,
                    rect[3] - radius,
                ],
                !clockwise,
            )?);
        }
        return Ok(result);
    }
    for (ri, line) in lines.iter().enumerate() {
        work.take(1)?;
        let Some(&first) = line.first() else {
            continue;
        };
        let capacity = line
            .len()
            .checked_mul(6)
            .and_then(|n| n.checked_add(if closed { 14 } else { 8 }))
            .ok_or(Error::Limit)?;
        let mut outer = Vec::new();
        outer
            .try_reserve_exact(capacity)
            .map_err(|_| Error::Allocation)?;
        let mut inner = Vec::new();
        inner
            .try_reserve_exact(capacity)
            .map_err(|_| Error::Allocation)?;
        let (
            mut prev,
            mut prev_normal,
            mut prev_unit,
            mut first_normal,
            mut first_outer,
            mut first_unit,
        ) = (first, [0., 0.], [0., 0.], [0., 0.], [0., 0.], [0., 0.]);
        let mut segments = 0;
        let closing = closed && line.last() != Some(&first);
        for (i, &curr) in line
            .iter()
            .skip(1)
            .chain(closing.then_some(&first))
            .enumerate()
            .map(|(i, p)| (i + 1, p))
        {
            work.take(1)?;
            let delta = sub(curr, prev);
            let teeny = delta.iter().all(|v| v.abs() <= 1. / 16384.);
            if teeny {
                if cap_kind == Cap::Butt || segments > 0 {
                    continue;
                }
                let mut future = false;
                for segment in line[i..].windows(2) {
                    work.take(1)?;
                    if segment[0] != segment[1] {
                        future = true;
                        break;
                    }
                }
                if future {
                    continue;
                }
            }
            let unit = length(delta, 1.).map(|u| [u[1], -u[0]]);
            let (unit, normal) = if let Some(unit) = unit {
                (unit, scale(unit, radius))
            } else if cap_kind == Cap::Butt {
                continue;
            } else {
                ([1., 0.], [radius, 0.])
            };
            if segments == 0 {
                first_unit = unit;
                first_normal = normal;
                first_outer = add(prev, normal);
                push(&mut outer, first_outer, work)?;
                push(&mut inner, sub(prev, normal), work)?;
            } else {
                join(&mut outer, &mut inner, prev_unit, prev, unit, radius, work)?;
            }
            push(&mut outer, add(curr, normal), work)?;
            push(&mut inner, sub(curr, normal), work)?;
            prev = curr;
            prev_normal = normal;
            prev_unit = unit;
            segments += 1;
        }
        if segments > 0 {
            if closed {
                join(
                    &mut outer, &mut inner, prev_unit, prev, first_unit, radius, work,
                )?;
                // Source closes outer and emits reversed inner as its OWN ring.
                // No cap connects them; winding leaves the source center hole.
                if outer
                    .iter()
                    .chain(&inner)
                    .flatten()
                    .any(|x| x.abs() > limits.coordinate)
                {
                    return Err(Error::Limit);
                }
                inner.reverse();
                result.push(outer);
                result.push(inner);
                continue;
            }
            // A following moveTo finishes the previous contour with false;
            // done() uses lastSegment==line only for the final active contour.
            cap(
                &mut outer,
                prev,
                prev_normal,
                *inner.last().ok_or(Error::Invalid)?,
                cap_kind,
                Some(ri) == last,
                work,
            )?;
            for &p in inner[..inner.len() - 1].iter().rev() {
                push(&mut outer, p, work)?;
            }
            cap(
                &mut outer,
                first,
                neg(first_normal),
                first_outer,
                cap_kind,
                true,
                work,
            )?;
            if outer.len() > capacity {
                return Err(Error::Limit);
            }
            if outer.iter().flatten().any(|x| x.abs() > limits.coordinate) {
                return Err(Error::Limit);
            }
            result.push(outer);
        }
    }
    Ok(result)
}

enum Geometry<'a> {
    Borrowed(&'a Polygon),
    Owned(Polygon),
}
struct Prepared<'a> {
    paint: Paint,
    rule: Rule,
    geometry: Geometry<'a>,
}
impl Prepared<'_> {
    fn polygon(&self) -> &Polygon {
        match &self.geometry {
            Geometry::Borrowed(p) => p,
            Geometry::Owned(p) => p,
        }
    }
}
fn plus(a: &mut usize, b: usize) -> Result<(), Error> {
    *a = a.checked_add(b).ok_or(Error::Limit)?;
    Ok(())
}
pub(super) fn render(
    width: usize,
    height: usize,
    draws: &[Draw<'_>],
    limits: Limits,
    destination: Option<Vec<u8>>,
) -> Result<Image, Error> {
    let cells = super::validate_canvas(width, height, limits)?;
    let mut work = Work {
        remaining: limits.work,
    };
    let (mut polygons, mut contours, mut points, mut maximum, mut owned) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    for draw in draws {
        work.take(1)?;
        match *draw {
            Draw::Fill { polygons: fill, .. } => {
                plus(&mut polygons, fill.len())?;
                for p in fill {
                    work.take(1)?;
                    plus(&mut contours, p.len())?;
                    let mut count = 0;
                    for r in p {
                        plus(&mut count, r.len())?;
                        for v in r {
                            work.take(1)?;
                            if v.iter().any(|x| !x.is_finite()) {
                                return Err(Error::Invalid);
                            }
                            if v.iter().any(|x| x.abs() > limits.coordinate) {
                                return Err(Error::Limit);
                            }
                        }
                    }
                    plus(&mut points, count)?;
                    maximum = maximum.max(count);
                }
            }
            Draw::Stroke {
                lines,
                width: stroke_width,
                ..
            }
            | Draw::ClosedStroke {
                rings: lines,
                width: stroke_width,
                ..
            } => {
                let closed = matches!(draw, Draw::ClosedStroke { .. });
                if !stroke_width.is_finite() || stroke_width <= 0. {
                    return Err(Error::Invalid);
                }
                if stroke_width <= 1. || stroke_width > if closed { 32. } else { 64. } {
                    return Err(Error::Unsupported);
                }
                plus(&mut polygons, 1)?;
                plus(
                    &mut contours,
                    lines
                        .len()
                        .checked_mul(if closed { 2 } else { 1 })
                        .ok_or(Error::Limit)?,
                )?;
                let bound = point_bound(lines, closed)?;
                plus(&mut points, bound)?;
                maximum = maximum.max(bound);
                let bytes = bound
                    .checked_mul(std::mem::size_of::<Point>() * 2)
                    .and_then(|n| {
                        n.checked_add(lines.len().checked_mul(
                            std::mem::size_of::<Ring>() * (if closed { 2 } else { 1 }),
                        )?)
                    })
                    .ok_or(Error::Limit)?;
                plus(&mut owned, bytes)?;
                for r in lines {
                    work.take(1)?;
                    for p in r {
                        work.take(1)?;
                        if p.iter().any(|v| !v.is_finite()) {
                            return Err(Error::Invalid);
                        }
                        if p.iter()
                            .any(|v| v.abs() + stroke_width * 5. > limits.coordinate)
                        {
                            return Err(Error::Limit);
                        }
                    }
                }
            }
        }
    }
    let all_edges = points
        .checked_mul(3)
        .and_then(|n| n.checked_add(2))
        .ok_or(Error::Limit)?;
    if polygons > limits.polygons
        || contours > limits.contours
        || points > limits.vertices
        || all_edges > limits.edges
    {
        return Err(Error::Limit);
    }
    plus(
        &mut owned,
        polygons
            .checked_mul(std::mem::size_of::<Prepared<'_>>())
            .ok_or(Error::Limit)?,
    )?;
    let edges = maximum
        .checked_mul(3)
        .and_then(|n| n.checked_add(2))
        .ok_or(Error::Limit)?;
    let scratch = cells
        .checked_mul(2)
        .and_then(|n| {
            n.checked_add(edges.checked_mul(
                std::mem::size_of::<super::edge::Edge>() + std::mem::size_of::<usize>(),
            )?)
        })
        .and_then(|n| n.checked_add((width + 1) * 2))
        .and_then(|n| n.checked_add(owned))
        .ok_or(Error::Limit)?;
    if scratch > limits.scratch_bytes {
        return Err(Error::Limit);
    }
    let mut prepared = Vec::new();
    prepared
        .try_reserve_exact(polygons)
        .map_err(|_| Error::Allocation)?;
    for draw in draws {
        work.take(1)?;
        match *draw {
            Draw::Fill { polygons, paint } => {
                for p in polygons {
                    work.take(1)?;
                    prepared.push(Prepared {
                        paint,
                        rule: Rule::EvenOdd,
                        geometry: Geometry::Borrowed(p),
                    });
                }
            }
            Draw::Stroke {
                lines,
                width,
                cap,
                paint,
            } => {
                let polygon = prepare(lines, width, cap, false, limits, &mut work)?;
                prepared.push(Prepared {
                    paint,
                    rule: Rule::NonZero,
                    geometry: Geometry::Owned(polygon),
                });
            }
            Draw::ClosedStroke {
                rings,
                width,
                paint,
            } => {
                let polygon = prepare(rings, width, Cap::Butt, true, limits, &mut work)?;
                prepared.push(Prepared {
                    paint,
                    rule: Rule::NonZero,
                    geometry: Geometry::Owned(polygon),
                });
            }
        }
    }
    let mut image = super::render(
        width,
        height,
        prepared.iter().map(|p| (p.paint, p.polygon(), p.rule)),
        Limits {
            scratch_bytes: limits.scratch_bytes - owned,
            work: work.remaining,
            ..limits
        },
        false,
        draws.len(),
        destination,
    )?;
    image.work += limits.work - work.remaining;
    Ok(image)
}
