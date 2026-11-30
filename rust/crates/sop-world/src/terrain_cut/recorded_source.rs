//! Recorded indexed source algorithm; test-only until cumulative resource admission.
use super::earcut;
use crate::bounded::Polygon;
fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn source_round(x: f64) -> i64 {
    let lo = x.floor();
    (if x < lo + 0.5 { lo } else { lo + 1. }) as i64
}
fn source_sign(x: f64) -> f64 {
    if x > 0. {
        1.
    } else if x < 0. {
        -1.
    } else {
        x
    }
}
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

const EPS: f64 = 1e-7;
const CELL: f64 = 16.;
const MAX_PARTS: usize = 65_536;
type Key = (i64, i64);
#[derive(Clone, Copy, Debug)]
struct Vertex {
    pub p: [f64; 2],
    pub alpha: f64,
    original: Option<usize>,
}
fn key(p: [f64; 2]) -> Key {
    (source_round(p[0] / EPS), source_round(p[1] / EPS))
}
#[derive(Clone, Copy)]
struct Segment {
    a: [f64; 2],
    b: [f64; 2],
    normal: [f64; 2],
}
impl Segment {
    fn distance(self, p: [f64; 2]) -> f64 {
        (p[0] - self.a[0]) * self.normal[0] + (p[1] - self.a[1]) * self.normal[1]
    }
    fn enters(self, tri: &[Vertex; 3]) -> bool {
        let c = [
            (tri[0].p[0] + tri[1].p[0] + tri[2].p[0]) / 3.,
            (tri[0].p[1] + tri[1].p[1] + tri[2].p[1]) / 3.,
        ];
        let (mut lo, mut hi) = (0_f64, 1_f64);
        for i in 0..3 {
            let a = tri[i].p;
            let b = tri[(i + 1) % 3].p;
            let sign = source_sign(cross(a, b, c));
            let da = sign * cross(a, b, self.a);
            let db = sign * cross(a, b, self.b);
            if da < 0. && db < 0. {
                return false;
            }
            if da < 0. {
                lo = lo.max(da / (da - db));
            } else if db < 0. {
                hi = hi.min(da / (da - db));
            }
            if lo > hi {
                return false;
            }
        }
        hi - lo > 1e-10
    }
}
pub struct RecordedIndex {
    segments: Vec<Segment>,
    cells: BTreeMap<(i64, i64), Vec<usize>>,
    seen: Vec<u32>,
    stamp: u32,
}
impl RecordedIndex {
    pub fn new<'a>(polys: impl Iterator<Item = &'a Polygon>) -> Result<Self> {
        let mut result = Self {
            segments: Vec::new(),
            cells: BTreeMap::new(),
            seen: Vec::new(),
            stamp: 0,
        };
        let mut unique = BTreeSet::new();
        let mut entries = 0_usize;
        for polygon in polys {
            for ring in polygon {
                for i in 0..ring.len() {
                    let a = ring[i];
                    let b = ring[(i + 1) % ring.len()];
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let len = crate::source_math::hypot2(dx, dy);
                    ensure!(
                        a.iter()
                            .chain(&b)
                            .all(|v| v.is_finite() && v.abs() <= 100_000_000.)
                            && len <= 100_000.,
                        "invalid terrain cut outline"
                    );
                    if len <= EPS {
                        continue;
                    }
                    let (ka, kb) = (key(a), key(b));
                    if !unique.insert(if ka < kb { (ka, kb) } else { (kb, ka) }) {
                        continue;
                    }
                    let id = result.segments.len();
                    result.segments.push(Segment {
                        a,
                        b,
                        normal: [-dy / len, dx / len],
                    });
                    let lo = [
                        (a[0].min(b[0]) / CELL).floor() as i64,
                        (a[1].min(b[1]) / CELL).floor() as i64,
                    ];
                    let hi = [
                        (a[0].max(b[0]) / CELL).floor() as i64,
                        (a[1].max(b[1]) / CELL).floor() as i64,
                    ];
                    let n = (hi[0] - lo[0] + 1) as usize * (hi[1] - lo[1] + 1) as usize;
                    entries = entries.saturating_add(n);
                    ensure!(entries <= 4_000_000, "terrain cut index exceeds budget");
                    for x in lo[0]..=hi[0] {
                        for y in lo[1]..=hi[1] {
                            result.cells.entry((x, y)).or_default().push(id);
                        }
                    }
                }
            }
        }
        result.seen.resize(result.segments.len(), 0);
        Ok(result)
    }
    fn near(&mut self, tri: &[Vertex; 3]) -> Result<Vec<Segment>> {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen.fill(0);
            self.stamp = 1;
        }
        let lo = [
            tri.iter().map(|v| v.p[0]).fold(f64::INFINITY, f64::min),
            tri.iter().map(|v| v.p[1]).fold(f64::INFINITY, f64::min),
        ];
        let hi = [
            tri.iter().map(|v| v.p[0]).fold(f64::NEG_INFINITY, f64::max),
            tri.iter().map(|v| v.p[1]).fold(f64::NEG_INFINITY, f64::max),
        ];
        ensure!(
            lo.iter()
                .chain(&hi)
                .all(|v| v.is_finite() && v.abs() <= 100_000_000.),
            "invalid terrain cut triangle"
        );
        let mut out = Vec::new();
        let from = lo.map(|v| (v / CELL).floor() as i64);
        let to = hi.map(|v| (v / CELL).floor() as i64);
        ensure!(
            (to[0] - from[0] + 1) as u128 * (to[1] - from[1] + 1) as u128 <= 1_000_000,
            "terrain cut query exceeds budget"
        );
        for x in from[0]..=to[0] {
            for y in from[1]..=to[1] {
                for &id in self.cells.get(&(x, y)).into_iter().flatten() {
                    if self.seen[id] == self.stamp {
                        continue;
                    }
                    self.seen[id] = self.stamp;
                    let s = self.segments[id];
                    if s.a[0].max(s.b[0]) < lo[0]
                        || s.a[0].min(s.b[0]) > hi[0]
                        || s.a[1].max(s.b[1]) < lo[1]
                        || s.a[1].min(s.b[1]) > hi[1]
                    {
                        continue;
                    }
                    out.push(s);
                }
            }
        }
        Ok(out)
    }
    /// Expanded triangles preserve the source's side ownership and interpolated
    /// alpha; the ordinary chunk indexer later shares identical render vertices.
    fn triangles(
        &mut self,
        tri: [Vertex; 3],
        at: &impl Fn(f64, f64) -> u8,
        corner: &impl Fn(Vertex) -> u8,
    ) -> Result<Vec<(u8, [Vertex; 3])>> {
        ensure!(
            tri.iter()
                .all(|v| v.p.iter().all(|p| p.is_finite() && p.abs() <= 100_000_000.)),
            "invalid terrain cut triangle"
        );
        let signed = cross(tri[0].p, tri[1].p, tri[2].p);
        if signed.abs() <= EPS * EPS {
            return Ok(Vec::new());
        }
        let sign = source_sign(signed);
        let nearby = self.near(&tri)?;
        let segments = nearby
            .iter()
            .filter(|s| {
                let ds = tri.map(|v| s.distance(v.p));
                ds.into_iter().fold(f64::INFINITY, f64::min) < -EPS
                    && ds.into_iter().fold(f64::NEG_INFINITY, f64::max) > EPS
                    && s.enters(&tri)
            })
            .collect::<Vec<_>>();
        let centre = |poly: &[Vertex]| {
            at(
                poly.iter().map(|v| v.p[0]).sum::<f64>() / poly.len() as f64,
                poly.iter().map(|v| v.p[1]).sum::<f64>() / poly.len() as f64,
            )
        };
        if segments.is_empty() {
            return Ok(vec![(
                if nearby.is_empty() {
                    corner(tri[0])
                } else {
                    centre(&tri)
                },
                tri,
            )]);
        }
        let mut parts = vec![tri.to_vec()];
        for s in segments {
            parts = parts.into_iter().flat_map(|part| split(part, *s)).collect();
            ensure!(
                parts.len() <= MAX_PARTS,
                "terrain cut arrangement exceeds budget"
            );
        }
        // Vec preserves Map insertion order; labels are at most 256 values.
        let mut sides: Vec<(u8, Vec<Vec<Vertex>>)> = Vec::new();
        for part in parts {
            let label = centre(&part);
            if let Some((_, list)) = sides.iter_mut().find(|(l, _)| *l == label) {
                list.push(part);
            } else {
                sides.push((label, vec![part]));
            }
        }
        if sides.len() == 1 {
            return Ok(vec![(sides[0].0, tri)]);
        }
        let mut output = Vec::new();
        let push = |output: &mut Vec<_>, label, mut t: [Vertex; 3]| {
            let signed = cross(t[0].p, t[1].p, t[2].p);
            if signed.abs() > EPS * EPS {
                if source_sign(signed) != sign {
                    t.swap(1, 2);
                }
                output.push((label, t));
            }
        };
        for (label, parts) in sides {
            if parts.len() == 1 {
                let ring = simplify(parts.into_iter().next().unwrap());
                for i in 1..ring.len() - 1 {
                    push(&mut output, label, [ring[0], ring[i], ring[i + 1]]);
                }
                continue;
            }
            let rings = outline(parts, sign)?;
            let outer = rings
                .iter()
                .filter(|r| area(r) * sign > EPS * EPS)
                .collect::<Vec<_>>();
            let mut assigned = vec![Vec::new(); outer.len()];
            for hole in rings.iter().filter(|r| area(r) * sign < -EPS * EPS) {
                let owner = outer
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| inside(hole[0].p, r))
                    .min_by(|(_, a), (_, b)| area(a).abs().total_cmp(&area(b).abs()))
                    .map(|(i, _)| i);
                let Some(owner) = owner else {
                    anyhow::bail!("terrain cut hole has no outer ring");
                };
                assigned[owner].push(hole);
            }
            for (i, ring) in outer.into_iter().enumerate() {
                // ShapeUtils removes repeated closing vertices before earcut.
                let open = |r: &[Vertex]| {
                    let n = r.len();
                    if n > 2 && r[0].p == r[n - 1].p {
                        n - 1
                    } else {
                        n
                    }
                };
                let mut flat = ring[..open(ring)].to_vec();
                let mut holes = Vec::new();
                for h in &assigned[i] {
                    holes.push(flat.len());
                    flat.extend_from_slice(&h[..open(h)]);
                }
                let coords = flat.iter().map(|v| v.p).collect::<Vec<_>>();
                for ids in earcut::triangulate(&coords, &holes)?.as_chunks::<3>().0 {
                    push(
                        &mut output,
                        label,
                        [flat[ids[0]], flat[ids[1]], flat[ids[2]]],
                    );
                }
            }
        }
        Ok(output)
    }
}
fn split(poly: Vec<Vertex>, s: Segment) -> Vec<Vec<Vertex>> {
    let ds = poly.iter().map(|v| s.distance(v.p)).collect::<Vec<_>>();
    if !ds.iter().any(|&d| d > EPS) || !ds.iter().any(|&d| d < -EPS) {
        return vec![poly];
    }
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let da = ds[i];
        let db = ds[(i + 1) % poly.len()];
        if da >= -EPS {
            left.push(a);
        }
        if da <= EPS {
            right.push(a);
        }
        if (da > EPS && db < -EPS) || (da < -EPS && db > EPS) {
            let t = da / (da - db);
            let v = Vertex {
                p: [
                    a.p[0] + (b.p[0] - a.p[0]) * t,
                    a.p[1] + (b.p[1] - a.p[1]) * t,
                ],
                alpha: a.alpha + (b.alpha - a.alpha) * t,
                original: None,
            };
            left.push(v);
            right.push(v);
        }
    }
    vec![left, right]
}
fn simplify(mut ring: Vec<Vertex>) -> Vec<Vertex> {
    while ring.len() > 3 {
        let n = ring.len();
        let Some(i) = (0..n).find(|&i| {
            let a = ring[(i + n - 1) % n].p;
            let b = ring[i].p;
            let c = ring[(i + 1) % n].p;
            ((b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])).abs()
                <= EPS
                    * (crate::source_math::hypot2(b[0] - a[0], b[1] - a[1])
                        + crate::source_math::hypot2(c[0] - b[0], c[1] - b[1]))
        }) else {
            break;
        };
        ring.remove(i);
    }
    ring
}
#[derive(Clone, Copy)]
struct Edge {
    a: Vertex,
    b: Vertex,
    from: Key,
    to: Key,
}
fn outline(parts: Vec<Vec<Vertex>>, sign: f64) -> Result<Vec<Vec<Vertex>>> {
    let mut canonical = BTreeMap::new();
    let mut lookup = BTreeMap::new();
    let mut edges: Vec<Option<Edge>> = Vec::new();
    for part in parts {
        for i in 0..part.len() {
            let a0 = part[i];
            let b0 = part[(i + 1) % part.len()];
            let from = key(a0.p);
            let to = key(b0.p);
            if from == to {
                continue;
            }
            let a = *canonical.entry(from).or_insert(a0);
            let b = *canonical.entry(to).or_insert(b0);
            if let Some(id) = lookup.remove(&(to, from)) {
                edges[id] = None;
            } else {
                let e = Some(Edge { a, b, from, to });
                if let Some(&id) = lookup.get(&(from, to)) {
                    edges[id] = e;
                } else {
                    lookup.insert((from, to), edges.len());
                    edges.push(e);
                }
            }
        }
    }
    let mut outgoing = BTreeMap::<Key, Vec<usize>>::new();
    for (id, e) in edges.iter().enumerate() {
        if let Some(e) = e {
            outgoing.entry(e.from).or_default().push(id);
        }
    }
    let mut rings = Vec::new();
    for start_id in 0..edges.len() {
        let Some(mut edge) = edges[start_id] else {
            continue;
        };
        let mut id = start_id;
        let start = edge.from;
        let mut ring = Vec::new();
        loop {
            ring.push(edge.a);
            edges[id] = None;
            if edge.to == start {
                break;
            }
            let choices = outgoing
                .get(&edge.to)
                .into_iter()
                .flatten()
                .copied()
                .filter(|&id| edges[id].is_some());
            let dx = edge.b.p[0] - edge.a.p[0];
            let dy = edge.b.p[1] - edge.a.p[1];
            let turn = |id: usize| {
                let q = edges[id].unwrap();
                let ex = q.b.p[0] - q.a.p[0];
                let ey = q.b.p[1] - q.a.p[1];
                sign * (dx * ey - dy * ex).atan2(dx * ex + dy * ey)
            };
            let next =
                choices.reduce(|best, next| if turn(next) > turn(best) { next } else { best });
            let Some(next) = next else {
                anyhow::bail!("open terrain cut outline");
            };
            id = next;
            edge = edges[id].unwrap();
        }
        let ring = simplify(ring);
        if ring.len() >= 3 {
            rings.push(ring);
        }
    }
    Ok(rings)
}
fn area(ring: &[Vertex]) -> f64 {
    let o = ring[0].p;
    (0..ring.len())
        .map(|i| cross(o, ring[i].p, ring[(i + 1) % ring.len()].p))
        .sum::<f64>()
        / 2.
}
fn inside(p: [f64; 2], ring: &[Vertex]) -> bool {
    let mut on = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let a = ring[i].p;
        let b = ring[j].p;
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            on = !on;
        }
        j = i;
    }
    on
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Id {
    Original(usize, u8),
    Generated(Key, u8, Option<u32>),
}
struct Output {
    positions: Vec<f64>,
    indices: Vec<usize>,
    sides: Vec<u8>,
    extra: Option<Vec<f64>>,
}
impl RecordedIndex {
    fn indexed(
        &mut self,
        geometry: crate::ground_subdivision::Geometry,
        at: impl Fn(f64, f64) -> u8,
    ) -> Result<Output> {
        use std::cell::RefCell;
        ensure!(
            geometry.indices.len().is_multiple_of(3)
                && geometry
                    .indices
                    .iter()
                    .all(|&i| i < geometry.positions.len())
                && geometry
                    .extra
                    .as_ref()
                    .is_none_or(|v| v.len() == geometry.positions.len()),
            "recorded source input"
        );
        let input = geometry
            .positions
            .iter()
            .enumerate()
            .map(|(i, p)| Vertex {
                p: [p[0], -p[2]],
                alpha: geometry.extra.as_ref().map_or(0., |v| v[i]),
                original: Some(i),
            })
            .collect::<Vec<_>>();
        let labels = RefCell::new(vec![None; input.len()]);
        let corner = |v: Vertex| {
            let i = v.original.expect("source original corner");
            if let Some(label) = labels.borrow()[i] {
                return label;
            }
            let label = at(v.p[0], v.p[1]);
            labels.borrow_mut()[i] = Some(label);
            label
        };
        let mut out = Output {
            positions: Vec::new(),
            indices: Vec::new(),
            sides: Vec::new(),
            extra: geometry.extra.as_ref().map(|_| Vec::new()),
        };
        let mut ids = BTreeMap::new();
        for tri in geometry.indices.as_chunks::<3>().0 {
            for (label, vertices) in self.triangles(tri.map(|i| input[i]), &at, &corner)? {
                for p in vertices {
                    let key = if let Some(i) = p.original {
                        Id::Original(i, label)
                    } else {
                        Id::Generated(
                            key(p.p),
                            label,
                            out.extra.as_ref().map(|_| {
                                let a = p.alpha as f32;
                                if a.is_nan() {
                                    0x7fc00000
                                } else if a == 0. {
                                    0
                                } else {
                                    a.to_bits()
                                }
                            }),
                        )
                    };
                    let id = if let Some(&id) = ids.get(&key) {
                        id
                    } else {
                        let id = out.sides.len();
                        out.positions.extend([p.p[0], 0., -p.p[1]]);
                        out.sides.push(label);
                        if let Some(alpha) = &mut out.extra {
                            alpha.push(p.alpha);
                        }
                        ids.insert(key, id);
                        id
                    };
                    out.indices.push(id);
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use serde_json::Value;
    use std::cell::Cell;
    #[derive(Deserialize)]
    struct Fixture {
        cases: Vec<Case>,
    }
    #[derive(Deserialize)]
    struct Case {
        name: String,
        outlines: Vec<Polygon>,
        index: IndexRecord,
        near: Vec<Near>,
        jobs: Vec<Job>,
    }
    #[derive(Deserialize)]
    struct IndexRecord {
        segments: Vec<SegmentRecord>,
        cells: Vec<(String, Vec<usize>)>,
    }
    #[derive(Deserialize)]
    struct SegmentRecord {
        a: [Value; 2],
        b: [Value; 2],
        nx: Value,
        ny: Value,
    }
    #[derive(Deserialize)]
    struct Near {
        #[serde(rename = "box")]
        box_: [f64; 4],
        stamp: u32,
        ids: Vec<usize>,
    }
    #[derive(Deserialize)]
    struct Input {
        pos: Vec<[Value; 3]>,
        idx: Vec<usize>,
        extra: Option<Vec<Value>>,
    }
    #[derive(Deserialize)]
    struct Job {
        input: Input,
        pos: Vec<Value>,
        idx: Vec<usize>,
        side: Vec<u8>,
        extra: Option<Vec<Value>>,
        calls: Vec<(Value, Value, u8)>,
    }
    fn value(v: &Value) -> f64 {
        match v.as_str() {
            Some("nan") => f64::NAN,
            Some("inf") => f64::INFINITY,
            Some("-inf") => f64::NEG_INFINITY,
            Some("-zero") => -0.,
            _ => v.as_f64().unwrap(),
        }
    }
    fn same(a: f64, b: f64) -> bool {
        a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
    }
    #[test]
    fn complete_recorded_source_indexed_cut_arrays_and_query_order() {
        let f: Fixture = serde_json::from_slice(
            &crate::unpack(include_bytes!(
                "../../../../tests/fixtures/ground-cut.json.gz"
            ))
            .unwrap(),
        )
        .unwrap();
        for c in f.cases {
            let mut index = RecordedIndex::new(c.outlines.iter()).unwrap();
            assert_eq!(
                index.segments.len(),
                c.index.segments.len(),
                "{} source unique",
                c.name
            );
            for (a, b) in index.segments.iter().zip(&c.index.segments) {
                for (a, b) in
                    a.a.into_iter()
                        .chain(a.b)
                        .chain(a.normal)
                        .zip(b.a.iter().chain(&b.b).chain([&b.nx, &b.ny]))
                {
                    assert!(same(a, value(b)), "{} source segment {a:?}!={b:?}", c.name);
                }
            }
            assert_eq!(index.cells.len(), c.index.cells.len());
            for (key, ids) in c.index.cells {
                let (x, y) = key.split_once(',').unwrap();
                assert_eq!(
                    index.cells.get(&(x.parse().unwrap(), y.parse().unwrap())),
                    Some(&ids)
                );
            }
            index.stamp = 0xfffffffe;
            for near in c.near {
                let [x0, y0, x1, y1] = near.box_;
                let query = [[x0, y0], [x1, y0], [x1, y1]].map(|p| Vertex {
                    p,
                    alpha: 0.,
                    original: None,
                });
                let actual = index.near(&query).unwrap();
                let ids = actual
                    .iter()
                    .map(|s| {
                        index
                            .segments
                            .iter()
                            .position(|t| t.a == s.a && t.b == s.b)
                            .unwrap()
                    })
                    .collect::<Vec<_>>();
                assert_eq!(ids, near.ids, "{} source near", c.name);
                assert_eq!(index.stamp, near.stamp);
            }
            for j in c.jobs {
                let at = Cell::new(0);
                let out = index
                    .indexed(
                        crate::ground_subdivision::Geometry {
                            positions: j
                                .input
                                .pos
                                .iter()
                                .map(|p| p.each_ref().map(value))
                                .collect(),
                            indices: j.input.idx,
                            extra: j
                                .input
                                .extra
                                .as_ref()
                                .map(|v| v.iter().map(value).collect()),
                        },
                        |x, y| {
                            let n = at.get();
                            at.set(n + 1);
                            let (ex, ey, label) = &j.calls[n];
                            assert!(
                                same(x, value(ex)) && same(y, value(ey)),
                                "{} label call{n} ({x:?},{y:?}) !=({ex:?},{ey:?})",
                                c.name
                            );
                            *label
                        },
                    )
                    .unwrap();
                assert_eq!(at.get(), j.calls.len(), "{} query count", c.name);
                assert_eq!(out.indices, j.idx, "{} indices", c.name);
                assert_eq!(out.sides, j.side, "{} sides", c.name);
                assert_eq!(
                    out.positions.len(),
                    j.pos.len(),
                    "{} position count",
                    c.name
                );
                for (a, b) in out.positions.iter().zip(&j.pos) {
                    assert!(same(*a, value(b)), "{} position {a:?}!={b:?}", c.name);
                }
                assert_eq!(out.extra.is_some(), j.extra.is_some());
                if let (Some(a), Some(b)) = (out.extra, j.extra) {
                    assert_eq!(a.len(), b.len());
                    for (a, b) in a.iter().zip(&b) {
                        assert!(same(*a, value(b)), "{} alpha", c.name);
                    }
                }
            }
        }
    }
}
