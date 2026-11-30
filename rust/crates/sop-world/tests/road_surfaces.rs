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
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count(false);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count(true);
        count(false);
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
    for c in f.cases {
        let p = Prepared::new(&c.patches, 180.).unwrap();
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
