//! Where grass ends at harder ground: the strip on which it wears thin, bare earth shows
//! and blades, moss and dirt creep over the edge. Laid over everything else, because both
//! sides change along it; the shader (grass_edge.wgsl) draws it from how far across a point
//! lies. All of it hangs on the map alone, so two tiles agree where they meet.
use super::{Meter, Prepared, World, shade, source_layers, wear::rnd};
use crate::{bounded::Polygon, ground_subdivision as g, mapped_water::Depth};
use anyhow::{Context, Result, ensure};
use std::collections::HashMap;
type Point = [f64; 2];

/// Metres from the edge that the strip reaches into the grass.
const GRASS: f64 = 0.45;
/// The stones that `physics_source::kerbs` lays along the outside of a street.
const KERB: f64 = 0.3;
/// How far from an edge its two sides are read, and the raster they are read from.
const LOOK: f64 = 0.3;
const CELL: f64 = 0.25;
const STEP: f64 = 0.4;
/// Ends of outlines this close belong together; a kerb's end is known less exactly.
const JOIN: f64 = 0.35;
const JOIN_KERB: f64 = 0.8;

/// What grass can end at, in the order the shader knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hard {
    Loose,
    Stone,
    Asphalt,
    Kerb,
}
impl Hard {
    /// Metres that grass and dirt may creep out over it.
    fn reach(self) -> f64 {
        match self {
            Hard::Loose => 0.3,
            Hard::Asphalt => 0.2,
            Hard::Stone | Hard::Kerb => 0.12,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Top {
    Grass(u8),
    Hard(Hard),
    Other,
}
fn of(spec: &super::Spec) -> Option<Top> {
    Some(match spec.pattern {
        // The season's row and whether its green is a light one.
        5 | 7 | 13..=15 => Top::Grass(spec.season as u8 * 2 + u8::from(spec.rgb[1] > 155)),
        1 => Top::Hard(Hard::Asphalt),
        4 | 9 | 29 => Top::Hard(Hard::Stone),
        8 if spec.alpha < 1. => return None,
        8 | 11 | 26..=28 => Top::Hard(Hard::Loose),
        30 | 255 => return None,
        _ => Top::Other,
    })
}

/// The mapped covers in the order they are laid, and which of them are grass.
pub(crate) fn lawns() -> impl Iterator<Item = (&'static str, bool)> {
    source_layers().filter_map(|(_, spec)| of(spec).map(|top| (spec.name, matches!(top, Top::Grass(_)))))
}
struct Layer<'a> {
    top: Top,
    polygons: Vec<&'a Polygon>,
    /// Where the bits that name its kerbs begin (`World::gutter_edges`).
    kerbs: Option<usize>,
}
/// Everything that covers the ground of a tile, the lowest first.
fn layers(world: &World) -> Vec<Layer<'_>> {
    let t = &world.tiles[0].metadata;
    let rows = |map: &'_ std::collections::BTreeMap<String, Vec<Polygon>>, name: &str| map.get(name).map_or(0, Vec::len);
    let mut out = vec![Layer { top: Top::Hard(Hard::Asphalt), polygons: Vec::new(), kerbs: None }];
    let mut push = |polygons: Vec<_>, top, kerbs| {
        if !polygons.is_empty() {
            out.push(Layer { top, polygons, kerbs });
        }
    };
    for (_, spec) in source_layers() {
        if let Some(top) = of(spec) {
            push(t.areas.get(spec.name).into_iter().flatten().collect(), top, None);
        }
    }
    let corners = |map: &std::collections::BTreeMap<String, Vec<Polygon>>, name: &str| map.get(name).into_iter().flatten().flatten().map(Vec::len).sum::<usize>();
    let road = corners(&t.roads, "road");
    let sett = road + corners(&t.roads, "sett");
    let bed = sett + corners(&t.areas, "parking");
    let kerbs = |at| (!world.gutter_edges.is_empty()).then_some(at);
    push(t.areas.get("square_asphalt").into_iter().flatten().collect(), Top::Hard(Hard::Asphalt), None);
    push(t.areas.get("parking").into_iter().flatten().collect(), Top::Hard(Hard::Asphalt), kerbs(sett));
    for (name, top, bits) in [
        ("dirt", Top::Hard(Hard::Loose), None),
        ("path", Top::Hard(Hard::Stone), None),
        ("pavement", Top::Hard(Hard::Stone), None),
        ("pavement_asphalt", Top::Hard(Hard::Asphalt), None),
        ("road", Top::Hard(Hard::Asphalt), kerbs(0)),
        ("sett", Top::Hard(Hard::Stone), kerbs(road)),
        ("trambed", Top::Hard(Hard::Loose), kerbs(bed)),
        ("bed_gravel", Top::Hard(Hard::Loose), None),
        ("raised_grass", Top::Other, None),
        ("raised_gravel", Top::Other, None),
        ("bridge", Top::Other, None),
    ] {
        if rows(&t.roads, name) > 0 {
            push(t.roads[name].iter().collect(), top, bits);
        }
    }
    for name in ["water", "bridge"] {
        push(t.areas.get(name).into_iter().flatten().collect(), Top::Other, None);
    }
    push(t.structures.iter().filter(|s| s.level >= 0).flat_map(|s| &s.polys).collect(), Top::Other, None);
    push(t.buildings.iter().filter(|b| b.minh < 3.).map(|b| &b.rings).collect(), Top::Other, None);
    out
}

/// Which layer lies on top, by quarter metre.
struct Map {
    corner: Point,
    size: [usize; 2],
    cells: Vec<u8>,
}
impl Map {
    fn new(b: [f64; 4], m: &mut Meter<'_>, prior: usize) -> Result<Self> {
        let size = [b[2] - b[0], b[3] - b[1]].map(|v| (v / CELL).ceil().max(1.) as usize);
        ensure!(size.iter().all(|n| *n <= 4096), "grass edge map");
        m.phase(prior + size[0] * size[1])?;
        let mut cells = Vec::new();
        cells.try_reserve_exact(size[0] * size[1])?;
        cells.resize(size[0] * size[1], 0);
        Ok(Self { corner: [b[0], b[1]], size, cells })
    }
    fn fill(&mut self, polygon: &Polygon, value: u8, cuts: &mut Vec<(u32, f32)>, m: &mut Meter<'_>) -> Result<()> {
        cuts.clear();
        for ring in polygon {
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                let (a, b) = if a[1] < b[1] { (a, b) } else { (b, a) };
                let row = |y: f64| ((y - self.corner[1]) / CELL - 0.5).ceil().clamp(0., self.size[1] as f64) as usize;
                let rows = row(a[1])..row(b[1]);
                m.work(1 + rows.len() as u64)?;
                cuts.try_reserve(rows.len())?;
                for j in rows {
                    let y = self.corner[1] + (j as f64 + 0.5) * CELL;
                    cuts.push((j as u32, (a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1])) as f32));
                }
            }
        }
        m.work(cuts.len() as u64 * 4)?;
        cuts.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for pair in cuts.chunks_exact(2) {
            let column = |x: f32| ((f64::from(x) - self.corner[0]) / CELL - 0.5).ceil().clamp(0., self.size[0] as f64) as usize;
            let (from, to) = (column(pair[0].1), column(pair[1].1));
            if pair[0].0 == pair[1].0 && from < to {
                m.work(1 + (to - from) as u64 / 16)?;
                let row = pair[0].0 as usize * self.size[0];
                self.cells[row + from..row + to].fill(value);
            }
        }
        Ok(())
    }
    fn at(&self, p: Point) -> Option<u8> {
        let [i, j] = [0, 1].map(|k| ((p[k] - self.corner[k]) / CELL).floor());
        (i >= 0. && j >= 0. && i < self.size[0] as f64 && j < self.size[1] as f64).then(|| self.cells[j as usize * self.size[0] + i as usize])
    }
}

/// One straight stretch, the grass to its left.
#[derive(Clone, Copy, Debug)]
struct Edge {
    a: Point,
    b: Point,
    hard: Hard,
    green: u8,
    /// Down on a street that has no kerb here.
    low: bool,
}
impl Edge {
    fn length(&self) -> f64 {
        (self.b[0] - self.a[0]).hypot(self.b[1] - self.a[1])
    }
    fn way(&self) -> Point {
        let l = self.length().max(1e-9);
        [(self.b[0] - self.a[0]) / l, (self.b[1] - self.a[1]) / l]
    }
    /// Into the grass.
    fn out(&self) -> Point {
        let [x, y] = self.way();
        [-y, x]
    }
    fn shift(&self) -> f64 {
        if self.hard == Hard::Kerb { KERB } else { 0. }
    }
    fn code(&self) -> f64 {
        f64::from(self.hard as u8 + self.green * 4)
    }
}
fn on_box(b: [f64; 4], p: Point, within: f64) -> bool {
    (0..4).any(|k| (p[k % 2] - b[k]).abs() < within)
}
fn trace(layers: &[Layer<'_>], map: &Map, bits: &[u8], b: [f64; 4], m: &mut Meter<'_>, prior: usize) -> Result<Vec<Edge>> {
    let mut out = Vec::<Edge>::new();
    for (rank, layer) in layers.iter().enumerate().filter(|(_, l)| l.top != Top::Other) {
        let mut ordinal = layer.kerbs.unwrap_or(0);
        for ring in layer.polygons.iter().copied().flatten() {
            let first = ordinal;
            ordinal += ring.len();
            for i in 0..ring.len() {
                let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
                let l = (q[0] - p[0]).hypot(q[1] - p[1]);
                if l < 0.02 || (0..4).any(|k| (p[k % 2] - b[k]).abs() < 0.05 && (q[k % 2] - b[k]).abs() < 0.05) {
                    continue;
                }
                let kerb = layer.kerbs.is_some() && {
                    let at = first + i;
                    bits.get(at / 8).context("grass edge kerb bits")? & (1 << (at % 8)) != 0
                };
                let count = (l / STEP).ceil();
                m.work(count as u64 * 4)?;
                let side = [-(q[1] - p[1]) / l, (q[0] - p[0]) / l];
                let look = if kerb { LOOK + KERB } else { LOOK };
                let point = |t: f64| [p[0] + (q[0] - p[0]) * t / count, p[1] + (q[1] - p[1]) * t / count];
                let read = |t: f64, d: f64| {
                    let c = point(t);
                    map.at([c[0] + side[0] * d, c[1] + side[1] * d])
                };
                let mut open: Option<(f64, (bool, Hard, u8, bool))> = None;
                let mut close = |from: f64, to: f64, (left, hard, green, low): (bool, Hard, u8, bool)| -> Result<()> {
                    let (a, b) = if left { (point(from), point(to)) } else { (point(to), point(from)) };
                    if out.len() == out.capacity() {
                        let grow = out.capacity().max(256);
                        m.phase(prior + (out.capacity() + 2 * grow) * size_of::<Edge>())?;
                        out.try_reserve_exact(grow)?;
                    }
                    out.push(Edge { a, b, hard, green, low });
                    Ok(())
                };
                for k in 0..=count as usize {
                    let t = k as f64;
                    let found = if t < count { read(t + 0.5, look).zip(read(t + 0.5, -look)) } else { None };
                    // Outlines that lie on one another belong to the layer on top.
                    let found = found.filter(|(u, v)| usize::from(*u.max(v)) == rank).and_then(|(u, v)| {
                        let [u, v] = [u, v].map(|k| &layers[usize::from(k)]);
                        let (left, hard, green, street) = match (u.top, v.top) {
                            (Top::Grass(green), Top::Hard(hard)) => (true, hard, green, v.kerbs),
                            (Top::Hard(hard), Top::Grass(green)) => (false, hard, green, u.kerbs),
                            _ => return None,
                        };
                        Some((left, if kerb { Hard::Kerb } else { hard }, green, street.is_some() && !kerb))
                    });
                    if let Some((from, kind)) = open.filter(|(_, kind)| found != Some(*kind)) {
                        close(from, t, kind)?;
                        open = None;
                    }
                    if let (None, Some(kind)) = (open, found) {
                        open = Some((t, kind));
                    }
                }
            }
        }
    }
    Ok(out)
}

/// The strip's three lines: out over the hard ground, the edge itself, in the grass.
type Row = [Point; 3];
const NONE: u32 = u32::MAX;
/// Follows every edge into the next one, across outlines too.
fn chain(edges: &[Edge], m: &mut Meter<'_>, prior: usize) -> Result<Vec<u32>> {
    m.phase(prior + edges.len() * 64)?;
    m.work(edges.len() as u64 * 16)?;
    let cell = |p: Point| p.map(|v| (v / JOIN_KERB).floor() as i32);
    let mut starts = HashMap::<[i32; 2], Vec<u32>>::with_capacity(edges.len());
    for (i, e) in edges.iter().enumerate() {
        starts.entry(cell(e.a)).or_default().push(i as u32);
    }
    let mut next = vec![NONE; edges.len()];
    let mut taken = vec![false; edges.len()];
    for (i, e) in edges.iter().enumerate() {
        let [x, y] = cell(e.b);
        let mut best = (f64::MAX, NONE);
        for (u, v) in (-1..=1).flat_map(|u| (-1..=1).map(move |v| (u, v))) {
            for &j in starts.get(&[x + u, y + v]).into_iter().flatten() {
                let s = &edges[j as usize];
                let d = (s.a[0] - e.b[0]).hypot(s.a[1] - e.b[1]);
                let most = if (e.hard == Hard::Kerb) != (s.hard == Hard::Kerb) { JOIN_KERB } else { JOIN };
                if d < most.min(best.0) && !taken[j as usize] && j as usize != i {
                    best = (d, j);
                }
            }
        }
        if best.1 != NONE {
            next[i] = best.1;
            taken[best.1 as usize] = true;
        }
    }
    Ok(next)
}
/// How far to move a corner so that it lies `d` into the grass from both edges.
fn mitre(e: &Edge, f: &Edge, d: [f64; 2]) -> Point {
    let (n, k) = (e.out(), f.out());
    let cos = n[0] * k[0] + n[1] * k[1];
    let cross = n[0] * k[1] - n[1] * k[0];
    let most = d[0].abs().max(d[1].abs());
    let mut x = if cos > 0.97 {
        let half = (d[0] + d[1]) / 2. / (1. + cos);
        [(n[0] + k[0]) * half, (n[1] + k[1]) * half]
    } else if cross.abs() < 0.1 {
        [n[0] * d[0], n[1] * d[0]]
    } else {
        [(d[0] * k[1] - d[1] * n[1]) / cross, (d[1] * n[0] - d[0] * k[0]) / cross]
    };
    // Never farther than the edges themselves reach, or the strip would fold over.
    let along = |v: Point, x: Point| v[0] * x[0] + v[1] * x[1];
    let back = (-along(e.way(), x)).max(along(f.way(), x));
    let scale = (2.2 * most / x[0].hypot(x[1]).max(1e-9)).min(0.45 * e.length().min(f.length()) / back.max(1e-9)).min(1.);
    x = x.map(|v| v * scale);
    x
}
/// Metres of a corner between two ways that are trodden bare: people cut across.
fn trodden(e: &Edge, f: &Edge) -> Option<f64> {
    let (v, w) = (e.way(), f.way());
    let turn = (v[0] * w[1] - v[1] * w[0]).atan2(v[0] * w[0] + v[1] * w[1]).to_degrees();
    let walked = |e: &Edge| e.hard != Hard::Kerb;
    let long = e.length().min(f.length()) > 1.2;
    ((40. ..150.).contains(&turn) && walked(e) && walked(f) && long).then(|| {
        let [x, y] = e.b.map(|v| v.round());
        0.45 + 0.75 * rnd(x, y, 51)
    })
}
/// How long the widening at a trodden corner takes to run out.
const FLARE: f64 = 2.2;
struct Strip<'a> {
    edges: &'a [Edge],
    bounds: [f64; 4],
}
impl Strip<'_> {
    fn row(&self, p: Point, e: &Edge, wide: f64) -> Row {
        let n = e.out();
        [-e.hard.reach(), 0., wide].map(|d| {
            let d = d + e.shift();
            [p[0] + n[0] * d, p[1] + n[1] * d]
        })
    }
    /// Where one edge runs into the next.
    fn joint(&self, e: &Edge, f: &Edge) -> Row {
        let mut p = [(e.b[0] + f.a[0]) / 2., (e.b[1] + f.a[1]) / 2.];
        let (v, w) = (e.way(), f.way());
        let cross = v[0] * w[1] - v[1] * w[0];
        if (e.b[0] - f.a[0]).hypot(e.b[1] - f.a[1]) > 0.01 && cross.abs() > 0.3 {
            let t = ((f.a[0] - e.b[0]) * w[1] - (f.a[1] - e.b[1]) * w[0]) / cross;
            if t.abs() < 1. {
                p = [e.b[0] + v[0] * t, e.b[1] + v[1] * t];
            }
        }
        let wide = trodden(e, f).unwrap_or(GRASS);
        [[-e.hard.reach(), -f.hard.reach()], [0.; 2], [wide; 2]].map(|d| {
            let x = mitre(e, f, [d[0] + e.shift(), d[1] + f.shift()]);
            [p[0] + x[0], p[1] + x[1]]
        })
    }
    /// Rows along one edge, from its start to its end.
    fn rows(&self, before: Option<&Edge>, e: &Edge, after: Option<&Edge>, out: &mut Vec<Row>) {
        out.clear();
        let (l, v) = (e.length(), e.way());
        let at = |s: f64| self.row([e.a[0] + v[0] * s, e.a[1] + v[1] * s], e, GRASS);
        // A strip that simply stops runs to a point, but not where the next tile goes on.
        let end = |p: Point, inside: f64, out: &mut Vec<Row>, first: bool| {
            let whole = self.row(p, e, GRASS);
            if on_box(self.bounds, p, 0.2) {
                out.push(whole);
            } else if first {
                out.push([whole[1]; 3]);
                out.push(at(inside));
            } else {
                out.push(at(l - inside));
                out.push([whole[1]; 3]);
            }
        };
        let short = (l * 0.4).min(0.6);
        match before {
            Some(b) => {
                out.push(self.joint(b, e));
                if trodden(b, e).is_some() && l > FLARE {
                    out.push(at(FLARE.min(l * 0.45)));
                }
            }
            None => end(e.a, short, out, true),
        }
        match after {
            Some(f) => {
                if trodden(e, f).is_some() && l > FLARE {
                    out.push(at(l - FLARE.min(l * 0.45)));
                }
                out.push(self.joint(e, f));
            }
            None => end(e.b, short, out, false),
        }
    }
}

pub(super) fn prepare(world: &World, out: &mut Prepared, m: &mut Meter<'_>) -> Result<()> {
    let b = world.tiles[0].metadata.r#box;
    let layers = layers(world);
    if !layers.iter().any(|l| matches!(l.top, Top::Grass(_))) {
        return Ok(());
    }
    ensure!(layers.len() < 255, "grass edge layers");
    let held = out.heap_bytes() + layers.iter().map(|l| size_of::<Layer>() + l.polygons.capacity() * 8).sum::<usize>();
    let mut map = Map::new(b, m, held)?;
    let mut cuts = Vec::new();
    for (rank, layer) in layers.iter().enumerate() {
        for polygon in &layer.polygons {
            map.fill(polygon, rank as u8, &mut cuts, m)?;
            m.phase(held + map.cells.len() + cuts.capacity() * size_of::<(u32, f32)>())?;
        }
    }
    // A wall or the foot of a fence stands on its edge; nothing creeps out from under it.
    let mut layers = layers;
    for w in &world.tiles[0].metadata.walls {
        let half = crate::steps::wall_half(w) + LOOK + 0.1;
        for pair in w.pts.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
            let [x, y] = [(b[1] - a[1]) / l * half, (a[0] - b[0]) / l * half];
            let quad = vec![vec![[a[0] + x, a[1] + y], [b[0] + x, b[1] + y], [b[0] - x, b[1] - y], [a[0] - x, a[1] - y]]];
            map.fill(&quad, layers.len() as u8, &mut cuts, m)?;
        }
    }
    layers.push(Layer { top: Top::Other, polygons: Vec::new(), kerbs: None });
    drop(cuts);
    let edges = trace(&layers, &map, &world.gutter_edges, b, m, held + map.cells.len())?;
    drop((map, layers));
    let scratch = edges.capacity() * (size_of::<Edge>() + 16);
    let next = chain(&edges, m, out.heap_bytes() + scratch)?;
    lay(&edges, &next, b, |mesh, low| {
        let prior = out.heap_bytes() + scratch;
        m.work(mesh.positions.len() as u64 * 4)?;
        shade::drape(world, mesh, out, m, prior, super::GRASS_EDGE, if low { Depth::Kerbs } else { Depth::Top })
    })
}
fn empty() -> g::Geometry {
    g::Geometry { extra: Some(Vec::new()), ..Default::default() }
}
fn lay(edges: &[Edge], next: &[u32], bounds: [f64; 4], mut done: impl FnMut(g::Geometry, bool) -> Result<()>) -> Result<()> {
    let mut before = vec![NONE; edges.len()];
    for (i, &j) in next.iter().enumerate().filter(|(_, j)| **j != NONE) {
        before[j as usize] = i as u32;
    }
    let strip = Strip { edges, bounds };
    let get = |i: u32| (i != NONE).then(|| &strip.edges[i as usize]);
    let mut rows = Vec::new();
    let mut meshes = [empty(), empty()];
    for (i, e) in edges.iter().enumerate() {
        let mesh = &mut meshes[usize::from(e.low)];
        strip.rows(get(before[i]), e, get(next[i]), &mut rows);
        if mesh.positions.len() > 4096 {
            done(std::mem::replace(mesh, empty()), e.low)?;
        }
        let at = mesh.positions.len();
        for row in &rows {
            for (p, across) in row.iter().zip([1., 2., 3.]) {
                mesh.positions.push([p[0], 0., -p[1]]);
                mesh.extra.as_mut().context("grass edge values")?.push(e.code() * 4. + across);
            }
        }
        for k in 0..rows.len() - 1 {
            for side in 0..2 {
                let [a, c] = [at + k * 3 + side, at + (k + 1) * 3 + side];
                // Seen from above and turning left, as the grass lies to the left.
                mesh.indices.extend([a, c, c + 1, a, c + 1, a + 1]);
            }
        }
    }
    let [level, low] = meshes;
    for (mesh, low) in [(level, false), (low, true)] {
        if !mesh.indices.is_empty() {
            done(mesh, low)?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests;
