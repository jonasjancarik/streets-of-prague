use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::{
    driving::Car,
    network::{GraphBudget, GraphLimits},
    tree_escape::{Body, Error, Shape, TreeEscape, Trunk},
    two_wheel,
    vehicle::{self, BodyStyle, FourWheelClass},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    io::Read,
};
thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static ALLOCS:Cell<usize>=const{Cell::new(0)};static MAX_ERROR:Cell<f64>=const{Cell::new(0.)};}
struct Allocator;
fn count() {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
    }
}
unsafe impl GlobalAlloc for Allocator {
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
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Golden {
    objects: Vec<Shape>,
    samples: Vec<Sample>,
    distances: Vec<Distance>,
    traces: Vec<Trace>,
    car_traces: Vec<CarTrace>,
    ownership: Vec<Ownership>,
}
#[derive(Deserialize)]
struct Sample {
    kind: String,
    style: BodyStyle,
    variant: Option<String>,
    half: [f64; 2],
}
#[derive(Deserialize)]
struct Distance {
    sample: usize,
    body: Body,
    x: f64,
    y: f64,
    distance: f64,
}
#[derive(Deserialize)]
struct Trace {
    name: String,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    begin: Body,
    direction: i8,
    after_begin: Value,
    hits: Vec<Hit>,
    end: Body,
    dt: f64,
    state: Value,
}
#[derive(Deserialize)]
struct Hit {
    trunk: Option<usize>,
    state: Value,
}
#[derive(Deserialize)]
struct CarTrace {
    kind: String,
    frames: Vec<CarFrame>,
}
#[derive(Deserialize)]
struct CarFrame {
    events: Vec<Event>,
    has_escape: bool,
    state: Option<Value>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Event {
    Begin {
        body: Body,
        direction: i8,
        state: Value,
    },
    Hit {
        trunk: Option<usize>,
        state: Value,
    },
    End {
        body: Body,
        dt: f64,
        state: Value,
    },
}
#[derive(Deserialize)]
struct Ownership {
    name: String,
    owners: Vec<(usize, usize)>,
    raw: Vec<(usize, u8)>,
}
fn data() -> Golden {
    const CAP: usize = 16 * 1024 * 1024;
    let mut b = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/tree-escape.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut b)
    .unwrap();
    assert!(b.len() <= CAP);
    serde_json::from_slice(&b).unwrap()
}
fn close(a: f64, b: f64) {
    MAX_ERROR.with(|m| m.set(m.get().max((a - b).abs())));
    assert!((a - b).abs() < 1e-7, "{a}!={b}");
}
fn same(a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => close(a.as_f64().unwrap(), b.as_f64().unwrap()),
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len());
            for (k, a) in a {
                same(a, &b[k]);
            }
        }
        _ => assert_eq!(a, b),
    }
}
fn snapshot(t: &TreeEscape, objects: &[Trunk]) -> Value {
    let s = t.snapshot();
    let id = |t: Option<&Trunk>| t.map(|t| objects.iter().position(|v| v.same(t)).unwrap());
    json!({"ignored":id(s.ignored),"direction":s.direction,"tree":id(s.tree),"touched":id(s.touched),"time":s.time,"gap":s.gap,"x":s.x,"y":s.y,"seeking":s.seeking})
}
fn car(sample: &Sample) -> Car {
    match sample.kind.as_str() {
        "bike" => Car::from_two_wheel(two_wheel::Kind::Bike, 0., 0., 0.).unwrap(),
        "moto" => Car::from_two_wheel(two_wheel::Kind::Moto, 0., 0., 0.).unwrap(),
        kind => {
            let kind: FourWheelClass = serde_json::from_value(json!(kind)).unwrap();
            Car::from_profile(
                vehicle::profile_with_style(kind, sample.style, sample.variant.as_deref()).unwrap(),
                0.,
                0.,
                0.,
            )
            .unwrap()
        }
    }
}
#[test]
fn actual_source_sample_geometry_tree_state_and_car_hook_event_replay() {
    let g = data();
    assert_eq!(g.samples.len(), 89);
    assert_eq!(g.objects.len(), 22);
    let budget = GraphBudget::new(GraphLimits::default());
    let objects = g
        .objects
        .into_iter()
        .map(|s| Trunk::new(s, &budget).unwrap())
        .collect::<Vec<_>>();
    for sample in &g.samples {
        let body = Body::from_car(&car(sample), None).unwrap();
        close(body.half_length, sample.half[0]);
        close(body.half_width, sample.half[1]);
    }
    assert_eq!(g.distances.len(), 2136);
    for d in g.distances {
        let mut car = car(&g.samples[d.sample]);
        car.x = d.body.x;
        car.y = d.body.y;
        car.h = d.body.h;
        let body = Body::from_car(&car, d.body.level).unwrap();
        close(body.distance_to(d.x, d.y).unwrap(), d.distance);
    }
    assert_eq!(g.traces.len(), 32);
    let mut steps = 0;
    for trace in g.traces {
        let mut state = TreeEscape::default();
        for s in trace.steps {
            steps += 1;
            state
                .begin(s.begin, s.direction)
                .unwrap_or_else(|e| panic!("{}:{e:?}", trace.name));
            same(&snapshot(&state, &objects), &s.after_begin);
            for h in s.hits {
                state.hit(h.trunk.map(|i| &objects[i]));
                same(&snapshot(&state, &objects), &h.state);
            }
            state.end(s.end, s.dt).unwrap();
            same(&snapshot(&state, &objects), &s.state);
        }
    }
    assert_eq!(steps, 1852);
    assert_eq!(g.car_traces.len(), 18);
    let (mut frames, mut events, mut physical_frames) = (0, 0, 0);
    for trace in g.car_traces {
        let mut state = None;
        for frame in trace.frames {
            frames += 1;
            if trace.kind == "hatch" {
                assert!(frame.events.is_empty());
                assert!(!frame.has_escape);
                physical_frames += 1;
            }
            for e in frame.events {
                events += 1;
                let tree = state.get_or_insert_with(TreeEscape::default);
                let expected = match e {
                    Event::Begin {
                        body,
                        direction,
                        state,
                    } => {
                        tree.begin(body, direction).unwrap();
                        state
                    }
                    Event::Hit { trunk, state } => {
                        tree.hit(trunk.map(|i| &objects[i]));
                        state
                    }
                    Event::End { body, dt, state } => {
                        tree.end(body, dt).unwrap();
                        state
                    }
                };
                same(&snapshot(tree, &objects), &expected);
            }
            assert_eq!(state.is_some(), frame.has_escape);
            if let (Some(t), Some(expected)) = (&state, frame.state) {
                same(&snapshot(t, &objects), &expected);
            }
        }
    }
    assert_eq!((frames, events, physical_frames), (5040, 6732, 1680));
    MAX_ERROR.with(|m|eprintln!("Source TreeEscape: {steps} direct steps/{events} real Car hooks, maximum numeric error {:e}",m.get()));
}
fn body() -> Body {
    Body {
        x: 0.,
        y: 0.,
        h: 0.,
        half_length: 1.95,
        half_width: 0.875,
        level: Some(0),
    }
}
fn ignore(tree: &mut TreeEscape, trunk: &Trunk) {
    tree.begin(body(), 1).unwrap();
    tree.hit(Some(trunk));
    tree.end(body(), 0.).unwrap();
    tree.begin(body(), 1).unwrap();
    tree.hit(Some(trunk));
    tree.end(body(), 1.).unwrap();
    assert!(tree.ignored().unwrap().same(trunk));
}
#[test]
fn source_object_aliasing_overlap_filter_and_retired_memory_remain_exact_until_final_drop() {
    let g = data();
    let budget = GraphBudget::new(GraphLimits::default());
    let objects = g
        .objects
        .iter()
        .map(|s| Trunk::new(*s, &budget).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(objects[0].shape(), objects[1].shape());
    assert!(!objects[0].same(&objects[1]));
    let alias = objects[0].clone();
    assert!(alias.same(&objects[0]));
    let mut tree = TreeEscape::default();
    ignore(&mut tree, &objects[0]);
    assert!(tree.ignores(Some(&alias)));
    assert!(!tree.ignores(Some(&objects[1])));
    assert!(!tree.ignores(None));
    for record in &g.ownership {
        if record.name == "overlap-deletes-owner" {
            assert!(record.owners.is_empty());
            assert!(!record.raw.is_empty());
        }
        if record.name == "single" {
            assert!(record.owners.len() > 1);
            assert!(
                record
                    .owners
                    .iter()
                    .all(|(_, id)| tree.ignores(Some(&objects[*id])))
            );
        }
        if record.name == "same-shape-new-build" {
            assert!(
                record
                    .owners
                    .iter()
                    .all(|(_, id)| !tree.ignores(Some(&objects[*id])))
            );
        }
    }
    let bounded = GraphBudget::new(GraphLimits {
        points: 1,
        bytes: Trunk::retained_bytes(),
        ..Default::default()
    });
    let shape = objects[0].shape();
    let trunk = Trunk::new(shape, &bounded).unwrap();
    let alias = trunk.clone();
    let mut state = TreeEscape::default();
    ignore(&mut state, &trunk);
    drop(trunk);
    drop(alias);
    assert_eq!(bounded.usage().points, 1);
    assert_eq!(bounded.usage().bytes, Trunk::retained_bytes());
    assert!(matches!(Trunk::new(shape, &bounded), Err(Error::Limit)));
    assert_eq!(bounded.usage().points, 1);
    let old = snapshot(&state, &[state.ignored().unwrap().clone()]);
    assert_eq!(
        state.begin(
            Body {
                half_width: 0.,
                ..body()
            },
            1
        ),
        Err(Error::Invalid)
    );
    same(&snapshot(&state, &[state.ignored().unwrap().clone()]), &old);
    state
        .begin(
            Body {
                level: Some(-1),
                ..body()
            },
            1,
        )
        .unwrap();
    assert_eq!((bounded.usage().points, bounded.usage().bytes), (0, 0));
    let usage = bounded.usage();
    assert!(matches!(
        Trunk::new(
            Shape {
                radius: f64::NAN,
                ..shape
            },
            &bounded
        ),
        Err(Error::Invalid)
    ));
    assert_eq!(
        (bounded.usage().points, bounded.usage().bytes),
        (usage.points, usage.bytes)
    );
}
#[test]
fn prepared_begin_hit_end_and_identity_filter_allocate_nothing_per_step() {
    let budget = GraphBudget::new(GraphLimits::default());
    let trunk = Trunk::new(
        Shape {
            x: 2.25,
            y: 1.25,
            radius: 0.95,
        },
        &budget,
    )
    .unwrap();
    let mut tree = TreeEscape::default();
    ALLOCS.with(|n| n.set(0));
    TRACK.with(|t| t.set(true));
    for i in 0..10000 {
        let b = Body {
            level: Some(if i % 120 == 119 { 1 } else { 0 }),
            ..body()
        };
        tree.begin(b, 1).unwrap();
        if tree.seeking() {
            tree.hit(Some(&trunk));
        }
        tree.end(b, 1. / 60.).unwrap();
        std::hint::black_box(tree.ignores(Some(&trunk)));
    }
    TRACK.with(|t| t.set(false));
    assert_eq!(ALLOCS.with(Cell::get), 0);
    assert_eq!(budget.usage().points, 1);
}
