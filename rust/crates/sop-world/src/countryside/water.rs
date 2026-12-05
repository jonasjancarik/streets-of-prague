//! Bounded polygon union for Source water (one outer ring plus all holes).
//! Split real boundary intersections, keep only union boundaries and walk their
//! left faces. Refusal leaves the tile unpublished; no raster/surface substitute.
use super::{geometry::*, vector::Point};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
type Key = [i64; 2];
fn key(p: Point) -> Key {
    [(p[0] * 1e9).round() as i64, (p[1] * 1e9).round() as i64]
}
fn orient(a: Point, b: Point, c: Point) -> f64 {
    robust::orient2d(
        robust::Coord { x: a[0], y: a[1] },
        robust::Coord { x: b[0], y: b[1] },
        robust::Coord { x: c[0], y: c[1] },
    )
}
fn parameter(p: Point, a: Point, b: Point) -> f64 {
    let k = usize::from((b[1] - a[1]).abs() > (b[0] - a[0]).abs());
    (p[k] - a[k]) / (b[k] - a[k])
}
fn split(a: Point, b: Point, c: Point, d: Point) -> Vec<(f64, f64)> {
    if !meet(box_of(&[a, b]), box_of(&[c, d]), 0.) {
        return Vec::new();
    }
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let cross = |a: Point, b: Point| a[0] * b[1] - a[1] * b[0];
    let denominator = cross(r, s);
    if denominator == 0. {
        if orient(a, b, c) != 0. || orient(a, b, d) != 0. {
            return Vec::new();
        }
        let mut out = Vec::new();
        for p in [a, b, c, d] {
            let t = parameter(p, a, b);
            let u = parameter(p, c, d);
            if (-1e-12..=1. + 1e-12).contains(&t) && (-1e-12..=1. + 1e-12).contains(&u) {
                out.push((t.clamp(0., 1.), u.clamp(0., 1.)));
            }
        }
        return out;
    }
    let delta = [c[0] - a[0], c[1] - a[1]];
    let t = cross(delta, s) / denominator;
    let u = cross(delta, r) / denominator;
    if (0. ..=1.).contains(&t) && (0. ..=1.).contains(&u) {
        vec![(t, u)]
    } else {
        Vec::new()
    }
}
fn phase_bytes(segments: usize, intersections: usize) -> Result<usize> {
    segments
        .checked_add(
            intersections
                .checked_mul(2)
                .context("country water cuts invoice")?,
        )
        .and_then(|n| n.checked_mul(1024))
        .and_then(|n| n.checked_add(segments.checked_mul(256)?))
        .and_then(|n| n.checked_add(intersections.checked_mul(64)?))
        .and_then(|n| n.checked_add(16384))
        .context("country water union invoice")
}
pub fn union(polys: &[Polygon]) -> Result<Vec<Polygon>> {
    union_limited(polys, super::memory::WORKING_BYTES)
}
pub fn union_limited(polys: &[Polygon], available: usize) -> Result<Vec<Polygon>> {
    let input = polys.iter().map(super::memory::polygon).sum::<usize>();
    ensure!(
        input <= available,
        "country water identity clone before allocation"
    );
    if polys.len() <= 1 {
        return Ok(polys.to_vec());
    }
    let segment_count = polys
        .iter()
        .flat_map(|p| p.iter())
        .map(|r| {
            r.iter()
                .enumerate()
                .filter(|(i, a)| **a != r[(*i + 1) % r.len()])
                .count()
        })
        .sum::<usize>();
    ensure!(
        segment_count <= 20000 && phase_bytes(segment_count, 0)? <= available,
        "country water union initial phase before allocation"
    );
    let mut segments = Vec::new();
    for poly in polys {
        for r in poly {
            for i in 0..r.len() {
                let a = r[i];
                let b = r[(i + 1) % r.len()];
                if a != b {
                    ensure!(segments.len() < 20000, "country water boundary work bound");
                    segments.push((a, b));
                }
            }
        }
    }
    let mut cuts = vec![vec![0., 1.]; segments.len()];
    let mut work = 0usize;
    let mut intersections = 0usize;
    for i in 0..segments.len() {
        for j in i + 1..segments.len() {
            work += 1;
            ensure!(work <= 20000000, "country water intersection work bound");
            for (t, u) in split(segments[i].0, segments[i].1, segments[j].0, segments[j].1) {
                intersections += 1;
                ensure!(intersections <= 200000, "country water subdivision bound");
                ensure!(
                    phase_bytes(segment_count, intersections)? <= available,
                    "country water subdivision before allocation"
                );
                cuts[i].push(t);
                cuts[j].push(u);
            }
        }
    }
    let contains = |p| polys.iter().any(|poly| in_rings(p, poly));
    let mut boundary: BTreeMap<(Key, Key), (Point, Point)> = BTreeMap::new();
    for (i, &(a, b)) in segments.iter().enumerate() {
        cuts[i].sort_by(f64::total_cmp);
        cuts[i].dedup_by(|a, b| (*a - *b).abs() < 1e-12);
        for span in cuts[i].windows(2) {
            if span[1] - span[0] <= 1e-12 {
                continue;
            }
            let mut p = along(a, b, span[0]);
            let mut q = along(a, b, span[1]);
            let dx = q[0] - p[0];
            let dy = q[1] - p[1];
            let len = dx.hypot(dy);
            if len < 1e-10 {
                continue;
            }
            let mid = along(p, q, 0.5);
            let eps = (len * 1e-5).min(1e-7);
            let n = [-dy / len * eps, dx / len * eps];
            let left = contains([mid[0] + n[0], mid[1] + n[1]]);
            let right = contains([mid[0] - n[0], mid[1] - n[1]]);
            if left == right {
                continue;
            }
            if !left {
                std::mem::swap(&mut p, &mut q);
            }
            if key(p) != key(q) {
                ensure!(
                    boundary.len() < 200000,
                    "country water union boundary bound"
                );
                boundary.entry((key(p), key(q))).or_insert((p, q));
            }
        }
    }
    let mut outgoing: BTreeMap<Key, Vec<Key>> = BTreeMap::new();
    for &(a, b) in boundary.keys() {
        outgoing.entry(a).or_default().push(b);
    }
    let mut used = BTreeSet::new();
    let mut rings = Vec::new();
    for &(a, b) in boundary.keys() {
        if used.contains(&(a, b)) {
            continue;
        }
        let mut ring = Vec::new();
        let (mut from, mut to) = (a, b);
        for _ in 0..=boundary.len() {
            ensure!(
                used.insert((from, to)),
                "country water boundary repeats before closure"
            );
            let (p, q) = boundary[&(from, to)];
            ring.push(p);
            if to == a {
                break;
            }
            let back = (p[1] - q[1]).atan2(p[0] - q[0]);
            let next = outgoing
                .get(&to)
                .context("country water union open boundary")?
                .iter()
                .filter(|n| !used.contains(&(to, **n)))
                .min_by(|x, y| {
                    let px = boundary[&(to, **x)].1;
                    let py = boundary[&(to, **y)].1;
                    let ax = (back - (px[1] - q[1]).atan2(px[0] - q[0]))
                        .rem_euclid(std::f64::consts::TAU);
                    let ay = (back - (py[1] - q[1]).atan2(py[0] - q[0]))
                        .rem_euclid(std::f64::consts::TAU);
                    ax.total_cmp(&ay)
                })
                .copied()
                .context("country water boundary continuation")?;
            from = to;
            to = next;
        }
        ensure!(to == a, "country water union traversal bound");
        let mut changed = true;
        while changed && ring.len() > 3 {
            changed = false;
            for i in 0..ring.len() {
                if orient(
                    ring[(i + ring.len() - 1) % ring.len()],
                    ring[i],
                    ring[(i + 1) % ring.len()],
                ) == 0.
                {
                    ring.remove(i);
                    changed = true;
                    break;
                }
            }
        }
        if ring.len() >= 3 && area(&ring).abs() > 1e-9 {
            let at = (0..ring.len())
                .min_by(|a, b| {
                    ring[*a][0]
                        .total_cmp(&ring[*b][0])
                        .then(ring[*a][1].total_cmp(&ring[*b][1]))
                })
                .unwrap();
            ring.rotate_left(at);
            rings.push(ring);
        }
    }
    let mut out: Vec<Polygon> = rings
        .iter()
        .filter(|r| area(r) > 0.)
        .cloned()
        .map(|r| vec![r])
        .collect();
    for hole in rings.into_iter().filter(|r| area(r) < 0.) {
        let at = out
            .iter()
            .enumerate()
            .filter(|(_, p)| in_rings(hole[0], &p[..1]))
            .min_by(|(_, a), (_, b)| area(&a[0]).total_cmp(&area(&b[0])))
            .map(|(i, _)| i)
            .context("country water hole has no outer boundary")?;
        out[at].push(hole);
    }
    out.sort_by(|a, b| {
        a[0][0][0]
            .total_cmp(&b[0][0][0])
            .then(a[0][0][1].total_cmp(&b[0][0][1]))
    });
    for poly in &mut out {
        for ring in poly {
            for p in ring.iter_mut() {
                *p = p.map(r2);
            }
            ring.dedup();
            if ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
        }
    }
    Ok(out)
}
