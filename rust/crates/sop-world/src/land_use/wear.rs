//! Source ground.ts streetWear and joint gutter shading. All randomness
//! is positional, independent of the gameplay generator and traffic state.
use super::{Meter, Prepared, STREET_WEAR, World, cellar, kerb_row, mends, shade};
use crate::{
    ground_subdivision as g,
    roads::{self, Street},
    source_math::hypot2,
};
use anyhow::{Context, Result, ensure};
use sop_core::network::offset_point;
use std::collections::HashMap;
type Point = [f64; 2];

pub(super) fn rnd(x: f64, y: f64, k: usize) -> f64 {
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
        crate::mapped_water::Depth::Street,
    )
}
pub(super) fn prepare(w: &World, out: &mut Prepared, m: &mut Meter<'_>) -> Result<()> {
    let t = &w.tiles[0].metadata;
    let mut mesh = empty();
    let mut base = 0;
    let asphalt = t.roads.get("road").map_or(0, Vec::len);
    for (polygon_id, polygon) in t
        .roads
        .get("road")
        .into_iter()
        .chain(t.roads.get("sett"))
        .chain(t.areas.get("parking"))
        .flatten()
        .enumerate()
    {
        for (k, ring) in polygon.iter().enumerate() {
            let n = ring.len();
            if mesh.positions.len() + 6 * n > 8192 {
                flush(&mut mesh, w, out, m, 4096)?
            }
            m.phase(out.heap_bytes() + 2 * mesh.retained_bytes() + n * 336 + 4096)?;
            m.work(n as u64 * 24)?;
            reserve(&mut mesh, n * 6, n * 12)?;
            // First the stones, then the dirt that gathers over them.
            if polygon_id < asphalt && n >= 3 {
                kerb_row::lay(&mut mesh, ring, k == 0, |i| {
                    let edge = base + i;
                    Ok(w.gutter_edges.get(edge / 8).context("kerb row edges")? & (1 << (edge % 8)) != 0)
                })?;
            }
            shade::skirt(&mut mesh, ring, k == 0, Some((&w.gutter_edges, base)))?;
            base += n;
        }
    }
    flush(&mut mesh, w, out, m, 4096)?;
    cellars(w, &mut mesh, out, m)?;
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
        repairs(e, &t.utility, t.paving_joints(), &mut mesh, m, scratch + out.heap_bytes())?;
    }
    flush(&mut mesh, w, out, m, scratch)
}
fn cellars(w: &World, mesh: &mut g::Geometry, out: &mut Prepared, m: &mut Meter<'_>) -> Result<()> {
    let t = &w.tiles[0].metadata;
    let mut pavements = Vec::new();
    let sources = ["pavement", "pavement_asphalt"].map(|k| t.roads.get(k));
    pavements.try_reserve_exact(sources.iter().flatten().map(|v| v.len()).sum())?;
    pavements.extend(sources.into_iter().flatten().flatten());
    let points = pavements.iter().flat_map(|p| p.iter()).map(Vec::len).sum::<usize>() as u64;
    for house in t.buildings.iter().filter(|b| cellar::has(b)) {
        if mesh.positions.len() > 4096 {
            flush(mesh, w, out, m, 4096)?;
        }
        let ring = &house.rings[0];
        // A light every three metres at the closest, tested in three places.
        let most = ring.len() + ((0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])).map(|(a, b)| hypot2(b[0] - a[0], b[1] - a[1])).sum::<f64>() / 3.) as usize;
        m.phase(out.heap_bytes() + 2 * mesh.retained_bytes() + most * (cellar::VERTICES * 32 + cellar::INDICES * 8) + pavements.capacity() * 8 + 4096)?;
        m.work(most as u64 * (3 * points + 64))?;
        reserve(mesh, most * cellar::VERTICES, most * cellar::INDICES)?;
        cellar::lay(mesh, house, &pavements)?;
    }
    flush(mesh, w, out, m, 4096)
}
fn ends(e: &Street) -> Result<(&str, &str)> {
    Ok((
        e.u.as_deref().context("wear street start")?,
        e.v.as_deref().context("wear street end")?,
    ))
}
/// Metres over which a wheel track fades at the end of its street.
const SCATTER: f64 = 9.;
fn shade_in(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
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
    let (offsets, num) = crate::ground_relief::cues::lane_offsets(width, lanes, r.oneway);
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
    let points = count * num * 3;
    let indices = count * num * 12;
    m.phase(prior + 2 * mesh.retained_bytes() + count * 24 + points * 32 + indices * 8)?;
    m.work((count * num * 24) as u64)?;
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
    // Where the traffic turns off or stops, the tracks scatter over a few metres.
    let ends_here = |id: &str, p: Point| {
        ways.get(id).is_none_or(|a| a[1].is_none() || a[2].is_some())
            && (0..4).all(|i| (p[i % 2] - bounds[i]).abs() >= 0.05)
    };
    let scatter = [ends_here(u, e.pts[0]), ends_here(v, *e.pts.last().unwrap())];
    let kept = |on: bool, s: f64| if on { shade_in(s / SCATTER) } else { 1. };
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
            let weight = weight * kept(scatter[0], s) * kept(scatter[1], total - s);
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
    Ok(())
}
/// Dug up and closed again. Setts are mended too, only less often.
fn repairs(e: &Edge<'_>, covers: &[crate::utility_covers::Mark], joints: &[[f64; 4]], mesh: &mut g::Geometry, m: &mut Meter<'_>, prior: usize) -> Result<()> {
    let r = e.road;
    if r.bridge || r.tunnel || matches!(r.hw.as_str(), "service" | "pedestrian" | "track" | "footway" | "path" | "cycleway" | "steps") {
        return Ok(());
    }
    let (u, v) = ends(r)?;
    if !r.oneway && u > v {
        return Ok(());
    }
    let (width, lanes) = (r.width.context("mended street width")?, r.lanes.unwrap_or(0.));
    ensure!(width.is_finite() && width > 0. && width <= 100. && lanes.is_finite() && lanes <= 64., "mended street width/lanes");
    let total = e.pts.windows(2).map(|p| hypot2(p[1][0] - p[0][0], p[1][1] - p[0][1])).sum::<f64>();
    if width < 3. || total < 16. {
        return Ok(());
    }
    let (offsets, num) = crate::ground_relief::cues::lane_offsets(width, lanes, r.oneway);
    // A mend dug later has taken the old line with it.
    if !r.oneway && lanes >= 2. && matches!(r.hw.as_str(), "primary" | "secondary" | "tertiary") && !crate::road_markings::paint::cobbled(r) {
        mends::ghosts(mesh, &e.pts, total, m, prior)?;
    }
    for mend in mends::choose(r, e.pts[0], total, width, &offsets[..num], crate::road_markings::paint::cobbled(r)) {
        mends::lay(mesh, &e.pts, mend, joints, m, prior)?;
    }
    m.work((covers.len() * e.pts.len()) as u64)?;
    for &[x, y, _] in covers.iter().filter(|c| c[2] == 0.) {
        if let Some(mend) = mends::round_cover([x, y], &e.pts, total, width, crate::road_markings::paint::cobbled(r)) {
            mends::lay(mesh, &e.pts, mend, joints, m, prior)?;
        }
    }
    mends::spray(mesh, &e.pts, total, width, m, prior)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_oil_wait_and_bend() -> Result<()> {
        let mut ways = Ways::new();
        for b in ["22", "33", "44"] {
            way(&mut ways, "11", b)
        }
        // FNV over Float32 positions and alpha then Uint32 indices from
        // ground.ts streetWear, with one interior three-way junction. Without its
        // patches, which `mends` replaced; the oil matched to the bit until the tracks
        // were made to fade at both ends (`SCATTER`), which changed these digests.
        let mut found = Vec::new();
        let mut expected = Vec::new();
        for (lanes, oneway, count, digest) in [
            (0, false, 1608, 1571063621u32),
            (3, true, 2412, 351287259),
            (4, false, 3216, 2071583284),
            (1, true, 804, 3883418837),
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
            found.push((mesh.indices.len(), h));
            expected.push((count, digest));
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
        assert_eq!(found, expected);
        Ok(())
    }
    #[test]
    fn tracks_fade_at_a_junction_but_run_on_into_the_next_tile() -> Result<()> {
        let mut ways = Ways::new();
        for b in ["22", "33", "44"] {
            way(&mut ways, "11", b)
        }
        way(&mut ways, "22", "11");
        let road: Street = serde_json::from_value(
            serde_json::json!({"u":"11","v":"22","hw":"primary","width":7,"lanes":1,"oneway":true,"pts":[[0,0],[100,0]]}),
        )?;
        for (east, last_fades) in [(210., true), (100., false)] {
            let e = Edge { road: &road, pts: road.pts.clone() };
            let mut mesh = empty();
            let mut m = Meter { work_limit: crate::land_use::WORK, limit: 1024 * 1024, retained: 0, stats: Default::default(), cancel: &|| false };
            street(&e, &ways, [-210., -210., east, 210.], &mut mesh, &mut m, 0)?;
            let extra = mesh.extra.unwrap();
            // The middle of every three points across carries the weight.
            let track: Vec<f64> = extra.iter().skip(1).step_by(3).copied().take(26).collect();
            assert!(track[0] == 0. && track[1] < 0.5 && track[1] < track[2], "{track:?}");
            assert_eq!(track[25] == 0., last_fades, "{track:?}");
            assert!(track[4..22].iter().all(|w| *w > 0.2), "{track:?}");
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
