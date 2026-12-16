//! Flat fallible supporting-line arrangements, preserving source part order.
//! Joining outlines and indexed output are separate resource boundaries.
use crate::ground_subdivision::{Budget, Error, Limits};
use std::{convert::Infallible, mem::size_of};
type Result<T> = std::result::Result<T, Error<Infallible>>;
const EPS: f64 = 1e-7;
const MAX_PARTS: usize = 65_536;
mod stair_retained;
pub(crate) use stair_retained::{arrange_transient_in,arrange_retained_in,arrange_retained_polygon_in};
pub(crate) trait ClipVertex: Copy {
    fn point(self) -> [f64; 2];
    /// Preserve the source's interpolation arithmetic and generated identity.
    fn between(self, other: Self, t: f64) -> Self;
}
pub(crate) trait ClipPlane {
    fn distance(&self, p: [f64; 2]) -> f64;
}
#[derive(Clone, Copy)]
struct Span {
    start: usize,
    end: usize,
}
pub(crate) struct Arrangement<V> {
    vertices: Vec<V>,
    spans: Vec<Span>,
}
impl<V: ClipVertex> Arrangement<V> {
    pub(crate) fn new(b: &mut Budget) -> Result<Self> {
        b.add(size_of::<Self>())?;
        Ok(Self {
            vertices: Vec::new(),
            spans: Vec::new(),
        })
    }
    pub(crate) fn push_part(&mut self,part:&[V],b:&mut Budget)->Result<()>{
        let start=self.vertices.len();
        for &v in part{self.vertex(v,b)?;}
        self.finish(start,b)
    }
    pub(crate) fn parts(&self) -> impl Iterator<Item = &[V]> {
        self.spans.iter().map(|s| &self.vertices[s.start..s.end])
    }
    pub(crate) fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * size_of::<V>()
            + self.spans.capacity() * size_of::<Span>()
    }
    fn vertex(&mut self, v: V, b: &mut Budget) -> Result<()> {
        let needed = self.vertices.len().checked_add(1).ok_or(Error::Limit)?;
        b.reserve(&mut self.vertices, needed, b.limits.vertices)?;
        b.take(1)?;
        self.vertices.push(v);
        Ok(())
    }
    fn finish(&mut self, start: usize, b: &mut Budget) -> Result<()> {
        let needed = self.spans.len().checked_add(1).ok_or(Error::Limit)?;
        b.reserve(&mut self.spans, needed, MAX_PARTS)?;
        b.take(1)?;
        self.spans.push(Span {
            start,
            end: self.vertices.len(),
        });
        Ok(())
    }
}
/// Caller charges borrowed input owners. Returned flat arrays remain charged;
/// no input/partial result escapes an error. Work and peak never reset.
pub(crate) fn arrange_in<V: ClipVertex, S: ClipPlane>(
    triangle: [V; 3],
    planes: &[&S],
    b: &mut Budget,
) -> Result<Arrangement<V>> {
    let baseline = b.bytes;
    let result = job(triangle, planes, b);
    b.bytes = baseline + result.as_ref().map_or(0, Arrangement::retained_bytes);
    result
}
fn job<V: ClipVertex, S: ClipPlane>(
    triangle: [V; 3],
    planes: &[&S],
    b: &mut Budget,
) -> Result<Arrangement<V>> {
    if planes.len() > 262_144 {
        return Err(Error::Limit);
    }
    b.take(6)?;
    if !triangle
        .iter()
        .all(|v| v.point().iter().all(|x| x.is_finite() && x.abs() <= 1e8))
    {
        return Err(Error::Invalid);
    }
    let mut current = Arrangement::new(b)?;
    for v in triangle {
        current.vertex(v, b)?;
    }
    current.finish(0, b)?;
    b.add(size_of::<Vec<f64>>())?;
    let mut distances = Vec::new();
    for plane in planes {
        b.take(1)?;
        let mut next = Arrangement::new(b)?;
        for poly in current.parts() {
            b.take(1)?;
            distances.clear();
            b.reserve(&mut distances, poly.len(), b.limits.vertices)?;
            let (mut positive, mut negative) = (false, false);
            for v in poly {
                b.take(1)?;
                let d = plane.distance(v.point());
                if !d.is_finite() {
                    return Err(Error::Invalid);
                }
                positive |= d > EPS;
                negative |= d < -EPS;
                distances.push(d);
            }
            if !positive || !negative {
                let start = next.vertices.len();
                for &v in poly {
                    next.vertex(v, b)?;
                }
                next.finish(start, b)?;
                continue;
            }
            // Source split returns left followed by right, preserving original
            // corners and interpolated alpha (including certified NaN/Inf).
            for left in [true, false] {
                let start = next.vertices.len();
                for i in 0..poly.len() {
                    b.take(1)?;
                    let j = (i + 1) % poly.len();
                    let (da, db) = (distances[i], distances[j]);
                    if if left { da >= -EPS } else { da <= EPS } {
                        next.vertex(poly[i], b)?;
                    }
                    if (da > EPS && db < -EPS) || (da < -EPS && db > EPS) {
                        next.vertex(poly[i].between(poly[j], da / (da - db)), b)?;
                    }
                }
                next.finish(start, b)?;
            }
        }
        let retired = current.retained_bytes();
        drop(current);
        b.release(retired);
        current = next;
    }
    Ok(current)
}
/// Existing expanded MVP/recorded adapters. A complete layer caller must use
/// arrange_in with its shared budget instead of treating this as job admission.
pub(crate) fn arrange<V: ClipVertex, S: ClipPlane>(
    triangle: [V; 3],
    planes: &[&S],
) -> anyhow::Result<Arrangement<V>> {
    let mut b = Budget {
        cancel: None,
        limits: Limits::default(),
        bytes: 0,
        peak: 0,
        work: 0,
    };
    arrange_in(triangle, planes, &mut b).map_err(|e| anyhow::anyhow!("terrain arrangement: {e:?}"))
}

type Key = [i64; 2];
fn key(p: [f64; 2]) -> Key {
    p.map(|x| {
        let x = x / EPS;
        let lo = x.floor();
        (if x < lo + 0.5 { lo } else { lo + 1. }) as i64
    })
}
#[derive(Clone, Copy)]
struct Edge<V> {
    a: V,
    b: V,
    from: Key,
    to: Key,
}
fn canonical<V: ClipVertex>(
    entries: &mut Vec<(Key, V)>,
    key: Key,
    value: V,
    b: &mut Budget,
) -> Result<V> {
    for &(k, v) in entries.iter() {
        b.take(1)?;
        if k == key {
            return Ok(v);
        }
    }
    let needed = entries.len().checked_add(1).ok_or(Error::Limit)?;
    b.reserve(entries, needed, b.limits.vertices)?;
    b.take(1)?;
    entries.push((key, value));
    Ok(value)
}
fn lookup<V: Copy>(
    edges: &[Option<Edge<V>>],
    from: Key,
    to: Key,
    b: &mut Budget,
) -> Result<Option<usize>> {
    for (id, e) in edges.iter().enumerate() {
        b.take(1)?;
        if e.is_some_and(|e| e.from == from && e.to == to) {
            return Ok(Some(id));
        }
    }
    Ok(None)
}
pub(crate) fn simplify_in<V: ClipVertex>(ring: &mut Vec<V>, b: &mut Budget) -> Result<()> {
    while ring.len() > 3 {
        let n = ring.len();
        let mut remove = None;
        for i in 0..n {
            b.take(1)?;
            let a = ring[(i + n - 1) % n].point();
            let q = ring[i].point();
            let c = ring[(i + 1) % n].point();
            let cross = (q[0] - a[0]) * (c[1] - q[1]) - (q[1] - a[1]) * (c[0] - q[0]);
            if cross.abs()
                <= EPS
                    * (crate::source_math::hypot2(q[0] - a[0], q[1] - a[1])
                        + crate::source_math::hypot2(c[0] - q[0], c[1] - q[1]))
            {
                remove = Some(i);
                break;
            }
        }
        let Some(i) = remove else {
            break;
        };
        b.take(n - i - 1)?;
        ring.remove(i);
    }
    Ok(())
}
/// Source Map insertion/deletion semantics, with all probes charged. Linear
/// lookups avoid hidden tree/hash allocations; pathological joins fail the
/// shared work limit rather than obtaining an unbounded search allowance.
pub(crate) fn outline_in<V: ClipVertex>(
    parts: &[&[V]],
    sign: f64,
    b: &mut Budget,
) -> Result<Arrangement<V>> {
    let baseline = b.bytes;
    let result = outline_job(parts, sign, b);
    b.bytes = baseline + result.as_ref().map_or(0, Arrangement::retained_bytes);
    result
}
fn outline_job<V: ClipVertex>(parts: &[&[V]], sign: f64, b: &mut Budget) -> Result<Arrangement<V>> {
    if parts.len() > MAX_PARTS || (sign != 1. && sign != -1.) {
        return Err(Error::Invalid);
    }
    b.add(size_of::<Vec<(Key, V)>>() + size_of::<Vec<Option<Edge<V>>>>() + size_of::<Vec<V>>())?;
    let mut canon = Vec::new();
    let mut edges: Vec<Option<Edge<V>>> = Vec::new();
    for part in parts {
        b.take(1)?;
        for i in 0..part.len() {
            b.take(1)?;
            let (a0, b0) = (part[i], part[(i + 1) % part.len()]);
            if !a0
                .point()
                .iter()
                .chain(&b0.point())
                .all(|x| x.is_finite() && x.abs() <= 1e8)
            {
                return Err(Error::Invalid);
            }
            let (from, to) = (key(a0.point()), key(b0.point()));
            if from == to {
                continue;
            }
            let a = canonical(&mut canon, from, a0, b)?;
            let q = canonical(&mut canon, to, b0, b)?;
            if let Some(id) = lookup(&edges, to, from, b)? {
                edges[id] = None;
            } else {
                let e = Some(Edge { a, b: q, from, to });
                if let Some(id) = lookup(&edges, from, to, b)? {
                    edges[id] = e;
                } else {
                    let needed = edges.len().checked_add(1).ok_or(Error::Limit)?;
                    b.reserve(&mut edges, needed, b.limits.vertices)?;
                    b.take(1)?;
                    edges.push(e);
                }
            }
        }
    }
    let mut result = Arrangement::new(b)?;
    let mut ring = Vec::new();
    for start_id in 0..edges.len() {
        b.take(1)?;
        let Some(mut edge) = edges[start_id] else {
            continue;
        };
        let (mut id, start) = (start_id, edge.from);
        ring.clear();
        loop {
            b.take(1)?;
            let needed = ring.len().checked_add(1).ok_or(Error::Limit)?;
            b.reserve(&mut ring, needed, b.limits.vertices)?;
            ring.push(edge.a);
            edges[id] = None;
            if edge.to == start {
                break;
            }
            let a = edge.a.point();
            let q = edge.b.point();
            let (dx, dy) = (q[0] - a[0], q[1] - a[1]);
            let turn = |e: Edge<V>| {
                let a = e.a.point();
                let q = e.b.point();
                let (ex, ey) = (q[0] - a[0], q[1] - a[1]);
                sign * (dx * ey - dy * ex).atan2(dx * ex + dy * ey)
            };
            let mut best: Option<(usize, Edge<V>)> = None;
            for (next, e) in edges.iter().enumerate() {
                b.take(1)?;
                if let Some(e) = e.filter(|e| e.from == edge.to)
                    && best.is_none_or(|(_, previous)| turn(e) > turn(previous))
                {
                    best = Some((next, e));
                }
            }
            let Some(next) = best else {
                return Err(Error::Invalid);
            };
            (id, edge) = next;
        }
        simplify_in(&mut ring, b)?;
        if ring.len() >= 3 {
            let start = result.vertices.len();
            for &v in &ring {
                result.vertex(v, b)?;
            }
            result.finish(start, b)?;
        }
    }
    Ok(result)
}
pub(crate) fn outline<V: ClipVertex>(
    parts: &[Vec<V>],
    sign: f64,
) -> anyhow::Result<Arrangement<V>> {
    let mut b = Budget {
        cancel: None,
        limits: Limits::default(),
        bytes: 0,
        peak: 0,
        work: 0,
    };
    let mut refs = Vec::new();
    b.add::<Infallible>(size_of::<Vec<&[V]>>())
        .map_err(|e| anyhow::anyhow!("terrain outline: {e:?}"))?;
    b.reserve::<_, Infallible>(&mut refs, parts.len(), MAX_PARTS)
        .map_err(|e| anyhow::anyhow!("terrain outline: {e:?}"))?;
    b.take::<Infallible>(parts.len())
        .map_err(|e| anyhow::anyhow!("terrain outline: {e:?}"))?;
    refs.extend(parts.iter().map(Vec::as_slice));
    outline_in(&refs, sign, &mut b).map_err(|e| anyhow::anyhow!("terrain outline: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    #[derive(Clone, Copy)]
    struct Vertex {
        p: [f64; 2],
        alpha: f64,
        original: Option<usize>,
    }
    impl ClipVertex for Vertex {
        fn point(self) -> [f64; 2] {
            self.p
        }
        fn between(self, other: Self, t: f64) -> Self {
            Self {
                p: [
                    self.p[0] + (other.p[0] - self.p[0]) * t,
                    self.p[1] + (other.p[1] - self.p[1]) * t,
                ],
                alpha: self.alpha + (other.alpha - self.alpha) * t,
                original: None,
            }
        }
    }
    struct Plane {
        a: [f64; 2],
        nx: f64,
        ny: f64,
    }
    impl ClipPlane for Plane {
        fn distance(&self, p: [f64; 2]) -> f64 {
            (p[0] - self.a[0]) * self.nx + (p[1] - self.a[1]) * self.ny
        }
    }
    fn number(v: &Value) -> f64 {
        v.as_f64().unwrap_or_else(|| match v.as_str().unwrap() {
            "nan" => f64::NAN,
            "inf" => f64::INFINITY,
            "-inf" => f64::NEG_INFINITY,
            "-zero" => -0.,
            _ => panic!("scalar"),
        })
    }
    fn vertex(v: &Value) -> Vertex {
        Vertex {
            p: [number(&v["p"][0]), number(&v["p"][1])],
            alpha: number(&v["alpha"]),
            original: v["original"].as_u64().map(|n| n as usize),
        }
    }
    fn assert_parts(result: &Arrangement<Vertex>, expected: &Value, name: &str) {
        let expected = expected.as_array().unwrap();
        assert_eq!(result.spans.len(), expected.len(), "{name}");
        for (a, b) in result.parts().zip(expected) {
            let b = b.as_array().unwrap();
            assert_eq!(a.len(), b.len(), "{name}");
            for (a, b) in a.iter().zip(b) {
                let b = vertex(b);
                assert_eq!(a.original, b.original, "{name} identity");
                for (a, b) in
                    a.p.into_iter()
                        .chain([a.alpha])
                        .zip(b.p.into_iter().chain([b.alpha]))
                {
                    assert!(
                        a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()),
                        "{name} {a:?} != {b:?}"
                    );
                }
            }
        }
    }
    fn budget() -> Budget {
        Budget {
            cancel: None,
            limits: Limits::default(),
            bytes: 321,
            peak: 999,
            work: 123,
        }
    }
    #[test]
    fn actual_source_order_identity_alpha_every_step_and_resource_frontiers() {
        let fixture: Value = serde_json::from_slice(
            &crate::unpack(include_bytes!(
                "../../../../tests/fixtures/ground-arrangement.json.gz"
            ))
            .unwrap(),
        )
        .unwrap();
        let (mut maximum_peak, mut maximum_work) = (0, 0);
        for c in fixture["cases"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let triangle = std::array::from_fn(|i| vertex(&c["triangle"][i]));
            let planes = c["planes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| Plane {
                    a: [number(&p["a"][0]), number(&p["a"][1])],
                    nx: number(&p["nx"]),
                    ny: number(&p["ny"]),
                })
                .collect::<Vec<_>>();
            let refs = planes.iter().collect::<Vec<_>>();
            for end in 0..=planes.len() {
                let mut b = budget();
                let result = arrange_in(triangle, &refs[..end], &mut b).unwrap();
                let initial = serde_json::json!([c["triangle"]]);
                let expected = if end == 0 {
                    &initial
                } else {
                    &c["steps"][end - 1]
                };
                assert_parts(&result, expected, name);
                assert_eq!(b.bytes, 321 + result.retained_bytes());
            }
            let mut b = budget();
            let result = arrange_in(triangle, &refs, &mut b).unwrap();
            assert_parts(&result, &c["parts"], name);
            maximum_peak = maximum_peak.max(b.peak);
            maximum_work = maximum_work.max(b.work);
            let (peak, work) = (b.peak, b.work);
            let mut exact = budget();
            exact.limits.bytes = peak;
            exact.limits.work = work;
            assert_parts(
                &arrange_in(triangle, &refs, &mut exact).unwrap(),
                &c["parts"],
                name,
            );
            if peak > 999 {
                let mut low = budget();
                low.limits.bytes = peak - 1;
                assert!(
                    matches!(arrange_in(triangle, &refs, &mut low), Err(Error::Limit)),
                    "{name} byte frontier"
                );
                assert_eq!(low.bytes, 321);
            }
            let mut low = budget();
            low.limits.work = work - 1;
            assert!(
                matches!(arrange_in(triangle, &refs, &mut low), Err(Error::Limit)),
                "{name} work frontier"
            );
            assert_eq!(low.bytes, 321);
        }
        eprintln!(
            "96 source arrangements max charged heap={maximum_peak}, cumulative work={maximum_work}"
        );
    }
    #[test]
    fn invalid_and_cumulative_retained_results_cannot_evade_limits() {
        let triangle = [[0., 0.], [4., 0.], [0., 4.]].map(|p| Vertex {
            p,
            alpha: 0.,
            original: None,
        });
        let bad = Plane {
            a: [0., 0.],
            nx: f64::NAN,
            ny: 0.,
        };
        let mut b = budget();
        assert!(matches!(
            arrange_in(triangle, &[&bad], &mut b),
            Err(Error::Invalid)
        ));
        assert_eq!(b.bytes, 321);
        let first = arrange_in(triangle, &[] as &[&Plane], &mut b).unwrap();
        let work = b.work;
        let second = arrange_in(triangle, &[] as &[&Plane], &mut b).unwrap();
        assert_eq!(
            b.bytes,
            321 + first.retained_bytes() + second.retained_bytes()
        );
        assert!(b.work > work);
        b.limits.bytes = b.bytes;
        assert!(matches!(
            arrange_in(triangle, &[] as &[&Plane], &mut b),
            Err(Error::Limit)
        ));
        b.limits = Limits {
            vertices: 2,
            ..Limits::default()
        };
        assert!(matches!(
            arrange_in(triangle, &[] as &[&Plane], &mut b),
            Err(Error::Limit)
        ));
    }

    #[test]
    fn actual_source_outline_order_canonical_identity_and_resource_frontiers() {
        let fixture: Value = serde_json::from_slice(
            &crate::unpack(include_bytes!(
                "../../../../tests/fixtures/ground-outline.json.gz"
            ))
            .unwrap(),
        )
        .unwrap();
        let (mut maximum_peak, mut maximum_work) = (0, 0);
        for c in fixture["cases"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let sign = number(&c["sign"]);
            let parts = c["parts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p.as_array().unwrap().iter().map(vertex).collect::<Vec<_>>())
                .collect::<Vec<_>>();
            let refs = parts.iter().map(Vec::as_slice).collect::<Vec<_>>();
            let mut b = budget();
            let result = outline_in(&refs, sign, &mut b);
            if c["error"] == true {
                assert!(matches!(result, Err(Error::Invalid)), "{name}");
                assert_eq!(b.bytes, 321);
                continue;
            }
            let result = result.unwrap();
            assert_parts(&result, &c["rings"], name);
            assert_eq!(b.bytes, 321 + result.retained_bytes());
            maximum_peak = maximum_peak.max(b.peak);
            maximum_work = maximum_work.max(b.work);
            let (peak, work) = (b.peak, b.work);
            let mut exact = budget();
            exact.limits.bytes = peak;
            exact.limits.work = work;
            assert_parts(
                &outline_in(&refs, sign, &mut exact).unwrap(),
                &c["rings"],
                name,
            );
            if peak > 999 {
                let mut low = budget();
                low.limits.bytes = peak - 1;
                assert!(
                    matches!(outline_in(&refs, sign, &mut low), Err(Error::Limit)),
                    "{name} byte frontier"
                );
                assert_eq!(low.bytes, 321);
            }
            if work > 123 {
                let mut low = budget();
                low.limits.work = work - 1;
                assert!(
                    matches!(outline_in(&refs, sign, &mut low), Err(Error::Limit)),
                    "{name} work frontier"
                );
                assert_eq!(low.bytes, 321);
            }
        }
        eprintln!(
            "source outline maximum charged heap={maximum_peak}, cumulative work={maximum_work}"
        );
    }
}
