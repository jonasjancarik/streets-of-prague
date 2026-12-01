use serde_json::Value;
use sop_core::{network::*, routing::*, signals::*};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    io::Read,
    sync::Arc,
};
thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static ALLOCS:Cell<usize>=const{Cell::new(0)};}
struct Alloc;
fn allocated() {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
    }
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocated();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocated();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocated();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
fn fixture() -> Value {
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../tests/fixtures/signals.json.gz")[..])
        .take(128 * 1024 + 1)
        .read_to_end(&mut raw)
        .unwrap();
    assert!(raw.len() <= 128 * 1024);
    serde_json::from_slice(&raw).unwrap()
}
fn definitions(f: &Value) -> Definitions {
    let data: Value = serde_json::from_str(f["raw_json"].as_str().unwrap()).unwrap();
    Definitions {
        junctions: data["junctions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|j| Junction {
                green: [j[0].as_f64().unwrap(), j[1].as_f64().unwrap()],
                offset: j[2].as_f64().unwrap(),
            })
            .collect(),
        cars: data["edges"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(edge, row)| CarSignal {
                edge: edge.clone(),
                stop: row[0].as_f64().unwrap(),
                junction: row[1].as_u64().unwrap() as usize,
                phase: row[2].as_u64().unwrap() as u8,
                poles: row.as_array().unwrap()[3..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                    .collect(),
            })
            .collect(),
        walks: data["walk"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(edge, row)| WalkSignal {
                edge: edge.clone(),
                heads: row
                    .as_array()
                    .unwrap()
                    .as_chunks::<5>()
                    .0
                    .iter()
                    .map(|p| WalkHead {
                        junction: p[0].as_u64().unwrap() as usize,
                        phase: p[1].as_u64().unwrap() as u8,
                        point: [p[2].as_f64().unwrap(), p[3].as_f64().unwrap()],
                        heading: p[4].as_f64().unwrap() * std::f64::consts::PI / 180.
                            + std::f64::consts::PI,
                    })
                    .collect(),
            })
            .collect(),
    }
}
fn graph(f: &Value) -> (DriveGraph, DriveBatch) {
    let mut g = DriveGraph::default();
    let b = g
        .add_batch(serde_json::from_value(f["roads"].clone()).unwrap())
        .unwrap();
    (g, b)
}
fn route(g: &DriveGraph, f: &Value, s: f64) -> (Route, usize) {
    let mut draws = 0;
    let mut rng = || {
        draws += 1;
        0.5
    };
    let r = Route::new(
        g,
        Arc::clone(g.get(f["first_edge"].as_str().unwrap()).unwrap()),
        s,
        &mut RouteChoice {
            random: &mut rng,
            pick: None,
        },
        RouteOptions::default(),
        SearchLimits::default(),
    )
    .unwrap();
    (r, draws)
}
#[test]
fn actual_typescript_timing_and_first_mapped_junction_queries_match() {
    let f = fixture();
    let (g, _batch) = graph(&f);
    let c = Catalogue::prepare(g.budget(), definitions(&f), Limits::default()).unwrap();
    assert_eq!(
        (
            c.counts().junctions,
            c.counts().car_edges,
            c.counts().walk_heads
        ),
        (6, 13, 25)
    );
    for row in f["phases"].as_array().unwrap() {
        assert_eq!(
            c.light(
                row["junction"].as_u64().unwrap() as usize,
                row["phase"].as_u64().unwrap() as u8,
                row["time"].as_f64().unwrap()
            )
            .unwrap()
            .code(),
            row["light"].as_u64().unwrap() as u8,
            "{row}"
        );
    }
    let mut held_without_stop = 0;
    let mut finite = 0;
    for row in f["queries"].as_array().unwrap() {
        let (r, draws) = route(&g, &f, row["station"].as_f64().unwrap());
        assert_eq!(draws, row["route_draws"].as_u64().unwrap() as usize);
        let before = (r.station(), r.legs().len());
        let result = c
            .ahead(
                &g,
                &r,
                row["front"].as_f64().unwrap(),
                row["speed"].as_f64().unwrap(),
                row["time"].as_f64().unwrap(),
                row["reckless"].as_bool().unwrap(),
            )
            .unwrap();
        let expected = row["distance"].as_f64().unwrap_or(f64::INFINITY);
        assert!(
            result.distance == expected || (result.distance - expected).abs() < 1e-8,
            "{row}: {} != {expected}",
            result.distance
        );
        assert_eq!(result.held, row["held"].as_bool().unwrap(), "{row}");
        assert_eq!(
            (r.station(), r.legs().len()),
            before,
            "signal query mutated route"
        );
        held_without_stop += usize::from(result.held && !result.distance.is_finite());
        finite += usize::from(result.distance.is_finite());
    }
    assert!(
        finite > 0 && held_without_stop > 0,
        "held and stop-distance are independent source outcomes"
    );
}
#[test]
fn repeated_queries_allocate_nothing_and_own_no_clock_or_rng() {
    let f = fixture();
    let (g, _batch) = graph(&f);
    let c = Catalogue::prepare(g.budget(), definitions(&f), Limits::default()).unwrap();
    let (r, _) = route(&g, &f, 0.);
    let before = (c.retained_bytes(), g.budget().usage().bytes);
    ALLOCS.set(0);
    TRACK.set(true);
    for i in 0..4096 {
        let result = c
            .ahead(&g, &r, 1.95, 5., 43200. + i as f64 / 60., false)
            .unwrap();
        assert!(!result.distance.is_nan());
    }
    TRACK.set(false);
    assert_eq!(ALLOCS.get(), 0);
    assert_eq!((c.retained_bytes(), g.budget().usage().bytes), before);
}
#[test]
fn invalid_table_foreign_graph_input_and_budget_fail_without_retained_mutation() {
    let f = fixture();
    let (g, _batch) = graph(&f);
    let budget = g.budget();
    let initial = budget.usage();
    for mode in 0..6 {
        let mut d = definitions(&f);
        match mode {
            0 => d.junctions[0].green[0] = 0.,
            1 => d.cars[0].phase = 2,
            2 => d.cars[0].junction = 99,
            3 => d.cars[0].poles.push([f64::NAN, 0.]),
            4 => d.cars[0].edge = d.cars[1].edge.clone(),
            _ => d.walks[0].heads[0].heading = f64::INFINITY,
        }
        assert!(Catalogue::prepare(budget, d, Limits::default()).is_err());
        assert_eq!(budget.usage().bytes, initial.bytes);
    }
    assert!(
        Catalogue::prepare(
            budget,
            definitions(&f),
            Limits {
                bytes: 1,
                ..Default::default()
            }
        )
        .is_err()
    );
    let c = Catalogue::prepare(budget, definitions(&f), Limits::default()).unwrap();
    let (r, _) = route(&g, &f, 0.);
    let (foreign, _b) = graph(&f);
    assert!(c.ahead(&foreign, &r, 1., 2., 43200., false).is_err());
    for (front, speed, time) in [(-1., 2., 0.), (1., f64::NAN, 0.), (1., 2., f64::INFINITY)] {
        assert!(c.ahead(&g, &r, front, speed, time, false).is_err());
    }
    assert!(c.light(0, 0, f64::NAN).is_err());
    assert!(c.light(0, 2, 0.).is_err());
    assert!(c.light(99, 0, 0.).is_err());
    assert!(c.signal("genuinely-unsignalled-edge").is_none());
    drop(r);
    drop(c);
    assert_eq!(budget.usage().bytes, initial.bytes);
    let empty = Catalogue::prepare(budget, Definitions::default(), Limits::default()).unwrap();
    let (r, _) = route(&g, &f, 0.);
    let clear = empty.ahead(&g, &r, 1., 2., 43200., false).unwrap();
    assert_eq!(clear.distance, f64::INFINITY);
    assert!(!clear.held);
}
