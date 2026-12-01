// Adapted from delaunator-rs 1.1.0 (Mapbox), matching the reference JS tie order.
/*
ISC License

Copyright (c) 2018, Mapbox
Copyright (c) 2026, Mapbox (reference JavaScript tie ordering)

Permission to use, copy, modify, and/or distribute this software for any purpose
with or without fee is hereby granted, provided that the above copyright notice
and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS
OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
THIS SOFTWARE.
*/
#![allow(dead_code)]
use core::fmt;
use robust::orient2d;

// The same triangulator/order serves normal rendering and bounded cold capture.
// Only the opt-in caller supplies work/cancellation; failure drops the whole
// provisional result rather than returning a partially triangulated surface.
struct Work<'a>(Option<&'a mut dyn FnMut() -> anyhow::Result<()>>);
impl Work<'_> {
    fn take(&mut self) -> anyhow::Result<()> {
        if let Some(take) = self.0.as_mut() {
            take()?;
        }
        Ok(())
    }
    fn stack(&self, len: usize, points: usize) -> anyhow::Result<()> {
        if self.0.is_some() {
            anyhow::ensure!(
                len <= points.saturating_mul(6),
                "TIN edge-stack input limit"
            );
        }
        Ok(())
    }
}

/// Near-duplicate points (where both `x` and `y` only differ within this value)
/// will not be included in the triangulation for robustness.
pub const EPSILON: f64 = f64::EPSILON;

/// Represents a 2D point in the input vector.
#[derive(Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl fmt::Debug for Point {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "[{}, {}]", self.x, self.y)
    }
}

impl From<&Point> for robust::Coord<f64> {
    fn from(p: &Point) -> robust::Coord<f64> {
        robust::Coord::<f64> { x: p.x, y: p.y }
    }
}

impl From<(f64, f64)> for Point {
    fn from((x, y): (f64, f64)) -> Self {
        Point { x, y }
    }
}

impl From<[f64; 2]> for Point {
    fn from([x, y]: [f64; 2]) -> Self {
        Point { x, y }
    }
}

impl From<Point> for (f64, f64) {
    fn from(pt: Point) -> Self {
        (pt.x, pt.y)
    }
}

impl From<Point> for [f64; 2] {
    fn from(pt: Point) -> Self {
        [pt.x, pt.y]
    }
}

impl Point {
    fn dist2(&self, p: &Self) -> f64 {
        let dx = self.x - p.x;
        let dy = self.y - p.y;
        dx * dx + dy * dy
    }

    /// Returns a **negative** value if ```self```, ```q``` and ```r``` occur in counterclockwise order (```r``` is to the left of the directed line ```self``` --> ```q```)
    /// Returns a **positive** value if they occur in clockwise order(```r``` is to the right of the directed line ```self``` --> ```q```)
    /// Returns zero is they are collinear
    fn orient(&self, q: &Self, r: &Self) -> f64 {
        // robust-rs orients Y-axis upwards, our convention is Y downwards. This means that the interpretation of the result must be flipped
        orient2d(self.into(), q.into(), r.into())
    }

    fn circumdelta(&self, b: &Self, c: &Self) -> (f64, f64) {
        let dx = b.x - self.x;
        let dy = b.y - self.y;
        let ex = c.x - self.x;
        let ey = c.y - self.y;

        let bl = dx * dx + dy * dy;
        let cl = ex * ex + ey * ey;
        let d = 0.5 / (dx * ey - dy * ex);

        let x = (ey * bl - dy * cl) * d;
        let y = (dx * cl - ex * bl) * d;
        (x, y)
    }

    fn circumradius2(&self, b: &Self, c: &Self) -> f64 {
        let (x, y) = self.circumdelta(b, c);
        x * x + y * y
    }

    fn circumcenter(&self, b: &Self, c: &Self) -> Self {
        let (x, y) = self.circumdelta(b, c);
        Self {
            x: self.x + x,
            y: self.y + y,
        }
    }

    fn in_circle(&self, b: &Self, c: &Self, p: &Self) -> bool {
        let dx = self.x - p.x;
        let dy = self.y - p.y;
        let ex = b.x - p.x;
        let ey = b.y - p.y;
        let fx = c.x - p.x;
        let fy = c.y - p.y;

        let ap = dx * dx + dy * dy;
        let bp = ex * ex + ey * ey;
        let cp = fx * fx + fy * fy;

        dx * (ey * cp - bp * fy) - dy * (ex * cp - bp * fx) + ap * (ex * fy - ey * fx) < 0.0
    }

    fn nearly_equals(&self, p: &Self) -> bool {
        (self.x - p.x).abs() <= EPSILON && (self.y - p.y).abs() <= EPSILON
    }
}

/// Represents the area outside of the triangulation.
/// Halfedges on the convex hull (which don't have an adjacent halfedge)
/// will have this value.
pub const EMPTY: usize = usize::MAX;

/// Next halfedge in a triangle.
pub fn next_halfedge(i: usize) -> usize {
    if i % 3 == 2 { i - 2 } else { i + 1 }
}

/// Previous halfedge in a triangle.
pub fn prev_halfedge(i: usize) -> usize {
    if i.is_multiple_of(3) { i + 2 } else { i - 1 }
}

/// Result of the Delaunay triangulation.
#[derive(Debug, Clone)]
pub struct Triangulation {
    /// A vector of point indices where each triple represents a Delaunay triangle.
    /// All triangles are directed counter-clockwise.
    pub triangles: Vec<usize>,

    /// A vector of adjacent halfedge indices that allows traversing the triangulation graph.
    ///
    /// `i`-th half-edge in the array corresponds to vertex `triangles[i]`
    /// the half-edge is coming from. `halfedges[i]` is the index of a twin half-edge
    /// in an adjacent triangle (or `EMPTY` for outer half-edges on the convex hull).
    pub halfedges: Vec<usize>,

    /// A vector of indices that reference points on the convex hull of the triangulation,
    /// counter-clockwise.
    pub hull: Vec<usize>,
}

impl Triangulation {
    fn new(n: usize) -> Self {
        let max_triangles = if n > 2 { 2 * n - 5 } else { 0 };

        Self {
            triangles: Vec::with_capacity(max_triangles * 3),
            halfedges: Vec::with_capacity(max_triangles * 3),
            hull: Vec::new(),
        }
    }

    /// The number of triangles in the triangulation.
    pub fn len(&self) -> usize {
        self.triangles.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    fn add_triangle(
        &mut self,
        i0: usize,
        i1: usize,
        i2: usize,
        a: usize,
        b: usize,
        c: usize,
    ) -> usize {
        let t = self.triangles.len();

        self.triangles.push(i0);
        self.triangles.push(i1);
        self.triangles.push(i2);

        self.halfedges.push(a);
        self.halfedges.push(b);
        self.halfedges.push(c);

        if a != EMPTY {
            self.halfedges[a] = t;
        }
        if b != EMPTY {
            self.halfedges[b] = t + 1;
        }
        if c != EMPTY {
            self.halfedges[c] = t + 2;
        }

        t
    }

    fn legalize(
        &mut self,
        mut a: usize,
        points: &[Point],
        hull: &mut Hull,
        work: &mut Work<'_>,
    ) -> anyhow::Result<usize> {
        // if the pair of triangles doesn't satisfy the Delaunay condition
        // (p1 is inside the circumcircle of [p0, pl, pr]), flip them,
        // then do the same check/flip for the new pair of triangles
        //
        //           pl                    pl
        //          /||\                  /  \
        //       al/ || \bl            al/    \a
        //        /  ||  \              /      \
        //       /  a||b  \    flip    /___ar___\
        //     p0\   ||   /p1   =>   p0\---bl---/p1
        //        \  ||  /              \      /
        //       ar\ || /br             b\    /br
        //          \||/                  \  /
        //           pr                    pr
        //
        // Recursion eliminated with an explicit edge stack (mirrors the JS implementation):
        // after a flip we push `br` and re-evaluate `a` (which now has a different neighbor);
        // pushed edges are processed once the current chain terminates.
        let mut ar;

        loop {
            work.take()?;
            let b = self.halfedges[a];
            ar = prev_halfedge(a);

            let illegal = b != EMPTY && {
                let al = next_halfedge(a);
                let bl = prev_halfedge(b);
                let p0 = self.triangles[ar];
                let pr = self.triangles[a];
                let pl = self.triangles[al];
                let p1 = self.triangles[bl];
                points[p0].in_circle(&points[pr], &points[pl], &points[p1])
            };

            if !illegal {
                match hull.edge_stack.pop() {
                    Some(next) => a = next,
                    None => return Ok(ar),
                }
                continue;
            }

            // flip
            let bl = prev_halfedge(b);
            let p1 = self.triangles[bl];
            let p0 = self.triangles[ar];

            self.triangles[a] = p1;
            self.triangles[b] = p0;

            let hbl = self.halfedges[bl];
            let har = self.halfedges[ar];

            // edge swapped on the other side of the hull (rare); fix the halfedge reference
            if hbl == EMPTY {
                let mut e = hull.start;
                loop {
                    work.take()?;
                    if hull.tri[e] == bl {
                        hull.tri[e] = a;
                        break;
                    }
                    e = hull.prev[e];
                    if e == hull.start {
                        break;
                    }
                }
            }

            self.halfedges[a] = hbl;
            self.halfedges[b] = har;
            self.halfedges[ar] = bl;

            if hbl != EMPTY {
                self.halfedges[hbl] = a;
            }
            if har != EMPTY {
                self.halfedges[har] = b;
            }
            if bl != EMPTY {
                self.halfedges[bl] = ar;
            }

            let br = next_halfedge(b);
            work.stack(hull.edge_stack.len() + 1, points.len())?;
            hull.edge_stack.push(br);
            // `a` unchanged — re-evaluate with its new neighbor
        }
    }
}

// data structure for tracking the edges of the advancing convex hull
struct Hull {
    prev: Vec<usize>,
    next: Vec<usize>,
    tri: Vec<usize>,
    hash: Vec<usize>,
    start: usize,
    center: Point,
    // scratch buffer reused across legalize() calls to avoid per-call allocation
    edge_stack: Vec<usize>,
}

impl Hull {
    fn new(n: usize, center: Point, i0: usize, i1: usize, i2: usize, points: &[Point]) -> Self {
        let hash_len = (n as f64).sqrt().ceil() as usize;

        let mut hull = Self {
            prev: vec![0; n],            // edge to prev edge
            next: vec![0; n],            // edge to next edge
            tri: vec![0; n],             // edge to adjacent halfedge
            hash: vec![EMPTY; hash_len], // angular edge hash
            start: i0,
            center,
            edge_stack: Vec::new(),
        };

        hull.next[i0] = i1;
        hull.prev[i2] = i1;
        hull.next[i1] = i2;
        hull.prev[i0] = i2;
        hull.next[i2] = i0;
        hull.prev[i1] = i0;

        hull.tri[i0] = 0;
        hull.tri[i1] = 1;
        hull.tri[i2] = 2;

        hull.hash_edge(&points[i0], i0);
        hull.hash_edge(&points[i1], i1);
        hull.hash_edge(&points[i2], i2);

        hull
    }

    fn hash_key(&self, p: &Point) -> usize {
        let dx = p.x - self.center.x;
        let dy = p.y - self.center.y;

        let p = dx / (dx.abs() + dy.abs());
        let a = (if dy > 0.0 { 3.0 - p } else { 1.0 + p }) / 4.0; // [0..1]

        let len = self.hash.len();
        (((len as f64) * a).floor() as usize) % len
    }

    fn hash_edge(&mut self, p: &Point, i: usize) {
        let key = self.hash_key(p);
        self.hash[key] = i;
    }

    fn find_visible_edge(
        &self,
        p: &Point,
        points: &[Point],
        work: &mut Work<'_>,
    ) -> anyhow::Result<(usize, bool)> {
        let mut start: usize = 0;
        let key = self.hash_key(p);
        let len = self.hash.len();
        for j in 0..len {
            work.take()?;
            start = self.hash[(key + j) % len];
            if start != EMPTY && self.next[start] != EMPTY {
                break;
            }
        }
        start = self.prev[start];
        let mut e = start;

        while p.orient(&points[e], &points[self.next[e]]) <= 0. {
            work.take()?;
            e = self.next[e];
            if e == start {
                return Ok((EMPTY, false));
            }
        }
        Ok((e, e == start))
    }
}

fn calc_bbox_center(points: &[Point], work: &mut Work<'_>) -> anyhow::Result<Point> {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for p in points {
        work.take()?;
        if p.x < min_x {
            min_x = p.x;
        }
        if p.y < min_y {
            min_y = p.y;
        }
        if p.x > max_x {
            max_x = p.x;
        }
        if p.y > max_y {
            max_y = p.y;
        }
    }
    Ok(Point {
        x: (min_x + max_x) / 2.0,
        y: (min_y + max_y) / 2.0,
    })
}

// Returns the index of the point closest to `p0`, skipping any point that coincides
// with `p0` (distance 0). The zero-distance filter both excludes `p0` itself when
// `p0` is a point in the slice (the second seed-selection call) and guards against
// degenerate duplicate-coordinate inputs.
fn find_closest_point(
    points: &[Point],
    p0: &Point,
    work: &mut Work<'_>,
) -> anyhow::Result<Option<usize>> {
    let mut min_dist = f64::INFINITY;
    let mut k: usize = 0;
    for (i, p) in points.iter().enumerate() {
        work.take()?;
        let d = p0.dist2(p);
        if d > 0.0 && d < min_dist {
            k = i;
            min_dist = d;
        }
    }
    if min_dist == f64::INFINITY {
        Ok(None)
    } else {
        Ok(Some(k))
    }
}

fn find_seed_triangle(
    points: &[Point],
    work: &mut Work<'_>,
) -> anyhow::Result<Option<(usize, usize, usize)>> {
    // pick a seed point close to the center
    let bbox_center = calc_bbox_center(points, work)?;
    let Some(i0) = find_closest_point(points, &bbox_center, work)? else {
        return Ok(None);
    };
    let p0 = &points[i0];

    // find the point closest to the seed
    let Some(i1) = find_closest_point(points, p0, work)? else {
        return Ok(None);
    };
    let p1 = &points[i1];

    // find the third point which forms the smallest circumcircle with the first two
    let mut min_radius = f64::INFINITY;
    let mut i2: usize = 0;
    for (i, p) in points.iter().enumerate() {
        work.take()?;
        if i == i0 || i == i1 {
            continue;
        }
        let r = p0.circumradius2(p1, p);
        if r < min_radius {
            i2 = i;
            min_radius = r;
        }
    }

    if min_radius == f64::INFINITY {
        Ok(None)
    } else {
        // swap the order of the seed points for counter-clockwise orientation
        Ok(Some(if p0.orient(p1, &points[i2]) > 0. {
            (i0, i2, i1)
        } else {
            (i0, i1, i2)
        }))
    }
}

// Preserve JS quicksort tie ordering, which affects side-label propagation.
fn sortf(f: &mut [(usize, f64)], work: &mut Work<'_>) -> anyhow::Result<()> {
    if !f.is_empty() {
        quicksort(f, 0, f.len() - 1, work)?;
    }
    Ok(())
}
fn quicksort(
    f: &mut [(usize, f64)],
    left: usize,
    right: usize,
    work: &mut Work<'_>,
) -> anyhow::Result<()> {
    work.take()?;
    if right <= left {
        return Ok(());
    }
    if right - left <= 20 {
        for i in left + 1..=right {
            work.take()?;
            let temp = f[i];
            let mut j = i;
            while j > left && f[j - 1].1 > temp.1 {
                work.take()?;
                f[j] = f[j - 1];
                j -= 1;
            }
            f[j] = temp;
        }
    } else {
        let median = (left + right) / 2;
        let mut i = left + 1;
        let mut j = right;
        f.swap(median, i);
        if f[left].1 > f[right].1 {
            f.swap(left, right);
        }
        if f[i].1 > f[right].1 {
            f.swap(i, right);
        }
        if f[left].1 > f[i].1 {
            f.swap(left, i);
        }
        let temp = f[i];
        loop {
            work.take()?;
            loop {
                work.take()?;
                i += 1;
                if f[i].1 >= temp.1 {
                    break;
                }
            }
            loop {
                work.take()?;
                j -= 1;
                if f[j].1 <= temp.1 {
                    break;
                }
            }
            if j < i {
                break;
            }
            f.swap(i, j);
        }
        f[left + 1] = f[j];
        f[j] = temp;
        if right + 1 - i >= j - left {
            quicksort(f, i, right, work)?;
            quicksort(f, left, j - 1, work)?;
        } else {
            quicksort(f, left, j - 1, work)?;
            quicksort(f, i, right, work)?;
        }
    }
    Ok(())
}

/// Order collinear points by dx (or dy if all x are identical) and return the list as a hull
fn handle_collinear_points(points: &[Point], work: &mut Work<'_>) -> anyhow::Result<Triangulation> {
    let (x, y) = match points.first() {
        Some(p) => (p.x, p.y),
        None => return Ok(Triangulation::new(0)),
    };

    let mut dist: Vec<_> = points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let d = p.x - x;
            work.take()?;
            Ok((i, if d == 0.0 { p.y - y } else { d }))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    sortf(&mut dist, work)?;

    let mut triangulation = Triangulation::new(0);
    let mut d0 = f64::NEG_INFINITY;
    for (i, distance) in dist {
        work.take()?;
        if distance > d0 {
            triangulation.hull.push(i);
            d0 = distance;
        }
    }

    Ok(triangulation)
}

/// Triangulate a set of 2D points.
/// Returns the triangulation for the input points.
/// For the degenerated case when all points are collinear, returns an empty triangulation where all points are in the hull.
pub fn triangulate(points: &[Point]) -> Triangulation {
    triangulate_inner(points, &mut Work(None)).expect("unmetered triangulation cannot exhaust work")
}

pub(super) fn triangulate_cancellable(
    points: &[Point],
    take: &mut dyn FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<Triangulation> {
    triangulate_inner(points, &mut Work(Some(take)))
}

fn triangulate_inner(points: &[Point], work: &mut Work<'_>) -> anyhow::Result<Triangulation> {
    work.take()?;
    let Some((i0, i1, i2)) = find_seed_triangle(points, work)? else {
        return handle_collinear_points(points, work);
    };

    let n = points.len();
    let center = points[i0].circumcenter(&points[i1], &points[i2]);

    let mut triangulation = Triangulation::new(n);
    triangulation.add_triangle(i0, i1, i2, EMPTY, EMPTY, EMPTY);

    // sort the points by distance from the seed triangle circumcenter
    let mut dists: Vec<_> = points
        .iter()
        .enumerate()
        .map(|(i, point)| {
            work.take()?;
            Ok((i, center.dist2(point)))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;

    sortf(&mut dists, work)?;

    let mut hull = Hull::new(n, center, i0, i1, i2, points);

    // skip near-duplicates by comparing against the last *kept* point, matching
    // the canonical JS impl (comparing against the immediate predecessor in sort
    // order would diverge across transitive near-duplicates).
    let mut prev_kept: Option<&Point> = None;

    for &(i, _) in &dists {
        work.take()?;
        let p = &points[i];

        // skip near-duplicates
        if prev_kept.is_some_and(|q| p.nearly_equals(q)) {
            continue;
        }
        prev_kept = Some(p);

        // skip seed triangle points
        if i == i0 || i == i1 || i == i2 {
            continue;
        }

        // find a visible edge on the convex hull using edge hash
        let (mut e, walk_back) = hull.find_visible_edge(p, points, work)?;
        if e == EMPTY {
            continue; // likely a near-duplicate point; skip it
        }

        // add the first triangle from the point
        let t = triangulation.add_triangle(e, i, hull.next[e], EMPTY, EMPTY, hull.tri[e]);

        // recursively flip triangles from the point until they satisfy the Delaunay condition
        hull.tri[i] = triangulation.legalize(t + 2, points, &mut hull, work)?;
        hull.tri[e] = t; // keep track of boundary triangles on the hull

        // walk forward through the hull, adding more triangles and flipping recursively
        let mut n = hull.next[e];
        loop {
            work.take()?;
            let q = hull.next[n];
            if p.orient(&points[n], &points[q]) <= 0. {
                break;
            }
            let t = triangulation.add_triangle(n, i, q, hull.tri[i], EMPTY, hull.tri[n]);
            hull.tri[i] = triangulation.legalize(t + 2, points, &mut hull, work)?;
            hull.next[n] = EMPTY; // mark as removed
            n = q;
        }

        // walk backward from the other side, adding more triangles and flipping
        if walk_back {
            loop {
                work.take()?;
                let q = hull.prev[e];
                if p.orient(&points[q], &points[e]) <= 0. {
                    break;
                }
                let t = triangulation.add_triangle(q, i, e, EMPTY, hull.tri[e], hull.tri[q]);
                triangulation.legalize(t + 2, points, &mut hull, work)?;
                hull.tri[q] = t;
                hull.next[e] = EMPTY; // mark as removed
                e = q;
            }
        }

        // update the hull indices
        hull.prev[i] = e;
        hull.next[i] = n;
        hull.prev[n] = i;
        hull.next[e] = i;
        hull.start = e;

        // save the two new edges in the hash table
        hull.hash_edge(p, i);
        hull.hash_edge(&points[e], e);
    }

    // expose hull as a vector of point indices
    let mut e = hull.start;
    loop {
        work.take()?;
        triangulation.hull.push(e);
        e = hull.next[e];
        if e == hull.start {
            break;
        }
    }

    triangulation.triangles.shrink_to_fit();
    triangulation.halfedges.shrink_to_fit();

    Ok(triangulation)
}
