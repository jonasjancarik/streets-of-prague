use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    bounded::Polygon,
    ground_subdivision::{Error, IndexLimits, Limits, StepIndex},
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
            let n = live + new as isize - old as isize;
            h.set(Some((n, peak.max(n.max(0) as usize))));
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
struct Fixture {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    outlines: Vec<Polygon>,
    index: IndexRecord,
    near: Vec<Near>,
}
#[derive(Deserialize)]
struct IndexRecord {
    segments: Vec<Segment>,
}
#[derive(Deserialize)]
struct Segment {
    a: [Value; 2],
    b: [Value; 2],
    nx: Value,
    ny: Value,
}
#[derive(Deserialize)]
struct Near {
    #[serde(rename = "box")]
    box_: [f64; 4],
    ids: Vec<usize>,
}
fn load() -> Fixture {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/ground-cut.json.gz")).unwrap(),
    )
    .unwrap()
}
fn value(v: &Value) -> f64 {
    match v.as_str() {
        Some("-zero") => -0.,
        _ => v.as_f64().unwrap(),
    }
}
fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits()
}
#[test]
fn source_unique_segments_all_cell_walks_and_requested_allocations_match() {
    let mut max_peak = 0;
    for c in load().cases {
        HEAP.with(|h| h.set(Some((0, 0))));
        let mut index = StepIndex::new(&c.outlines, IndexLimits::default()).unwrap();
        assert_eq!(
            index.segments().len(),
            c.index.segments.len(),
            "{} segments",
            c.name
        );
        for (a, b) in index.segments().iter().zip(&c.index.segments) {
            for (a, b) in
                a.a.into_iter()
                    .chain(a.b)
                    .chain(a.normal)
                    .zip(b.a.iter().chain(&b.b).chain([&b.nx, &b.ny]))
            {
                assert!(same(a, value(b)), "{} segment", c.name);
            }
        }
        for n in &c.near {
            let out = index.near(n.box_).unwrap();
            assert_eq!(out.ids(), n.ids, "{} ordered near", c.name);
            assert!(index.owns(&out));
            assert!(index.outstanding_result_bytes() > 0);
            drop(out);
            assert_eq!(index.outstanding_result_bytes(), 0);
        }
        let declared = index.peak_bytes();
        drop(index);
        let (live, peak) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
        assert!(peak <= declared, "{} actual {peak} > {declared}", c.name);
        max_peak = max_peak.max(peak);
    }
    eprintln!("step index source corpus maximum requested heap {max_peak} bytes");
}
fn outlines() -> Vec<Polygon> {
    (0..100)
        .map(|i| {
            let x = (i % 10) as f64 * 5.;
            let y = (i / 10) as f64 * 5.;
            vec![vec![[x, y], [x + 3., y], [x + 3., y + 3.], [x, y + 3.]]]
        })
        .collect()
}
#[test]
fn exact_preparation_frontiers_refusals_and_input_capacities_are_bounded() {
    let input = outlines();
    let index = StepIndex::new(&input, IndexLimits::default()).unwrap();
    let (peak, work) = (index.peak_bytes(), index.work());
    drop(index);
    for k in 0..7 {
        let mut l = IndexLimits::default();
        match k {
            0 => l.shared.bytes = peak - 1,
            1 => l.shared.work = work - 1,
            2 => l.points = 3,
            3 => l.segments = 3,
            4 => l.entries = 3,
            5 => l.shared.bytes = Limits::default().bytes + 1,
            _ => l.segments = 262145,
        };
        HEAP.with(|h| h.set(Some((0, 0))));
        let result = StepIndex::new(&input, l);
        assert!(matches!(result, Err(Error::Limit)));
        drop(result);
        let (live, _) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
    }
    assert!(
        StepIndex::new(
            &input,
            IndexLimits {
                shared: Limits {
                    bytes: peak,
                    work,
                    ..Limits::default()
                },
                ..IndexLimits::default()
            }
        )
        .is_ok()
    );
    let mut bad = outlines();
    bad[0][0][0][0] = f64::NAN;
    assert!(matches!(
        StepIndex::new(&bad, IndexLimits::default()),
        Err(Error::Invalid)
    ));
    let mut excess = Vec::with_capacity(10000);
    excess.extend([[0., 0.], [1., 0.], [0., 1.]]);
    let input = vec![vec![excess]];
    assert!(matches!(
        StepIndex::new(
            &input,
            IndexLimits {
                shared: Limits {
                    bytes: 10000,
                    ..Limits::default()
                },
                ..IndexLimits::default()
            }
        ),
        Err(Error::Limit)
    ));
}
#[test]
fn outstanding_results_retirement_foreign_owner_and_failed_queries_keep_identity() {
    let input = outlines();
    let base = StepIndex::new(&input, IndexLimits::default()).unwrap();
    let limit = base.peak_bytes() + 4096;
    drop(base);
    let mut index = StepIndex::new(
        &input,
        IndexLimits {
            shared: Limits {
                bytes: limit,
                ..Limits::default()
            },
            ..IndexLimits::default()
        },
    )
    .unwrap();
    let mut held = Vec::new();
    let mut refused = false;
    for _ in 0..100 {
        match index.near([-1., -1., 50., 50.]) {
            Ok(out) => held.push(out),
            Err(Error::Limit) => {
                refused = true;
                break;
            }
            Err(_) => panic!("unexpected source query error"),
        }
    }
    assert!(refused && !held.is_empty());
    let charged = index.outstanding_result_bytes();
    assert!(charged > 0);
    let foreign = StepIndex::new(&input, IndexLimits::default()).unwrap();
    assert!(!foreign.owns(&held[0]));
    drop(foreign);
    held.truncate(1);
    assert!(index.outstanding_result_bytes() < charged);
    let result = held.pop().unwrap();
    let expected = result.ids().to_vec();
    drop(index);
    // The immutable source storage outlives its mutable query worker.
    std::thread::spawn(move || {
        assert_eq!(result.ids(), expected);
        assert_eq!(result.segments().count(), expected.len());
    })
    .join()
    .unwrap();
    let mut limited = StepIndex::new(
        &input,
        IndexLimits {
            query_cells: 1,
            ..IndexLimits::default()
        },
    )
    .unwrap();
    assert!(matches!(
        limited.near([-100., -100., 100., 100.]),
        Err(Error::Limit)
    ));
    assert_eq!(limited.outstanding_result_bytes(), 0);
    assert!(matches!(
        limited.near([f64::NAN, 0., 1., 1.]),
        Err(Error::Invalid)
    ));
}
