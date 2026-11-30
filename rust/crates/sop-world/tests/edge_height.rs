use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    edge_height::{Error, Limits, Sampler},
    road_height::Side,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static HEAP:Cell<Option<(isize,usize)>>=const{Cell::new(None)};}
struct Allocator;
fn bytes(old: usize, new: usize) {
    let _ = HEAP.try_with(|h| {
        if let Some((live, peak)) = h.get() {
            h.set(Some((
                live + new as isize - old as isize,
                peak.max((live + new as isize).max(0) as usize),
            )));
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        bytes(0, l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        bytes(l.size(), 0);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        bytes(l.size(), n);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Query {
    x: Value,
    y: Value,
    side: Option<Side>,
    h: Value,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    #[serde(rename = "box")]
    box_: [f64; 4],
    spacing: f64,
    queries: Vec<Query>,
    #[serde(rename = "rawCalls")]
    raw: Vec<Query>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn load() -> Fixture {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/edge-height.json.gz"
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
#[test]
fn actual_source_float32_classification_profile_calls_and_cache_keys_match() {
    let mut peak_max = 0;
    for c in load().cases {
        let at = Cell::new(0);
        let raw = |x, y, side| {
            let i = at.get();
            at.set(i + 1);
            let q = &c.raw[i];
            assert!(
                same(x, value(&q.x)) && same(y, value(&q.y)),
                "{} raw {i}",
                c.name
            );
            assert_eq!(side, q.side);
            Ok::<_, ()>(value(&q.h))
        };
        HEAP.with(|h| h.set(Some((0, 0))));
        let mut sampler = Sampler::new(raw, c.box_, c.spacing, Limits::default()).unwrap();
        for q in &c.queries {
            let out = sampler.sample(value(&q.x), value(&q.y), q.side).unwrap();
            assert!(
                same(out, value(&q.h)),
                "{} output {out:?}!={:?}",
                c.name,
                q.h
            );
        }
        assert_eq!(
            at.get(),
            c.raw.len(),
            "{} exact cached/uncached calls",
            c.name
        );
        let declared = sampler.peak_bytes();
        drop(sampler);
        let (live, peak) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
        assert!(peak <= declared);
        peak_max = peak_max.max(peak);
    }
    eprintln!("edge height requested heap peak {peak_max} bytes");
}
#[test]
fn explicit_resource_and_raw_errors_never_manufacture_a_height() {
    for failure in 0..5 {
        HEAP.with(|h| h.set(Some((0, 0))));
        {
            let mut limits = Limits::default();
            match failure {
                0 => limits.entries = 1,
                1 => limits.bytes = 256,
                2 => limits.work = 3,
                3 => limits.queries = 0,
                _ => {}
            }
            let raw = |x: f64, y: f64, _| if failure == 4 { Err(17u8) } else { Ok(x + y) };
            let mut s = Sampler::new(raw, [0., 0., 4., 4.], 2., limits).unwrap();
            let result = s.sample(0., 1., None);
            if failure == 4 {
                assert_eq!(result, Err(Error::Raw(17)));
            } else {
                assert_eq!(result, Err(Error::Limit));
            }
        }
        let (live, _) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0, "failure {failure} cleans all owned cache");
    }
    let mut s = Sampler::new(
        |x: f64, y: f64, _| Ok::<_, ()>(x + y),
        [0., 0., 4., 4.],
        2.,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(s.sample(f64::NAN, 0., None), Err(Error::Invalid));
    assert!(s.sample(0., 1., None).is_ok());
    let peak = s.peak_bytes();
    let mut exact = Sampler::new(
        |x: f64, y: f64, _| Ok::<_, ()>(x + y),
        [0., 0., 4., 4.],
        2.,
        Limits {
            bytes: peak - 1,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(exact.sample(0., 1., None), Err(Error::Limit));
    let make_raw = || |x: f64, y: f64, _| Ok::<_, ()>(x + y);
    let mut baseline = Sampler::new(make_raw(), [0., 0., 4., 4.], 2., Limits::default()).unwrap();
    assert_eq!(baseline.sample(0., 1., None), Ok(1.));
    let work = baseline.work();
    let peak = baseline.peak_bytes();
    let mut exact = Sampler::new(
        make_raw(),
        [0., 0., 4., 4.],
        2.,
        Limits {
            work,
            bytes: peak,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(exact.sample(0., 1., None), Ok(1.));
    let mut short = Sampler::new(
        make_raw(),
        [0., 0., 4., 4.],
        2.,
        Limits {
            work: work - 1,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(short.sample(0., 1., None), Err(Error::Limit));
}
