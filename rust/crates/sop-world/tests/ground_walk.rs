use flate2::read::GzDecoder;
use serde::Deserialize;
use serde_json::Value;
use sop_core::network::RawStreetEdge;
use sop_world::{bridge_walk as bridge, kerb_height as kerb, road_height::Side};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    io::Read,
};
thread_local! {static ALLOCS:Cell<Option<usize>>=const{Cell::new(None)};}
struct Allocator;
fn allocate() {
    let _ = ALLOCS.try_with(|n| {
        if let Some(v) = n.get() {
            n.set(Some(v + 1))
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocate();
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocate();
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
    drop: Option<f64>,
    depth: Option<f64>,
}
#[derive(Deserialize)]
struct Fit {
    #[serde(rename = "box")]
    box_: [f64; 4],
    segments: Vec<bridge::Segment>,
}
#[derive(Deserialize)]
struct BridgeCase {
    name: String,
    ways: Option<Vec<RawStreetEdge>>,
    fit: Option<Fit>,
    queries: Vec<Query>,
}
#[derive(Deserialize)]
struct KerbCase {
    name: String,
    raster: Option<kerb::Input>,
    queries: Vec<Query>,
}
#[derive(Deserialize)]
struct Fixture {
    bridges: Vec<BridgeCase>,
    kerbs: Vec<KerbCase>,
    stacks: Vec<Stack>,
}
#[derive(Deserialize)]
struct Stack {
    bridge_name: String,
    kerb_name: String,
    queries: Vec<Query>,
}
fn fixture() -> Fixture {
    let bytes = include_bytes!("../../../tests/fixtures/ground-walk.json.gz");
    let mut decoded = Vec::new();
    GzDecoder::new(&bytes[..])
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut decoded)
        .unwrap();
    assert!(decoded.len() <= 64 * 1024 * 1024);
    serde_json::from_slice(&decoded).unwrap()
}
fn number(v: &Value) -> f64 {
    match v.as_str() {
        Some("nan") => f64::NAN,
        Some("inf") => f64::INFINITY,
        Some("-inf") => f64::NEG_INFINITY,
        Some("-0") => -0.,
        _ => v.as_f64().unwrap(),
    }
}
fn same(a: f64, b: f64) -> bool {
    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
}
fn base(x: f64, y: f64, s: Option<Side>, mode: &str) -> Result<f64, &'static str> {
    Ok(match mode {
        "missing" => return Err("unready"),
        "nan" => f64::NAN,
        "inf" => f64::INFINITY,
        "-inf" => f64::NEG_INFINITY,
        "-0" => -0.,
        _ => {
            2.5 + x * 0.003 - y * 0.007
                + match s {
                    None => 0.03125,
                    Some(Side::False) => 0.,
                    Some(Side::True) => 0.5,
                    Some(Side::Label(n)) => n as f64 * 0.125,
                }
        }
    })
}
fn compare(q: &Query, result: Result<f64, ()>, calls: &[Call], name: &str, failures: &mut usize) {
    if calls != q.calls
        || result.is_err() != q.error
        || result.is_ok_and(|v| !same(v, number(&q.value)))
    {
        *failures += 1;
        if *failures < 10 {
            eprintln!(
                "{name} ({},{}) {:?} {}: actual={result:?} expected={} actual calls={calls:?} expected={:?}",
                q.x, q.y, q.side, q.mode, q.value, q.calls
            );
        }
    }
}
#[test]
fn actual_full_bridge_compiler_and_both_height_wrappers_match() {
    let fixture = fixture();
    let (mut failures, mut queries, mut segments, mut cells) = (0, 0, 0, 0);
    for c in fixture.bridges {
        let fit =
            bridge::compile(c.ways.as_deref().unwrap_or(&[]), bridge::Limits::default()).unwrap();
        assert_eq!(fit.is_some(), c.fit.is_some(), "{}", c.name);
        if let (Some(f), Some(expected)) = (&fit, c.fit) {
            assert_eq!(f.bounds(), expected.box_, "{} bounds", c.name);
            assert_eq!(f.segments().len(), expected.segments.len());
            for (actual, expected) in f.segments().iter().zip(expected.segments) {
                assert_eq!(
                    serde_json::to_value(actual).unwrap(),
                    serde_json::to_value(expected).unwrap(),
                    "{} segment",
                    c.name
                );
                segments += 1;
            }
        }
        for q in &c.queries {
            let mut calls = Vec::new();
            let result = bridge::sample(fit.as_ref(), q.x, q.y, q.side, 180., |x, y, s| {
                calls.push(Call { x, y, side: s });
                base(x, y, s, &q.mode)
            })
            .map_err(|_| ());
            compare(q, result, &calls, &c.name, &mut failures);
            queries += 1;
        }
    }
    for c in fixture.kerbs {
        let k = c
            .raster
            .map(|input| kerb::Raster::new(input, kerb::Limits::default()).unwrap());
        if let Some(k) = &k {
            cells += k.source().drop.len() + k.source().fade.as_ref().map_or(0, |f| f.cells.len());
        }
        for q in &c.queries {
            let mut calls = Vec::new();
            let result = kerb::with_kerbs(k.as_ref(), q.x, q.y, q.side, |x, y, s| {
                calls.push(Call { x, y, side: s });
                base(x, y, s, &q.mode)
            })
            .map_err(|_| ());
            compare(q, result, &calls, &c.name, &mut failures);
            if let Some(drop) = q.drop {
                let actual = k.as_ref().unwrap().drop_at(q.x, q.y).unwrap();
                if !same(actual, drop) {
                    failures += 1;
                    if failures < 10 {
                        eprintln!("{} drop {actual:?} != {drop:?}", c.name);
                    }
                }
            }
            assert!(
                same(
                    kerb::street_depth(k.as_ref(), q.x, q.y).unwrap(),
                    q.depth.unwrap()
                ),
                "{} street depth",
                c.name
            );
            queries += 1;
        }
    }
    eprintln!(
        "Ground walk: {queries} queries, {segments} source segments, {cells} source raster cells; {failures} failures"
    );
    assert_eq!(failures, 0);
}
fn ways() -> Vec<RawStreetEdge> {
    fixture()
        .bridges
        .into_iter()
        .find(|c| c.name == "filters-and-rails")
        .unwrap()
        .ways
        .unwrap()
}
#[test]
fn actual_nested_source_wrappers_preserve_omission_and_call_order() {
    let cases = fixture();
    let mut failures = 0;
    let mut queries = 0;
    for stack in cases.stacks {
        let f = fixture();
        let b = f
            .bridges
            .iter()
            .find(|b| b.name == stack.bridge_name)
            .unwrap();
        let fit =
            bridge::compile(b.ways.as_deref().unwrap_or(&[]), bridge::Limits::default()).unwrap();
        let k = f
            .kerbs
            .into_iter()
            .find(|k| k.name == stack.kerb_name)
            .unwrap();
        let raster = k
            .raster
            .map(|k| kerb::Raster::new(k, kerb::Limits::default()).unwrap());
        for q in stack.queries {
            let mut calls = Vec::new();
            let value = kerb::with_kerbs(raster.as_ref(), q.x, q.y, q.side, |x, y, s| {
                bridge::sample(fit.as_ref(), x, y, s, 180., |x, y, s| {
                    calls.push(Call { x, y, side: s });
                    base(x, y, s, &q.mode)
                })
            })
            .map_err(|_| ());
            compare(&q, value, &calls, &stack.kerb_name, &mut failures);
            queries += 1;
        }
    }
    eprintln!("Composed source wrappers: {queries} queries, {failures} failures");
    assert_eq!(failures, 0);
}
fn raster() -> kerb::Input {
    fixture()
        .kerbs
        .into_iter()
        .find(|c| c.name == "fade-join")
        .unwrap()
        .raster
        .unwrap()
}
#[test]
fn preparation_caps_ownership_and_query_failure_boundaries() {
    let ways = ways();
    for limits in [
        bridge::Limits {
            edges: 1,
            ..Default::default()
        },
        bridge::Limits {
            vertices: 1,
            ..Default::default()
        },
        bridge::Limits {
            segments: 1,
            ..Default::default()
        },
        bridge::Limits {
            text: 1,
            ..Default::default()
        },
        bridge::Limits {
            bytes: 1,
            ..Default::default()
        },
        bridge::Limits {
            work: 1,
            ..Default::default()
        },
        bridge::Limits {
            work: 4_000_001,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            bridge::compile(&ways, limits),
            Err(bridge::PrepareError::Limit)
        ));
    }
    let mut bad = ways.clone();
    bad[0].pts[0][0] = f64::NAN;
    assert!(matches!(
        bridge::compile(&bad, bridge::Limits::default()),
        Err(bridge::PrepareError::Invalid)
    ));
    let fit = bridge::compile(&ways, bridge::Limits::default())
        .unwrap()
        .unwrap();
    assert!(fit.retained_bytes() <= bridge::Limits::default().bytes);
    assert_eq!(
        bridge::sample(Some(&fit), 1., 0., None, 180., |_, _, s| {
            assert_eq!(s, Some(Side::False));
            Err("missing")
        }),
        Err(bridge::QueryError::Base("missing"))
    );
    let mut called = false;
    assert_eq!(
        bridge::sample::<()>(Some(&fit), f64::NAN, 0., None, 180., |_, _, _| {
            called = true;
            Ok(1.)
        }),
        Err(bridge::QueryError::Invalid)
    );
    assert!(!called);
    let k = kerb::Raster::new(raster(), kerb::Limits::default()).unwrap();
    let pointer = k.source().drop.as_ptr();
    let input = raster();
    let expected_pointer = input.drop.as_ptr();
    let moved = kerb::Raster::new(input, kerb::Limits::default()).unwrap();
    assert_eq!(moved.source().drop.as_ptr(), expected_pointer);
    assert_ne!(pointer, expected_pointer);
    assert!(k.retained_bytes() <= kerb::Limits::default().bytes);
    for limits in [
        kerb::Limits {
            cells: 1,
            ..Default::default()
        },
        kerb::Limits {
            bytes: 1,
            ..Default::default()
        },
        kerb::Limits {
            cells: 16 * 1024 * 1024 + 1,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            kerb::Raster::new(raster(), limits),
            Err(kerb::PrepareError::Limit)
        ));
    }
    let mut bad = raster();
    bad.drop.pop();
    assert!(matches!(
        kerb::Raster::new(bad, kerb::Limits::default()),
        Err(kerb::PrepareError::Invalid)
    ));
    let mut bad = raster();
    bad.fade.as_mut().unwrap().w += 1;
    assert!(matches!(
        kerb::Raster::new(bad, kerb::Limits::default()),
        Err(kerb::PrepareError::Invalid)
    ));
    let mut bad = raster();
    bad.box_[2] = f64::INFINITY;
    assert!(matches!(
        kerb::Raster::new(bad, kerb::Limits::default()),
        Err(kerb::PrepareError::Invalid)
    ));
    assert_eq!(
        kerb::with_kerbs(Some(&k), 1., 2., None, |_, _, s| {
            assert_eq!(s, None);
            Err("missing")
        }),
        Err(kerb::QueryError::Base("missing"))
    );
    assert_eq!(k.drop_at(f64::NAN, 0.), Err(kerb::QueryError::Invalid));
    // A scratch input's retained spare capacity must remain charged.
    let mut large = raster();
    large.drop.reserve_exact(100_000);
    assert!(matches!(
        kerb::Raster::new(
            large,
            kerb::Limits {
                bytes: 50_000,
                ..Default::default()
            }
        ),
        Err(kerb::PrepareError::Limit)
    ));
}
#[test]
fn complete_prepared_queries_allocate_nothing() {
    let fit = bridge::compile(&ways(), bridge::Limits::default())
        .unwrap()
        .unwrap();
    let k = kerb::Raster::new(raster(), kerb::Limits::default()).unwrap();
    ALLOCS.with(|n| n.set(Some(0)));
    for i in 0..1000 {
        let x = i as f64 * 0.01;
        for s in [
            None,
            Some(Side::False),
            Some(Side::True),
            Some(Side::Label(0)),
            Some(Side::Label(1)),
        ] {
            let _ = bridge::sample(Some(&fit), x, 0., s, 180., |_, _, _| Ok::<_, ()>(2.)).unwrap();
            let _ = kerb::with_kerbs(Some(&k), x, 0., s, |_, _, _| Ok::<_, ()>(2.)).unwrap();
            let _ = k.street_depth(x, 0.).unwrap();
        }
    }
    assert_eq!(ALLOCS.with(|n| n.replace(None)), Some(0));
}
