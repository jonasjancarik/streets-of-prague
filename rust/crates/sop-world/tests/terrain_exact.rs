use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    HeightGrid,
    road_height::Side,
    terrain::{SourceSampler, StepLine, Terrace},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static HEAP:Cell<Option<(isize,usize,usize,usize)>>=const{Cell::new(None)};}
struct Allocator;
fn change(old: usize, new: usize, allocate: bool, free: bool) {
    let _ = HEAP.try_with(|h| {
        if let Some((live, peak, a, d)) = h.get() {
            h.set(Some((
                live + new as isize - old as isize,
                peak.max((live + new as isize).max(0) as usize),
                a + usize::from(allocate),
                d + usize::from(free),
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
#[derive(Deserialize)]
struct Query {
    x: f64,
    y: f64,
    side: Option<Side>,
    value: Value,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    n: usize,
    step: f64,
    corner: [f64; 2],
    heights: Vec<f64>,
    labels: Option<Vec<u8>>,
    terraces: Vec<Terrace>,
    lines: Vec<StepLine>,
    unit: f64,
    r#ref: f64,
    queries: Vec<Query>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
    decodes: Vec<Decode>,
}
#[derive(Deserialize)]
struct Decode {
    unit: f64,
    n: usize,
    reference: f64,
    input: Vec<u8>,
    heights: Vec<f64>,
    labels: Option<Vec<u8>>,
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
fn source_default_terrain_matches_all_output_bits() {
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/terrain-exact.json.gz"
    ))
    .unwrap();
    let f: Fixture = serde_json::from_slice(&bytes).unwrap();
    for d in f.decodes {
        let grid = HeightGrid::decode(
            &d.input,
            &sop_world::TerrainMetadata {
                n: d.n,
                step: 4.,
                unit: d.unit,
                bare: None, structures: None,
            },
            d.reference,
        )
        .unwrap();
        assert_eq!(
            grid.heights.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
            d.heights.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(grid.labels, d.labels);
    }
    for c in f.cases {
        let grid = HeightGrid {
            n: c.n,
            step: c.step,
            heights: c.heights,
            labels: c.labels,
        };
        HEAP.with(|h| h.set(Some((0, 0, 0, 0))));
        let s =
            SourceSampler::new(&grid, &c.terraces, &c.lines, c.corner, c.r#ref, c.unit).unwrap();
        let (_, peak, _, _) = HEAP.with(|h| h.replace(None).unwrap());
        assert!(peak <= 128 * 1024 * 1024);
        for (i, q) in c.queries.into_iter().enumerate() {
            HEAP.with(|h| h.set(Some((0, 0, 0, 0))));
            let a = s.sample(q.x, q.y, q.side).unwrap();
            assert_eq!(HEAP.with(|h| h.replace(None).unwrap()), (0, 0, 0, 0));
            let b = scalar(&q.value);
            assert!(
                a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits(),
                "{} {i} ({},{}) {:?}: {a:?}!={b:?}",
                c.name,
                q.x,
                q.y,
                q.side
            );
        }
    }
}
#[test]
fn terrain_preparation_refuses_capacity_and_releases_partial_indices() {
    let grid = HeightGrid {
        n: 3,
        step: 4.,
        heights: vec![0.; 9],
        labels: Some(vec![0; 9]),
    };
    let good = [StepLine {
        l: 0,
        r: 1,
        pts: vec![
            (0., 0., Some(190.), Some(180.)),
            (4., 4., Some(190.), Some(180.)),
        ],
    }];
    let bad = [
        StepLine {
            l: 0,
            r: 1,
            pts: good[0].pts.clone(),
        },
        StepLine {
            l: 0,
            r: 1,
            pts: vec![(f64::NAN, 0., None, None), (0., 0., None, None)],
        },
    ];
    let mut huge = HeightGrid {
        n: 3,
        step: 4.,
        heights: vec![0.; 9],
        labels: None,
    };
    huge.heights.reserve(17 * 1024 * 1024);
    for (grid, lines, expected) in [
        (&grid, good.as_slice(), true),
        (&grid, bad.as_slice(), false),
        (&huge, &[][..], false),
    ] {
        HEAP.with(|h| h.set(Some((0, 0, 0, 0))));
        let r = SourceSampler::new(grid, &[], lines, [0., 0.], 180., 0.1);
        assert_eq!(r.is_ok(), expected);
        drop(r);
        let (live, peak, a, d) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
        assert_eq!(a, d);
        assert!(peak <= 128 * 1024 * 1024);
    }
    let s = SourceSampler::new(&grid, &[], &good, [0., 0.], 180., 0.1).unwrap();
    assert!(s.sample(f64::NAN, 0., None).is_err());
    assert!(s.sample(1e6 + 1., 0., None).is_err());
}
