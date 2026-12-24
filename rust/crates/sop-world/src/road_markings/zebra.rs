//! Source ground.ts crossingHits/roadSpan/zebras/tactile. Borrowed actual
//! footprints and street order; every loop charges bounded worker work.
use crate::bounded::{Polygon, in_polygon};
use anyhow::{Result, ensure};
use std::ops::Range;
pub type Point = [f64; 2];
pub struct Edge<'a> {
    pub pts: Vec<Point>,
    pub width: f64,
    pub hw: &'a str,
    pub bridge: bool,
    pub tunnel: bool,
}
#[derive(Clone)]
pub struct End<'a> {
    pub at: Point,
    pub out: Point,
    pub along: Point,
    pub width: f64,
    pub hw: &'a str,
}
pub struct Output<'a> {
    pub bars: Vec<Vec<Point>>,
    pub ends: Vec<End<'a>>,
    pub studs: Vec<Polygon>,
    pub ribs: Vec<Polygon>,
    pub stone_studs: Vec<Polygon>,
    pub stone_ribs: Vec<Polygon>,
    pub work: u64,
}
// Complete typed maximum, including the previous largest Vec during one
// reserve_exact growth, borrowed polygon refs, all escape paths and headers.
// This is an actual worker loan, not a second persistent/cache owner.
pub const SCRATCH: usize = 2 * 8192 * std::mem::size_of::<Hit<'static>>()
    + 2048 * std::mem::size_of::<Point>()
    + 4096 * (std::mem::size_of::<Vec<Point>>() + 2 * std::mem::size_of::<Point>())
    + 4096 * std::mem::size_of::<End<'static>>()
    + 2 * 2048 * std::mem::size_of::<Zebra<'static>>()
    + 8192
        * (std::mem::size_of::<Polygon>()
            + std::mem::size_of::<Vec<Point>>()
            + 5 * std::mem::size_of::<Point>())
    + 65536 * std::mem::size_of::<f64>()
    + 2 * 32768 * std::mem::size_of::<[f64; 2]>()
    + 65536 * std::mem::size_of::<&Polygon>()
    + 4096;
const BAR: f64 = 0.5;
/// Half the length of a bar.
const HALF_LONG: f64 = 1.5;
const SQUARE: f64 = 0.8660254037844387;
/// One painted crossing: bars along the street `road`, set side by side from
/// `at + axis * lo` to `at + axis * hi`.
#[derive(Clone)]
struct Zebra<'a> {
    way: usize,
    at: Point,
    road: Point,
    axis: Point,
    lo: f64,
    hi: f64,
    ends: [Option<End<'a>>; 2],
}
impl Zebra<'_> {
    /// How squarely the way crosses the street.
    fn square(&self) -> f64 {
        self.axis[1] * self.road[0] - self.axis[0] * self.road[1]
    }
    fn point(&self, t: f64) -> Point {
        [self.at[0] + self.axis[0] * t, self.at[1] + self.axis[1] * t]
    }
    fn width(&self) -> f64 {
        (self.hi - self.lo) * self.square() - 0.6
    }
    fn corners(&self) -> [Point; 4] {
        let [a, b] = [self.point(self.lo), self.point(self.hi)];
        let [x, y] = [self.road[0] * HALF_LONG, self.road[1] * HALF_LONG];
        [[a[0] - x, a[1] - y], [a[0] + x, a[1] + y], [b[0] + x, b[1] + y], [b[0] - x, b[1] - y]]
    }
    /// The bars' middles, along the crossing.
    fn bars(&self) -> impl Iterator<Item = Point> + '_ {
        let k = self.square();
        let width = self.width();
        let n = ((width - BAR) / 1.).floor() as usize + 1;
        let first = self.lo * k + 0.3 + (width - (BAR + (n - 1) as f64)) / 2. + BAR / 2.;
        (0..n).map(move |i| self.point((first + i as f64) / k))
    }
}
fn bar_line([at, road]: [Point; 2]) -> [Point; 2] {
    let [x, y] = [road[0] * HALF_LONG, road[1] * HALF_LONG];
    [[at[0] - x, at[1] - y], [at[0] + x, at[1] + y]]
}
fn line_shape(line: &[Point]) -> [Point; 4] {
    let (a, b) = (line[0], line[1]);
    let u = unit(a, b);
    let [x, y] = [-u[1] * BAR / 2., u[0] * BAR / 2.];
    [[a[0] - x, a[1] - y], [b[0] - x, b[1] - y], [b[0] + x, b[1] + y], [a[0] + x, a[1] + y]]
}
fn bar_shape(bar: [Point; 2]) -> [Point; 4] {
    line_shape(&bar_line(bar))
}
/// Whether two convex shapes share more than their edges.
fn overlap(a: &[Point; 4], b: &[Point; 4]) -> bool {
    [a, b].into_iter().all(|shape| {
        (0..4).all(|i| {
            let (p, q) = (shape[i], shape[(i + 1) % 4]);
            let normal = [p[1] - q[1], q[0] - p[0]];
            let along = |s: &[Point; 4]| {
                s.iter().map(|c| c[0] * normal[0] + c[1] * normal[1])
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
            };
            let ((a0, a1), (b0, b1)) = (along(a), along(b));
            let slack = 0.01 * normal[0].hypot(normal[1]);
            a0 + slack < b1 && b0 + slack < a1
        })
    })
}
/// A way that meets several streets inside one junction, or both carriageways
/// of one street, is a single crossing from kerb to kerb. Its hits lie too far
/// apart to be the same place, and each would be painted across the other.
fn join<'a>(a: &Zebra<'a>, b: &Zebra<'a>, road: &[&Polygon], m: &mut Meter<'_>) -> Result<Option<Zebra<'a>>> {
    let turn = a.axis[0] * b.axis[0] + a.axis[1] * b.axis[1];
    if turn.abs() < std::f64::consts::FRAC_1_SQRT_2 {
        return Ok(None);
    }
    // The outer kerbs are the two ends that lie farthest apart.
    let mut best = (0., 0, 0);
    for i in 0..2 {
        for j in 0..2 {
            let p = a.point([a.lo, a.hi][i]);
            let q = b.point([b.lo, b.hi][j]);
            let d = (q[0] - p[0]).hypot(q[1] - p[1]);
            if d > best.0 {
                best = (d, i, j);
            }
        }
    }
    let (length, i, j) = best;
    let (mut from, mut to) = (a.point([a.lo, a.hi][i]), b.point([b.lo, b.hi][j]));
    let mut ends = [a.ends[i].clone(), b.ends[j].clone()];
    // One crossing never swallows a refuge or a corner of the pavement.
    let steps = length.ceil().max(2.) as usize;
    for step in 1..steps {
        let t = step as f64 / steps as f64;
        if !in_road(road, [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t], m)? {
            return Ok(None);
        }
    }
    let same = if a.road[0] * b.road[0] + a.road[1] * b.road[1] < 0. { -1. } else { 1. };
    let mut street = unit([0., 0.], [a.road[0] + same * b.road[0], a.road[1] + same * b.road[1]]);
    let mut axis = unit(from, to);
    if axis[1] * street[0] - axis[0] * street[1] < 0. {
        std::mem::swap(&mut from, &mut to);
        ends.swap(0, 1);
        axis = [-axis[0], -axis[1]];
    }
    // The kerbs decide where the crossing runs, so turn the bars and not the way.
    if !(0.5..=SQUARE).contains(&(axis[1] * street[0] - axis[0] * street[1])) {
        street = [axis[1], -axis[0]];
    }
    let out = Zebra { way: a.way, at: from, road: street, axis, lo: 0., hi: length, ends };
    Ok((BAR..=40.).contains(&out.width()).then_some(out))
}
struct Meter<'a> {
    work: u64,
    limit: u64,
    cancel: &'a dyn Fn() -> bool,
}
impl Meter<'_> {
    fn take(&mut self, n: usize) -> Result<()> {
        ensure!(!(self.cancel)(), "crossing cancelled");
        self.work = self
            .work
            .checked_add(n as u64)
            .ok_or_else(|| anyhow::anyhow!("crossing work overflow"))?;
        ensure!(self.work <= self.limit, "crossing work bound");
        Ok(())
    }
}
fn push<T>(v: &mut Vec<T>, value: T, max: usize) -> Result<()> {
    ensure!(v.len() < max, "crossing complete output bound");
    if v.len() == v.capacity() {
        let extra = 64.min(max - v.len());
        v.try_reserve_exact(extra)?;
        ensure!(v.capacity() <= max, "crossing exact capacity");
    }
    v.push(value);
    Ok(())
}
fn unit(a: Point, b: Point) -> Point {
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let len = if len == 0. { 1. } else { len };
    [(b[0] - a[0]) / len, (b[1] - a[1]) / len]
}
fn dist(p: Point, a: Point, b: Point) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l = dx * dx + dy * dy;
    let t =
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / if l == 0. { 1. } else { l }).clamp(0., 1.);
    (p[0] - a[0] - dx * t).hypot(p[1] - a[1] - dy * t)
}
fn cross(a: Point, b: Point, c: Point, d: Point) -> Option<Point> {
    let rx = b[0] - a[0];
    let ry = b[1] - a[1];
    let sx = d[0] - c[0];
    let sy = d[1] - c[1];
    let den = rx * sy - ry * sx;
    if den.abs() < 1e-9 {
        return None;
    }
    let t = ((c[0] - a[0]) * sy - (c[1] - a[1]) * sx) / den;
    let u = ((c[0] - a[0]) * ry - (c[1] - a[1]) * rx) / den;
    ((0. ..=1.).contains(&t) && (0. ..=1.).contains(&u)).then_some([a[0] + rx * t, a[1] + ry * t])
}
struct Hit<'a> {
    at: Point,
    road: Point,
    along: Point,
    width: f64,
    hw: &'a str,
}
fn hits<'a>(pts: &[Point], edges: &[Edge<'a>], m: &mut Meter<'_>) -> Result<Vec<Hit<'a>>> {
    let mut hits = Vec::new();
    for e in edges.iter().filter(|e| !e.bridge && !e.tunnel) {
        for p in pts.windows(2) {
            for q in e.pts.windows(2) {
                m.take(1)?;
                if let Some(at) = cross(p[0], p[1], q[0], q[1]) {
                    push(
                        &mut hits,
                        Hit {
                            at,
                            road: unit(q[0], q[1]),
                            along: unit(p[0], p[1]),
                            width: e.width,
                            hw: e.hw,
                        },
                        8192,
                    )?;
                }
            }
        }
    }
    if !hits.is_empty() || pts.len() < 2 {
        return Ok(hits);
    }
    let mid = pts[(pts.len() - 1) / 2];
    let next = pts[(pts.len() - 1) / 2 + 1];
    let mut best = None;
    let mut best_d = f64::INFINITY;
    for e in edges.iter().filter(|e| !e.bridge && !e.tunnel) {
        for q in e.pts.windows(2) {
            m.take(1)?;
            let d = dist(mid, q[0], q[1]);
            if d >= best_d || d > e.width / 2. + 3. {
                continue;
            }
            let a = q[0];
            let b = q[1];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let l = dx * dx + dy * dy;
            let t = (((mid[0] - a[0]) * dx + (mid[1] - a[1]) * dy) / if l == 0. { 1. } else { l })
                .clamp(0., 1.);
            best_d = d;
            best = Some(Hit {
                at: [a[0] + dx * t, a[1] + dy * t],
                road: unit(a, b),
                along: unit(mid, next),
                width: e.width,
                hw: e.hw,
            });
        }
    }
    if let Some(h) = best {
        push(&mut hits, h, 8192)?;
    }
    Ok(hits)
}
fn span(road: &[&Polygon], p: Point, a: Point, m: &mut Meter<'_>) -> Result<Option<[f64; 2]>> {
    let mut spans = Vec::<[f64; 2]>::new();
    for rings in road {
        let mut ts = Vec::new();
        for ring in rings.iter() {
            for (i, b) in ring.iter().enumerate() {
                m.take(1)?;
                let c = ring[(i + 1) % ring.len()];
                let ex = c[0] - b[0];
                let ey = c[1] - b[1];
                let den = a[0] * ey - a[1] * ex;
                if den.abs() < 1e-9 {
                    continue;
                }
                let u = ((b[0] - p[0]) * a[1] - (b[1] - p[1]) * a[0]) / den;
                if !(0. ..1.).contains(&u) {
                    continue;
                }
                push(
                    &mut ts,
                    ((b[0] - p[0]) * ey - (b[1] - p[1]) * ex) / den,
                    65536,
                )?;
            }
        }
        ts.sort_unstable_by(f64::total_cmp);
        for pair in ts.as_chunks::<2>().0 {
            push(&mut spans, [pair[0], pair[1]], 32768)?;
        }
    }
    spans.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    let mut merged = Vec::<[f64; 2]>::new();
    for sp in spans {
        if let Some(last) = merged.last_mut().filter(|last| sp[0] <= last[1] + 0.3) {
            last[1] = last[1].max(sp[1]);
        } else {
            push(&mut merged, sp, 32768)?;
        }
    }
    Ok(merged
        .into_iter()
        .find(|[lo, hi]| *lo <= 0.3 && *hi >= -0.3))
}
fn in_road(road: &[&Polygon], p: Point, m: &mut Meter<'_>) -> Result<bool> {
    for r in road {
        m.take(r.iter().map(Vec::len).sum())?;
        if in_polygon(r, p[0], p[1]) {
            return Ok(true);
        }
    }
    Ok(false)
}
fn rect(p: Point, u: Point, len: f64, width: f64) -> Polygon {
    let v = [-u[1], u[0]];
    let a = len / 2.;
    let b = width / 2.;
    let corners = [
        [p[0] - u[0] * a - v[0] * b, p[1] - u[1] * a - v[1] * b],
        [p[0] + u[0] * a - v[0] * b, p[1] + u[1] * a - v[1] * b],
        [p[0] + u[0] * a + v[0] * b, p[1] + u[1] * a + v[1] * b],
        [p[0] - u[0] * a + v[0] * b, p[1] - u[1] * a + v[1] * b],
    ];
    vec![vec![
        corners[0], corners[1], corners[2], corners[3], corners[0],
    ]]
}
fn tactile(
    surveyed: &[super::TactileEnd],
    out: &mut Output<'_>,
    blocked: &mut impl FnMut(Point, u64, &mut u64) -> Result<bool>,
    m: &mut Meter<'_>,
) -> Result<()> {
    for e in &out.ends {
        m.take(surveyed.len())?;
        let tag = surveyed.iter().find(|p| (p.at[0]-e.at[0]).abs()<1e-6 && (p.at[1]-e.at[1]).abs()<1e-6);
        if tag.is_some_and(|p|p.skip) { continue; }
        let stone = tag.is_some_and(|p|p.stone);
        let at = |d: f64, s: f64| {
            [
                e.at[0] + e.out[0] * d + e.along[0] * s,
                e.at[1] + e.out[1] * d + e.along[1] * s,
            ]
        };
        let mut test = |d, s| {
            m.take(1)?;
            blocked(at(d, s), m.limit, &mut m.work)
        };
        let mut kerb = 0.;
        while kerb < 3. && test(kerb + 0.05, 0.)? {
            kerb += 0.1;
        }
        let w0 = kerb + 0.25;
        let w1 = w0 + 0.4;
        let mut clear = |s| -> Result<bool> { Ok(!test(w0 + 0.05, s)? && !test(w1 - 0.05, s)?) };
        let mut left = e.width / 2.;
        let mut right = e.width / 2.;
        while left > 0. && !clear(-left)? {
            left -= 0.1;
        }
        while right > 0. && !clear(right)? {
            right -= 0.1;
        }
        if left + right < 1.2 || !clear(0.)? {
            continue;
        }
        push(
            if stone { &mut out.stone_studs } else { &mut out.studs },
            rect(
                at((w0 + w1) / 2., (right - left) / 2.),
                e.along,
                left + right,
                0.4,
            ),
            2048,
        )?;
        let mut reach = w1;
        while reach < 4.
            && !test(reach + 0.25, 0.)?
            && !test(reach + 0.25, 0.4)?
            && !test(reach + 0.25, -0.4)?
        {
            reach += 0.25;
        }
        if reach - w1 >= 0.75 {
            push(
                if stone { &mut out.stone_ribs } else { &mut out.ribs },
                rect(at((w1 + reach) / 2., 0.), e.out, reach - w1, 0.8),
                2048,
            )?;
        }
    }
    Ok(())
}
pub struct Input<'a, 's> {
    pub crossings: &'a [Vec<Point>],
    pub edges: &'a [Edge<'s>],
    pub road: &'a [&'a Polygon],
    pub box_: [f64; 4],
}
pub(super) fn prepare<'a>(
    surveyed: &[super::TactileEnd],
    input: Input<'_, 'a>,
    work: u64,
    cancel: &dyn Fn() -> bool,
    mut blocked: impl FnMut(Point, u64, &mut u64) -> Result<bool>,
) -> Result<Output<'a>> {
    let mut out = crossings(input, work, cancel)?;
    let mut m = Meter { work: out.work, limit: work.min(20_000_000), cancel };
    tactile(surveyed, &mut out, &mut blocked, &mut m)?;
    out.work = m.work;
    Ok(out)
}

pub(crate) fn crossings<'a>(
    input: Input<'_, 'a>,
    work: u64,
    cancel: &dyn Fn() -> bool,
) -> Result<Output<'a>> {
    ensure!(!cancel(), "crossing cancelled before preparation");
    let Input {
        crossings,
        edges,
        road,
        box_,
    } = input;
    ensure!(
        crossings.len() <= 4096 && crossings.iter().map(Vec::len).sum::<usize>() <= 16384,
        "crossing input bound"
    );
    ensure!(
        road.iter()
            .flat_map(|p| p.iter())
            .map(Vec::len)
            .sum::<usize>()
            <= 65536,
        "crossing road corners"
    );
    ensure!(
        edges.len() <= 16384 && edges.iter().map(|e| e.pts.len()).sum::<usize>() <= 65536,
        "crossing street spans"
    );
    ensure!(
        crossings
            .iter()
            .flatten()
            .flatten()
            .chain(edges.iter().flat_map(|e| e.pts.iter().flatten()))
            .all(|v| v.is_finite() && v.abs() < 1e7),
        "crossing source coordinate"
    );
    ensure!(
        edges
            .iter()
            .all(|e| e.width.is_finite() && e.width > 0. && e.width <= 100.),
        "crossing actual street width"
    );
    let mut m = Meter {
        work: 0,
        limit: work.min(20_000_000),
        cancel,
    };
    let mut out = Output {
        bars: Vec::new(),
        ends: Vec::new(),
        stone_studs: Vec::new(),
        stone_ribs: Vec::new(),
        studs: Vec::new(),
        ribs: Vec::new(),
        work: 0,
    };
    let mut done = Vec::<Point>::new();
    let mut zebras = Vec::<Zebra<'a>>::new();
    for (way, pts) in crossings.iter().enumerate() {
        let before = zebras.len();
        for hit in hits(pts, edges, &mut m)? {
            m.take(done.len())?;
            if done
                .iter()
                .any(|q| (q[0] - hit.at[0]).hypot(q[1] - hit.at[1]) < 2.5)
            {
                continue;
            }
            push(&mut done, hit.at, 2048)?;
            let [px, py] = hit.at;
            let [rx, ry] = hit.road;
            let [nx, ny] = [-ry, rx];
            let [mut ax, mut ay] = hit.along;
            if ax * nx + ay * ny < 0. {
                ax = -ax;
                ay = -ay;
            }
            let square = ax * nx + ay * ny;
            if !(0.5..=SQUARE).contains(&square) {
                ax = nx;
                ay = ny;
            }
            let k = ax * nx + ay * ny;
            ensure!(
                k.is_finite() && k > 0.,
                "crossing nondegenerate Source street"
            );
            let half = hit.width / 2. / k;
            let sp = span(road, hit.at, [ax, ay], &mut m)?.unwrap_or([-half, half]);
            let off = |t: f64| {
                let x = px + ax * t;
                let y = py + ay * t;
                x < box_[0] + 0.5 || x > box_[2] - 0.5 || y < box_[1] + 0.5 || y > box_[3] - 0.5
            };
            let mut lo = if off(sp[0]) { sp[0].min(-half) } else { sp[0] };
            let mut hi = if off(sp[1]) { sp[1].max(half) } else { sp[1] };
            let reach = (hit.width / 2. + 2.) / k;
            lo = lo.max(-reach);
            hi = hi.min(reach);
            let width = (hi - lo) * k - 0.6;
            if !(BAR..=40.).contains(&width) {
                continue;
            }
            let mut ends = [None, None];
            for (end, (t0, sx)) in ends.iter_mut().zip([(lo, -1.), (hi, 1.)]) {
                let mut t = t0 * k;
                while t * sx < t0 * k * sx + 4.
                    && in_road(road, [px + ax * t / k, py + ay * t / k], &mut m)?
                {
                    t += sx * 0.1;
                }
                if !off(t / k) && !in_road(road, [px + ax * t / k, py + ay * t / k], &mut m)? {
                    *end = Some(End {
                        at: [px + ax * t / k, py + ay * t / k],
                        out: [sx * ax, sx * ay],
                        along: [rx, ry],
                        width: 3.,
                        hw: hit.hw,
                    });
                }
            }
            push(
                &mut zebras,
                Zebra { way, at: hit.at, road: hit.road, axis: [ax, ay], lo, hi, ends },
                2048,
            )?;
        }
        let mut i = before;
        while i < zebras.len() {
            let mut joined = None;
            for j in i + 1..zebras.len() {
                m.take(1)?;
                if overlap(&zebras[i].corners(), &zebras[j].corners())
                    && let Some(one) = join(&zebras[i], &zebras[j], road, &mut m)?
                {
                    joined = Some((j, one));
                    break;
                }
            }
            if let Some((j, one)) = joined {
                zebras[i] = one;
                zebras.remove(j);
                i = before;
            } else {
                i += 1;
            }
        }
    }
    // Ways that still meet, at a corner or mapped twice, share the paint: the
    // longer crossing keeps its bars and the other one stops at them.
    let mut order = Vec::new();
    order.try_reserve_exact(zebras.len())?;
    order.extend(0..zebras.len());
    order.sort_by(|&a, &b| zebras[b].width().total_cmp(&zebras[a].width()).then(a.cmp(&b)));
    let mut painted = Vec::<Range<usize>>::new();
    painted.try_reserve_exact(zebras.len())?;
    for (rank, &z) in order.iter().enumerate() {
        let zebra = &zebras[z];
        let shape = zebra.corners();
        let start = out.bars.len();
        for at in zebra.bars() {
            m.take(1)?;
            let bar = [at, zebra.road];
            let mut covered = false;
            for (other, bars) in order[..rank].iter().zip(&painted) {
                m.take(1)?;
                if !overlap(&shape, &zebras[*other].corners()) {
                    continue;
                }
                m.take(bars.len())?;
                if out.bars[bars.clone()].iter().any(|b| overlap(&bar_shape(bar), &line_shape(b))) {
                    covered = true;
                    break;
                }
            }
            if !covered {
                push(&mut out.bars, bar_line(bar).to_vec(), 4096)?;
            }
        }
        painted.push(start..out.bars.len());
    }
    for zebra in zebras {
        for end in zebra.ends.into_iter().flatten() {
            push(&mut out.ends, end, 4096)?;
        }
    }
    out.work = m.work;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_holes_and_cancel_remain_real_geometry() -> Result<()> {
        let road = vec![
            vec![[-5., -2.], [5., -2.], [5., 2.], [-5., 2.]],
            vec![[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]],
        ];
        let polys = vec![&road];
        let mut meter = Meter {
            work: 0,
            limit: 20000,
            cancel: &|| false,
        };
        assert_eq!(span(&polys, [0., 0.], [1., 0.], &mut meter)?, None);
        assert!(!in_road(&polys, [0., 0.], &mut meter)?);
        assert!(in_road(&polys, [-3., 0.], &mut meter)?);
        assert!(
            prepare(
                &[],
                Input {
                    crossings: &[],
                    edges: &[],
                    road: &polys,
                    box_: [-10., -10., 10., 10.]
                },
                20000,
                &|| true,
                |_, _, _| Ok(false)
            )
            .is_err()
        );
        Ok(())
    }
    fn painted<'a>(crossings: &[Vec<Point>], edges: &[Edge<'a>], road: &Polygon) -> Result<Output<'a>> {
        super::crossings(Input { crossings, edges, road: &[road], box_: [-500., -500., 500., 500.] },
            100_000, &|| false)
    }
    fn street(pts: Vec<Point>, width: f64) -> Edge<'static> {
        Edge { pts, width, hw: "secondary", bridge: false, tunnel: false }
    }
    fn doubled(out: &Output<'_>) -> usize {
        let bars: Vec<_> = out.bars.iter().map(|b| line_shape(b)).collect();
        (0..bars.len()).flat_map(|i| (0..i).map(move |j| (i, j)))
            .filter(|&(i, j)| overlap(&bars[i], &bars[j])).count()
    }
    fn square(a: f64) -> Polygon {
        vec![vec![[-a, -a], [a, -a], [a, a], [-a, a]]]
    }
    #[test]
    fn one_street_keeps_its_plain_crossing() -> Result<()> {
        let road = vec![vec![[-50., -4.], [50., -4.], [50., 4.], [-50., 4.]]];
        let out = painted(&[vec![[0., -8.], [0., 8.]]], &[street(vec![[-50., 0.], [50., 0.]], 8.)], &road)?;
        assert_eq!((out.bars.len(), out.ends.len(), doubled(&out)), (7, 2, 0));
        assert!(out.bars.iter().all(|b| (b[0][1] - b[1][1]).abs() < 1e-9 && b[1][0] - b[0][0] == 3.));
        Ok(())
    }
    /// Nadrazni and Na Belidle: the way meets the centre lines of two streets
    /// 2.8 m apart, both inside one mouth of the junction.
    #[test]
    fn a_way_over_two_streets_of_a_junction_is_one_crossing() -> Result<()> {
        let way = vec![[0., 8.8], [2.34, 2.98], [3.54, 0.4], [7.29, -9.51]];
        let edges = [
            street(vec![[-9.93, 6.63], [-7.39, 4.69], [-1.62, 2.94], [2.34, 2.98], [6.82, 4.11]], 8.),
            street(vec![[1.1, -4.61], [2.1, -2.61], [3.54, 0.4], [4.72, 2.16], [6.82, 4.11]], 7.),
        ];
        let road = vec![vec![[-20., -5.2], [20., -5.2], [20., 7.4], [-20., 7.4]]];
        let out = painted(&[way], &edges, &road)?;
        assert_eq!(doubled(&out), 0);
        assert_eq!(out.ends.len(), 2);
        let middles: Vec<Point> = out.bars.iter()
            .map(|b| [b[0][0].midpoint(b[1][0]), b[0][1].midpoint(b[1][1])]).collect();
        for pair in middles.windows(3) {
            let step = |a: Point, b: Point| [b[0] - a[0], b[1] - a[1]];
            let (a, b) = (step(pair[0], pair[1]), step(pair[1], pair[2]));
            assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9, "one straight row: {middles:?}");
        }
        Ok(())
    }
    #[test]
    fn carriageways_share_a_crossing_and_a_refuge_splits_it() -> Result<()> {
        let edges = || [street(vec![[-50., 3.5], [50., 3.5]], 7.), street(vec![[50., -3.5], [-50., -3.5]], 7.)];
        let way = [vec![[0., -12.], [0., 12.]]];
        let open = vec![vec![[-50., -7.], [50., -7.], [50., 7.], [-50., 7.]]];
        let out = painted(&way, &edges(), &open)?;
        assert_eq!((out.bars.len(), out.ends.len(), doubled(&out)), (13, 2, 0));
        let mut split = open;
        split.push(vec![[-5., -1.], [5., -1.], [5., 1.], [-5., 1.]]);
        let out = painted(&way, &edges(), &split)?;
        assert_eq!((out.ends.len(), doubled(&out)), (4, 0));
        assert!(out.bars.iter().all(|b| b[0][1].abs() > 1.), "{:?}", out.bars);
        Ok(())
    }
    #[test]
    fn ways_that_meet_at_a_corner_or_repeat_do_not_paint_over_each_other() -> Result<()> {
        let edges = || [street(vec![[-50., 0.], [50., 0.]], 8.), street(vec![[0., -50.], [0., 50.]], 8.)];
        let corner = [vec![[3., -9.], [3., 9.]], vec![[-9., 3.], [9., 3.]]];
        let out = painted(&corner, &edges(), &square(5.))?;
        assert_eq!(doubled(&out), 0);
        assert!(out.bars.len() > 8);
        let twice = [vec![[20., -9.], [20., 9.]], vec![[22.6, -9.], [22.6, 9.]]];
        let road = vec![vec![[-50., -4.], [50., -4.], [50., 4.], [-50., 4.]]];
        assert_eq!(doubled(&painted(&twice, &edges(), &road)?), 0);
        Ok(())
    }
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    #[ignore = "requires SOP_TEST_PRAHA_DATA pointing to the production survey"]
    fn beta_crossings_are_painted_once() -> Result<()> {
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        let data = std::path::PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").unwrap());
        let index = crate::MapIndex::decode(&std::fs::read(data.join("index.json"))?)?;
        let tiles: Vec<_> = index.tiles.iter().map(|t| (t[0] as i32, t[1] as i32)).collect();
        let (next, bars, wrong) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) {
                scope.spawn(|| while let Some(&(i, j)) = tiles.get(next.fetch_add(1, Relaxed)) {
                    let raw = std::fs::read(data.join(format!("tiles/{i}_{j}.json"))).unwrap();
                    let t = crate::TileMetadata::decode(&raw, &index, i, j).unwrap();
                    if t.crossings.is_empty() { continue; }
                    let inputs = super::super::approaches(&t, true, 256 << 20, &|| false).unwrap();
                    let out = super::crossings(Input { crossings: &t.crossings, edges: &inputs.edges,
                        road: &inputs.road, box_: t.r#box }, 20_000_000, &|| false).unwrap();
                    bars.fetch_add(out.bars.len(), Relaxed);
                    let n = doubled(&out);
                    if n != 0 { eprintln!("wrong {i}_{j}: {n}"); wrong.fetch_add(n, Relaxed); }
                });
            }
        });
        eprintln!("{} tiles, {bars:?} bars", tiles.len());
        assert!(bars.load(Relaxed) > 0);
        assert_eq!(wrong.load(Relaxed), 0);
        Ok(())
    }
}
