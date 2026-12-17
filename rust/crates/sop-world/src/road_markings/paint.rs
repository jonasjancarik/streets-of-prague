//! Source ground.ts lane dividers, edge lines, turn arrows and parking bay paint.
//! All decisions are pure borrowed source geometry, with one bounded work/owner.
use crate::{
    bounded::{Polygon, in_polygon, in_ring},
    parking_inputs::Section,
    roads::Street,
    sign_placement::raw::JunctionTurns,
};
use anyhow::{Context, Result, ensure};
type Point = [f64; 2];
type Lines = Vec<Vec<Point>>;
pub(super) const SCRATCH: usize = 16 * 1024 * 1024;
const POINTS: usize = 131072;
const LINES: usize = 8192;
pub(super) struct Edge<'a> {
    pub raw: &'a Street,
    pub pts: Vec<Point>,
}
pub(super) struct Output {
    pub dashed: Vec<Vec<Point>>,
    pub solid: Vec<Vec<Point>>,
    pub arrows: Vec<Polygon>,
    pub bays: [Vec<Vec<Point>>; 4],
    pub work: u64,
    pub peak: usize,
}
struct Budget<'a> {
    work: u64,
    limit: u64,
    bytes: usize,
    byte_limit: usize,
    peak: usize,
    points: usize,
    cancel: &'a dyn Fn() -> bool,
}
impl Budget<'_> {
    fn take(&mut self, n: usize) -> Result<()> {
        self.work = self.work.checked_add(n as u64).context("road paint work")?;
        ensure!(
            self.work <= self.limit && !(self.cancel)(),
            "road paint work/cancel bound"
        );
        Ok(())
    }
    fn reserve<T>(&mut self, v: &mut Vec<T>, n: usize) -> Result<()> {
        if v.capacity() >= n {
            return Ok(());
        }
        let next = n.next_multiple_of(32);
        let old = v.capacity() * std::mem::size_of::<T>();
        let size = next
            .checked_mul(std::mem::size_of::<T>())
            .context("paint allocation")?;
        ensure!(
            self.bytes + size <= self.byte_limit,
            "road paint scratch before allocation"
        );
        self.peak = self.peak.max(self.bytes + size);
        v.try_reserve_exact(next - v.len())?;
        ensure!(v.capacity() == next, "paint exact capacity");
        self.bytes = self.bytes + size - old;
        Ok(())
    }
    fn push<T>(&mut self, v: &mut Vec<T>, value: T, max: usize) -> Result<()> {
        self.take(1)?;
        ensure!(v.len() < max, "road paint complete output count");
        self.reserve(v, v.len() + 1)?;
        v.push(value);
        Ok(())
    }
    fn point(&mut self, v: &mut Vec<Point>, p: Point) -> Result<()> {
        ensure!(
            p.iter().all(|v| v.is_finite() && v.abs() <= 1e7),
            "paint actual point"
        );
        self.points += 1;
        ensure!(self.points <= POINTS, "paint complete point count");
        self.push(v, p, POINTS)
    }
    fn copy(&mut self, p: &[Point]) -> Result<Vec<Point>> {
        let mut out = Vec::new();
        for &p in p {
            self.point(&mut out, p)?;
        }
        Ok(out)
    }
    fn line(&mut self, out: &mut Vec<Vec<Point>>, p: Vec<Point>) -> Result<()> {
        if p.len() > 1 {
            self.push(out, p, LINES)?;
        }
        Ok(())
    }
}
fn dist(p: Point, a: Point, c: Point) -> f64 {
    let d = [c[0] - a[0], c[1] - a[1]];
    let den = d[0] * d[0] + d[1] * d[1];
    let t = if den == 0. {
        0.
    } else {
        ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / den
    }
    .clamp(0., 1.);
    (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t)
}
fn len(p: &[Point], b: &mut Budget<'_>) -> Result<f64> {
    let mut n = 0.;
    for p in p.windows(2) {
        b.take(1)?;
        n += (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]);
    }
    Ok(n)
}
fn at(p: &[Point], s: f64, b: &mut Budget<'_>) -> Result<[f64; 3]> {
    let total = len(p, b)?;
    let mut left = s.clamp(0., total);
    for (i, q) in p.windows(2).enumerate() {
        b.take(1)?;
        let dx = q[1][0] - q[0][0];
        let dy = q[1][1] - q[0][1];
        let n = dx.hypot(dy);
        if left <= n || i == p.len() - 2 {
            let t = left / if n == 0. { 1. } else { n };
            return Ok([q[0][0] + dx * t, q[0][1] + dy * t, dy.atan2(dx)]);
        }
        left -= n;
    }
    anyhow::bail!("paint actual polyline missing segment")
}
fn offset(p: &[Point], d: f64, b: &mut Budget<'_>) -> Result<Vec<Point>> {
    let mut out = Vec::new();
    for (i, q) in p.iter().enumerate() {
        b.take(1)?;
        let a = p[i.saturating_sub(1)];
        let c = p[(i + 1).min(p.len() - 1)];
        let n = (c[0] - a[0]).hypot(c[1] - a[1]);
        let n = if n == 0. { 1. } else { n };
        b.point(
            &mut out,
            [q[0] + (c[1] - a[1]) / n * d, q[1] - (c[0] - a[0]) / n * d],
        )?;
    }
    Ok(out)
}
fn major(hw: &str) -> bool {
    matches!(
        hw,
        "motorway"
            | "trunk"
            | "primary"
            | "secondary"
            | "tertiary"
            | "motorway_link"
            | "trunk_link"
            | "primary_link"
            | "secondary_link"
            | "tertiary_link"
    )
}
fn edge_lines(hw: &str) -> bool {
    matches!(
        hw,
        "motorway" | "trunk" | "primary" | "motorway_link" | "trunk_link"
    )
}
pub(crate) fn cobbled(e: &Street) -> bool {
    matches!(
        e.surface.as_deref(),
        Some("sett" | "cobblestone" | "unhewn_cobblestone" | "paving_stones")
    )
}
fn width(e: &Street) -> Result<f64> {
    let w = e.width.context("paint source road width absent")?;
    ensure!(w.is_finite() && w > 0. && w <= 100., "paint source width");
    Ok(w)
}
fn lane_edge(e: &Street, w: f64) -> f64 {
    let Some(k) = e.kerb.and_then(|k| k[0]) else {
        return w / 2.;
    };
    let depth = match e.park.and_then(|p| p[0]) {
        Some(sop_core::network::ParkingOrientation::Parallel) => 2.,
        Some(
            sop_core::network::ParkingOrientation::Diagonal
            | sop_core::network::ParkingOrientation::Perpendicular,
        ) => 5.,
        _ => 0.,
    };
    let edge = k - depth;
    if (edge - w / 2.).abs() <= 2.5 {
        edge
    } else {
        w / 2.
    }
}
fn same(a: &Street, b: &Street) -> bool {
    a.u == b.u && a.v == b.v || a.u == b.v && a.v == b.u
}
fn off_other(
    line: Vec<Point>,
    own: usize,
    edges: &[Edge<'_>],
    b: &mut Budget<'_>,
) -> Result<Vec<Vec<Point>>> {
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in &line {
        b.take(1)?;
        bounds[0] = bounds[0].min(p[0]);
        bounds[1] = bounds[1].min(p[1]);
        bounds[2] = bounds[2].max(p[0]);
        bounds[3] = bounds[3].max(p[1]);
    }
    let mut others = Vec::new();
    let e = edges[own].raw;
    for (i, o) in edges.iter().enumerate() {
        b.take(1)?;
        if i == own || same(e, o.raw) || o.raw.bridge != e.bridge || o.raw.tunnel != e.tunnel {
            continue;
        }
        let r = width(o.raw)? / 2.;
        let mut hit = false;
        for p in &o.pts {
            b.take(1)?;
            if p[0] > bounds[0] - r - 30.
                && p[0] < bounds[2] + r + 30.
                && p[1] > bounds[1] - r - 30.
                && p[1] < bounds[3] + r + 30.
            {
                hit = true;
                break;
            }
        }
        if hit {
            b.push(&mut others, i, 8192)?;
        }
    }
    let mut out = Vec::new();
    if others.is_empty() {
        b.line(&mut out, line)?;
        return Ok(out);
    }
    let mut run = Vec::new();
    let mut straight = false;
    for q in line.windows(2) {
        let n = ((q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1]) / 2.)
            .ceil()
            .max(1.) as usize;
        ensure!(n <= 65536, "paint edge sampling count");
        for k in 0..n {
            b.take(1)?;
            let a = [
                q[0][0] + (q[1][0] - q[0][0]) * k as f64 / n as f64,
                q[0][1] + (q[1][1] - q[0][1]) * k as f64 / n as f64,
            ];
            let c = [
                q[0][0] + (q[1][0] - q[0][0]) * (k + 1) as f64 / n as f64,
                q[0][1] + (q[1][1] - q[0][1]) * (k + 1) as f64 / n as f64,
            ];
            let p = [(a[0] + c[0]) / 2., (a[1] + c[1]) / 2.];
            let mut covered = false;
            for &i in &others {
                for s in edges[i].pts.windows(2) {
                    b.take(1)?;
                    if dist(p, s[0], s[1]) < width(edges[i].raw)? / 2. - 0.6 {
                        covered = true;
                        break;
                    }
                }
                if covered {
                    break;
                }
            }
            if covered {
                b.line(&mut out, std::mem::take(&mut run))?;
            } else if run.is_empty() {
                b.point(&mut run, a)?;
                b.point(&mut run, c)?;
                straight = true;
            } else if straight && k > 0 {
                *run.last_mut().unwrap() = c;
            } else {
                b.point(&mut run, c)?;
                straight = true;
            }
        }
    }
    b.line(&mut out, run)?;
    Ok(out)
}
fn add_edge_lines(
    own: usize,
    right: f64,
    left: f64,
    edges: &[Edge<'_>],
    solid: &mut Vec<Vec<Point>>,
    b: &mut Budget<'_>,
) -> Result<()> {
    for d in [right - 0.4, left + 0.4] {
        let line = offset(&edges[own].pts, d, b)?;
        for p in off_other(line, own, edges, b)? {
            b.line(solid, p)?;
        }
    }
    Ok(())
}
fn roads(edges: &[Edge<'_>], trams: &[Vec<Point>], b: &mut Budget<'_>) -> Result<(Lines, Lines)> {
    let mut dashed = Vec::new();
    let mut solid = Vec::new();
    for (i, edge) in edges.iter().enumerate() {
        b.take(1)?;
        let e = edge.raw;
        let n = e.lanes.unwrap_or(0.);
        ensure!(
            n.is_finite() && (0. ..=64.).contains(&n),
            "paint lane count"
        );
        if cobbled(e) || !major(&e.hw) && n < 2. {
            continue;
        }
        let u = e.u.as_ref().context("paint actual u absent")?;
        let v = e.v.as_ref().context("paint actual v absent")?;
        if !e.oneway && u > v {
            continue;
        }
        let w = width(e)?;
        if e.oneway {
            let lanes = n.max(1.);
            let lw = w / lanes;
            let right = lane_edge(e, w);
            let left = (right - w).max(-e.kerb.and_then(|k| k[1]).unwrap_or(f64::INFINITY));
            let mut k = 1;
            while (k as f64) < lanes {
                let p = offset(&edge.pts, right - k as f64 * lw, b)?;
                b.line(&mut dashed, p)?;
                k += 1;
            }
            if edge_lines(&e.hw)
                || lanes > 1.
                || e.hw.ends_with("_link")
                || major(&e.hw)
                    && (e.maxspeed.unwrap_or(0.) >= 70.
                        || e.name.as_deref().is_none_or(str::is_empty))
            {
                add_edge_lines(i, right, left, edges, &mut solid, b)?;
            }
            continue;
        }
        let per = (n.max(2.) / 2.).floor().max(1.) as usize;
        let lw = w / (2 * per) as f64;
        let mut near = false;
        for &p in &[
            edge.pts[0],
            edge.pts[edge.pts.len() / 2],
            *edge.pts.last().unwrap(),
        ] {
            for tram in trams {
                for q in tram.windows(2) {
                    b.take(1)?;
                    if dist(p, q[0], q[1]) < 3. {
                        near = true;
                        break;
                    }
                }
                if near {
                    break;
                }
            }
            if near {
                break;
            }
        }
        if !near {
            if per >= 2 {
                for d in [0.15, -0.15] {
                    let p = offset(&edge.pts, d, b)?;
                    b.line(&mut solid, p)?;
                }
            } else {
                let p = b.copy(&edge.pts)?;
                b.line(&mut dashed, p)?;
            }
        }
        for k in 1..per {
            for d in [k as f64 * lw, -(k as f64) * lw] {
                let p = offset(&edge.pts, d, b)?;
                b.line(&mut dashed, p)?;
            }
        }
        if edge_lines(&e.hw) {
            add_edge_lines(i, w / 2., -w / 2., edges, &mut solid, b)?;
        }
    }
    Ok((dashed, solid))
}
fn poly(out: &mut Vec<Polygon>, p: Vec<Point>, b: &mut Budget<'_>) -> Result<()> {
    let mut rings = Vec::new();
    b.push(&mut rings, p, 1)?;
    b.push(out, rings, 8192)
}
fn arrows(
    edges: &[Edge<'_>],
    turns: &[JunctionTurns],
    box_: [f64; 4],
    b: &mut Budget<'_>,
) -> Result<Vec<Polygon>> {
    let mut out = Vec::new();
    for edge in edges {
        b.take(1)?;
        let e = edge.raw;
        if cobbled(e) || e.bridge || e.tunnel || edge.pts.len() < 2 {
            continue;
        }
        let v = e.v.as_ref().context("arrow actual node absent")?;
        let mut rows = None;
        for turn in turns {
            b.take(1 + turn.key.len())?;
            if turn.key.iter().copied().eq(v.encode_utf16()) {
                rows = Some(&turn.rows);
                break;
            }
        }
        let Some(rows) = rows else {
            continue;
        };
        let pts = &edge.pts;
        let a = pts[pts.len() - 2];
        let c = pts[pts.len() - 1];
        let heading = (c[1] - a[1]).atan2(c[0] - a[0]);
        let mut hit = None;
        for row in rows {
            b.take(1)?;
            let d = ((row.angle - heading) % (2. * std::f64::consts::PI)
                + 3. * std::f64::consts::PI)
                % (2. * std::f64::consts::PI)
                - std::f64::consts::PI;
            if d.abs() < 0.6 {
                hit = Some(row);
                break;
            }
        }
        let Some(hit) = hit else {
            continue;
        };
        b.take(hit.text.len())?;
        ensure!(
            hit.text.len() <= 4096,
            "arrow lane text bound before allocation"
        );
        let text_bound = hit.text.len() * 3 + 24;
        ensure!(
            b.bytes + text_bound <= b.byte_limit,
            "arrow text before allocation"
        );
        b.peak = b.peak.max(b.bytes + text_bound);
        b.bytes += text_bound;
        let mut tokens = String::new();
        tokens.try_reserve_exact(hit.text.len() * 3)?;
        for c in char::decode_utf16(hit.text.iter().copied()) {
            tokens.push(c.context("arrow exact UTF16 native admission")?);
        }
        ensure!(
            tokens.capacity() == hit.text.len() * 3,
            "arrow exact text capacity"
        );
        let lane_count = tokens.split('|').count();
        ensure!(lane_count <= 64, "arrow real lane bound");
        let w = width(e)?;
        let (right, left) = if e.oneway {
            let right = lane_edge(e, w);
            (
                right,
                (right - w).max(-e.kerb.and_then(|k| k[1]).unwrap_or(f64::INFINITY)),
            )
        } else {
            (w / 2., 0.)
        };
        let lw = (right - left) / lane_count as f64;
        let mut mouth = 0f64;
        for o in edges {
            b.take(1)?;
            if o.raw.u.as_ref() == Some(v) || o.raw.v.as_ref() == Some(v) {
                mouth = mouth.max(width(o.raw)? / 2.);
            }
        }
        let length = len(pts, b)?;
        let first = 6. + mouth;
        let second = first + 25.;
        let repeats = if length >= second + 15. {
            2
        } else if length >= first + 9. {
            1
        } else {
            0
        };
        for repeat in 0..repeats {
            let mut back = if repeat == 0 { first } else { second };
            let mut q = None;
            for pair in pts.windows(2).rev() {
                b.take(1)?;
                let dx = pair[1][0] - pair[0][0];
                let dy = pair[1][1] - pair[0][1];
                let n = dx.hypot(dy);
                if n >= back && n > 1e-6 {
                    q = Some([
                        pair[1][0] - dx / n * back,
                        pair[1][1] - dy / n * back,
                        dy.atan2(dx),
                    ]);
                    break;
                }
                back -= n;
            }
            let Some(q) = q else {
                continue;
            };
            if q[0] < box_[0] || q[0] >= box_[2] || q[1] < box_[1] || q[1] >= box_[3] {
                continue;
            }
            let (dx, dy) = (q[2].cos(), q[2].sin());
            for (i, tokens) in tokens.split('|').enumerate() {
                let mid = left + (i as f64 + 0.5) * lw;
                let p = |f: f64, r: f64| {
                    [
                        q[0] + dx * (f - 5.) + dy * (mid + r),
                        q[1] + dy * (f - 5.) - dx * (mid + r),
                    ]
                };
                let through = tokens
                    .split(';')
                    .any(|t| t.trim_matches(crate::sign_placement::ecma_space) == "through");
                let mut sides = [0.; 4];
                let mut side_count = 0;
                for t in tokens
                    .split(';')
                    .map(|t| t.trim_matches(crate::sign_placement::ecma_space))
                {
                    let side = match t {
                        "left" => Some(-1.),
                        "right" => Some(1.),
                        "slight_left" => Some(-0.5),
                        "slight_right" => Some(0.5),
                        _ => None,
                    };
                    if let Some(side) = side
                        && !sides[..side_count].contains(&side)
                    {
                        sides[side_count] = side;
                        side_count += 1;
                    }
                }
                if !through && side_count == 0 {
                    continue;
                }
                let shaft = if through { 3.7 } else { 2.58 };
                let corners = [p(0., -0.08), p(0., 0.08), p(shaft, 0.08), p(shaft, -0.08)];
                let pp = b.copy(&corners)?;
                poly(&mut out, pp, b)?;
                if through {
                    let pp = b.copy(&[p(shaft, -0.31), p(shaft, 0.31), p(5., 0.)])?;
                    poly(&mut out, pp, b)?;
                }
                for &s in &sides[..side_count] {
                    let a: f64 = if f64::abs(s) < 1. { 0.45 } else { 1. };
                    let ux = a.sin() * f64::signum(s);
                    let uf = a.cos();
                    let f0 = 2.5;
                    let f1 = f0 + uf * 1.1;
                    let r1 = ux * 1.1;
                    let nx = -uf;
                    let nf = ux;
                    let pp = b.copy(&[
                        p(f0 - nf * 0.08, -nx * 0.08),
                        p(f1 - nf * 0.08, r1 - nx * 0.08),
                        p(f1 + nf * 0.08, r1 + nx * 0.08),
                        p(f0 + nf * 0.08, nx * 0.08),
                    ])?;
                    poly(&mut out, pp, b)?;
                    let pp = b.copy(&[
                        p(f1 - nf * 0.31, r1 - nx * 0.31),
                        p(f1 + uf, r1 + ux),
                        p(f1 + nf * 0.31, r1 + nx * 0.31),
                    ])?;
                    poly(&mut out, pp, b)?;
                }
            }
        }
    }
    Ok(out)
}
fn zone(sections: &[Section], p: Point, b: &mut Budget<'_>) -> Result<Option<usize>> {
    for (i, s) in sections.iter().enumerate() {
        for poly in &s.polys {
            b.take(poly.iter().map(Vec::len).sum())?;
            if in_polygon(poly, p[0], p[1]) {
                return Ok(Some(i));
            }
        }
    }
    Ok(None)
}
fn bay_lines(
    ring: &[Point],
    edges: &[Edge<'_>],
    box_: [f64; 4],
    b: &mut Budget<'_>,
) -> Result<Vec<Vec<Point>>> {
    let mut area = 0.;
    for i in 0..ring.len() {
        b.take(1)?;
        let a = ring[i];
        let c = ring[(i + 1) % ring.len()];
        area += a[0] * c[1] - c[0] * a[1];
    }
    let turn = if area > 0. { 1. } else { -1. };
    let mut out = Vec::new();
    let mut run = Vec::new();
    for i in 0..ring.len() {
        b.take(1)?;
        let a = ring[i];
        let c = ring[(i + 1) % ring.len()];
        let mut painted = ![(0, box_[0]), (0, box_[2]), (1, box_[1]), (1, box_[3])]
            .iter()
            .any(|&(k, v)| (a[k] - v).abs() < 0.05 && (c[k] - v).abs() < 0.05);
        let dx = c[0] - a[0];
        let dy = c[1] - a[1];
        let length = dx.hypot(dy);
        painted &= length >= 0.05;
        let m = [(a[0] + c[0]) / 2., (a[1] + c[1]) / 2.];
        let mut best = f64::INFINITY;
        let mut hit = [0.; 4];
        if painted {
            for e in edges.iter().filter(|e| !e.raw.tunnel) {
                for s in e.pts.windows(2) {
                    b.take(1)?;
                    let ex = s[1][0] - s[0][0];
                    let ey = s[1][1] - s[0][1];
                    let l = ex * ex + ey * ey;
                    let t = (((m[0] - s[0][0]) * ex + (m[1] - s[0][1]) * ey)
                        / if l == 0. { 1. } else { l })
                    .clamp(0., 1.);
                    let p = [s[0][0] + ex * t, s[0][1] + ey * t];
                    let d = (m[0] - p[0]).hypot(m[1] - p[1]);
                    if d < best && d < width(e.raw)? / 2. + 8. {
                        best = d;
                        hit = [p[0], p[1], ex, ey];
                    }
                }
            }
            if best.is_finite()
                && (dx * hit[2] + dy * hit[3]).abs() / (length * hit[2].hypot(hit[3])) >= 0.85
            {
                b.take(ring.len())?;
                painted = turn * (dy * (hit[0] - m[0]) - dx * (hit[1] - m[1])) > 0.
                    || in_ring(ring, hit[0], hit[1]);
            }
        }
        if !painted {
            b.line(&mut out, std::mem::take(&mut run))?;
            continue;
        }
        if run.is_empty() {
            b.point(&mut run, a)?;
        }
        b.point(&mut run, c)?;
    }
    b.line(&mut out, run)?;
    Ok(out)
}
fn category(s: Option<&str>) -> Option<usize> {
    match s {
        Some("RES") => Some(0),
        Some("MIX") => Some(1),
        Some("VIS") => Some(2),
        None => Some(3),
        _ => None,
    }
}
fn parking(
    edges: &[Edge<'_>],
    original: &[Edge<'_>],
    mapped: &[Polygon],
    sections: &[Section],
    crossings: &[Vec<Point>],
    box_: [f64; 4],
    b: &mut Budget<'_>,
) -> Result<[Vec<Vec<Point>>; 4]> {
    let mut out = std::array::from_fn(|_| Vec::new());
    for poly in mapped {
        let ring = poly.first().context("parking area outer ring absent")?;
        ensure!(!ring.is_empty(), "parking paint empty ring");
        let mut p = [0., 0.];
        for q in ring {
            b.take(1)?;
            p[0] += q[0];
            p[1] += q[1];
        }
        p[0] /= ring.len() as f64;
        p[1] /= ring.len() as f64;
        let z = zone(sections, p, b)?;
        let Some(cat) = category(
            z.map(|i| sections[i].category.as_str())
                .filter(|s| !s.is_empty()),
        ) else {
            continue;
        };
        for line in bay_lines(ring, edges, box_, b)? {
            b.line(&mut out[cat], line)?;
        }
    }
    for edge in original {
        let e = edge.raw;
        let length = len(&edge.pts, b)?;
        if e.bridge || e.tunnel {
            continue;
        }
        let w = width(e)?;
        let carriage = e.kerb.and_then(|k| Some(w.min(k[0]? + k[1]?))).unwrap_or(w);
        let lanes = e.lanes.unwrap_or(0.);
        let lane = if !e.oneway && carriage < 4.6 {
            0.5f64.max(carriage / 2. - 0.95)
        } else if e.oneway {
            let n = lanes.max(1.);
            carriage / 2. - carriage / n * (((n - 1.) / 2.).floor() + 0.5)
        } else {
            let per = (lanes.max(2.) / 2.).floor().max(1.);
            (carriage / (2. * per) * (per - 0.5))
                .max(1.6)
                .min(carriage / 2. - 1.)
        };
        let lane = e
            .kerb
            .and_then(|k| k[0])
            .map_or(lane, |k| lane.min(0.5f64.max(k - 1.)));
        let lane_path = offset(&edge.pts, lane, b)?;
        if len(&lane_path, b)? < 30. {
            continue;
        }
        for side in if e.oneway { &[1., -1.][..] } else { &[1.][..] } {
            use sop_core::network::ParkingOrientation as O;
            let i = usize::from(*side < 0.);
            let tagged = e.park.and_then(|p| p[i]);
            let o = tagged.unwrap_or(
                if matches!(
                    e.hw.as_str(),
                    "motorway"
                        | "motorway_link"
                        | "trunk"
                        | "trunk_link"
                        | "primary_link"
                        | "secondary_link"
                        | "tertiary_link"
                ) {
                    O::No
                } else {
                    O::Parallel
                },
            );
            if o == O::No {
                continue;
            }
            let k = e.kerb.and_then(|k| k[i]);
            if tagged.is_none()
                && k.is_some()
                && e.oneway
                && lanes >= 2.
                && matches!(e.hw.as_str(), "primary" | "secondary")
                && k.unwrap() - lanes * 1.5 < 1.9
            {
                continue;
            }
            let kerb = k.map_or(
                w / 2.
                    + if o == O::Parallel {
                        -1.05
                    } else if o == O::Diagonal {
                        2.55
                    } else {
                        2.5
                    },
                |k| {
                    if o == O::Parallel {
                        k - 1.05
                    } else {
                        (k - 2.45).max(w / 2. + 2.55)
                    }
                },
            );
            if o == O::Parallel && (*side * kerb - lane).abs() < 2.3 {
                continue;
            }
            let off = (kerb - if o == O::Parallel { 1.05 } else { 2.3 }) * side;
            let span = length - 20.;
            let n = (span / 2.).ceil() as usize;
            ensure!(n <= 65536, "parking kerb steps");
            let mut run = Vec::new();
            let mut cat = None;
            for i in 0..=n {
                b.take(1)?;
                let q = at(&edge.pts, 10. + span * i as f64 / n as f64, b)?;
                let p = [q[0] + q[2].sin() * off, q[1] - q[2].cos() * off];
                let mut excluded =
                    p[0] < box_[0] || p[0] > box_[2] || p[1] < box_[1] || p[1] > box_[3];
                for s in sections.iter().filter(|s|s.bays.is_some()) {
                    for poly in &s.polys {
                        b.take(poly.iter().map(Vec::len).sum())?;
                        if in_polygon(poly,p[0],p[1]) {excluded=true;break;}
                    }
                    if excluded {break;}
                }
                for poly in mapped {
                    b.take(poly.iter().map(Vec::len).sum())?;
                    if in_polygon(poly, p[0], p[1]) {
                        excluded = true;
                        break;
                    }
                }
                if !excluded {
                    for crossing in crossings {
                        for s in crossing.windows(2) {
                            b.take(1)?;
                            if dist(p, s[0], s[1]) < 5. {
                                excluded = true;
                                break;
                            }
                        }
                        if excluded {
                            break;
                        }
                    }
                }
                let here = if excluded {
                    None
                } else {
                    zone(sections, p, b)?.map(|i| sections[i].category.as_str())
                };
                if here != cat {
                    if cat.is_some() && !run.is_empty() {
                        b.point(&mut run, p)?;
                    }
                    if let Some(c) = cat
                        && let Some(index) = category(Some(c))
                    {
                        b.line(&mut out[index], std::mem::take(&mut run))?;
                    }
                    run = Vec::new();
                    cat = here;
                }
                if cat.is_some() {
                    b.point(&mut run, p)?;
                }
            }
            if let Some(c) = cat
                && let Some(index) = category(Some(c))
            {
                b.line(&mut out[index], run)?;
            }
        }
    }
    Ok(out)
}
pub(super) struct Input<'a> {
    pub surveyed:bool,
    pub clipped: &'a [Edge<'a>],
    pub original: &'a [Edge<'a>],
    pub trams: &'a [Vec<Point>],
    pub turns: &'a [JunctionTurns],
    pub mapped: &'a [Polygon],
    pub sections: &'a [Section],
    pub crossings: &'a [Vec<Point>],
    pub box_: [f64; 4],
}
pub(super) fn prepare(input: Input<'_>, limit: u64, cancel: &dyn Fn() -> bool) -> Result<Output> {
    let mut b = Budget {
        work: 0,
        limit,
        bytes: 0,
        byte_limit: SCRATCH,
        peak: 0,
        points: 0,
        cancel,
    };
    ensure!(
        input.clipped.len() <= 8192
            && input.original.len() <= 8192
            && input.sections.len() <= 16384,
        "paint source counts"
    );
    for e in input.clipped.iter().chain(input.original) {
        ensure!(
            e.pts.len() >= 2 && e.pts.len() <= 16384,
            "paint source polyline count"
        );
        width(e.raw)?;
        for p in &e.pts {
            b.take(1)?;
            ensure!(
                p.iter().all(|v| v.is_finite() && v.abs() <= 1e7),
                "paint input finite"
            );
        }
    }
    let (dashed, solid) = if input.surveyed{(Vec::new(),Vec::new())}else{roads(input.clipped, input.trams, &mut b)?};
    let arrows = if input.surveyed{Vec::new()}else{arrows(input.original, input.turns, input.box_, &mut b)?};
    let bays = parking(
        input.clipped,
        input.original,
        input.mapped,
        input.sections,
        input.crossings,
        input.box_,
        &mut b,
    )?;
    Ok(Output {
        dashed,
        solid,
        arrows,
        bays,
        work: b.work,
        peak: b.peak,
    })
}
/// Source dashes restart once per polyline, and continue through every vertex.
pub(super) fn dash(
    lines: &[Vec<Point>],
    on: f64,
    off: f64,
    limit: u64,
    bytes: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<(Vec<Vec<Point>>, u64, usize)> {
    let mut b = Budget {
        work: 0,
        limit,
        bytes: 0,
        byte_limit: bytes.min(SCRATCH),
        peak: 0,
        points: 0,
        cancel,
    };
    let mut out = Vec::new();
    for line in lines {
        let mut drawing = true;
        let mut left = on;
        for pair in line.windows(2) {
            let mut a = pair[0];
            let end = pair[1];
            let mut seg = (end[0] - a[0]).hypot(end[1] - a[1]);
            while seg > 1e-6 {
                b.take(1)?;
                let step = seg.min(left);
                let t = step / seg;
                let c = [a[0] + (end[0] - a[0]) * t, a[1] + (end[1] - a[1]) * t];
                if drawing {
                    let p = b.copy(&[a, c])?;
                    b.line(&mut out, p)?;
                }
                a = c;
                seg -= step;
                left -= step;
                if left <= 1e-6 {
                    drawing = !drawing;
                    left = if drawing { on } else { off };
                }
            }
        }
    }
    Ok((out, b.work, b.peak))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_dash_phase_bends_and_cancellation_remain_exact() -> Result<()> {
        let lines = vec![vec![[0., 0.], [2., 0.], [2., 4.]]];
        let (out, work, _) = dash(&lines, 3., 6., 1000, SCRATCH, &|| false)?;
        assert_eq!(
            out,
            vec![vec![[0., 0.], [2., 0.]], vec![[2., 0.], [2., 1.]]]
        );
        assert!(work > 0);
        assert!(dash(&lines, 3., 6., 1, SCRATCH, &|| false).is_err());
        assert!(dash(&lines, 3., 6., 1000, 0, &|| false).is_err());
        assert!(dash(&lines, 3., 6., 1000, SCRATCH, &|| true).is_err());
        Ok(())
    }
    #[test]
    fn mapped_bays_preserve_tile_cuts_and_street_side() -> Result<()> {
        let raw: Street = serde_json::from_value(
            serde_json::json!({"id":"a","u":"1","v":"2","hw":"residential","width":6,"pts":[[0,0],[20,0]]}),
        )?;
        let edge = Edge {
            raw: &raw,
            pts: raw.pts.clone(),
        };
        let mut b = Budget {
            work: 0,
            limit: 10000,
            bytes: 0,
            byte_limit: SCRATCH,
            peak: 0,
            points: 0,
            cancel: &|| false,
        };
        let lines = bay_lines(
            &[[2., 3.], [18., 3.], [18., 5.], [2., 5.]],
            &[edge],
            [-1., -1., 30., 20.],
            &mut b,
        )?;
        assert_eq!(
            lines,
            vec![
                vec![[2., 3.], [18., 3.], [18., 5.]],
                vec![[2., 5.], [2., 3.]]
            ]
        );
        assert_eq!(category(Some("OTHER")), None);
        assert_eq!(category(None), Some(3));
        Ok(())
    }
}
