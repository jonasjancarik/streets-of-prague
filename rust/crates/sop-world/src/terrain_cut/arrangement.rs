//! Flat fallible supporting-line arrangements, preserving source part order.
//! Joining outlines and indexed output are separate resource boundaries.
use crate::ground_subdivision::{Budget, Error, Limits};
use std::{convert::Infallible, mem::size_of};
type Result<T> = std::result::Result<T, Error<Infallible>>;
const EPS: f64 = 1e-7;
const MAX_PARTS: usize = 65_536;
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
    fn new(b: &mut Budget) -> Result<Self> {
        b.add(size_of::<Self>())?;
        Ok(Self {
            vertices: Vec::new(),
            spans: Vec::new(),
        })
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
        limits: Limits::default(),
        bytes: 0,
        peak: 0,
        work: 0,
    };
    arrange_in(triangle, planes, &mut b).map_err(|e| anyhow::anyhow!("terrain arrangement: {e:?}"))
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
}
