use serde::Deserialize;
use serde_json::Value;
use sop_world::ground_subdivision::{self as source, Error, Geometry, Limits, Prepared};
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
struct Input {
    pos: Vec<[Value; 3]>,
    idx: Vec<usize>,
    extra: Option<Vec<Value>>,
    side: Option<Vec<u8>>,
    #[serde(rename = "box")]
    box_: [f64; 4],
    spacing: f64,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    input: Input,
    pos: Vec<[Value; 3]>,
    idx: Vec<usize>,
    extra: Option<Vec<Value>>,
    side: Option<Vec<u8>>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn load() -> Fixture {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/edge-conform.json.gz"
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
type NoRefine = fn(&[[f64; 3]], usize, usize, f64) -> Result<bool, ()>;
fn previous(i: &Input) -> Prepared {
    source::prepare(
        Geometry {
            positions: i.pos.iter().map(|p| p.each_ref().map(value)).collect(),
            indices: i.idx.clone(),
            extra: i.extra.as_ref().map(|a| a.iter().map(value).collect()),
        },
        1e6,
        None::<NoRefine>,
        Limits::default(),
    )
    .unwrap()
}
#[test]
fn actual_source_complete_station_topology_attributes_and_fans_match() {
    let (mut peak_max, mut work_max) = (0, 0);
    for c in load().cases {
        HEAP.with(|h| h.set(Some((0, 0))));
        let before = previous(&c.input);
        let prior_work = before.work;
        let prior_peak = before.peak_bytes;
        let out = source::conform(
            before,
            c.input.side.clone(),
            c.input.box_,
            c.input.spacing,
            Limits::default(),
        )
        .unwrap();
        assert_eq!(out.prepared.geometry.indices, c.idx, "{} topology", c.name);
        assert_eq!(out.sides, c.side, "{} side ownership", c.name);
        assert_eq!(out.prepared.geometry.positions.len(), c.pos.len());
        for (a, b) in out.prepared.geometry.positions.iter().zip(&c.pos) {
            for (a, b) in a.iter().zip(b) {
                assert!(same(*a, value(b)), "{} coordinate {a:?}!={b:?}", c.name)
            }
        }
        match (&out.prepared.geometry.extra, &c.extra) {
            (Some(a), Some(b)) => {
                assert_eq!(a.len(), b.len());
                for (a, b) in a.iter().zip(b) {
                    assert!(same(*a, value(b)), "{} extra", c.name)
                }
            }
            (None, None) => {}
            _ => panic!("{} alpha presence", c.name),
        }
        assert!(out.prepared.work >= prior_work && out.prepared.peak_bytes >= prior_peak);
        let declared = out.prepared.peak_bytes;
        work_max = work_max.max(out.prepared.work);
        drop(out);
        let (live, peak) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
        assert!(peak <= declared, "{} heap {peak}>{declared}", c.name);
        peak_max = peak_max.max(peak);
    }
    eprintln!("edge conformity requested peak {peak_max} bytes, cumulative work {work_max}");
}
#[test]
fn prior_work_and_peak_are_not_reset_and_all_failure_staging_is_freed() {
    let c = load()
        .cases
        .into_iter()
        .find(|c| c.name == "large:0.5:true")
        .unwrap();
    let complete = source::conform(
        previous(&c.input),
        c.input.side.clone(),
        c.input.box_,
        c.input.spacing,
        Limits::default(),
    )
    .unwrap();
    let (work, peak) = (complete.prepared.work, complete.prepared.peak_bytes);
    drop(complete);
    for failure in 0..4 {
        HEAP.with(|h| h.set(Some((0, 0))));
        {
            let before = previous(&c.input);
            let mut limits = Limits::default();
            match failure {
                0 => limits.work = work - 1,
                1 => limits.bytes = peak - 1,
                2 => limits.work = before.work - 1,
                _ => limits.vertices = 4,
            }
            let result = source::conform(
                before,
                c.input.side.clone(),
                c.input.box_,
                c.input.spacing,
                limits,
            );
            assert!(matches!(result, Err(Error::Limit)));
        }
        let (live, _) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0, "failure {failure} drops all owners");
    }
    let exact = source::conform(
        previous(&c.input),
        c.input.side.clone(),
        c.input.box_,
        c.input.spacing,
        Limits {
            work,
            bytes: peak,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(exact.prepared.geometry.indices, c.idx);
}
