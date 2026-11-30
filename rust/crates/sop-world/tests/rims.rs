use serde_json::Value;
use sop_core::physical::{Rim, RimError};
use sop_world::rims::{RimCache, RimWorld};
use std::collections::VecDeque;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static HEAP:Cell<Option<usize>>=const{Cell::new(None)};}
struct Counted;
fn count() {
    let _ = HEAP.try_with(|v| {
        if let Some(n) = v.get() {
            v.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count();
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
fn number(v: &Value) -> f64 {
    match v.as_str() {
        Some("NaN") => f64::NAN,
        Some("-Infinity") => f64::NEG_INFINITY,
        Some("Infinity") => f64::INFINITY,
        _ => v.as_f64().unwrap(),
    }
}
struct Replay(VecDeque<Value>);
impl Replay {
    fn at(&mut self, kind: &str, point: &[f64]) -> f64 {
        let q = self.0.pop_front().expect("extra native query");
        assert_eq!(q["kind"], kind);
        assert_eq!(q["point"].as_array().unwrap().len(), point.len());
        for (a, b) in q["point"].as_array().unwrap().iter().zip(point) {
            assert!((number(a) - b).abs() < 1e-12, "{} != {}", number(a), b);
        }
        number(&q["result"])
    }
}
impl RimWorld for Replay {
    fn level_at(&mut self, x: f64, y: f64, l: i32) -> Result<f64, RimError> {
        Ok(self.at("level", &[x, y, f64::from(l)]))
    }
    fn cell_at(&mut self, x: f64, y: f64, l: i32, z: f64) -> Result<u8, RimError> {
        Ok(self.at("cell", &[x, y, f64::from(l), z]) as u8)
    }
    fn below_height(&mut self, x: f64, y: f64, z: f64) -> Result<f64, RimError> {
        Ok(self.at("below", &[x, y, z]))
    }
    fn rooftop_at(&mut self, x: f64, y: f64) -> Result<f64, RimError> {
        Ok(self.at("roof", &[x, y]))
    }
}
#[test]
fn actual_source_rim_drops_parapets_roofs_cache_aliases_and_revision_queries() {
    let f: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/world-rims.json.gz")).unwrap(),
    )
    .unwrap();
    for case in f["cases"].as_array().unwrap() {
        let mut cache = RimCache::prepare().unwrap();
        assert!(cache.budget_bytes() <= 16 * 1024 * 1024);
        for step in case["steps"].as_array().unwrap() {
            let i = &step["input"];
            let mut replay = Replay(step["queries"].as_array().unwrap().clone().into());
            let r = cache
                .at(
                    number(&i["x"]),
                    number(&i["y"]),
                    i["level"].as_i64().unwrap() as i32,
                    number(&i["z"]),
                    number(&i["stamp"]),
                    &mut replay,
                )
                .unwrap();
            assert!(replay.0.is_empty());
            assert_eq!(cache.len(), step["size"].as_u64().unwrap() as usize);
            let e = &step["result"];
            match r {
                Rim::Clear => assert!(e.is_null()),
                Rim::Air => assert_eq!(e, "air"),
                Rim::Wall { top, foot, nx, ny } => {
                    for (k, v) in [("top", top), ("foot", foot), ("nx", nx), ("ny", ny)] {
                        assert!(
                            (v - number(&e[k])).abs() < 1e-12,
                            "{} {i} {k}",
                            case["scene"]
                        );
                    }
                }
            }
        }
    }
}
struct Ready;
impl RimWorld for Ready {
    fn level_at(&mut self, _: f64, _: f64, _: i32) -> Result<f64, RimError> {
        Ok(10.)
    }
    fn cell_at(&mut self, _: f64, _: f64, _: i32, _: f64) -> Result<u8, RimError> {
        Ok(0)
    }
    fn below_height(&mut self, _: f64, _: f64, _: f64) -> Result<f64, RimError> {
        panic!("unexpected below")
    }
    fn rooftop_at(&mut self, _: f64, _: f64) -> Result<f64, RimError> {
        panic!("unexpected roof")
    }
}
#[test]
fn source_cache_allows_entry100001_then_clears_and_errors_never_become_known_clear() {
    let mut cache = RimCache::prepare().unwrap();
    let bytes = cache.budget_bytes();
    HEAP.with(|h| h.set(Some(0)));
    for i in 0..100001 {
        assert_eq!(
            cache.at(i as f64, 0., 1, 10., 0., &mut Ready),
            Ok(Rim::Clear)
        );
    }
    assert_eq!(cache.len(), 100001);
    assert_eq!(cache.at(0., 0., 1, 10., 0., &mut Ready), Ok(Rim::Clear));
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.budget_bytes(), bytes);
    let heap = HEAP.with(|h| h.replace(None)).unwrap();
    assert_eq!(
        heap, 0,
        "prepared queries and capacity clear allocate/free nothing"
    );
    let mut missing = Replay(VecDeque::new());
    assert_eq!(
        cache.at(f64::NAN, 0., 1, 10., 0., &mut missing),
        Err(RimError::Invalid)
    );
    assert_eq!(cache.len(), 1);
    struct Missing;
    impl RimWorld for Missing {
        fn level_at(&mut self, _: f64, _: f64, _: i32) -> Result<f64, RimError> {
            Err(RimError::Unready)
        }
        fn cell_at(&mut self, _: f64, _: f64, _: i32, _: f64) -> Result<u8, RimError> {
            unreachable!()
        }
        fn below_height(&mut self, _: f64, _: f64, _: f64) -> Result<f64, RimError> {
            unreachable!()
        }
        fn rooftop_at(&mut self, _: f64, _: f64) -> Result<f64, RimError> {
            unreachable!()
        }
    }
    assert_eq!(
        cache.at(99., 0., 1, 10., 0., &mut Missing),
        Err(RimError::Unready)
    );
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.at(99., 0., 1, 10., 0., &mut Ready), Ok(Rim::Clear));
    assert_eq!(cache.len(), 2);
}
