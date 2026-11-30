// Bounded source full-circle composition. Shared line Draw/entry points and
// their allocation/work contracts remain unchanged.
mod arena;
mod clip;
mod conic;
mod quadratic;
use super::{
    Cap, Draw, Error, Image, Limits, Output, Paint, Point, Polygon, Rule, Work,
    blit::Blitter,
    edge::{self, Edge, ONE},
    path, scan, stroke, validate_canvas, zeros,
};
use arena::{Arena, Build, Circle, Count, Oval};
use quadratic::QuadState;

/// Ordered opaque commands. Each FullCircle is a separate source fill; adjacent
/// circles are never combined into one winding path. Only the verified source
/// empty-path, identity-transform, clockwise 0..2pi ArcPaint branch is admitted.
#[derive(Clone, Copy, Debug)]
pub enum CurveDraw<'a> {
    /// The established polygon/stroke operation, with unchanged Draw ABI.
    Existing(Draw<'a>),
    FullCircle {
        /// Source JS doubles, retained until the actual Blink float cast.
        center: [f64; 2],
        /// Must round to a finite source float >=1; smaller radii are Unsupported.
        radius: f64,
        paint: Paint,
    },
}
/// Additional curve subcaps within the SAME Limits scratch/work allowance.
/// These do not grant another scratch buffer or work budget.
#[derive(Clone, Copy, Debug)]
pub struct CurveLimits {
    /// FullCircle commands, including geometrically clipped-out commands.
    pub circles: usize,
    /// Cumulative source generated quads before geometric clipping.
    pub conic_quads: usize,
    /// Cumulative retained analytic edges from circles, including boundary lines.
    pub curve_edges: usize,
    /// Peak optional sidecar plus bounded typed curve temporary overlap.
    pub curve_bytes: usize,
}
impl Default for CurveLimits {
    fn default() -> Self {
        Self {
            circles: 4096,
            conic_quads: 131072,
            curve_edges: 131072,
            curve_bytes: 16 * 1024 * 1024,
        }
    }
}
enum Geometry<'a> {
    Borrowed(&'a Polygon),
    Owned(Polygon),
    Circle(Circle),
}
struct Prepared<'a> {
    paint: Paint,
    rule: Rule,
    geometry: Geometry<'a>,
}
fn plus(v: &mut usize, n: usize) -> Result<(), Error> {
    *v = v.checked_add(n).ok_or(Error::Limit)?;
    Ok(())
}
fn times(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_mul(b).ok_or(Error::Limit)
}
fn intersect(oval: Oval, width: usize, height: usize) -> bool {
    let b = oval.bounds;
    b[0] < (width as f32) && b[2] > 0.0 && b[1] < (height as f32) && b[3] > 0.0
}
// Typed logical temporary overlap: max source conic recursion level5 (six
// frames), fixed conic/clip packets, extrema/chop controls and scalar state.
// Compiler call-frame overhead is not part of this logical scratch metric.
const TEMP_BYTES: usize = std::mem::size_of::<Oval>()
    + std::mem::size_of::<Count>()
    + std::mem::size_of::<clip::Clipped>()
    + std::mem::size_of::<[Point; 65]>()
    + 3 * std::mem::size_of::<[Point; 5]>()
    + 6 * 3 * std::mem::size_of::<conic::Conic>()
    + std::mem::size_of::<QuadState>()
    + std::mem::size_of::<quadratic::Segment>()
    + std::mem::size_of::<Edge>();

/// Compose opaque fills/strokes and source full circles over black, retaining
/// raw red-channel bytes. All commands share one unpublished output, raster kit,
/// scratch cap and work budget. Errors discard output and prepared geometry.
///
/// Circle doubles must be finite and within Limits.coordinate (at most 8192);
/// their source float radius must be >=1. Negative source float radius is Invalid; zero and
/// tiny-radius/two-half-arc branches are Unsupported. No transform, arbitrary
/// sweep, ellipse, transparency or antialias threshold is inferred.
///
/// Scratch accounts for input wrapper metadata overlap, owned source strokes,
/// prepared metadata, all six raster buffers, the optional 44B edge sidecar and
/// typed temporary buffers. Compiler call-frame and allocator overhead are not
/// part of these logical/requested-byte metrics. Existing render_opaque retains
/// its original Draw ABI, six-buffer allocation and charged-work contract.
pub fn render_opaque_curves(
    width: usize,
    height: usize,
    draws: &[CurveDraw<'_>],
    limits: Limits,
    curve_limits: CurveLimits,
) -> Result<Image, Error> {
    let cells = validate_canvas(width, height, limits)?;
    if draws.len() > limits.polygons {
        return Err(Error::Limit);
    }
    let mut work = Work {
        remaining: limits.work,
    };
    work.take(draws.len())?;
    let (mut polygons, mut contours, mut points, mut line_points, mut maximum, mut owned) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut circles, mut quads, mut curve_edges, mut maximum_states) =
        (0usize, 0usize, 0usize, 0usize);
    for draw in draws {
        work.take(1)?;
        match *draw {
            CurveDraw::FullCircle { center, radius, .. } => {
                plus(&mut circles, 1)?;
                plus(&mut polygons, 1)?;
                plus(&mut contours, 1)?;
                let oval = arena::oval(Circle { center, radius }, limits.coordinate)?;
                let mut count = Count::default();
                if intersect(oval, width, height) {
                    arena::build(
                        oval,
                        [0.0, 0.0, width as f32, height as f32],
                        &mut count,
                        &mut work,
                    )?;
                } else {
                    count.controls = 9;
                }
                plus(&mut points, count.controls)?;
                plus(&mut quads, count.quads)?;
                plus(&mut curve_edges, count.edges)?;
                maximum = maximum.max(count.edges);
                maximum_states =
                    maximum_states.max(count.edges.checked_add(2).ok_or(Error::Limit)?);
            }
            CurveDraw::Existing(Draw::Fill { polygons: ps, .. }) => {
                for p in ps {
                    work.take(1)?;
                    plus(&mut polygons, 1)?;
                    plus(&mut contours, p.len())?;
                    let mut n = 0;
                    for r in p {
                        work.take(1)?;
                        plus(&mut n, r.len())?;
                        for point in r {
                            work.take(1)?;
                            if point.iter().any(|v| !v.is_finite()) {
                                return Err(Error::Invalid);
                            }
                            if point.iter().any(|v| v.abs() > limits.coordinate) {
                                return Err(Error::Limit);
                            }
                        }
                    }
                    plus(&mut points, n)?;
                    plus(&mut line_points, n)?;
                    maximum = maximum.max(times(n, 3)?);
                }
            }
            CurveDraw::Existing(
                Draw::Stroke {
                    lines, width: sw, ..
                }
                | Draw::ClosedStroke {
                    rings: lines,
                    width: sw,
                    ..
                },
            ) => {
                let closed = matches!(draw, CurveDraw::Existing(Draw::ClosedStroke { .. }));
                if !sw.is_finite() || sw <= 0.0 {
                    return Err(Error::Invalid);
                }
                if sw <= 1.0 || sw > if closed { 32.0 } else { 64.0 } {
                    return Err(Error::Unsupported);
                }
                plus(&mut polygons, 1)?;
                plus(
                    &mut contours,
                    times(lines.len(), if closed { 2 } else { 1 })?,
                )?;
                let bound = stroke::point_bound(lines, closed)?;
                plus(&mut points, bound)?;
                plus(&mut line_points, bound)?;
                maximum = maximum.max(times(bound, 3)?);
                plus(&mut owned, times(bound, std::mem::size_of::<Point>() * 2)?)?;
                plus(
                    &mut owned,
                    times(
                        lines.len(),
                        std::mem::size_of::<Vec<Point>>() * if closed { 2 } else { 1 },
                    )?,
                )?;
                for r in lines {
                    work.take(1)?;
                    for p in r {
                        work.take(1)?;
                        if p.iter().any(|v| !v.is_finite()) {
                            return Err(Error::Invalid);
                        }
                        if p.iter().any(|v| v.abs() + sw * 5.0 > limits.coordinate) {
                            return Err(Error::Limit);
                        }
                    }
                }
            }
        }
    }
    let all_edges = times(line_points, 3)?
        .checked_add(curve_edges)
        .and_then(|n| n.checked_add(2))
        .ok_or(Error::Limit)?;
    if polygons > limits.polygons
        || contours > limits.contours
        || points > limits.vertices
        || all_edges > limits.edges
        || circles > curve_limits.circles
        || quads > curve_limits.conic_quads
        || curve_edges > curve_limits.curve_edges
    {
        return Err(Error::Limit);
    }
    let max_edges = maximum.checked_add(2).ok_or(Error::Limit)?;
    let state_bytes = times(maximum_states, std::mem::size_of::<QuadState>())?;
    let extra = state_bytes
        .checked_add(if circles > 0 { TEMP_BYTES } else { 0 })
        .ok_or(Error::Limit)?;
    if extra > curve_limits.curve_bytes {
        return Err(Error::Limit);
    }
    // One shared cap includes input wrapper metadata overlap, owned stroke
    // geometry, prepared metadata, all six raster buffers and curve sidecar.
    let mut scratch = owned;
    plus(
        &mut scratch,
        times(draws.len(), std::mem::size_of::<CurveDraw<'_>>())?,
    )?;
    plus(
        &mut scratch,
        times(polygons, std::mem::size_of::<Prepared<'_>>())?,
    )?;
    plus(&mut scratch, extra)?;
    plus(&mut scratch, times(cells, 2)?)?;
    plus(
        &mut scratch,
        times(
            max_edges,
            std::mem::size_of::<Edge>() + std::mem::size_of::<usize>(),
        )?,
    )?;
    plus(&mut scratch, times(width + 1, 2)?)?;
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
            CurveDraw::FullCircle {
                center,
                radius,
                paint,
            } => prepared.push(Prepared {
                paint,
                rule: Rule::NonZero,
                geometry: Geometry::Circle(Circle { center, radius }),
            }),
            CurveDraw::Existing(Draw::Fill { polygons, paint }) => {
                for p in polygons {
                    work.take(1)?;
                    prepared.push(Prepared {
                        paint,
                        rule: Rule::EvenOdd,
                        geometry: Geometry::Borrowed(p),
                    });
                }
            }
            CurveDraw::Existing(Draw::Stroke {
                lines,
                width,
                cap,
                paint,
            }) => prepared.push(Prepared {
                paint,
                rule: Rule::NonZero,
                geometry: Geometry::Owned(stroke::prepare(
                    lines, width, cap, false, limits, &mut work,
                )?),
            }),
            CurveDraw::Existing(Draw::ClosedStroke {
                rings,
                width,
                paint,
            }) => prepared.push(Prepared {
                paint,
                rule: Rule::NonZero,
                geometry: Geometry::Owned(stroke::prepare(
                    rings,
                    width,
                    Cap::Butt,
                    true,
                    limits,
                    &mut work,
                )?),
            }),
        }
    }
    work.take(
        times(cells, 2)?
            .checked_add(times(width + 1, 2)?)
            .ok_or(Error::Limit)?,
    )?;
    let mut output = zeros::<u8>(cells)?;
    let mut alpha = zeros::<u8>(cells)?;
    let mut edges = Vec::new();
    edges
        .try_reserve_exact(max_edges)
        .map_err(|_| Error::Allocation)?;
    let mut order = Vec::new();
    order
        .try_reserve_exact(max_edges)
        .map_err(|_| Error::Allocation)?;
    let mut row = zeros::<u8>(width + 1)?;
    let mut temp = zeros::<u8>(width + 1)?;
    let mut arena = Arena { states: Vec::new() };
    arena
        .states
        .try_reserve_exact(maximum_states)
        .map_err(|_| Error::Allocation)?;
    for p in prepared {
        work.take(1)?;
        let poly = match &p.geometry {
            Geometry::Borrowed(poly) => Some(*poly),
            Geometry::Owned(poly) => Some(poly),
            Geometry::Circle(_) => None,
        };
        let oval = match p.geometry {
            Geometry::Circle(c) => Some(arena::oval(c, limits.coordinate)?),
            _ => None,
        };
        if let Some(poly) = poly {
            work.take(poly.len() + poly.iter().map(Vec::len).sum::<usize>())?;
            if poly.iter().all(Vec::is_empty) {
                continue;
            }
        }
        let bounds = if let Some(poly) = poly {
            path::bounds(poly)
        } else {
            oval.ok_or(Error::Invalid)?.bounds
        };
        let ir = [
            bounds[0].floor() as i32,
            bounds[1].floor() as i32,
            bounds[2].ceil() as i32,
            bounds[3].ceil() as i32,
        ];
        if ir[0] >= width as i32 || ir[2] <= 0 || ir[1] >= height as i32 || ir[3] <= 0 {
            continue;
        }
        let small = ir[2] - ir[0] <= 32
            && i64::from((ir[2] - ir[0] + 3) & !3) * i64::from(ir[3] - ir[1]) <= 1024;
        let convex = if let Some(poly) = poly {
            path::convex(poly, &mut work)?
        } else {
            true
        };
        let dirty = [
            ir[0].max(0) as usize,
            ir[1].max(0) as usize,
            ir[2].min(width as i32) as usize,
            ir[3].min(height as i32) as usize,
        ];
        let clipped = ir[0] < 0 || ir[2] > width as i32;
        let mode = Output::Opaque(p.paint);
        let mut b = Blitter {
            width: width as i32,
            height: height as i32,
            dirty,
            output: &mut output,
            alpha: &mut alpha,
            row: &mut row,
            temp: &mut temp,
            small,
            clipped,
            mode,
            work: &mut work,
        };
        b.clear()?;
        if let Some(poly) = poly
            && small
            && path::fat_rect(poly, &mut b)?
        {
            continue;
        }
        edges.clear();
        order.clear();
        arena.states.clear();
        if let Some(poly) = poly {
            edge::build(
                poly,
                [0.0, 0.0, width as f32, height as f32],
                convex,
                &mut edges,
                &mut work,
            )?;
        } else {
            arena::build(
                oval.ok_or(Error::Invalid)?,
                [0.0, 0.0, width as f32, height as f32],
                &mut Build {
                    edges: &mut edges,
                    arena: &mut arena,
                    capacity: maximum_states.saturating_sub(2),
                },
                &mut work,
            )?;
        }
        let n = edges.len();
        if n == 0 {
            continue;
        }
        edge::sort_link(&mut edges, &mut order, &mut work)?;
        let start = ir[1].max(0);
        let stop = ir[3].min(height as i32);
        let (left, right) = if small {
            (ir[0].max(0) * ONE, ir[2].min(width as i32) * ONE)
        } else {
            (0, width as i32 * ONE)
        };
        let mut b = Blitter {
            width: width as i32,
            height: height as i32,
            dirty,
            output: &mut output,
            alpha: &mut alpha,
            row: &mut row,
            temp: &mut temp,
            small,
            clipped,
            mode,
            work: &mut work,
        };
        if let Some(poly) = poly {
            if convex && n >= 2 {
                scan::convex(&mut edges, &mut b, start, stop, left, right)?;
            } else {
                scan::general(
                    &mut edges,
                    &mut b,
                    start,
                    stop,
                    left,
                    right,
                    poly.iter().map(Vec::len).sum::<usize>() > ((stop - start) * 2) as usize,
                    p.rule,
                )?;
            }
        } else {
            if edges.len() > arena.states.capacity() {
                return Err(Error::Limit);
            }
            arena.states.resize(edges.len(), QuadState::default());
            if convex && n >= 2 {
                scan::convex_with(&mut edges, &mut b, start, stop, left, right, &mut arena)?;
            } else {
                scan::general_with(
                    &mut edges,
                    &mut b,
                    start,
                    stop,
                    left,
                    right,
                    9 > ((stop - start) * 2) as usize,
                    p.rule,
                    &mut arena,
                )?;
            }
        }
        b.finish()?;
    }
    Ok(Image {
        red: output,
        width,
        height,
        work: limits.work - work.remaining,
    })
}

#[cfg(test)]
mod tests;
