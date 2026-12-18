//! Source ground.ts crossingHits/roadSpan/zebras/tactile. Borrowed actual
//! footprints and street order; every loop charges bounded worker work.
use crate::bounded::{Polygon, in_polygon};
use anyhow::{Result, ensure};
pub type Point = [f64; 2];
pub struct Edge<'a> {
    pub pts: Vec<Point>,
    pub width: f64,
    pub hw: &'a str,
    pub bridge: bool,
    pub tunnel: bool,
}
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
    + 8192
        * (std::mem::size_of::<Polygon>()
            + std::mem::size_of::<Vec<Point>>()
            + 5 * std::mem::size_of::<Point>())
    + 65536 * std::mem::size_of::<f64>()
    + 2 * 32768 * std::mem::size_of::<[f64; 2]>()
    + 65536 * std::mem::size_of::<&Polygon>()
    + 4096;
const BAR: f64 = 0.5;
const SQUARE: f64 = 0.8660254037844387;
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
    for pts in crossings {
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
            for (t0, sx) in [(lo, -1.), (hi, 1.)] {
                let mut t = t0 * k;
                while t * sx < t0 * k * sx + 4.
                    && in_road(road, [px + ax * t / k, py + ay * t / k], &mut m)?
                {
                    t += sx * 0.1;
                }
                if !off(t / k) && !in_road(road, [px + ax * t / k, py + ay * t / k], &mut m)? {
                    push(
                        &mut out.ends,
                        End {
                            at: [px + ax * t / k, py + ay * t / k],
                            out: [sx * ax, sx * ay],
                            along: [rx, ry],
                            width: 3.,
                            hw: hit.hw,
                        },
                        4096,
                    )?;
                }
            }
            let n = ((width - BAR) / 1.).floor() as usize + 1;
            let first = lo * k + 0.3 + (width - (BAR + (n - 1) as f64)) / 2. + BAR / 2.;
            for i in 0..n {
                m.take(1)?;
                let t = (first + i as f64) / k;
                let cx = px + ax * t;
                let cy = py + ay * t;
                push(
                    &mut out.bars,
                    vec![
                        [cx - rx * 1.5, cy - ry * 1.5],
                        [cx + rx * 1.5, cy + ry * 1.5],
                    ],
                    4096,
                )?;
            }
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
}
