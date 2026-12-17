//! Source main.ts tyre material (`surfaceUnder`, `surfaceT`) for hosts that
//! hold each tile's own street receipt instead of a DriveGraph (the browser).
//! It uses the same predicate, graph admission and edge identity as
//! `tyre_surface` over the graph. It builds no graph, Arc or path and does
//! not allocate.
use super::{Error, Missing, Result, TyreSurface, spend, surface_of, valid_point};
use sop_core::{
    interaction::distance,
    network::{
        GraphLimits, RawStreetEdge, admit_batch, kerb_middle, offset_point, offset_with_middle,
        seg_dist,
    },
};

/// Source `surfaceUnder(x, y)` over `tiles`. These are the tiles of Source
/// `around(x, y, 20)`, in that order, each as its complete street receipt.
/// `None` means the receipt is not known yet, never an empty street.
///
/// - Every tile is admitted exactly as `DriveGraph::add_batch` admits it. A
///   refused tile is missing graph coverage, as for the native graph host.
/// - Each edge's distance is `project(lane path).d - width / 2 - |laneOffset - middle|`.
///   The lane path is computed point by point, with the same arithmetic.
/// - Source `DriveGraph.add` returns the already known edge for an id. So
///   every repeat of an id (in a later tile or later in the same tile) is the
///   first copy met in this order. That is the history in which the first
///   tile of the query loaded first. The work charge per edge is the native
///   one.
pub fn tyre_surface_streets(
    x: f64,
    y: f64,
    coverage_ready: bool,
    tiles: &[Option<&[RawStreetEdge]>],
) -> Result<TyreSurface> {
    if !valid_point(x, y) {
        return Err(Error::Invalid);
    }
    if !coverage_ready {
        return Err(Error::Missing(Missing::GraphCoverage));
    }
    // Native `near()`: every tile has an admitted receipt before any edge is read.
    for tile in tiles {
        let edges = tile.ok_or(Error::Missing(Missing::GraphCoverage))?;
        admit_batch(edges, GraphLimits::default())
            .map_err(|_| Error::Missing(Missing::GraphCoverage))?;
    }
    let shifted = tiles
        .iter()
        .flatten()
        .flat_map(|t| t.iter())
        .any(|e| kerb_middle(e) != 0.);
    let mut best: Option<&RawStreetEdge> = None;
    let mut best_d = f64::INFINITY;
    let mut work = 0;
    for (t, tile) in tiles.iter().enumerate() {
        let edges = tile.unwrap_or_default();
        for (i, raw) in edges.iter().enumerate() {
            spend(
                &mut work,
                raw.source_lane
                    .as_ref()
                    .map_or(raw.pts.len(), |l| l.path.len()),
            )?;
            let middle = if shifted {
                receipt_middle(tiles, t, raw)
            } else {
                0.
            };
            let off = offset_with_middle(raw, middle);
            let d = lane_distance(raw, off, x, y)? - raw.width / 2.0 - (off - middle).abs();
            if d < best_d && !known_before(tiles, t, i, &raw.id) {
                best_d = d;
                best = Some(raw);
            }
        }
    }
    Ok(best
        .filter(|_| best_d < 1.0)
        .map_or(TyreSurface::Pavement, |e| surface_of(e.surface.as_deref())))
}

// Same first reverse direction as DriveGraph::add_batch. A reverse already
// admitted owns its middle. Two new directions split their kerb estimates.
fn receipt_middle(tiles: &[Option<&[RawStreetEdge]>], t: usize, edge: &RawStreetEdge) -> f64 {
    let own = kerb_middle(edge);
    if edge.oneway || edge.source_lane.is_some() {
        return own;
    }
    let first = |end: usize, reverse: bool| {
        tiles[..=end].iter().enumerate().find_map(|(index, rows)| {
            rows.unwrap_or_default()
                .iter()
                .find(|r| {
                    if reverse {
                        r.u == edge.v && r.v == edge.u
                    } else {
                        r.u == edge.u && r.v == edge.v
                    }
                })
                .map(|r| (index, r))
        })
    };
    let Some((j, other)) = first(t, true) else {
        return own;
    };
    if other.oneway {
        return own;
    }
    let reverse = kerb_middle(other);
    if j == t {
        return (own - reverse) / 2.;
    }
    if other.source_lane.is_some() {
        return -reverse;
    }
    let Some((i, forward)) = first(j, false) else {
        return -reverse;
    };
    if forward.oneway {
        return -reverse;
    }
    if i < j {
        kerb_middle(forward)
    } else {
        (kerb_middle(forward) - reverse) / 2.
    }
}

/// `project(&Polyline::new(offset_line(pts, off))?, x, y, 0, length).d`, without
/// building the path. The points come from `offset_point` and the segment
/// distance from `seg_dist`, which uses the same arithmetic as `project`. The
/// `cum` window never excludes a segment over [0, length]. `Polyline::new`
/// would refuse the edge (and with it the native batch) for non-finite points,
/// segments or length.
fn lane_distance(raw: &RawStreetEdge, off: f64, x: f64, y: f64) -> Result<f64> {
    let refused = Error::Missing(Missing::GraphCoverage);
    let pts = raw.source_lane.as_ref().map_or(&raw.pts, |lane| &lane.path);
    let offset = if raw.source_lane.is_some() { 0. } else { off };
    let mut a = offset_point(pts, 0, offset);
    if !a.iter().all(|v| v.is_finite()) {
        return Err(refused);
    }
    let (mut d, mut length) = (f64::INFINITY, 0.0);
    for i in 1..pts.len() {
        let b = offset_point(pts, i, offset);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        if !b.iter().all(|v| v.is_finite()) || !(dx * dx + dy * dy).is_finite() {
            return Err(refused);
        }
        length += distance(dx, dy);
        let s = seg_dist(x, y, a, b);
        if s < d {
            d = s;
        }
        a = b;
    }
    if length.is_finite() {
        Ok(d)
    } else {
        Err(refused)
    }
}

/// Whether `id` already appeared before edge `i` of tile `t`. This is only
/// asked when an edge would become the nearest, so it is rare.
fn known_before(tiles: &[Option<&[RawStreetEdge]>], t: usize, i: usize, id: &str) -> bool {
    tiles[..t]
        .iter()
        .flat_map(|tile| tile.unwrap_or_default())
        .chain(&tiles[t].unwrap_or_default()[..i])
        .any(|e| e.id == id)
}

/// Source main.ts `surfaceT`, on the render clock. The query runs only while a
/// car is occupied and the timer has gone strictly negative, then waits 0.2 s.
/// A changed graph revision forgets the last result at once, without an early
/// query and without falling back to asphalt. Native and browser share this
/// latch.
#[derive(Clone, Copy, Debug, Default)]
pub struct TyreLatch {
    surface: Option<Result<TyreSurface>>,
    t: f64,
    revision: Option<u64>,
}
impl TyreLatch {
    pub fn material(
        &mut self,
        driving: bool,
        dt: f64,
        revision: Option<u64>,
        query: impl FnOnce() -> Result<TyreSurface>,
    ) {
        if revision != self.revision {
            self.surface = None;
            self.revision = revision;
        }
        self.t -= dt;
        if driving && self.t < 0. {
            self.t = 0.2;
            self.surface = Some(query());
        }
    }
    /// The latched Source material. A failed or forgotten query gives none.
    pub fn surface(&self) -> Option<TyreSurface> {
        self.surface.and_then(Result::ok)
    }
    pub fn last(&self) -> Option<Result<TyreSurface>> {
        self.surface
    }
    pub fn refresh_in(&self) -> f64 {
        self.t
    }
    pub fn revision(&self) -> Option<u64> {
        self.revision
    }
}
