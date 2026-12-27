//! Street-running trams need clearance for cars and space for passengers.
use super::*;
use sop_core::network::{PathPoint, Polyline};
use terrain::Regions;

pub fn beside(center: &[Point], width: f64, tracks: &[Vec<Point>], base: f64) -> Vec<f64> {
    let mut offsets = vec![base; center.len()];
    if tracks.is_empty() || width < 5.3 {
        return offsets;
    }
    let half = width / 2.;
    for (i, &[x, y]) in center.iter().enumerate() {
        let a = center[i.saturating_sub(1)];
        let b = center[(i + 1).min(center.len() - 1)];
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if len < 1e-6 {
            continue;
        }
        let fx = (b[0] - a[0]) / len;
        let fy = (b[1] - a[1]) / len;
        let mut track = f64::NEG_INFINITY;
        for seg in tracks.iter().flat_map(|t| t.windows(2)) {
            let [u, v] = seg[0];
            let dx = seg[1][0] - u;
            let dy = seg[1][1] - v;
            let along = dx * fx + dy * fy;
            if along.abs() < 1e-8 || along.abs() < dx.hypot(dy) * 20f64.to_radians().cos() {
                continue;
            }
            let t = ((x - u) * fx + (y - v) * fy) / along;
            if !(0. ..=1.).contains(&t) {
                continue;
            }
            let right = (u + t * dx - x) * fy - (v + t * dy - y) * fx;
            if right > -1. && right < half {
                track = track.max(right);
            }
        }
        let side = track + 1.25;
        if side.is_finite() && half - side >= 2.4 {
            offsets[i] = base.max((side + half) / 2.);
        }
    }
    // Two sweeps give the upper envelope of all 15% tapers.
    for forward in [true, false] {
        for k in 1..center.len() {
            let (i, j) = if forward {
                (k, k - 1)
            } else {
                (center.len() - 1 - k, center.len() - k)
            };
            let ds = (center[i][0] - center[j][0]).hypot(center[i][1] - center[j][1]);
            offsets[i] = offsets[i].max(offsets[j] - 0.15 * ds);
        }
    }
    offsets
}
pub fn halts(lines: V) -> Result<Vec<PathPoint>> {
    let mut out: Vec<PathPoint> = vec![];
    for line in items(&lines["lines"]) {
        let pts: Vec<Point> = parse(&line["pts"])?;
        if pts.len() < 2 {
            continue;
        }
        let path = Polyline::new(pts).map_err(|e| anyhow::anyhow!("tram route {e:?}"))?;
        for stop in items(&line["stops"]) {
            let p = path.at(parse(&stop[0])?);
            if !out
                .iter()
                .any(|q| (q.x - p.x).hypot(q.y - p.y) < 8. && (q.ang - p.ang).cos() > 0.5)
            {
                out.push(p);
            }
        }
    }
    Ok(out)
}

fn near(p: Point, lines: &[Vec<Point>], radius: f64) -> bool {
    lines.iter().flat_map(|l| l.windows(2)).any(|w| {
        let x = p[0] - w[0][0];
        let y = p[1] - w[0][1];
        let dx = w[1][0] - w[0][0];
        let dy = w[1][1] - w[0][1];
        let t = ((x * dx + y * dy) / (dx * dx + dy * dy).max(1e-8)).clamp(0., 1.);
        (x - t * dx).hypot(y - t * dy) < radius
    })
}
pub fn stops(
    halts: &[PathPoint],
    mask: &Regions,
    crossings: &[Vec<Point>],
    bounds: Bounds,
    paint: &mut V,
) {
    let [a, b, c, d] = bounds;
    let mut lanes = vec![];
    for &PathPoint { x, y, ang } in halts {
        if x < a - 60. || x > c + 60. || y < b - 60. || y > d + 60. {
            continue;
        }
        let (fy, fx) = ang.sin_cos();
        let at = |back: f64, r: f64| [x - back * fx + r * fy, y - back * fy - r * fx];
        let kerb = |s: f64| {
            let mut w = 1.1;
            if mask.at(at(s, w)) != 1 {
                return None;
            }
            for step in [0.5, 0.25, 0.05] {
                while w < 7.75 && mask.at(at(s, w + step)) == 1 {
                    w += step;
                }
            }
            (3. ..=7.5).contains(&w).then_some(w)
        };
        if kerb(1.9).is_none() {
            continue;
        }
        let mut end = 3.;
        let mut edge = 7.5f64;
        for s in (3..=55).step_by(2) {
            let Some(w) = kerb(s as f64) else { break };
            if near(at(s as f64, (w + 1.5) / 2.), crossings, 2.) {
                break;
            }
            edge = edge.min(w);
            end = s as f64;
        }
        if end < 23. {
            continue;
        }
        let count = 2 * ((end - 3.) / 11.).round() as usize;
        let zig: Vec<_> = (0..=count)
            .map(|i| {
                at(
                    3. + (end - 3.) * i as f64 / count as f64,
                    if i % 2 == 0 { 1.5 } else { edge + 0.05 },
                )
            })
            .collect();
        for line in [vec![at(0.8, 1.5), at(end + 2.2, 1.5)], zig] {
            for section in sop_world::roads::clip_line(&line, bounds) {
                paint["lines"].as_array_mut().unwrap().push(json!(section));
            }
        }
        lanes.push(json!({"x":x,"y":y,"ang":ang,"near":1.5,"far":edge,"from":0.8,"to":end+2.2}));
    }
    paint["stops"] = json!(lanes);
}
#[test]
fn shared_track_needs_room_before_passing() {
    let path = [[0., 0.], [5., 0.], [10., 0.]];
    let tracks = [vec![[5., -1.], [10., -1.]]];
    assert_eq!(beside(&path, 8., &tracks, 2.), vec![2.; 3]);
    assert_eq!(beside(&path, 12., &tracks, 3.), vec![3.375, 4.125, 4.125]);
}
