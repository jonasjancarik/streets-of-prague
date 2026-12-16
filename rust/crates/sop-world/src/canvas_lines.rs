//! Bounded Canvas line masks and ordered opaque line/stroke/full-circle fills.
//!
//! Derived from Skia 3279352fdf1fbbd01a6dd024a52d3f178a6d5f07.
//! Copyright 2006, 2016 The Android Open Source Project; Copyright 2011 Google Inc.
//! Copyright 2025 Google LLC.
//! Copyright 2015 Google Inc.
//! BSD terms: rust/third_party/skia/LICENSE. See docs/rust-canvas-lines.md.
//! This is data preparation, not a general Canvas renderer.
mod blit;
mod curve;
mod edge;
mod path;
mod scan;
mod stroke;
use blit::Blitter;
pub use curve::{CurveDraw, CurveLimits, render_opaque_curves};
use edge::{Edge, ONE};
pub type Point = [f32; 2];
pub type Ring = Vec<Point>;
pub type Polygon = Vec<Ring>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Allocation,
    Unsupported,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Invalid => "invalid Canvas-mask input or scan state",
            Self::Limit => "Canvas-mask resource limit exceeded",
            Self::Allocation => "Canvas-mask allocation failed",
            Self::Unsupported => "Canvas operation outside admitted stroke or full-circle domains",
        })
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub dimension: usize,
    pub cells: usize,
    pub polygons: usize,
    pub contours: usize,
    pub vertices: usize,
    pub edges: usize,
    pub coordinate: f32,
    pub scratch_bytes: usize,
    pub work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            dimension: 4096,
            cells: 16 * 1024 * 1024,
            polygons: 4096,
            contours: 16384,
            vertices: 131072,
            edges: 131072,
            coordinate: 8192.,
            scratch_bytes: 128 * 1024 * 1024,
            work: 100_000_000,
        }
    }
}
#[derive(Debug)]
pub struct Mask {
    pub cells: Vec<u8>,
    pub width: usize,
    pub height: usize,
    pub work: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Black,
    White,
    /// Opaque source rgb(red, 0, 0); output retains only the red channel.
    Red(u8),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Butt,
    Square,
}
#[derive(Clone, Copy, Debug)]
pub enum Draw<'a> {
    Fill {
        polygons: &'a [Polygon],
        paint: Paint,
    },
    Stroke {
        /// Open source subpaths, combined into one stroke operation. Repeated
        /// endpoints stay lineTo; normal width is strictly 1 < width <= 64 pixels.
        lines: &'a [Ring],
        width: f32,
        cap: Cap,
        paint: Paint,
    },
    ClosedStroke {
        /// Each source ring is explicitly closePath'ed, sharing one stroke.
        /// Its separately qualified width domain remains 1 < width <= 32.
        rings: &'a [Ring],
        width: f32,
        paint: Paint,
    },
}
#[derive(Debug)]
pub struct Image {
    pub red: Vec<u8>,
    pub width: usize,
    pub height: usize,
    pub work: u64,
}
#[derive(Clone, Copy)]
pub(super) enum Output {
    Mask,
    Opaque(Paint),
}
#[derive(Clone, Copy)]
pub(super) enum Rule {
    EvenOdd,
    NonZero,
}
pub(super) struct Work {
    remaining: u64,
}
impl Work {
    fn take(&mut self, n: usize) -> Result<(), Error> {
        self.remaining = self.remaining.checked_sub(n as u64).ok_or(Error::Limit)?;
        Ok(())
    }
}
fn zeros<T: Clone + Default>(n: usize) -> Result<Vec<T>, Error> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
    v.resize(n, T::default());
    Ok(v)
}
/// Points are already rounded to source Canvas SkScalar device coordinates.
/// Every polygon is a separate source fill; rings within one fill use even-odd.
/// The output is unpublished until all validation/work succeeds.
pub fn rasterize(
    width: usize,
    height: usize,
    polygons: &[Polygon],
    limits: Limits,
) -> Result<Mask, Error> {
    let image = render(
        width,
        height,
        polygons.iter().map(|p| (Paint::White, p, Rule::EvenOdd)),
        limits,
        true,
        0,
        None,
    )?;
    Ok(Mask {
        cells: image.red,
        width: image.width,
        height: image.height,
        work: image.work,
    })
}
/// Ordered source-over black/white fills over an opaque black destination.
/// Returns raw source red bytes: callers own their source threshold/stamping.
/// Draws and all polygons share one fresh-output admission/work budget.
pub fn render_opaque(
    width: usize,
    height: usize,
    draws: &[Draw<'_>],
    limits: Limits,
) -> Result<Image, Error> {
    render_opaque_over(width,height,draws,limits,None)
}

/// Continue an unpublished opaque Canvas. Its owned destination replaces the
/// output allocation already included in the scratch quote.
pub(crate) fn render_opaque_over(
    width: usize,
    height: usize,
    draws: &[Draw<'_>],
    limits: Limits,
    destination: Option<Vec<u8>>,
) -> Result<Image, Error> {
    if draws.len() > limits.polygons {
        return Err(Error::Limit);
    }
    if draws
        .iter()
        .any(|d| matches!(d, Draw::Stroke { .. } | Draw::ClosedStroke { .. }))
    {
        return stroke::render(width, height, draws, limits, destination);
    }
    render(
        width,
        height,
        draws.iter().flat_map(|draw| match *draw {
            Draw::Fill { polygons, paint } => {
                polygons.iter().map(move |p| (paint, p, Rule::EvenOdd))
            }
            Draw::Stroke { .. } | Draw::ClosedStroke { .. } => {
                unreachable!("stroke commands use the prepared path")
            }
        }),
        limits,
        false,
        draws.len(),
        destination,
    )
}
fn validate_canvas(width: usize, height: usize, limits: Limits) -> Result<usize, Error> {
    if width == 0
        || height == 0
        || !limits.coordinate.is_finite()
        || limits.coordinate <= 0.
        || limits.coordinate > 8192.
    {
        return Err(Error::Invalid);
    }
    let cells = width.checked_mul(height).ok_or(Error::Limit)?;
    if width > limits.dimension
        || height > limits.dimension
        || width > 4096
        || height > 4096
        || cells > limits.cells
    {
        return Err(Error::Limit);
    }
    Ok(cells)
}
fn render<'a>(
    width: usize,
    height: usize,
    fills: impl Iterator<Item = (Paint, &'a Polygon, Rule)> + Clone,
    limits: Limits,
    binary: bool,
    commands: usize,
    destination: Option<Vec<u8>>,
) -> Result<Image, Error> {
    let cells = validate_canvas(width, height, limits)?;
    let mut contours = 0usize;
    let mut vertices = 0usize;
    let mut max_vertices = 0usize;
    let mut polygons = 0usize;
    let mut work = Work {
        remaining: limits.work,
    };
    work.take(commands)?;
    for (_, polygon, _) in fills.clone() {
        work.take(1)?;
        polygons = polygons.checked_add(1).ok_or(Error::Limit)?;
        if polygons > limits.polygons {
            return Err(Error::Limit);
        }
        contours = contours.checked_add(polygon.len()).ok_or(Error::Limit)?;
        let mut n = 0usize;
        for ring in polygon {
            work.take(1)?;
            n = n.checked_add(ring.len()).ok_or(Error::Limit)?;
            for p in ring {
                work.take(1)?;
                if p.iter().any(|v| !v.is_finite()) {
                    return Err(Error::Invalid);
                }
                if p.iter().any(|v| v.abs() > limits.coordinate) {
                    return Err(Error::Limit);
                }
            }
        }
        vertices = vertices.checked_add(n).ok_or(Error::Limit)?;
        max_vertices = max_vertices.max(n);
    }
    // Clipping may produce three actual source segments per input line.
    let max_edges = max_vertices
        .checked_mul(3)
        .and_then(|n| n.checked_add(2))
        .ok_or(Error::Limit)?;
    let all_edges = vertices
        .checked_mul(3)
        .and_then(|n| n.checked_add(2))
        .ok_or(Error::Limit)?;
    if contours > limits.contours || vertices > limits.vertices || all_edges > limits.edges {
        return Err(Error::Limit);
    }
    let scratch = cells
        .checked_mul(2)
        .and_then(|n| {
            n.checked_add(
                max_edges
                    .checked_mul(std::mem::size_of::<Edge>() + std::mem::size_of::<usize>())?,
            )
        })
        .and_then(|n| n.checked_add((width + 1).checked_mul(2)?))
        .ok_or(Error::Limit)?;
    if scratch > limits.scratch_bytes {
        return Err(Error::Limit);
    }
    work.take(
        cells
            .checked_mul(2)
            .and_then(|n| n.checked_add((width + 1) * 2))
            .ok_or(Error::Limit)?,
    )?;
    let mut output = match destination {
        Some(red) if red.len()==cells && red.capacity()==cells => red,
        Some(_) => return Err(Error::Invalid),
        None => zeros::<u8>(cells)?,
    };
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
    for (paint, polygon, rule) in fills {
        work.take(1)?;
        work.take(polygon.len() + polygon.iter().map(Vec::len).sum::<usize>())?;
        if polygon.iter().all(Vec::is_empty) {
            continue;
        }
        let bounds = path::bounds(polygon);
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
            && ((ir[2] - ir[0] + 3) & !3) as i64 * (ir[3] - ir[1]) as i64 <= 1024;
        let convex = path::convex(polygon, &mut work)?;
        // SkScanClipper wraps the real blitter only for horizontal clipping;
        // vertical clipping is handled by the walker start/stop coordinates.
        let clipped = ir[0] < 0 || ir[2] > width as i32;
        let mode = if binary {
            Output::Mask
        } else {
            Output::Opaque(paint)
        };
        // Only additive alpha consumption is bounded by the source IR. Direct
        // real-blitter writes use the Canvas clip, including fixed-point drift
        // just outside the geometric IR (qualified by actual tree-land cases).
        let dirty = [
            ir[0].max(0) as usize,
            ir[1].max(0) as usize,
            ir[2].min(width as i32) as usize,
            ir[3].min(height as i32) as usize,
        ];
        let mut blitter = Blitter {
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
        blitter.clear()?;
        if small && path::fat_rect(polygon, &mut blitter)? {
            continue;
        }
        edges.clear();
        order.clear();
        edge::build(
            polygon,
            [0., 0., width as f32, height as f32],
            convex,
            &mut edges,
            &mut work,
        )?;
        let edge_count = edges.len();
        // Pinned aaa_fill_path discards only count == 0: horizontal clipping of a
        // nonconvex outline can leave one edge, closed by the right-clip sentinel.
        if edge_count == 0 {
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
        let mut blitter = Blitter {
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
        if convex && edge_count >= 2 {
            scan::convex(&mut edges, &mut blitter, start, stop, left, right)?;
        } else {
            scan::general(
                &mut edges,
                &mut blitter,
                start,
                stop,
                left,
                right,
                polygon.iter().map(Vec::len).sum::<usize>() > ((stop - start) * 2) as usize,
                rule,
            )?;
        }
        blitter.finish()?;
    }
    Ok(Image {
        red: output,
        width,
        height,
        work: limits.work - work.remaining,
    })
}
