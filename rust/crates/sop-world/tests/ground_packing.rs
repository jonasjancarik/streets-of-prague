use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    ground_subdivision::{
        self as source, Conformed, DrapeSource, Error, Geometry, Limits, Prepared,
    },
    road_height::Side,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static HEAP:Cell<Option<(isize,usize)>>=const{Cell::new(None)};}
struct Allocator;
fn change(old: usize, new: usize) {
    let _ = HEAP.try_with(|h| {
        if let Some((live, peak)) = h.get() {
            let n = live + new as isize - old as isize;
            h.set(Some((n, peak.max(n.max(0) as usize))));
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        change(0, l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        change(l.size(), 0);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        change(l.size(), n);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Input {
    pos: Vec<[f64; 3]>,
    idx: Vec<usize>,
    extra: Option<Vec<Value>>,
    side: Option<Vec<u8>>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Call {
    Height {
        x: Value,
        y: Value,
        side: Side,
        value: Value,
    },
    Depth {
        x: Value,
        y: Value,
        value: Value,
    },
}
#[derive(Deserialize)]
struct Case {
    name: String,
    input: Input,
    afloat: bool,
    position: Vec<Value>,
    normal: Vec<Value>,
    index: Vec<u32>,
    alpha: Option<Vec<Value>>,
    calls: Vec<Call>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn load() -> Fixture {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/ground-packing.json.gz"
        ))
        .unwrap(),
    )
    .unwrap()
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
fn input(c: &Case) -> Conformed {
    Conformed {
        prepared: Prepared {
            geometry: Geometry {
                positions: c.input.pos.clone(),
                indices: c.input.idx.clone(),
                extra: c
                    .input
                    .extra
                    .as_ref()
                    .map(|v| v.iter().map(value).collect()),
            },
            work: 123,
            peak_bytes: 4096,
            passes: 7,
        },
        sides: c.input.side.clone(),
    }
}
struct Provider<'a> {
    calls: &'a [Call],
    at: usize,
    fail: Option<usize>,
}
impl Provider<'_> {
    fn next(&mut self) -> Result<&Call, ()> {
        let n = self.at;
        self.at += 1;
        if self.fail == Some(n) {
            return Err(());
        }
        Ok(&self.calls[n])
    }
}
fn coords(x: f64, y: f64, ex: &Value, ey: &Value) {
    assert!(same(x, value(ex)) && same(y, value(ey)));
}
impl DrapeSource for Provider<'_> {
    type Error = ();
    fn height(&mut self, x: f64, y: f64, s: Side) -> Result<f64, ()> {
        let Call::Height {
            x: ex,
            y: ey,
            side,
            value: v,
        } = self.next()?
        else {
            panic!("source height order")
        };
        coords(x, y, ex, ey);
        assert_eq!(s, *side);
        Ok(value(v))
    }
    fn depth(&mut self, x: f64, y: f64) -> Result<f64, ()> {
        let Call::Depth {
            x: ex,
            y: ey,
            value: v,
        } = self.next()?
        else {
            panic!("source depth order")
        };
        coords(x, y, ex, ey);
        Ok(value(v))
    }
}
fn check_f32(actual: impl Iterator<Item = f32>, expected: &[Value], name: &str) {
    let a = actual.collect::<Vec<_>>();
    assert_eq!(a.len(), expected.len());
    for (a, b) in a.into_iter().zip(expected) {
        let b = value(b) as f32;
        assert!(
            a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits(),
            "{name}: {a:?} != {b:?}"
        );
    }
}
#[test]
fn actual_finish_tail_matches_all_typed_arrays_and_source_calls() {
    let mut peak_max = 0;
    for c in load().cases {
        let mut p = Provider {
            calls: &c.calls,
            at: 0,
            fail: None,
        };
        HEAP.with(|h| h.set(Some((0, 0))));
        let out = source::pack_draped(input(&c), c.afloat, &mut p, Limits::default()).unwrap();
        assert_eq!(p.at, c.calls.len());
        assert_eq!(out.indices, c.index, "{} index", c.name);
        assert_eq!(out.alpha.is_some(), c.alpha.is_some());
        assert!(out.work > 123 && out.peak_bytes >= 4096);
        // Compare outside the allocator window so assertion helper allocations
        // are not falsely presented as production packing requirements.
        let measured = HEAP.with(|h| h.replace(None).unwrap());
        check_f32(
            out.positions.iter().flatten().copied(),
            &c.position,
            &c.name,
        );
        check_f32(out.normals.iter().flatten().copied(), &c.normal, &c.name);
        if let (Some(a), Some(b)) = (&out.alpha, &c.alpha) {
            check_f32(a.iter().copied(), b, &c.name);
        }
        HEAP.with(|h| h.set(Some(measured)));
        let bound = out.peak_bytes;
        drop(out);
        let (live, peak) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
        assert!(peak <= bound);
        peak_max = peak_max.max(peak);
    }
    eprintln!("source packing peak {peak_max} requested bytes");
}
#[test]
fn packing_carries_earlier_limits_and_failed_provider_drops_all_partial_arrays() {
    let c = load()
        .cases
        .into_iter()
        .find(|c| c.name == "fraction:true:false:true")
        .unwrap();
    let mut p = Provider {
        calls: &c.calls,
        at: 0,
        fail: None,
    };
    let out = source::pack_draped(input(&c), c.afloat, &mut p, Limits::default()).unwrap();
    let work = out.work;
    drop(out);
    for k in 0..6 {
        let mut l = Limits::default();
        let fail = match k {
            0 => {
                l.work = work - 1;
                None
            }
            1 => {
                l.bytes = 4095;
                None
            }
            2 => Some(0),
            3 => Some(1),
            4 => Some(c.calls.len() - 1),
            _ => {
                l.vertices = 3;
                None
            }
        };
        let mut p = Provider {
            calls: &c.calls,
            at: 0,
            fail,
        };
        HEAP.with(|h| h.set(Some((0, 0))));
        let result = source::pack_draped(input(&c), c.afloat, &mut p, l);
        assert!(result.is_err());
        if let Some(at) = fail {
            assert!(matches!(result, Err(Error::Refine(()))));
            assert_eq!(p.at, at + 1);
        }
        drop(result);
        let (live, _) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
    }
    let mut p = Provider {
        calls: &[],
        at: 0,
        fail: None,
    };
    let empty = Conformed {
        prepared: Prepared {
            geometry: Geometry {
                extra: Some(vec![]),
                ..Geometry::default()
            },
            work: 3,
            peak_bytes: 0,
            passes: 0,
        },
        sides: Some(vec![]),
    };
    let out = source::pack_draped(empty, false, &mut p, Limits::default()).unwrap();
    assert!(out.positions.is_empty() && out.indices.is_empty());
    assert_eq!(out.alpha, Some(vec![]));
    assert_eq!(p.at, 0);
}

#[test]
fn final_output_growth_shares_prior_budget_and_has_an_exact_byte_frontier() {
    struct Plane;
    impl DrapeSource for Plane {
        type Error = ();
        fn height(&mut self, x: f64, y: f64, _: Side) -> Result<f64, ()> {
            Ok(x + y)
        }
        fn depth(&mut self, _: f64, _: f64) -> Result<f64, ()> {
            Ok(0.)
        }
    }
    let make = || Conformed {
        prepared: Prepared {
            geometry: Geometry {
                positions: (0..200).map(|i| [i as f64, 0., -1.]).collect(),
                indices: (0..198).collect(),
                extra: Some(vec![0.5; 200]),
            },
            work: 37,
            peak_bytes: 1,
            passes: 2,
        },
        sides: Some(vec![2; 200]),
    };
    HEAP.with(|h| h.set(Some((0, 0))));
    let out = source::pack_draped(make(), false, &mut Plane, Limits::default()).unwrap();
    let (bytes, work) = (out.peak_bytes, out.work);
    drop(out);
    let (live, peak) = HEAP.with(|h| h.replace(None).unwrap());
    assert_eq!(live, 0);
    assert!(peak <= bytes);
    for (bound, ok) in [(bytes - 1, false), (bytes, true)] {
        HEAP.with(|h| h.set(Some((0, 0))));
        let result = source::pack_draped(
            make(),
            false,
            &mut Plane,
            Limits {
                bytes: bound,
                work,
                ..Limits::default()
            },
        );
        assert_eq!(result.is_ok(), ok);
        drop(result);
        let (live, _) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
    }
}
