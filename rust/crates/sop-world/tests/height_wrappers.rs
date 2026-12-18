use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    levels::{Grade, HeightQueryError, Ramp, SourceGrades, SourceRamps},
    road_height::Side,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static HEAP:Cell<Option<(usize,usize)>>=const{Cell::new(None)};}
struct Allocator;
fn count(alloc: bool) {
    let _ = HEAP.try_with(|h| {
        if let Some((a, d)) = h.get() {
            h.set(Some((a + usize::from(alloc), d + usize::from(!alloc))))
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
#[derive(Debug, Deserialize, PartialEq)]
struct Call {
    x: f64,
    y: f64,
    side: Option<Side>,
}
#[derive(Deserialize)]
struct Query {
    x: f64,
    y: f64,
    kind: String,
    side: Option<Side>,
    mode: String,
    calls: Vec<Call>,
    value: Value,
    error: bool,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    ramps: Vec<Ramp>,
    parts: Vec<Grade>,
    level: i32,
    reference: f64,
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
fn actual_source_ramps_grades_and_composed_wrappers_preserve_calls_and_bits() {
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/height-wrappers.json.gz"
    ))
    .unwrap();
    let f: Fixture = serde_json::from_slice(&bytes).unwrap();
    for c in f.cases {
        let ramps = SourceRamps::new(&c.ramps, c.reference).unwrap();
        let grades = SourceGrades::new(&c.parts, c.level, c.reference).unwrap();
        for (i, q) in c.queries.into_iter().enumerate() {
            let mut calls = Vec::new();
            let base = |x: f64, y: f64, side: Option<Side>| {
                calls.push(Call { x, y, side });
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
            let result = match q.kind.as_str() {
                "ramp" => ramps.sample(q.x, q.y, q.side, base),
                "grade" => grades.sample(q.x, q.y, q.side, base),
                _ => {
                    let mut base = base;
                    grades.sample(q.x, q.y, q.side, |x, y, side| {
                        ramps.sample(x, y, side, &mut base).map_err(|e| match e {
                            HeightQueryError::Base(e) => e,
                            HeightQueryError::Invalid => "invalid",
                        })
                    })
                }
            };
            assert_eq!(calls, q.calls, "{} {i} {}", c.name, q.kind);
            if q.error {
                assert_eq!(result, Err(HeightQueryError::Base("base")));
            } else {
                let a = result.unwrap();
                let b = scalar(&q.value);
                assert!(
                    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits(),
                    "{} {i} {} {a:?}!={b:?}",
                    c.name,
                    q.kind
                );
            }
        }
    }
}
#[test]
fn first_repeated_queries_and_failure_readiness_are_bounded() {
    let ramps = [Ramp {
        fallback: false,
        feather: None,
        bounds: None,
        w: 1.,
        pts: vec![[-3., -3., 181.], [0., 0., 184.], [3., 3., 187.]],
    }];
    let parts = [Grade::Survey([0., 2., -8., 0., 18400., 20., 8., 0., 18800., -10.])];
    let r = SourceRamps::new(&ramps, 180.).unwrap();
    let g = SourceGrades::new(&parts, 0, 180.).unwrap();
    let mut sum = 0.;
    HEAP.with(|h| h.set(Some((0, 0))));
    for i in 0..15000 {
        let x = (i % 200) as f64 / 10. - 10.;
        sum += g
            .sample(x, 0., None, |x, y, s| {
                r.sample(x, y, s, |_, _, _| Ok::<_, ()>(2.))
            })
            .unwrap();
    }
    assert_eq!(HEAP.with(|h| h.replace(None).unwrap()), (0, 0));
    std::hint::black_box(sum);
    assert_eq!(
        r.sample(100., 100., None, |_, _, _| Err("missing")),
        Err(HeightQueryError::Base("missing"))
    );
    assert_eq!(
        g.sample(f64::NAN, 0., None, |_, _, _| -> Result<f64, ()> {
            panic!("invalid queried base")
        }),
        Err(HeightQueryError::Invalid)
    );
    let over: Vec<_> = (0..65537)
        .map(|_| Ramp {
            fallback: false,
            feather: None,
            bounds: None,
            w: 1.,
            pts: vec![],
        })
        .collect();
    assert!(SourceRamps::new(&over, 180.).is_err());
    let broad = [Grade::Survey([0., 1000., -1e7, -1e7, 18000., 0., 1e7, 1e7, 18000., 0.])];
    assert!(SourceGrades::new(&broad, 0, 180.).is_err());
    let invalid = [Ramp {
        fallback: false,
        feather: None,
        bounds: None,
        w: 1.,
        pts: vec![[f64::NAN, 0., 180.]],
    }];
    assert!(SourceRamps::new(&invalid, 180.).is_err());
}

#[test]
fn fitted_road_planes_blend_and_respect_neighbouring_streets() {
    let rows: Vec<Grade> = serde_json::from_str(r#"[
        [0,2,0,0,19000,0,10,0,20000,0,100,100],
        [0,2,0,0,19200,0,10,0,20200,0,100,100],
        [0,2,0,4.25,0,0,10,4.25,0,0,-1,-1],
        [0,1,0,10,19400,0,10,10,19400,0]
    ]"#).unwrap();
    let grades = sop_world::levels::Grades::new(&rows).unwrap();
    let at = |x, y, side| grades.sample(&rows, || 4., [x, y], 0, side, 180.);
    assert_eq!(at(5., 0., None), 16.);
    assert_eq!(at(5., 2.25, None), 10.);
    assert_eq!(at(5., 0., Some(1)), 4.);
    assert_eq!(at(5., 10., None), 14.);
    assert!((at(11., 0., None) - 22.).abs() < 1e-10);
}
