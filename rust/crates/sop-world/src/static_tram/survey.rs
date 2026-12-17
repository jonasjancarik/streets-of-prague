use super::*;
use crate::{
    bounded::{Polygon, in_polygon},
    bridges::{DeckSurface, fitted},
    source_math::hypot2,
};
type P = [f64; 2];
fn distance(a: P, b: P) -> f64 {
    hypot2(a[0] - b[0], a[1] - b[1])
}

pub(super) fn bare(piece: &Polygon, s: &DeckSurface, m: &mut Meter<'_>) -> Result<bool> {
    let Some(r) = piece.first() else {
        return Ok(true);
    };
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in r {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let mut n = 0u64;
    let mut on = 0u64;
    let mut x = lo[0] + 0.5;
    ensure!(
        r.is_empty() || lo.iter().chain(&hi).all(|c| c.abs() < 1e8),
        "survey outline"
    );
    while x < hi[0] {
        let mut y = lo[1] + 0.5;
        m.work(1)?;
        while y < hi[1] {
            m.work(1)?;
            if in_polygon(piece, x, y) {
                n += 1;
                on += u64::from(fitted(Some(s), x, y))
            }
            y += 1.;
        }
        x += 1.;
    }
    Ok(n == 0 || on as f64 / (n as f64) < 0.97)
}
struct Edge {
    piece: usize,
    track: usize,
    a: P,
    b: P,
    len: f64,
}
fn extend(a: P, b: P, target: P) -> P {
    let (x, y) = (a[0] - b[0], a[1] - b[1]);
    let t = (((target[0] - a[0]) * x + (target[1] - a[1]) * y) / (x * x + y * y)).max(0.);
    [a[0] + x * t, a[1] + y * t]
}
pub(super) fn ballast(bed: &[Polygon], trams: &[&[P]], m: &mut Meter<'_>) -> Result<Vec<Polygon>> {
    let mut out = bed.to_vec();
    if trams.len() < 2 || bed.len() < 2 {
        return Ok(out);
    }
    let mut edges = Vec::new();
    for (piece, poly) in bed.iter().enumerate() {
        let Some(r) = poly.first() else { continue };
        for (i, &a) in r.iter().enumerate() {
            let b = r[(i + 1) % r.len()];
            let len = distance(a, b);
            if len < 5. {
                continue;
            }
            for (track, line) in trams.iter().enumerate() {
                m.work(line.len() as u64)?;
                if line.windows(2).any(|s| {
                    let (p, q) = (s[0], s[1]);
                    in_polygon(poly, p[0], p[1])
                        && sop_core::network::seg_dist(p[0], p[1], a, b) < 3.
                        && ((b[0] - a[0]) * (q[0] - p[0]) + (b[1] - a[1]) * (q[1] - p[1])).abs()
                            > 0.98 * len * distance(p, q)
                }) {
                    edges.push(Edge {
                        piece,
                        track,
                        a,
                        b,
                        len,
                    });
                    break;
                }
            }
        }
    }
    for (i, e) in edges.iter().enumerate() {
        m.work(i as u64)?;
        for f in &edges[..i] {
            let (e, f) = if e.len < f.len { (e, f) } else { (f, e) };
            if e.piece == f.piece
                || e.track == f.track
                || [e.a, e.b]
                    .iter()
                    .any(|p| sop_core::network::seg_dist(p[0], p[1], f.a, f.b) > 0.9)
            {
                continue;
            }
            let (c, d) = if distance(e.b, f.a) < distance(e.b, f.b) {
                (f.a, f.b)
            } else {
                (f.b, f.a)
            };
            if distance(e.a, d) > 3. || distance(e.b, c) > 3. {
                continue;
            }
            ensure!(out.len() < 8192, "ballast joints");
            out.push(vec![vec![
                extend(e.a, e.b, d),
                extend(e.b, e.a, c),
                extend(c, d, e.b),
                extend(d, c, e.a),
            ]]);
        }
    }
    Ok(out)
}
