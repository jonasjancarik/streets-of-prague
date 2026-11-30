use serde::Deserialize;
use serde_json::{Value, json};
use sop_world::road_height::{self, Prepared, Profile, QueryError, Side};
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
            )));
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
}
#[derive(Deserialize)]
struct Case {
    name: String,
    profile: Profile,
    reference: f64,
    bounds: [f64; 4],
    queries: Vec<Query>,
}
#[derive(Deserialize)]
struct Reader {
    name: String,
    value: Value,
    area: String,
    built: Option<String>,
    accepted: bool,
}
#[derive(Deserialize)]
struct Fixture {
    profiles: Vec<Case>,
    readers: Vec<Reader>,
}
fn scalar(v: &Value) -> f64 {
    match v.as_str() {
        Some("nan") => f64::NAN,
        Some("inf") => f64::INFINITY,
        Some("-inf") => f64::NEG_INFINITY,
        _ => v.as_f64().unwrap(),
    }
}
fn same(a: f64, b: f64) {
    assert!(
        a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits(),
        "{a:?} != {b:?}"
    );
}
#[test]
fn actual_source_profile_height_bounds_base_calls_and_reader_acceptance() {
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/road-height.json.gz"
    ))
    .unwrap();
    let f: Fixture = serde_json::from_slice(&bytes).unwrap();
    for r in f.readers {
        assert_eq!(
            road_height::read(&r.value, &r.area, r.built.as_deref())
                .unwrap()
                .is_some(),
            r.accepted,
            "{}",
            r.name
        );
    }
    for c in f.profiles {
        let p = Prepared::new(c.profile, c.reference).unwrap();
        for (a, b) in p.bounds().into_iter().zip(c.bounds) {
            same(a, b)
        }
        for q in c.queries {
            let mut calls = Vec::new();
            let r = p.sample(q.x, q.y, q.side, |x, y, side| {
                calls.push(Call { x, y, side });
                match q.mode.as_str() {
                    "missing" => Err(()),
                    "nan" => Ok(f64::NAN),
                    "inf" => Ok(f64::INFINITY),
                    _ => Ok(2.5 + x * 0.003 - y * 0.007
                        + match side {
                            Some(Side::Label(v)) => f64::from(v) * 0.125,
                            Some(Side::True) => 0.5,
                            Some(Side::False) | None => 0.,
                        }),
                }
            });
            assert_eq!(calls, q.calls, "{} query ({},{})", c.name, q.x, q.y);
            if q.error {
                assert_eq!(r, Err(QueryError::Base(())));
            } else {
                same(r.unwrap(), scalar(&q.value));
            }
        }
    }
}
#[test]
fn reader_source_acceptance_is_separate_from_native_scalar_and_query_bounds() {
    let value = json!({"version":1.0,"area":"x","built":"build","tiles":["00_001"],"profile":{"from":[-1e308,0],"to":[1e308,0],"half":1,"shoulder":1,"taper":1,"cross":0,"elevation":[180,0,0,0]}});
    let file = road_height::read(&value, "x", Some("build"))
        .unwrap()
        .unwrap();
    assert!(Prepared::new(file.profile, 180.).is_err());
    let p:Profile=serde_json::from_value(json!({"from":[0,0],"to":[100,0],"half":1,"shoulder":1,"taper":1,"cross":0,"elevation":[180,0,0,0]})).unwrap();
    let p = Prepared::new(p, 180.).unwrap();
    let mut calls = 0;
    assert_eq!(
        p.sample(f64::NAN, 0., Some(Side::False), |_, _, _| {
            calls += 1;
            Ok::<_, ()>(0.)
        }),
        Err(QueryError::Invalid)
    );
    assert_eq!(calls, 0);
    // Fully fitted surface needs no base tile; feathered queries cannot guess it.
    assert_eq!(
        p.sample(50., 0., Some(Side::False), |_, _, _| Err("unready")),
        Ok(0.)
    );
    assert_eq!(
        p.sample(0.5, 0., Some(Side::False), |_, _, _| Err("unready")),
        Err(QueryError::Base("unready"))
    );
}
#[test]
fn prepared_first_and_repeated_road_queries_have_no_heap_work() {
    let profile = Profile {
        from: [0., 0.],
        to: [100., 0.],
        half: 3.,
        shoulder: 2.,
        taper: 10.,
        elevation: [180., 1., 2., 3.],
        cross: 0.02,
    };
    let p = Prepared::new(profile, 180.).unwrap();
    let mut total = 0.;
    let mut calls = 0;
    HEAP.with(|h| h.set(Some((0, 0))));
    for i in 0..20000 {
        let x = (i % 105) as f64;
        let y = (i % 17) as f64 - 8.;
        let side = match i % 5 {
            0 => Some(Side::False),
            1 => Some(Side::True),
            2 => Some(Side::Label(0)),
            3 => Some(Side::Label(1)),
            _ => None,
        };
        total += p
            .sample(x, y, side, |x, y, _| {
                calls += 1;
                Ok::<_, ()>(x * 0.03 - y * 0.02)
            })
            .unwrap();
    }
    let heap = HEAP.with(|h| h.replace(None).unwrap());
    std::hint::black_box((total, calls));
    assert_eq!(heap, (0, 0));
    assert!(calls > 0 && calls < 20000);
}
