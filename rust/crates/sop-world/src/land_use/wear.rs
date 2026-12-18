//! Source ground.ts streetWear and joint gutter shading. All randomness
//! is positional, independent of the gameplay generator and traffic state.
use super::{Meter, Prepared, STREET_WEAR, World, shade};
use crate::{
    ground_subdivision as g,
    roads::{self, Street},
    source_math::hypot2,
};
use anyhow::{Context, Result, ensure};
use sop_core::network::offset_point;
use std::collections::HashMap;
type Point = [f64; 2];

fn rnd(x: f64, y: f64, k: usize) -> f64 {
    let v = (x * 127.1 + y * 311.7 + k as f64 * 74.7).sin() * 43758.5453;
    v - v.floor()
}
fn round(x: f64) -> f64 {
    let a = x.floor();
    a + f64::from(x - a >= 0.5)
}
struct Edge<'a> {
    road: &'a Street,
    pts: Vec<Point>,
}
type Ways<'a> = HashMap<&'a str, [Option<&'a str>; 3]>;
fn way<'a>(ways: &mut Ways<'a>, a: &'a str, b: &'a str) {
    let neighbours = ways.entry(a).or_default();
    if !neighbours.contains(&Some(b))
        && let Some(s) = neighbours.iter_mut().find(|s| s.is_none())
    {
        *s = Some(b)
    }
}
fn empty() -> g::Geometry {
    g::Geometry {
        extra: Some(Vec::new()),
        ..Default::default()
    }
}
fn reserve(mesh: &mut g::Geometry, v: usize, i: usize) -> Result<()> {
    mesh.positions.try_reserve_exact(v)?;
    mesh.extra.as_mut().unwrap().try_reserve_exact(v)?;
    mesh.indices.try_reserve_exact(i)?;
    Ok(())
}
fn flush(
    mesh: &mut g::Geometry,
    w: &World,
    out: &mut Prepared,
    m: &mut Meter<'_>,
    scratch: usize,
) -> Result<()> {
    let prior = out.heap_bytes() + scratch;
    shade::drape(
        w,
        std::mem::replace(mesh, empty()),
        out,
        m,
        prior,
        STREET_WEAR,
    )
}
pub(super) fn prepare(w: &World, out: &mut Prepared, m: &mut Meter<'_>) -> Result<()> {
    let t = &w.tiles[0].metadata;
    let mut mesh = empty();
    let mut base = 0;
    for polygon in t
        .roads
        .get("road")
        .into_iter()
        .chain(t.roads.get("sett"))
        .chain(t.areas.get("parking"))
        .flatten()
    {
        for (k, ring) in polygon.iter().enumerate() {
            let n = ring.len();
            if mesh.positions.len() + 2 * n > 4096 {
                flush(&mut mesh, w, out, m, 4096)?
            }
            m.phase(out.heap_bytes() + 2 * mesh.retained_bytes() + n * 112 + 4096)?;
            m.work(n as u64 * 12)?;
            reserve(&mut mesh, n * 2, n * 6)?;
            shade::skirt(&mut mesh, ring, k == 0, Some((&w.gutter_edges, base)))?;
            base += n;
        }
    }
    flush(&mut mesh, w, out, m, 4096)?;
    let count = t
        .drive
        .iter()
        .map(|e| 8 + e.pts.len() + e.levels.as_ref().map_or(0, |l| 4 * l.len()))
        .sum::<usize>();
    ensure!(count <= 65536, "wear clipped edge points");
    let scratch = 4096 + count * 256;
    m.phase(out.heap_bytes() + scratch)?;
    m.work(count as u64 * 12)?;
    let mut edges = Vec::new();
    edges.try_reserve_exact(count)?;
    let mut ways = Ways::new();
    ways.try_reserve(2 * t.drive.len())?;
    for road in &t.drive {
        for span in roads::by_level(road) {
            if !roads::lower_ground(road, span.level) {
                continue;
            }
            for pts in roads::clip_line(&span.pts, t.r#box) {
                ensure!(edges.len() < count, "wear clipped edges");
                let (u, v) = ends(road)?;
                way(&mut ways, u, v);
                way(&mut ways, v, u);
                edges.push(Edge { road, pts });
            }
        }
    }
    for e in &edges {
        if mesh.positions.len() >= 4096 {
            flush(&mut mesh, w, out, m, scratch)?
        }
        street(e, &ways, t.r#box, &mut mesh, m, scratch + out.heap_bytes())?;
    }
    flush(&mut mesh, w, out, m, scratch)
}
fn ends(e: &Street) -> Result<(&str, &str)> {
    Ok((
        e.u.as_deref().context("wear street start")?,
        e.v.as_deref().context("wear street end")?,
    ))
}
fn street(
    e: &Edge<'_>,
    ways: &Ways<'_>,
    bounds: [f64; 4],
    mesh: &mut g::Geometry,
    m: &mut Meter<'_>,
    prior: usize,
) -> Result<()> {
    let r = e.road;
    if r.bridge
        || r.tunnel
        || crate::road_markings::paint::cobbled(r)
        || matches!(
            r.hw.as_str(),
            "service"
                | "pedestrian"
                | "living_street"
                | "track"
                | "footway"
                | "path"
                | "cycleway"
                | "steps"
        )
    {
        return Ok(());
    }
    let (u, v) = ends(r)?;
    if !r.oneway && u > v {
        return Ok(());
    }
    let width = r.width.context("wear street width")?;
    let lanes = r.lanes.unwrap_or(0.);
    ensure!(
        width.is_finite() && width > 0. && width <= 100. && lanes.is_finite() && lanes <= 64.,
        "wear source width/lanes"
    );
    let mut offsets = [0.; 64];
    let num = if r.oneway {
        let n = lanes.max(1.);
        let w = width / n;
        for (i, d) in offsets.iter_mut().take(n.ceil() as usize).enumerate() {
            *d = -width / 2. + (i as f64 + 0.5) * w
        }
        n.ceil() as usize
    } else {
        let n = (lanes.max(2.) / 2.).floor() as usize;
        let w = width / (2 * n) as f64;
        for (i, pair) in offsets.as_chunks_mut::<2>().0.iter_mut().take(n).enumerate() {
            pair[0] = (i as f64 + 0.5) * w;
            pair[1] = -pair[0];
        }
        n * 2
    };
    let offsets = &offsets[..num];
    let length = |p: &[Point]| hypot2(p[1][0] - p[0][0], p[1][1] - p[0][1]);
    let steps = |l: f64| round(l / 4.).max(1.) as usize;
    let mut count = 1;
    let mut total = 0.;
    for p in e.pts.windows(2) {
        let l = length(p);
        ensure!(l.is_finite() && l <= 1e5, "wear length");
        count += steps(l);
        total += l;
    }
    if total < 6. {
        return Ok(());
    }
    ensure!(count <= 65536 && total <= 1e5, "wear stroke bound");
    let patches = 1 + (total / 18.4).ceil() as usize;
    let points = count * num * 3 + patches * 16;
    let indices = count * num * 12 + patches * 42;
    m.phase(prior + 2 * mesh.retained_bytes() + count * 24 + points * 32 + indices * 8)?;
    m.work((count * num * 24 + patches * 128) as u64)?;
    reserve(mesh, points, indices)?;
    let mut pts = Vec::new();
    let mut at = Vec::new();
    pts.try_reserve_exact(count)?;
    at.try_reserve_exact(count)?;
    let mut distance = 0.;
    for (i, p) in e.pts.windows(2).enumerate() {
        let l = length(p);
        let n = steps(l);
        for k in usize::from(i > 0)..=n {
            pts.push(std::array::from_fn(|j| {
                p[0][j] + (p[1][j] - p[0][j]) * k as f64 / n as f64
            }));
            at.push(distance + l * k as f64 / n as f64);
        }
        distance += l;
    }
    let junction = |id: &str, p: Point| {
        ways.get(id).is_some_and(|a| a[2].is_some())
            && (0..4).all(|i| (p[i % 2] - bounds[i]).abs() >= 0.05)
    };
    let first = junction(u, e.pts[0]);
    let last = junction(v, *e.pts.last().unwrap());
    let busy = (0.55 + width / 16.).min(1.);
    let alpha = mesh.extra.as_mut().unwrap();
    for &d in offsets {
        let base = mesh.positions.len();
        for (i, &s) in at.iter().enumerate() {
            let mid = offset_point(&pts, i, d);
            let wait = (if first { 1. - s / 24. } else { 0. })
                .max(if last { 1. - (total - s) / 24. } else { 0. })
                .max(0.);
            let weight = (0.62 + (rnd(round(mid[0]), round(mid[1]), 1) - 0.5) * 2. * 0.26) * busy
                + 0.34 * wait * wait;
            for [x, y] in [
                offset_point(&pts, i, d + 0.6),
                mid,
                offset_point(&pts, i, d - 0.6),
            ] {
                mesh.positions.push([x, 0., -y])
            }
            alpha.extend([0., weight.clamp(0., 0.95), 0.]);
        }
        for i in 0..pts.len() - 1 {
            let a = base + i * 3;
            let b = a + 3;
            mesh.indices.extend([
                a,
                a + 1,
                b + 1,
                a,
                b + 1,
                b,
                a + 1,
                a + 2,
                b + 2,
                a + 1,
                b + 2,
                b + 1,
            ]);
        }
    }
    let random = |k| rnd(round(e.pts[0][0] * 2.), round(e.pts[0][1] * 2.), k);
    let mut s = 5. + random(2) * 46.;
    let mut segment = 0;
    for k in 0..patches {
        if s >= total - 12. {
            break;
        }
        let trench = random(40 + k) < 0.22;
        let long = if trench {
            10. + random(60 + k) * 16.
        } else {
            2. + random(60 + k) * 7.
        };
        let mut wide = if trench {
            0.6 + random(80 + k) * 0.3
        } else {
            (width - 0.8).min(0.8 + random(80 + k) * 1.8)
        };
        let side = if num > 1 {
            let lane = width / num as f64;
            wide = wide.min(lane - 1.);
            let centre = offsets[((random(100 + k) * num as f64).floor() as usize).min(num - 1)];
            centre + (random(140 + k) - 0.5) * (lane - wide - 1.).max(0.)
        } else {
            (random(100 + k) - 0.5) * (width - wide - 0.6).max(0.)
        };
        if s + long <= total - 3. && wide >= 0.5 {
            let val = 0.5 + random(120 + k) * (0.74 - 0.5);
            let pieces = round(long / 4.).max(1.) as usize;
            let base = mesh.positions.len();
            // The next trench can begin before this one ends.
            while segment > 0 && at[segment] >= s {
                segment -= 1
            }
            for j in 0..=pieces {
                let pos = s + long * j as f64 / pieces as f64;
                while segment < at.len() - 2 && at[segment + 1] < pos {
                    segment += 1
                }
                let f = (pos - at[segment]) / (at[segment + 1] - at[segment]).max(1e-6);
                let a = pts[segment];
                let b = pts[segment + 1];
                let l = length(&pts[segment..=segment + 1]);
                let denom = if l == 0. { 1. } else { l };
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                for o in [side + wide / 2., side - wide / 2.] {
                    mesh.positions.push([
                        a[0] + dx * f - dy / denom * o,
                        0.,
                        -(a[1] + dy * f + dx / denom * o),
                    ]);
                    alpha.push(val);
                }
            }
            for j in 0..pieces {
                let a = base + j * 2;
                mesh.indices.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
            }
        }
        s += 46. * (0.4 + random(3 + k + 1) * 1.2);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_oil_wait_bend_and_patches() -> Result<()> {
        let mut ways = Ways::new();
        for b in ["22", "33", "44"] {
            way(&mut ways, "11", b)
        }
        // FNV over Float32 positions and alpha then Uint32 indices from
        // ground.ts streetWear, with one interior three-way junction.
        for (lanes, oneway, count, digest) in [
            (0, false, 1662, 3574438873),
            (3, true, 2466, 899484105),
            (4, false, 3270, 2246246165),
            (1, true, 858, 2227361293),
        ] {
            let r: Street = serde_json::from_value(
                serde_json::json!({"u":"11","v":"22","hw":"primary","width":10,"lanes":lanes,"oneway":oneway,"pts":[[-40.25,-20],[80,11],[120,60],[200,60]]}),
            )?;
            let e = Edge {
                road: &r,
                pts: r.pts.clone(),
            };
            let mut mesh = empty();
            let mut m = Meter {
                work_limit: crate::land_use::WORK,
                limit: 1024 * 1024,
                retained: 0,
                stats: Default::default(),
                cancel: &|| false,
            };
            street(&e, &ways, [-210., -210., 210., 210.], &mut mesh, &mut m, 0)?;
            assert_eq!(mesh.indices.len(), count);
            let mut h = 2166136261u32;
            for v in mesh
                .positions
                .iter()
                .flatten()
                .chain(mesh.extra.as_ref().unwrap())
                .map(|&x| (x as f32).to_bits())
                .chain(mesh.indices.iter().map(|&n| n as u32))
            {
                for b in v.to_le_bytes() {
                    h = (h ^ u32::from(b)).wrapping_mul(16777619)
                }
            }
            assert_eq!(h, digest, "{lanes}");
            m.limit = 1;
            assert!(
                street(
                    &e,
                    &ways,
                    [-210., -210., 210., 210.],
                    &mut empty(),
                    &mut m,
                    0
                )
                .is_err()
            );
        }
        Ok(())
    }
    #[test]
    fn gutter_consumes_rotated_source_edge_flags() -> Result<()> {
        let mut mesh = empty();
        shade::skirt(
            &mut mesh,
            &[[0., 0.], [8., 0.], [8., 6.], [0., 6.]],
            true,
            Some((&[0b0001], 0)),
        )?;
        assert_eq!(mesh.indices, [6, 7, 1, 6, 1, 0]);
        assert_eq!(mesh.extra.unwrap(), [0.9, 0.].repeat(4));
        assert!(mesh.positions[1][0] < 8. && mesh.positions[1][2] < 0.);
        Ok(())
    }
}
