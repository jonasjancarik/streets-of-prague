//! Terrain step ownership, vehicle/foot guards, parapets and retaining-wall faces.
//! Geometry and collision follow the same source outlines and crossing rules.
use crate::{
    Mesh, Vertex,
    bounded::{Polygon, in_polygon},
    roads::Crosser,
    terrain::Terrace,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub struct Sides<'a> {
    terraces: &'a [Terrace],
    water: &'a [Polygon],
}
impl<'a> Sides<'a> {
    pub fn new(terraces: Option<&'a [Terrace]>, map_water: &'a [Polygon]) -> Option<Self> {
        let terraces = terraces?;
        let water = terraces
            .iter()
            .find(|t| t.label == 1)
            .map_or(map_water, |t| t.polys.as_slice());
        if water.is_empty() && !terraces.iter().any(|t| t.label != 1) {
            return None;
        }
        Some(Self { terraces, water })
    }
    pub fn at(&self, x: f64, y: f64) -> u8 {
        for t in self.terraces {
            if t.label != 1 && t.h.is_some() && t.polys.iter().any(|p| in_polygon(p, x, y)) {
                return t.label;
            }
        }
        if self.water.iter().any(|p| in_polygon(p, x, y)) {
            return 1;
        }
        for t in self.terraces {
            if t.label != 1 && t.h.is_none() && t.polys.iter().any(|p| in_polygon(p, x, y)) {
                return t.label;
            }
        }
        0
    }
    fn boundary(&self, own: u8, x: f64, y: f64, nx: f64, ny: f64) -> Option<(u8, u8)> {
        let left = self.at(x + nx * 0.001, y + ny * 0.001);
        let right = self.at(x - nx * 0.001, y - ny * 0.001);
        if left == right {
            return None;
        }
        if shared(own, left, right) {
            let other = self
                .terraces
                .iter()
                .find(|t| t.label == left.max(right) && t.label != 1)?;
            let d = if left == own { 0.001 } else { -0.001 };
            if !other
                .polys
                .iter()
                .any(|p| in_polygon(p, x + nx * d, y + ny * d))
            {
                return None;
            }
        }
        Some((left, right))
    }
    pub fn outlines(&self) -> impl Iterator<Item = (u8, &'a Polygon)> + '_ {
        self.water.iter().map(|p| (1, p)).chain(
            self.terraces
                .iter()
                .filter(|t| t.label != 1)
                .flat_map(|t| t.polys.iter().map(move |p| (t.label, p))),
        )
    }
}
pub fn shared(own: u8, left: u8, right: u8) -> bool {
    (left == own || right == own) && left.max(right) != own
}
fn border(a: [f64; 2], b: [f64; 2], bounds: [f64; 4]) -> bool {
    [
        (0, bounds[0]),
        (0, bounds[2]),
        (1, bounds[1]),
        (1, bounds[3]),
    ]
    .into_iter()
    .any(|(axis, v)| (a[axis] - v).abs() < 0.05 && (b[axis] - v).abs() < 0.05)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Edge {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub nx: f64,
    pub ny: f64,
    pub ha: f64,
    pub hb: f64,
    pub drop: f64,
    pub wet: bool,
    pub parapet: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub railing: bool,
    pub first: bool,
    pub last: bool,
}
pub fn edges(
    sides: &Sides<'_>,
    height: impl Fn(f64, f64, u8) -> f64,
    bounds: [f64; 4],
    ways: &[Crosser],
) -> Result<Vec<Edge>> {
    landing_edges(sides, height, bounds, ways, &[])
}
pub(crate) fn landing_edges(
    sides: &Sides<'_>,
    height: impl Fn(f64, f64, u8) -> f64,
    bounds: [f64; 4],
    ways: &[Crosser],
    landings: &[crate::path_bridges::Landing],
) -> Result<Vec<Edge>> {
    let mut found = Vec::new();
    for (owner, rings) in sides.outlines() {
        for ring in rings {
            for i in 0..ring.len() {
                let a = ring[i];
                let b = ring[(i + 1) % ring.len()];
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let len = dx.hypot(dy);
                ensure!(
                    a.iter().chain(&b).all(|p| p.is_finite()) && len <= 100_000.,
                    "invalid step outline"
                );
                if len < 1e-6 || border(a, b, bounds) {
                    continue;
                }
                let nx = -dy / len;
                let ny = dx / len;
                let n = len.ceil().max(1.) as usize;
                ensure!(
                    found.len().saturating_add(n) <= 1_000_000,
                    "step edges exceed piece budget"
                );
                for k in 0..n {
                    let p = [
                        a[0] + dx * (k as f64 / n as f64),
                        a[1] + dy * (k as f64 / n as f64),
                    ];
                    let r = [
                        a[0] + dx * ((k + 1) as f64 / n as f64),
                        a[1] + dy * ((k + 1) as f64 / n as f64),
                    ];
                    let Some((left, right)) =
                        sides.boundary(owner, (p[0] + r[0]) / 2., (p[1] + r[1]) / 2., nx, ny)
                    else {
                        continue;
                    };
                    let (pl, pr, rl, rr) = (
                        height(p[0], p[1], left),
                        height(p[0], p[1], right),
                        height(r[0], r[1], left),
                        height(r[0], r[1], right),
                    );
                    let drop = (pl + rl - pr - rr) / 2.;
                    if !drop.is_finite()
                        || drop.abs() < 0.8
                        || (left == 1 && drop > 0.)
                        || (right == 1 && drop < 0.)
                    {
                        continue;
                    }
                    let up = if drop > 0. { 1. } else { -1. };
                    let wet = if drop > 0. { right } else { left } == 1;
                    let mut edge = Edge {
                        railing: false,
                        a: p,
                        b: r,
                        nx: nx * up,
                        ny: ny * up,
                        ha: pl.max(pr),
                        hb: rl.max(rr),
                        drop: drop.abs(),
                        wet,
                        parapet: !wet || drop.abs() >= 2.5,
                        first: false,
                        last: false,
                    };
                    if !landings.iter().any(|l| l.opens(owner, &mut edge)) {
                        found.push(edge)
                    }
                }
            }
        }
    }
    let mut cells = BTreeMap::<(i64, i64), Vec<usize>>::new();
    for (k, e) in found.iter().enumerate() {
        cells
            .entry((
                ((e.a[0] + e.b[0]) / 2. / 8.).floor() as i64,
                ((e.a[1] + e.b[1]) / 2. / 8.).floor() as i64,
            ))
            .or_default()
            .push(k);
    }
    let mut gaps = Vec::new();
    for way in ways {
        for pair in way.pts.windows(2) {
            let c = pair[0];
            let e = pair[1];
            let wx = e[0] - c[0];
            let wy = e[1] - c[1];
            let wl = wx.hypot(wy);
            ensure!(
                c.iter().chain(&e).all(|p| p.is_finite()) && wl <= 100_000.,
                "invalid step crosser"
            );
            if wl < 1e-6 {
                continue;
            }
            let lo = [
                ((c[0].min(e[0]) - 1.) / 8.).floor() as i64,
                ((c[1].min(e[1]) - 1.) / 8.).floor() as i64,
            ];
            let hi = [
                ((c[0].max(e[0]) + 1.) / 8.).floor() as i64,
                ((c[1].max(e[1]) + 1.) / 8.).floor() as i64,
            ];
            ensure!(
                (hi[0] - lo[0] + 1) * (hi[1] - lo[1] + 1) <= 1_000_000,
                "step crossing index exceeds budget"
            );
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for &k in cells.get(&(x, y)).into_iter().flatten() {
                        let edge = &found[k];
                        let px = edge.b[0] - edge.a[0];
                        let py = edge.b[1] - edge.a[1];
                        let den = wx * py - wy * px;
                        if den.abs() < 0.35 * wl * px.hypot(py) {
                            continue;
                        }
                        let t = ((edge.a[0] - c[0]) * py - (edge.a[1] - c[1]) * px) / den;
                        let u = ((edge.a[0] - c[0]) * wy - (edge.a[1] - c[1]) * wx) / den;
                        if !(0. ..=1.).contains(&t) || !(0. ..=1.).contains(&u) {
                            continue;
                        }
                        if let Some(half) = way.half {
                            gaps.push((c[0] + wx * t, c[1] + wy * t, half));
                        }
                    }
                }
            }
        }
    }
    found.retain(|e| {
        let mx = (e.a[0] + e.b[0]) / 2.;
        let my = (e.a[1] + e.b[1]) / 2.;
        !gaps
            .iter()
            .any(|&(x, y, half)| (x - mx).hypot(y - my) < half + 0.5)
    });
    for k in 0..found.len() {
        let first = k == 0
            || (found[k - 1].b[0] - found[k].a[0]).hypot(found[k - 1].b[1] - found[k].a[1]) > 0.01;
        let last = k + 1 == found.len()
            || (found[k + 1].a[0] - found[k].b[0]).hypot(found[k + 1].a[1] - found[k].b[1]) > 0.01;
        found[k].first = first;
        found[k].last = last;
    }
    Ok(found)
}
pub fn stamp(
    edges: &[Edge],
    cells: &mut [u8],
    width: usize,
    height: usize,
    px: impl Fn(f64, f64) -> [f64; 2],
) -> Result<()> {
    stamp_with_placement(edges, cells, &mut [], width, height, px)
}

pub(crate) fn stamp_with_placement(
    edges: &[Edge],
    cells: &mut [u8],
    placement: &mut [u64],
    width: usize,
    height: usize,
    px: impl Fn(f64, f64) -> [f64; 2],
) -> Result<()> {
    ensure!(
        width.checked_mul(height) == Some(cells.len())
            && (placement.is_empty() || placement.len() == cells.len().div_ceil(64)),
        "invalid step collision raster"
    );
    for e in edges {
        let len = (e.b[0] - e.a[0]).hypot(e.b[1] - e.a[1]);
        ensure!(
            len.is_finite() && len <= 100_000.,
            "invalid step collision segment"
        );
        let n = (len / 0.25).ceil().max(1.) as usize;
        for s in 0..=n {
            let x = e.a[0] + (e.b[0] - e.a[0]) * s as f64 / n as f64;
            let y = e.a[1] + (e.b[1] - e.a[1]) * s as f64 / n as f64;
            for d in [-0.25, 0., 0.25, 0.5] {
                let [u, v] = px(x + e.nx * d, y + e.ny * d);
                let i = u.floor();
                let j = v.floor();
                if i >= 0. && j >= 0. && i < width as f64 && j < height as f64 {
                    let index = j as usize * width + i as usize;
                    cells[index] = 255;
                    // Fence and model contacts are separate. A step is a
                    // genuine barrier in both grids, even over an old fence.
                    if let Some(word) = placement.get_mut(index / 64) {
                        *word |= 1 << (index % 64);
                    }
                }
            }
        }
    }
    Ok(())
}
#[test]
fn steps_share_only_their_own_stamps_with_placement() {
    let edge = Edge { a: [63., 0.], b: [65., 0.], nx: 0., ny: 1., ha: 1., hb: 1.,
        drop: 1., wet: false, parapet: false, railing: false, first: true, last: true };
    let mut cells = [0; 67];
    cells[3] = 1;
    cells[15] = 1;
    cells[64] = 1;
    let mut mask = [1 << 3, 0];
    let mut reference = cells;
    stamp(std::slice::from_ref(&edge), &mut reference, 67, 1, |x,y| [x,y]).unwrap();
    stamp_with_placement(&[edge], &mut cells, &mut mask, 67, 1, |x,y| [x,y]).unwrap();
    assert_eq!(cells, reference);
    assert_eq!(mask, [(1 << 3) | (1 << 63), 3]);
    for (i, &v) in cells.iter().enumerate() {
        assert_eq!(mask[i / 64] >> (i % 64) & 1 != 0, i == 3 || v == 255);
    }
}

fn quad(
    mesh: &mut Mesh,
    ps: [[f64; 3]; 4],
    normal: [f64; 3],
    color: [f32; 3],
    emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
) -> Result<()> {
    ordered_quad(mesh, ps, normal, color, [0, 1, 2, 0, 2, 3], emit)
}
fn ordered_quad(
    mesh: &mut Mesh,
    ps: [[f64; 3]; 4],
    normal: [f64; 3],
    color: [f32; 3],
    order: [usize; 6],
    emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
) -> Result<()> {
    let [a,b,c,d,e,f] = order;
    for [a, b, c] in [[a,b,c],[d,e,f]] {
        emit([ps[a], ps[b], ps[c]])?;
    }
    ensure!(
        mesh.vertices.len() + 6 <= crate::MAX_ASSET_BYTES * 4 / std::mem::size_of::<Vertex>(),
        "step mesh exceeds byte budget"
    );
    for i in order {
        let p = ps[i];
        mesh.vertices.push(Vertex {
            position: sop_core::render_position(p[0], p[1], p[2]),
            normal: [normal[0] as f32, normal[2] as f32, -normal[1] as f32],
            color,
            uv: [0.; 2],
        });
    }
    Ok(())
}
// Source map/wallPanels.ts. Station runs continuously across survey
// segments, including the reversed face and the returns at both ends.
fn stone_panel(
    mesh: &mut Mesh,
    ps: [[f64; 3]; 4],
    normal: [f64; 3],
    station: [f64; 2],
    cap: bool,
    emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
) -> Result<()> {
    let start = mesh.vertices.len();
    quad(mesh, ps, normal, [1.; 3], emit)?;
    let [u, v] = station.map(|s| s / 5.8);
    let foot = |h: f64| if cap { 0.9015 } else { (0.8805 - 0.3455 * h.max(0.) / 2.2).max(0.035) };
    let top = if cap { 0.989 } else { 0.8805 };
    let uv = [[u, foot(ps[3][2]-ps[0][2])], [v, foot(ps[2][2]-ps[1][2])], [v,top], [u,top]];
    for (vertex,i) in mesh.vertices[start..].iter_mut().zip([0,1,2,0,2,3]) {
        vertex.uv = uv[i].map(|x| x as f32);
    }
    Ok(())
}

pub fn parapets(edges: &[Edge]) -> Result<Mesh> {
    parapets_with_source(edges, &mut |_| Ok(()))
}
pub(crate) fn parapets_with_source(
    edges: &[Edge],
    emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
) -> Result<Mesh> {
    let mut mesh = Mesh::default();
    let mut station = 0.;
    for e in edges {
        if !e.parapet || e.railing {
            continue;
        }
        // Trace with high ground to the left on both ring orientations.
        let flip = (e.b[0] - e.a[0]) * e.ny < (e.b[1] - e.a[1]) * e.nx;
        let (a, b, ha, hb, first, last) = if flip {
            (e.b, e.a, e.hb, e.ha, e.last, e.first)
        } else {
            (e.a, e.b, e.ha, e.hb, e.first, e.last)
        };
        let ai = [a[0] + e.nx * 0.4, a[1] + e.ny * 0.4];
        let bi = [b[0] + e.nx * 0.4, b[1] + e.ny * 0.4];
        let (a0, a1, b0, b1) = (ha - 0.1, ha + 0.9, hb - 0.1, hb + 0.9);
        let p = |p: [f64; 2], h| [p[0], p[1], h];
        if e.first { station = 0.; }
        let start = station;
        station += (b[0]-a[0]).hypot(b[1]-a[1]);
        let (u,v) = if flip { (station,start) } else { (start,station) };
        stone_panel(&mut mesh, [p(a,a0),p(b,b0),p(b,b1),p(a,a1)],
            [-e.nx,-e.ny,0.], [u,v], false, emit)?;
        stone_panel(&mut mesh, [p(bi,b0),p(ai,a0),p(ai,a1),p(bi,b1)],
            [e.nx,e.ny,0.], [v,u], false, emit)?;
        stone_panel(&mut mesh, [p(a,a1),p(b,b1),p(bi,b1),p(ai,a1)],
            [0.,0.,1.], [u,v], true, emit)?;
        if first {
            stone_panel(&mut mesh, [p(ai,a0),p(a,a0),p(a,a1),p(ai,a1)],
                [-e.ny,e.nx,0.], [u-0.4,u], false, emit)?;
        }
        if last {
            stone_panel(&mut mesh, [p(b,b0),p(bi,b0),p(bi,b1),p(b,b1)],
                [e.ny,-e.nx,0.], [v,v+0.4], false, emit)?;
        }
    }
    if !mesh.vertices.is_empty() {
        mesh.double_sided.push(0..mesh.vertices.len());
    }
    crate::render_roles::mark(&mut mesh, crate::render_roles::Role::StonePanel)?;
    Ok(mesh)
}
/// Half of how thick a wall of the map is built.
pub fn wall_half(w: &crate::bounded::Barrier) -> f64 {
    match w.kind.as_str() {
        crate::villa_fences::KIND => crate::villa_fences::half(w),
        "city_wall" | "castle_wall" => 1.4,
        _ if w.h.is_some_and(|h| h != 0.) => 0.22,
        _ => 0.35,
    }
}
/// map/buildings.ts wallArrays: surveyed/ordinary/city wall strips. Decode the
/// source Float32 positions before sampling each face's own terrain side.
pub fn garden_walls(
    walls: &[crate::bounded::Barrier],
    height: impl Fn(f64, f64) -> f64,
) -> Result<Mesh> {
    garden_walls_with_source(walls, None, height, &mut |_| Ok(()))
}
pub(crate) fn garden_walls_with_source(
    walls: &[crate::bounded::Barrier],
    landmarks: Option<&crate::landmarks::Outcome>,
    height: impl Fn(f64, f64) -> f64,
    emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
) -> Result<Mesh> {
    let mut mesh = Mesh::default();
    for w in walls {
        if w.kind == crate::villa_fences::KIND {
            continue;
        }
        let big = matches!(w.kind.as_str(), "city_wall" | "castle_wall");
        let hw = wall_half(w);
        let h = w.h.unwrap_or(if big { 5. } else { 2.6 });
        ensure!(h.is_finite(), "invalid garden wall height");
        let mut station = 0.;
        for pair in w.pts.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            if landmarks.is_some_and(|l| l.replaces_wall(&w.kind, a, b)) {
                continue;
            }
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let len = dx.hypot(dy);
            ensure!(
                a.iter().chain(&b).all(|x| x.is_finite()) && len <= 100_000.,
                "invalid garden wall segment"
            );
            let len = if len == 0. { 1. } else { len };
            let nx = dy / len * hw;
            let ny = -dx / len * hw;
            let n = (len / 3.).ceil() as usize;
            let section = |t: f64| -> Result<_> {
                let x = a[0]+dx*t;
                let y = a[1]+dy*t;
                let left = height(x-nx,y-ny);
                let right = height(x+nx,y+ny);
                ensure!(left.is_finite() && right.is_finite(), "invalid wall foundation");
                let top = left.max(right)+h;
                Ok((station+len*t, [
                    [x-nx,y-ny,left-0.1], [x+nx,y+ny,right-0.1],
                    [x-nx,y-ny,top], [x+nx,y+ny,top],
                ]))
            };
            let (s0,first) = section(0.)?;
            let (s1,last) = section(1.)?;
            // Keep only two sections live. A bent segment is resampled
            // in order so capture and presentation emit identical triangles.
            let mut bent = false;
            for j in 1..n {
                let t = j as f64 / n as f64;
                let (_,mid) = section(t)?;
                if (0..3).any(|k| (mid[k][2]-(first[k][2]*(1.-t)+last[k][2]*t)).abs()>0.06) {
                    bent = true;
                    break;
                }
            }
            let count = if bent { n } else { 1 };
            let (mut u,mut prev) = (s0,first);
            for j in 1..=count {
                let (v,next) = if j == count { (s1,last) } else { section(j as f64/n as f64)? };
                stone_panel(&mut mesh,[prev[1],next[1],next[3],prev[3]],
                    [nx/hw,ny/hw,0.],[u,v],false,emit)?;
                stone_panel(&mut mesh,[next[0],prev[0],prev[2],next[2]],
                    [-nx/hw,-ny/hw,0.],[v,u],false,emit)?;
                stone_panel(&mut mesh,[prev[3],next[3],next[2],prev[2]],
                    [0.,0.,1.],[u,v],true,emit)?;
                (u,prev) = (v,next);
            }
            station = s1;
        }
    }
    if !mesh.vertices.is_empty() {
        mesh.double_sided.push(0..mesh.vertices.len());
    }
    crate::render_roles::mark(&mut mesh, crate::render_roles::Role::StonePanel)?;
    Ok(mesh)
}

/// Piecewise-linear, world-aligned edge profile used by every adjoining tile.
/// Cache anchors in the caller if needed; this function allocates no query state.
pub fn edge_height(
    raw: impl Fn(f64, f64, Option<u8>) -> f64,
    b: [f64; 4],
    spacing: f64,
    x: f64,
    y: f64,
    side: Option<u8>,
) -> f64 {
    let vertical = if x as f32 == b[0] as f32 {
        Some((true, b[0], y, b[1], b[3]))
    } else if x as f32 == b[2] as f32 {
        Some((true, b[2], y, b[1], b[3]))
    } else if y as f32 == b[1] as f32 {
        Some((false, b[1], x, b[0], b[2]))
    } else if y as f32 == b[3] as f32 {
        Some((false, b[3], x, b[0], b[2]))
    } else {
        None
    };
    let Some((vertical, normal, u, lo, hi)) = vertical else {
        return raw(x, y, side);
    };
    if u < lo - 1e-7 || u > hi + 1e-7 {
        return raw(x, y, side);
    }
    let start = (u.clamp(lo, hi) / spacing).floor() * spacing;
    let a = lo.max(start);
    let z = hi.min(start + spacing);
    let point = |v| {
        if vertical {
            raw(normal, v, side) as f32 as f64
        } else {
            raw(v, normal, side) as f32 as f64
        }
    };
    if (u - lo).abs() < 1e-7 {
        return point(lo);
    }
    if (u - hi).abs() < 1e-7 {
        return point(hi);
    }
    let af = a as f32 as f64;
    let zf = z as f32 as f64;
    if zf - af <= 1e-7 {
        return point(a);
    }
    let t = ((u as f32 as f64 - af) / (zf - af)).clamp(0., 1.);
    point(a) * (1. - t) + point(z) * t
}

pub struct Walls {
    pub faces: Mesh,
    pub door_fills: Mesh,
}
#[derive(Clone, Copy)]
pub(crate) struct Door {
    pub floor: f64,
    pub height: f64,
    pub direction: [f64; 2],
    pub rail: bool,
}
fn wall_quad<const DISPLAY: bool>(
    mesh: &mut Mesh,
    ps: [[f64; 3]; 4],
    normal: [f64; 3],
    color: [f32; 3],
    uv: [[f64; 2]; 4],
    emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
) -> Result<()> {
    let start = mesh.vertices.len();
    // Source quads(true) winds both returns toward the opening. The
    // ordinary wall panels already run toward the lower side.
    let [a, b, c, _] = ps;
    let facing = ((b[1] - a[1]) * normal[0] - (b[0] - a[0]) * normal[1]) * (c[2] - b[2]);
    let order = if facing < 0. { [0, 2, 1, 0, 3, 2] } else { [0, 1, 2, 0, 2, 3] };
    if !DISPLAY {
        let [a,b,c,d,e,f] = order;
        emit([ps[a], ps[b], ps[c]])?;
        return emit([ps[d], ps[e], ps[f]]);
    }
    ordered_quad(mesh, ps, normal, color, order, emit)?;
    for (v, i) in mesh.vertices[start..].iter_mut().zip(order) {
        v.uv = uv[i].map(|x| x as f32);
        // U is nonnegative. Preserve the bottom edge through indexed chunk
        // packing for the additional depth skirt on pages without a tunnel.
        if i < 2 {
            v.uv[0] = -1. - v.uv[0];
        }
    }
    Ok(())
}
pub fn walls(
    sides: &Sides<'_>,
    height: impl Fn(f64, f64, u8) -> f64,
    bounds: [f64; 4],
    door: impl Fn(f64, f64, f64, f64) -> f64,
) -> Result<Walls> {
    walls_with_source::<true>(
        sides,
        &Default::default(),
        height,
        bounds,
        true,
        |x, y, ux, uy| {
            let floor = door(x, y, ux, uy);
            floor.is_finite().then_some(Door {
                floor,
                height: 4.4,
                direction: [0.; 2],
                rail: false,
            })
        },
        &mut |_| Ok(()),
    )
}
pub(crate) fn walls_with_source<const DISPLAY: bool>(
    sides: &Sides<'_>,
    base:&crate::terrain_cut::BaseCuts,
    height: impl Fn(f64, f64, u8) -> f64,
    bounds: [f64; 4],
    has_doors: bool,
    door: impl Fn(f64, f64, f64, f64) -> Option<Door>,
    emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
) -> Result<Walls> {
    let mut station_work=0;
    let mut out = Walls {
        faces: Mesh::default(),
        door_fills: Mesh::default(),
    };
    let color = [crate::linear(124), crate::linear(119), crate::linear(108)];
    let dark = [crate::linear(30), crate::linear(31), crate::linear(33)];
    for (owner, rings) in sides.outlines() {
        for ring in rings {
            let mut station = 0.;
            for i in 0..ring.len() {
                let a = ring[i];
                let b = ring[(i + 1) % ring.len()];
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let len = dx.hypot(dy);
                ensure!(
                    a.iter().chain(&b).all(|p| p.is_finite()) && len <= 100_000.,
                    "invalid retaining-wall outline"
                );
                if border(a, b, bounds) {
                    station = 0.;
                    continue;
                }
                if len < 1e-6 {
                    continue;
                }
                let nx = -dy / len;
                let ny = dx / len;
                let n = (len / 2.).ceil().max(1.) as usize;
                let start = station;
                station += len;
                let at = |t: f64| [a[0] + dx * t, a[1] + dy * t];
                let open = |t: f64| {
                    let [x, y] = at(t);
                    door(x, y, dx / len, dy / len).is_some()
                };
                let cuts=base.stations(a,b,&mut station_work)?;
                let n=if cuts.is_empty(){n}else{cuts.len()+1};
                let mut stations = Vec::new();
                stations.try_reserve_exact(if has_doors { 2 * n + 1 } else { n + 1 })?;
                stations.push(0.);
                for j in 0..n {
                    let mut lo = *stations.last().expect("initial wall station");
                    let end=if cuts.is_empty(){(j+1) as f64/n as f64}else{cuts.get(j).copied().unwrap_or(1.)};
                    if has_doors {
                        let mut hi = end;
                        let before = open(lo);
                        if before != open(hi) {
                            while (hi - lo) * len > 0.005 {
                                let mid = (lo + hi) / 2.;
                                if open(mid) == before {
                                    lo = mid;
                                } else {
                                    hi = mid;
                                }
                            }
                            stations.push((lo + hi) / 2.);
                        }
                    }
                    stations.push(end);
                }
                for pair in stations.windows(2) {
                    let (u, v) = (pair[0], pair[1]);
                    let (p, r) = (at(u), at(v));
                    let Some((left, right)) =
                        sides.boundary(owner, (p[0] + r[0]) / 2., (p[1] + r[1]) / 2., nx, ny)
                    else {
                        continue;
                    };
                    let (pl, pr, rl, rr) = (
                        height(p[0], p[1], left),
                        height(p[0], p[1], right),
                        height(r[0], r[1], left),
                        height(r[0], r[1], right),
                    );
                    if [pl, pr, rl, rr].iter().any(|h| !h.is_finite()) {
                        continue;
                    }
                    if (pl - pr).abs() < 0.03 && (rl - rr).abs() < 0.03 {
                        continue;
                    }
                    if (left == 1 && pl + rl > pr + rr) || (right == 1 && pr + rr > pl + rl) {
                        continue;
                    }
                    let (mut p0, mut r0) = (pl.min(pr), rl.min(rr));
                    let (p1, r1) = (pl.max(pr), rl.max(rr));
                    let opening = door((p[0] + r[0]) / 2., (p[1] + r[1]) / 2., dx / len, dy / len);
                    let facing = if pl + rl < pr + rr { 1. } else { -1. };
                    let normal = [nx * facing, ny * facing, 0.];
                    let at = |p: [f64; 2], h| [p[0], p[1], h];
                    let quay = left == 1 || right == 1;
                    let concrete = [157, 152, 140].map(crate::linear);
                    let panel = |mesh: &mut Mesh,
                                 low: [f64; 2],
                                 high: [f64; 2],
                                 frame: bool,
                                 emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>|
                     -> Result<()> {
                        let [pd, rd] = low;
                        let [ph, rh] = high;
                        let ps = if facing > 0. {
                            [at(r, rd), at(p, pd), at(p, ph), at(r, rh)]
                        } else {
                            [at(p, pd), at(r, rd), at(r, rh), at(p, ph)]
                        };
                        let repeat = if quay { 5.8 } else { 6. };
                        let from = (start + len * if facing > 0. { v } else { u }) / repeat;
                        let to = (start + len * if facing > 0. { u } else { v }) / repeat;
                        let foot = |h: f64| 0.035_f64.max(0.8805 - 0.691 / 2. * h.max(0.) / 2.2);
                        let uv = if quay {
                            [
                                [from, foot(ps[3][2] - ps[0][2])],
                                [to, foot(ps[2][2] - ps[1][2])],
                                [to, 0.8805],
                                [from, 0.8805],
                            ]
                        } else {
                            [
                                [from, ps[0][2] / 4.5],
                                [to, ps[1][2] / 4.5],
                                [to, ps[2][2] / 4.5],
                                [from, ps[3][2] / 4.5],
                            ]
                        };
                        wall_quad::<DISPLAY>(
                            mesh,
                            ps,
                            normal,
                            if quay && !frame { color } else { concrete },
                            uv,
                            emit,
                        )
                    };
                    if let Some(d) = opening.filter(|d| {
                        d.rail && d.floor - (p0 + r0) / 2. >= 1.5 && d.floor < (p1 + r1) / 2. - 1.5
                    }) {
                        panel(&mut out.faces, [p0, r0], [d.floor; 2], true, emit)?;
                        p0 = d.floor;
                        r0 = d.floor;
                    }
                    let open = opening.filter(|d| (d.floor - (p0 + r0) / 2.).abs() < 1.5);
                    if let Some(d) = open {
                        let pd = p0;
                        let rd = r0;
                        p0 = p1.min(p0.max(d.floor + d.height));
                        r0 = r1.min(r0.max(d.floor + d.height));
                        if p0 > pd || r0 > rd {
                            let ps = if facing > 0. {
                                [at(r, rd), at(p, pd), at(p, p0), at(r, r0)]
                            } else {
                                [at(p, pd), at(r, rd), at(r, r0), at(p, p0)]
                            };
                            if DISPLAY { quad(&mut out.door_fills, ps, normal, dark, &mut |_| Ok(()))?; }
                            let [wx, wy] = d.direction;
                            let depth = if (nx * wx + ny * wy) * facing > 0. {
                                -1.6
                            } else {
                                1.6
                            };
                            if wx != 0. || wy != 0. {
                                for (a, b, sign) in
                                    [(at(p, pd), at(p, p0), 1.), (at(r, rd), at(r, r0), -1.)]
                                {
                                    let ux = sign * dx / len;
                                    let uy = sign * dy / len;
                                    if door(a[0] - ux * 0.01, a[1] - uy * 0.01, ux, uy).is_some() {
                                        continue;
                                    }
                                    let back =
                                        |v: [f64; 3]| [v[0] + depth * wx, v[1] + depth * wy, v[2]];
                                    let h = a[2] / 4.5;
                                    let top = b[2] / 4.5;
                                    let w = depth.abs() / 6.;
                                    wall_quad::<DISPLAY>(
                                        &mut out.faces,
                                        [a, back(a), back(b), b],
                                        [ux, uy, 0.],
                                        concrete,
                                        [[0., h], [w, h], [w, top], [0., top]],
                                        emit,
                                    )?;
                                }
                            }
                        }
                        if p1 - p0 < 0.03 && r1 - r0 < 0.03 {
                            continue;
                        }
                    }
                    panel(&mut out.faces, [p0, r0], [p1, r1], false, emit)?;
                }
            }
        }
    }
    Ok(out)
}
