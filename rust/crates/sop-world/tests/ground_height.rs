use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    HeightGrid,
    ground_height::{Owned, OwnedInput, PrepareError, Prepared, QueryError, Ready, Stage},
    road_height::Side,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::Arc,
};
thread_local! {static HEAP:Cell<Option<(usize,usize)>>=const{Cell::new(None)};}
thread_local! {static BYTES:Cell<Option<(isize,usize)>>=const{Cell::new(None)};}
struct Allocator;
fn bytes(delta: isize) {
    let _ = BYTES.try_with(|h| {
        if let Some((live, peak)) = h.get() {
            let live = live + delta;
            h.set(Some((live, peak.max(live.max(0) as usize))));
        }
    });
}
fn count(a: bool) {
    let _ = HEAP.try_with(|h| {
        if let Some((alloc, free)) = h.get() {
            h.set(Some((alloc + usize::from(a), free + usize::from(!a))))
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count(true);
        bytes(l.size() as isize);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count(false);
        bytes(-(l.size() as isize));
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count(true);
        count(false);
        bytes(n as isize - l.size() as isize);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Data {
    #[serde(rename = "box")]
    box_: [f64; 4],
    n: usize,
    step: f64,
    hm: Vec<Value>,
    labels: Option<Vec<u8>>,
    #[serde(default)]
    terraces: Vec<sop_world::terrain::Terrace>,
    #[serde(default, rename = "stepLines")]
    step_lines: Vec<sop_world::terrain::StepLine>,
    unit: Option<f64>,
    r#ref: Option<f64>,
    #[serde(default)]
    ramps: Vec<sop_world::levels::Ramp>,
    #[serde(rename = "roadProfile")]
    profile: Option<sop_world::road_height::Profile>,
    #[serde(rename = "roadSurfaces")]
    surfaces: Option<Vec<sop_world::road_surfaces::Patch>>,
    #[serde(default)]
    magistrala: Vec<sop_world::levels::Grade>,
    #[serde(rename = "roadLevel")]
    road_level: Option<i32>,
    #[serde(default)]
    underpass_ways: Vec<sop_core::network::RawStreetEdge>,
    tin_file: Option<sop_world::tin::File>,
    kerbs: Option<sop_world::kerb_height::Input>,
}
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
    data: Option<Data>,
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
fn with_ready<T>(d: Data, f: impl FnOnce(Ready<'_>) -> T) -> T {
    let reference = d.r#ref.unwrap_or(0.);
    let grid = HeightGrid {
        n: d.n,
        step: d.step,
        heights: d.hm.iter().map(scalar).collect(),
        labels: d.labels,
    };
    let terrain = sop_world::terrain::SourceSampler::new(
        &grid,
        &d.terraces,
        &d.step_lines,
        [d.box_[0], d.box_[1]],
        reference,
        d.unit.unwrap_or(0.1),
    )
    .unwrap();
    let tin = d.tin_file.map(|t| {
        sop_world::tin::SourceSampler::new(
            Arc::new(t.build().unwrap()),
            reference,
            Default::default(),
        )
        .unwrap()
    });
    let ramps = sop_world::levels::SourceRamps::new(&d.ramps, reference).unwrap();
    let grades =
        sop_world::levels::SourceGrades::new(&d.magistrala, d.road_level.unwrap_or(0), reference)
            .unwrap();
    let profile = d
        .profile
        .map(|p| sop_world::road_height::Prepared::new(p, reference).unwrap());
    let surfaces = d
        .surfaces
        .as_deref()
        .map(|p| sop_world::road_surfaces::Prepared::new(p, reference).unwrap());
    let bridge = sop_world::bridge_walk::compile(&d.underpass_ways, Default::default()).unwrap();
    let kerbs = d
        .kerbs
        .map(|k| sop_world::kerb_height::Raster::new(k, Default::default()).unwrap());
    f(Ready {
        box_: d.box_,
        reference,
        terrain: &terrain,
        tin: tin.as_ref(),
        ramps: &ramps,
        profile: profile.as_ref(),
        surfaces: surfaces.as_ref(),
        grades: &grades,
        bridge: bridge.as_ref(),
        kerbs: kerbs.as_ref(),
    })
}
fn own(d: Data) -> OwnedInput {
    let reference = d.r#ref.unwrap_or(0.);
    let grid = HeightGrid {
        n: d.n,
        step: d.step,
        heights: d.hm.iter().map(scalar).collect(),
        labels: d.labels,
    };
    OwnedInput {
        box_: d.box_,
        reference,
        terrain: sop_world::terrain::SourceSampler::new_owned(
            grid,
            d.terraces,
            &d.step_lines,
            [d.box_[0], d.box_[1]],
            reference,
            d.unit.unwrap_or(0.1),
        )
        .unwrap(),
        tin: d.tin_file.map(|t| {
            sop_world::tin::SourceSampler::new(
                Arc::new(t.build().unwrap()),
                reference,
                Default::default(),
            )
            .unwrap()
        }),
        ramps: sop_world::levels::SourceRamps::new_owned(d.ramps, reference).unwrap(),
        profile: d
            .profile
            .map(|p| sop_world::road_height::Prepared::new(p, reference).unwrap()),
        surfaces: d
            .surfaces
            .map(|p| sop_world::road_surfaces::Prepared::new_owned(p, reference).unwrap()),
        grades: sop_world::levels::SourceGrades::new_owned(
            d.magistrala,
            d.road_level.unwrap_or(0),
            reference,
        )
        .unwrap(),
        bridge: sop_world::bridge_walk::compile(&d.underpass_ways, Default::default()).unwrap(),
        kerbs: d
            .kerbs
            .map(|k| sop_world::kerb_height::Raster::new(k, Default::default()).unwrap()),
    }
}
fn load() -> Fixture {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/ground-height.json.gz"
        ))
        .unwrap(),
    )
    .unwrap()
}
fn check(p: &Prepared<'_>, name: &str, queries: Vec<Query>) {
    for (i, q) in queries.into_iter().enumerate() {
        HEAP.with(|h| h.set(Some((0, 0))));
        let a = p.sample(q.x, q.y, q.side).unwrap();
        assert_eq!(HEAP.with(|h| h.replace(None).unwrap()), (0, 0));
        let b = scalar(&q.value);
        assert!(
            a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits(),
            "{name} {i} {:?} {a:?}!={b:?}",
            q.side
        );
    }
}
#[test]
fn actual_complete_worker_stack_all_optional_combinations_match_every_bit() {
    for c in load().cases {
        if let Some(d) = c.data {
            with_ready(d, |ready| {
                HEAP.with(|h| h.set(Some((0, 0))));
                let p = Prepared::new(ready).unwrap();
                assert_eq!(HEAP.with(|h| h.replace(None).unwrap()), (0, 0));
                check(&p, &c.name, c.queries);
            });
        } else {
            check(&Prepared::certified_source_no_ground(), &c.name, c.queries);
        }
    }
}
#[test]
fn mixed_references_bounds_and_invalid_queries_never_become_flat_ready_ground() {
    let c = load()
        .cases
        .into_iter()
        .find(|c| c.name == "complete:127")
        .unwrap();
    with_ready(c.data.unwrap(), |ready| {
        assert!(matches!(
            Prepared::new(Ready {
                reference: ready.reference + 1.,
                ..ready
            }),
            Err(PrepareError::Reference)
        ));
        let mut box_ = ready.box_;
        box_[0] += 0.01;
        assert!(matches!(
            Prepared::new(Ready { box_, ..ready }),
            Err(PrepareError::Bounds)
        ));
        let mut box_ = ready.box_;
        box_[2] += 0.01;
        assert!(matches!(
            Prepared::new(Ready { box_, ..ready }),
            Err(PrepareError::Bounds)
        ));
        let p = Prepared::new(ready).unwrap();
        assert_eq!(p.sample(f64::NAN, 0., None), Err(QueryError(Stage::Input)));
        assert_eq!(p.sample(1e6 + 1., 0., None), Err(QueryError(Stage::Input)));
    });
}
#[test]
fn owned_complete_stack_moves_without_copying_and_matches_the_same_source_queries() {
    let raw = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/ground-height.json.gz"
    ))
    .unwrap();
    BYTES.with(|h| h.set(Some((0, 0))));
    {
        let fixture: Fixture = serde_json::from_slice(&raw).unwrap();
        for c in fixture.cases {
            let Some(d) = c.data else { continue };
            let input = own(d);
            HEAP.with(|h| h.set(Some((0, 0))));
            let owner = Owned::new(input, Owned::MAX_RETAINED_BYTES).unwrap();
            assert_eq!(HEAP.with(|h| h.replace(None).unwrap()), (0, 0));
            assert!(owner.retained_bytes() <= Owned::MAX_RETAINED_BYTES);
            for q in c.queries {
                HEAP.with(|h| h.set(Some((0, 0))));
                let actual = owner.sample(q.x, q.y, q.side).unwrap();
                assert_eq!(HEAP.with(|h| h.replace(None).unwrap()), (0, 0));
                let expected = scalar(&q.value);
                assert!(
                    actual.is_nan() && expected.is_nan() || actual.to_bits() == expected.to_bits(),
                    "{}",
                    c.name
                );
            }
        }
    }
    let (live, peak) = BYTES.with(|h| h.replace(None).unwrap());
    assert_eq!(
        live, 0,
        "every parsed/prepared owned allocation is released"
    );
    assert!(peak < 128 * 1024 * 1024);
    eprintln!("complete fixture parse/preparation owned peak: {peak} bytes");
}
#[test]
fn owner_survives_worker_move_and_arc_retirement_and_refuses_partial_admission() {
    let load_input = || {
        own(load()
            .cases
            .into_iter()
            .find(|c| c.name == "complete:127")
            .unwrap()
            .data
            .unwrap())
    };
    let owner = Arc::new(Owned::new(load_input(), Owned::MAX_RETAINED_BYTES).unwrap());
    let bytes = owner.retained_bytes();
    let weak = Arc::downgrade(&owner);
    let held = owner.clone();
    let expected = owner.sample(2., 2., None).unwrap().to_bits();
    drop(owner);
    std::thread::spawn(move || {
        assert_eq!(held.sample(2., 2., None).unwrap().to_bits(), expected);
    })
    .join()
    .unwrap();
    assert!(weak.upgrade().is_none());
    assert!(Owned::new(load_input(), bytes).is_ok());
    assert!(matches!(
        Owned::new(load_input(), bytes - 1),
        Err(PrepareError::Limit)
    ));
    assert!(matches!(
        Owned::new(load_input(), Owned::MAX_RETAINED_BYTES + 1),
        Err(PrepareError::Limit)
    ));
    let mut input = load_input();
    input.reference += 1.;
    assert!(matches!(
        Owned::new(input, Owned::MAX_RETAINED_BYTES),
        Err(PrepareError::Reference)
    ));
    let mut input = load_input();
    input.box_[3] += 1.;
    assert!(matches!(
        Owned::new(input, Owned::MAX_RETAINED_BYTES),
        Err(PrepareError::Bounds)
    ));
    let mut input = load_input();
    input.ramps = sop_world::levels::SourceRamps::new(&[], input.reference).unwrap();
    assert!(matches!(
        Owned::new(input, Owned::MAX_RETAINED_BYTES),
        Err(PrepareError::Ownership)
    ));
    for failure in 0..4 {
        BYTES.with(|h| h.set(Some((0, 0))));
        let mut input = load_input();
        let byte_limit = match failure {
            0 => bytes - 1,
            1 => {
                input.reference += 1.;
                Owned::MAX_RETAINED_BYTES
            }
            2 => {
                input.box_[2] += 1.;
                Owned::MAX_RETAINED_BYTES
            }
            _ => {
                input.grades =
                    sop_world::levels::SourceGrades::new(&[], 0, input.reference).unwrap();
                Owned::MAX_RETAINED_BYTES
            }
        };
        assert!(Owned::new(input, byte_limit).is_err());
        let (live, _) = BYTES.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0, "failure {failure} releases all owned staging");
    }
}
