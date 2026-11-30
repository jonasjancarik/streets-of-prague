use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    road_height::Side,
    tin::{File, QueryError, SourceLimits, SourceSampler},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::Arc,
};
thread_local! {static HEAP:Cell<Option<(isize,usize,usize,usize)>>=const{Cell::new(None)};}
struct Allocator;
fn change(old: usize, new: usize, a: bool, d: bool) {
    let _ = HEAP.try_with(|h| {
        if let Some((live, peak, alloc, free)) = h.get() {
            h.set(Some((
                live + new as isize - old as isize,
                peak.max((live + new as isize).max(0) as usize),
                alloc + usize::from(a),
                free + usize::from(d),
            )))
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        change(0, l.size(), true, false);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        change(l.size(), 0, false, true);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        change(l.size(), n, true, true);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize, Debug, PartialEq)]
struct Call {
    x: f64,
    y: f64,
    side: Option<Side>,
}
#[derive(Deserialize)]
struct Query {
    x: f64,
    y: f64,
    side: Option<Side>,
    mode: String,
    calls: Vec<Call>,
    value: Value,
    error: bool,
    label: i32,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    file: File,
    reference: f64,
    triangles: Vec<u32>,
    labels: Vec<u8>,
    queries: Vec<Query>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn scalar(v: &Value) -> f64 {
    match v.as_str() {
        Some("nan") => f64::NAN,
        Some("inf") => f64::INFINITY,
        Some("-inf") => f64::NEG_INFINITY,
        Some("-zero") => -0.,
        _ => v.as_f64().unwrap(),
    }
}
fn load() -> Fixture {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/tin-sampler.json.gz"
        ))
        .unwrap(),
    )
    .unwrap()
}
#[test]
fn actual_source_tin_samples_labels_and_fallbacks_match_every_bit() {
    let f = load();
    for c in f.cases {
        let tin = Arc::new(c.file.build().unwrap());
        assert_eq!(
            tin.triangles.iter().flatten().copied().collect::<Vec<_>>(),
            c.triangles,
            "{} source triangle order",
            c.name
        );
        assert_eq!(tin.labels, c.labels);
        let sampler = SourceSampler::new(tin, c.reference, SourceLimits::default()).unwrap();
        for (i, q) in c.queries.into_iter().enumerate() {
            let mut calls = Vec::with_capacity(1);
            HEAP.with(|h| h.set(Some((0, 0, 0, 0))));
            let result = sampler.sample(q.x, q.y, q.side, |x, y, side| {
                calls.push(Call { x, y, side });
                match q.mode.as_str() {
                    "missing" => Err("base"),
                    "nan" => Ok(f64::NAN),
                    "inf" => Ok(f64::INFINITY),
                    _ => Ok(2.5 + x * 0.003 - y * 0.007
                        + match side {
                            None => 0.75,
                            Some(Side::True) => 0.5,
                            Some(Side::False) => 0.,
                            Some(Side::Label(v)) => f64::from(v) * 0.125,
                        }),
                }
            });
            let label = sampler.label_at(q.x, q.y).unwrap().map_or(-1, i32::from);
            assert_eq!(HEAP.with(|h| h.replace(None).unwrap()), (0, 0, 0, 0));
            assert_eq!(calls, q.calls, "{} {i} base calls", c.name);
            assert_eq!(label, q.label, "{} {i} label", c.name);
            if q.error {
                assert_eq!(result, Err(QueryError::Base("base")));
            } else {
                let a = result.unwrap();
                let b = scalar(&q.value);
                assert!(
                    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits(),
                    "{} {i} {a:?}!={b:?}",
                    c.name
                );
            }
        }
    }
}
#[test]
fn fresh_index_limits_ownership_and_failure_cleanup_are_explicit() {
    let c = load().cases.remove(1);
    let tin = Arc::new(c.file.build().unwrap());
    HEAP.with(|h| h.set(Some((0, 0, 0, 0))));
    let p = SourceSampler::new(tin.clone(), c.reference, SourceLimits::default()).unwrap();
    let (live, peak, _, _) = HEAP.with(|h| h.replace(None).unwrap());
    assert!(peak <= 128 * 1024 * 1024);
    assert_eq!(
        live as usize + std::mem::size_of::<SourceSampler>(),
        p.retained_index_bytes()
    );
    let work = p.work;
    HEAP.with(|h| h.set(Some((live, peak, 0, 0))));
    drop(p);
    assert_eq!(HEAP.with(|h| h.replace(None).unwrap()).0, 0);
    assert_eq!(Arc::strong_count(&tin), 1);
    for limits in [
        SourceLimits {
            work: work - 1,
            ..Default::default()
        },
        SourceLimits {
            bytes: 1,
            ..Default::default()
        },
        SourceLimits {
            references: 0,
            ..Default::default()
        },
        SourceLimits {
            cells: 0,
            ..Default::default()
        },
    ] {
        HEAP.with(|h| h.set(Some((0, 0, 0, 0))));
        let r = SourceSampler::new(tin.clone(), c.reference, limits);
        assert!(r.is_err());
        drop(r);
        let (live, peak, a, d) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
        assert_eq!(a, d);
        assert!(peak <= 128 * 1024 * 1024);
        assert_eq!(Arc::strong_count(&tin), 1);
    }
    let p = SourceSampler::new(
        tin,
        c.reference,
        SourceLimits {
            work,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(p.work, work);
    assert_eq!(
        p.sample(f64::NAN, 0., None, |_, _, _| -> Result<f64, ()> {
            panic!("invalid query reached base")
        }),
        Err(QueryError::Invalid)
    );
}
