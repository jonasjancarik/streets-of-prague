use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    road_height::Side,
    road_surfaces::{Patch, Prepared, QueryError},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static HEAP:Cell<Option<(usize,usize)>>=const{Cell::new(None)};}
thread_local! {static BYTES:Cell<Option<(isize,usize)>>=const{Cell::new(None)};}
fn byte_change(old: usize, new: usize) {
    let _ = BYTES.try_with(|h| {
        if let Some((live, peak)) = h.get() {
            h.set(Some((
                live + new as isize - old as isize,
                peak.max((live + new as isize).max(0) as usize),
            )))
        }
    });
}
struct Allocator;
fn count(allocate: bool) {
    let _ = HEAP.try_with(|h| {
        if let Some((a, d)) = h.get() {
            h.set(Some((
                a + usize::from(allocate),
                d + usize::from(!allocate),
            )))
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count(true);
        byte_change(0, l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count(false);
        byte_change(l.size(), 0);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count(true);
        count(false);
        byte_change(l.size(), n);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Call {
    Base { x: f64, y: f64, side: Option<Side> },
    Label { x: f64, y: f64 },
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Query {
    x: f64,
    y: f64,
    side: Option<Side>,
    mode: String,
    label_mode: String,
    calls: Vec<Call>,
    value: Value,
    error: Option<String>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    patches: Vec<Patch>,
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
#[test]
fn actual_source_ordered_patches_labels_recursion_and_base_calls() {
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/road-surfaces.json.gz"
    ))
    .unwrap();
    let f: Fixture = serde_json::from_slice(&bytes).unwrap();
    let reader_bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/road-surface-files.json.gz"
    ))
    .unwrap();
    let readers: Readers = serde_json::from_slice(&reader_bytes).unwrap();
    let actual = readers
        .readers
        .iter()
        .find(|r| r.name == "actual-matching")
        .unwrap();
    let actual =
        sop_world::road_surfaces::read(&actual.value, &actual.area, actual.built.as_deref())
            .unwrap()
            .unwrap();
    for c in f.cases {
        let p = if let Some(key) = c.name.strip_prefix("actual:praha_now:") {
            actual.prepare_tile(key, 180.).unwrap().unwrap()
        } else {
            Prepared::new(&c.patches, 180.).unwrap()
        };
        for (index, q) in c.queries.into_iter().enumerate() {
            let calls = std::cell::RefCell::new(Vec::new());
            let base = |x: f64, y: f64, side: Option<Side>| {
                calls.borrow_mut().push(Call::Base { x, y, side });
                match q.mode.as_str() {
                    "missing" => Err("base"),
                    "nan" => Ok(f64::NAN),
                    "inf" => Ok(f64::INFINITY),
                    "negative_inf" => Ok(f64::NEG_INFINITY),
                    "negative_zero" => Ok(-0.),
                    _ => Ok(2.5 + x * 0.003 - y * 0.007
                        + match side {
                            None => 0.75,
                            Some(Side::True) => 0.5,
                            Some(Side::False) => 0.,
                            Some(Side::Label(v)) => f64::from(v) * 0.125,
                        }),
                }
            };
            let label = (q.label_mode != "none").then_some(|x, y| {
                calls.borrow_mut().push(Call::Label { x, y });
                match q.label_mode.as_str() {
                    "missing" => Err("label"),
                    "one" => Ok(1.),
                    "nan" => Ok(f64::NAN),
                    _ => Ok(0.),
                }
            });
            let result = p.sample(q.x, q.y, q.side, base, label);
            assert_eq!(*calls.borrow(), q.calls, "{} query {index}", c.name);
            match q.error.as_deref() {
                Some("base") => assert_eq!(result, Err(QueryError::Base("base"))),
                Some("label") => assert_eq!(result, Err(QueryError::Label("label"))),
                None => {
                    let a = result.unwrap();
                    let b = scalar(&q.value);
                    assert!(
                        a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits(),
                        "{} query {index}: {a:?} != {b:?}",
                        c.name
                    );
                }
                _ => panic!("unknown source error"),
            }
        }
    }
}
fn patch() -> Patch {
    Patch {
        id: "test".into(),
        r#box: [0., 0., 4., 4.],
        n: [5, 5],
        weights: (0..25)
            .map(|i| {
                if !(5..20).contains(&i) || i % 5 == 0 || i % 5 == 4 {
                    0
                } else {
                    128
                }
            })
            .collect(),
        heights: Some(vec![181.; 25]),
        z: None,
        lower_only: None,
    }
}
#[test]
fn borrowed_bounds_invalid_queries_and_first_repeated_queries_do_no_heap_work() {
    let patches = [patch()];
    let p = Prepared::new(&patches, 180.).unwrap();
    let mut calls = 0;
    let mut total = 0.;
    HEAP.with(|h| h.set(Some((0, 0))));
    for i in 0..20000 {
        total += p
            .sample(
                (i % 50) as f64 / 10.,
                1.5,
                None,
                |_, _, side| {
                    assert_eq!(side, Some(Side::False));
                    calls += 1;
                    Ok::<_, ()>(2.)
                },
                Some(|_, _| Ok::<_, ()>(0.)),
            )
            .unwrap();
    }
    let heap = HEAP.with(|h| h.replace(None).unwrap());
    assert_eq!(heap, (0, 0));
    std::hint::black_box((total, calls));
    let r = p.sample(
        f64::NAN,
        0.,
        None,
        |_, _, _| -> Result<f64, ()> { panic!("invalid queried base") },
        Some(|_, _| -> Result<f64, ()> { panic!("invalid queried label") }),
    );
    assert_eq!(r, Err(QueryError::Invalid));
    let mut invalid = patch();
    invalid.weights[0] = 1;
    assert!(Prepared::new(&[invalid], 180.).is_err());
    let mut invalid = patch();
    invalid.heights.as_mut().unwrap().pop();
    assert!(Prepared::new(&[invalid], 180.).is_err());
    let too_many: Vec<_> = (0..129).map(|_| patch()).collect();
    assert!(Prepared::new(&too_many, 180.).is_err());
    let mut excessive = patch();
    excessive.weights.reserve(33 * 1024 * 1024);
    assert!(Prepared::new(&[excessive], 180.).is_err());
}

#[derive(Deserialize)]
struct ReaderTile {
    key: String,
    patches: Vec<Patch>,
}
#[derive(Deserialize)]
struct Reader {
    name: String,
    value: Value,
    area: String,
    built: Option<String>,
    tiles: Option<Vec<ReaderTile>>,
}
#[derive(Deserialize)]
struct Readers {
    readers: Vec<Reader>,
}
fn same_patch(a: &Patch, b: &Patch) {
    assert_eq!(a.id, b.id);
    assert_eq!(a.n, b.n);
    assert_eq!(a.weights, b.weights);
    assert_eq!(a.lower_only, b.lower_only);
    for (a, b) in a.r#box.iter().zip(b.r#box) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    assert_eq!(
        a.z.map(|z| z.map(f64::to_bits)),
        b.z.map(|z| z.map(f64::to_bits))
    );
    assert_eq!(
        a.heights
            .as_ref()
            .map(|h| h.iter().map(|v| v.to_bits()).collect::<Vec<_>>()),
        b.heights
            .as_ref()
            .map(|h| h.iter().map(|v| v.to_bits()).collect::<Vec<_>>())
    );
}
#[test]
fn actual_file_reader_packing_wrapping_order_and_stale_builds() {
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/road-surface-files.json.gz"
    ))
    .unwrap();
    let f: Readers = serde_json::from_slice(&bytes).unwrap();
    for r in f.readers {
        BYTES.with(|h| h.set(Some((0, 0))));
        let result = sop_world::road_surfaces::read(&r.value, &r.area, r.built.as_deref()).unwrap();
        let (_, peak) = BYTES.with(|h| h.replace(None).unwrap());
        assert!(peak <= 64 * 1024 * 1024, "{} reader peak {peak}", r.name);
        assert_eq!(result.is_some(), r.tiles.is_some(), "{}", r.name);
        if let (Some(actual), Some(expected)) = (result, r.tiles) {
            assert_eq!(actual.tiles().len(), expected.len(), "{}", r.name);
            for (a, b) in actual.tiles().iter().zip(expected) {
                assert_eq!(a.key, b.key);
                assert_eq!(a.patches.len(), b.patches.len());
                assert_eq!(actual.indices(&a.key), Some(a.patches.as_slice()));
                for (&i, p) in a.patches.iter().zip(&b.patches) {
                    same_patch(&actual.patches()[i], p);
                }
            }
            assert_eq!(actual.indices("missing"), None);
            assert!(actual.prepare_tile("missing", 180.).unwrap().is_none());
        }
    }
}
#[test]
fn reader_refusal_releases_partial_outputs_and_keeps_resource_errors_distinct() {
    let valid = serde_json::json!({"version":1,"area":"x","built":"b","patches":[{"id":"x","box":[0,0,4,4],"n":[5,5],"weights":patch().weights,"z":[180,0,0,0,0,0],"tiles":["0_0","0_1"]}]});
    let mut late = valid.clone();
    late["patches"].as_array_mut().unwrap().push(serde_json::json!({"id":"y","box":[0,0,4,4],"n":[5,5],"weights":"malformed","z":[180,0,0,0,0,0],"tiles":["0_0"]}));
    let mut capped = valid.clone();
    capped["patches"] = Value::Array(vec![Value::Null; 4097]);
    for (v, kind) in [(&valid, 0), (&late, 1), (&capped, 2)] {
        HEAP.with(|h| h.set(Some((0, 0))));
        BYTES.with(|h| h.set(Some((0, 0))));
        let result = sop_world::road_surfaces::read(v, "x", Some("b"));
        assert_eq!(
            match &result {
                Ok(Some(_)) => 0,
                Ok(None) => 1,
                Err(_) => 2,
            },
            kind
        );
        drop(result);
        let (a, d) = HEAP.with(|h| h.replace(None).unwrap());
        let (live, peak) = BYTES.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
        assert!(peak <= 64 * 1024 * 1024);
        assert_eq!(a, d, "owned reader allocations did not release");
    }
}
