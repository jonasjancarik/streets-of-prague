use super::*;
use crate::{
    network::{GraphBudget, GraphLimits},
    tree_escape::{Body, Shape, TreeEscape},
    vehicle::{self, FourWheelClass},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::RefCell,
    collections::VecDeque,
    io::Read,
};

thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static ALLOCS:Cell<usize>=const{Cell::new(0)};}
struct Allocator;
fn allocation() {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
    }
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocation();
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
    ownership: Vec<Ownership>,
    primary: usize,
    other: usize,
    runs: Vec<Run>,
}
#[derive(Clone, Deserialize)]
struct Ownership {
    raw: Vec<(usize, u8)>,
    owners: Vec<(usize, usize)>,
}
#[derive(Clone, Deserialize)]
struct Definition {
    kind: FourWheelClass,
    h: f64,
    method: String,
    role: String,
    level: Option<i32>,
    raster: usize,
    escape: String,
    #[serde(default)]
    absent: bool,
    #[serde(default)]
    raw_clear: bool,
    #[serde(default)]
    touch: bool,
    rim: Option<String>,
}
#[derive(Deserialize)]
struct Run {
    definition: Definition,
    initial: Value,
    queries: Vec<Query>,
    impact: f64,
    body: [f64; 7],
    escape: Value,
    damage: Value,
}
#[derive(Deserialize)]
struct Query {
    kind: String,
    x: f64,
    y: f64,
    value: Value,
    touched: Option<usize>,
}
thread_local! { static MAX_ERROR:Cell<f64>=const{Cell::new(0.)}; }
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
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                same(a, b);
            }
        }
        _ => assert_eq!(a, b),
    }
}
fn snapshot(car: &Car, objects: &[Trunk]) -> Value {
    let id = |t: Option<&Trunk>| t.map(|t| objects.iter().position(|v| v.same(t)).unwrap());
    car.tree_escape.as_ref().map_or(Value::Null,|t|{
        let s=t.snapshot();json!({"ignored":id(s.ignored),"direction":s.direction,"tree":id(s.tree),"touched":id(s.touched),"time":s.time,"gap":s.gap,"x":s.x,"y":s.y,"seeking":s.seeking})
    })
}
fn load() -> Golden {
    const CAP: usize = 16 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/trunk-motion.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= CAP);
    serde_json::from_slice(&bytes).unwrap()
}
struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct World {
    definition: Definition,
    raw: [u8; 1600],
    owners: Vec<(usize, usize)>,
    objects: Vec<Trunk>,
    queries: RefCell<VecDeque<Query>>,
    verify: bool,
    preflight: bool,
    fail_trunk: bool,
    probes: Cell<usize>,
}
impl World {
    fn new(g: &Golden, run: &Run) -> Self {
        let budget = GraphBudget::new(GraphLimits::default());
        let objects = g
            .objects
            .iter()
            .map(|s| Trunk::new(*s, &budget).unwrap())
            .collect();
        let source = &g.ownership[run.definition.raster];
        let mut raw = [0; 1600];
        if !run.definition.raw_clear {
            for (i, v) in &source.raw {
                raw[*i] = *v;
            }
        }
        Self {
            definition: run.definition.clone(),
            raw,
            owners: source.owners.clone(),
            objects,
            queries: RefCell::new(VecDeque::new()),
            verify: false,
            preflight: true,
            fail_trunk: false,
            probes: Cell::new(0),
        }
    }
    fn record(&self, car: &Car, kind: &str, x: f64, y: f64, value: Value) {
        self.probes.set(self.probes.get() + 1);
        if !self.verify {
            return;
        }
        let q = self
            .queries
            .borrow_mut()
            .pop_front()
            .expect("unexpected native query");
        assert_eq!(kind, q.kind);
        close(x, q.x);
        close(y, q.y);
        same(&value, &q.value);
        let touched = car
            .tree_escape
            .as_ref()
            .and_then(|t| t.snapshot().touched)
            .map(|t| self.objects.iter().position(|v| v.same(t)).unwrap());
        assert_eq!(touched, q.touched, "hit must precede gradient probes only");
    }
    fn index(x: f64, y: f64) -> Option<usize> {
        let i = ((x + 10.) * 2.).floor();
        let j = ((20. - (y + 10.)) * 2.).floor();
        ((0.0..40.).contains(&i) && (0.0..40.).contains(&j)).then_some((j * 40. + i) as usize)
    }
}
impl Ground for World {
    fn height(&self, _: f64, _: f64) -> f64 {
        panic!("no legacy height");
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        panic!("no legacy solid")
    }
}
impl MotionWorld for World {
    fn prepare(&mut self, _: &Car, _: f64) -> Result<(), MotionError> {
        panic!("no legacy prepare")
    }
    fn has_height(&self) -> bool {
        false
    }
    fn at(&self, _: &Car, _: f64, _: f64) -> u8 {
        panic!("raw live input required")
    }
    fn furniture(&mut self, _: &mut Car) {} // Actual source registry certified empty.
    fn glass(&mut self, _: &mut Car) {}
    fn posts(&mut self, _: &mut Car) -> f64 {
        0.
    }
    fn fences(&mut self, _: &mut Car) -> (f64, ImpactKind) {
        (0., ImpactKind::Fence)
    }
    fn tree_begin(&mut self, _: &mut Car, _: f64) {
        panic!("Physical early return")
    }
    fn tree_end(&mut self, _: &mut Car, _: f64) {
        panic!("Physical early return")
    }
    fn knock(&mut self, _: &mut Car, _: Contact) {}
    fn crash(&mut self, _: &Car, _: Impact) {}
}
impl LiveMotionWorld for World {
    type Height = Flat;
    fn prepare_live(&mut self, _: &Car, _: PlayerInput) -> Result<(), MotionError> {
        if self.preflight {
            Ok(())
        } else {
            Err(MotionError::Unready)
        }
    }
    fn track_live(&mut self, _: &Car, _: Option<Overboard>) -> Result<(), bridge::Error> {
        Ok(())
    }
    fn physical_height(&mut self, _: &Car) -> Result<Option<Flat>, bridge::Error> {
        panic!("move owns no solver")
    }
    fn has_rim(&self) -> bool {
        self.definition.rim.is_some()
    }
    fn has_water(&self) -> bool {
        false
    }
    fn has_trunks(&self) -> bool {
        !self.definition.absent
    }
    fn raw_at_live(&self, car: &Car, x: f64, y: f64) -> Result<u8, bridge::Error> {
        let v = Self::index(x, y).map_or(255, |i| self.raw[i]);
        self.record(car, "at", x, y, json!(v));
        Ok(v)
    }
    fn trunk_at_live(&self, car: &Car, x: f64, y: f64) -> Result<Option<&Trunk>, bridge::Error> {
        assert!(!self.definition.absent);
        if self.fail_trunk {
            return Err(bridge::Error::Unready);
        }
        let n = if self.definition.level == Some(0) {
            Self::index(x, y).and_then(|i| {
                self.owners
                    .iter()
                    .find(|(cell, _)| *cell == i)
                    .map(|(_, n)| *n)
            })
        } else {
            None
        };
        self.record(car, "trunk", x, y, json!(n));
        Ok(n.map(|n| &self.objects[n]))
    }
    fn height_live(&self, _: &Car, _: f64, _: f64) -> Result<Option<f64>, bridge::Error> {
        panic!("certified absent")
    }
    fn rim_live(&self, car: &Car, x: f64, y: f64) -> Result<Option<Rim>, bridge::Error> {
        let r = match self.definition.rim.as_deref() {
            Some("clear") => Rim::Clear,
            Some("air") => Rim::Air,
            Some(t) => Rim::Wall {
                top: if t == "high" { 4. } else { -4. },
                foot: -5.,
                nx: -1.,
                ny: 0.,
            },
            None => panic!("certified absent"),
        };
        self.record(car, "rim", x, y, serde_json::to_value(r).unwrap());
        Ok(Some(r))
    }
    fn water_live(&self, _: &Car, _: f64, _: f64) -> Result<Option<f64>, bridge::Error> {
        panic!("certified absent")
    }
    fn surface_live(&self, _: &Car) -> Result<bridge::Surface, bridge::Error> {
        Ok(bridge::Surface {
            level: self.definition.level,
            gz: Some(0.),
        })
    }
    fn restore_shore_live(&mut self, _: &Car, _: bridge::Shore) -> Result<(), bridge::Error> {
        panic!("no shore transition in source move")
    }
}
fn car(g: &Golden, run: &Run, world: &World) -> Car {
    let d = &run.definition;
    let mut car =
        Car::from_profile(vehicle::profile(d.kind, None).unwrap(), 0.61, 0.27, d.h).unwrap();
    car.vx = 4.;
    car.vy = -0.2;
    car.w = 0.3;
    if d.rim.is_some() {
        car.physical = Some(Box::new(
            crate::physical::Physics::new(&mut car, &Flat).unwrap(),
        ));
    }
    if d.escape != "none" {
        let mut t = TreeEscape::default();
        let body = Body::from_car(&car, d.level).unwrap();
        let trunk = &world.objects[if d.escape == "other" {
            g.other
        } else {
            g.primary
        }];
        t.begin(body, 1).unwrap();
        t.hit(Some(trunk));
        t.end(body, 0.).unwrap();
        if d.escape != "seeking" {
            t.begin(body, 1).unwrap();
            t.hit(Some(trunk));
            t.end(body, 1.).unwrap();
        } else {
            t.begin(body, 1).unwrap();
        }
        car.tree_escape = Some(t);
    }
    car
}
#[test]
fn actual_source_car_collision_owns_trunk_identity_hits_and_raw_rim_query_order() {
    let mut g = load();
    let runs = std::mem::take(&mut g.runs);
    assert_eq!(runs.len(), 228);
    let mut count = 0;
    for run in runs {
        let mut world = World::new(&g, &run);
        let mut car = car(&g, &run, &world);
        same(&snapshot(&car, &world.objects), &run.initial);
        world.queries = RefCell::new(run.queries.into());
        world.verify = true;
        let role = if run.definition.role == "player" {
            Role::Player
        } else {
            Role::Other
        };
        let impact = if run.definition.method == "move" {
            car.move_body_in_world(
                &mut world,
                role,
                1. / 30.,
                Default::default(),
                run.definition.touch,
            )
            .unwrap()
        } else {
            car.collide_grid(
                &mut Live {
                    world: &mut world,
                    admitted: true,
                    solver: false,
                    role,
                },
                run.definition.touch && role == Role::Player,
            )
            .unwrap()
        };
        close(impact, run.impact);
        same(
            &json!([car.x, car.y, car.h, car.vx, car.vy, car.w, car.damage]),
            &json!(run.body),
        );
        same(&snapshot(&car, &world.objects), &run.escape);
        same(
            &serde_json::to_value(car.damage_state().unwrap()).unwrap(),
            &run.damage,
        );
        assert!(
            world.queries.borrow().is_empty(),
            "missing queries for {}",
            run.definition.method
        );
        count += world.probes.get();
    }
    assert_eq!(count, 61690);
    eprintln!(
        "Source trunk movement: 228 cases/{count} ordered queries, maximum numeric error {}",
        MAX_ERROR.with(Cell::get)
    );
}

#[test]
fn missing_trunk_data_has_clean_preflight_and_nonretryable_actor_failure_boundaries() {
    let g = load();
    let run = g
        .runs
        .iter()
        .find(|r| {
            r.definition.kind == FourWheelClass::Hatch
                && r.definition.method == "move"
                && r.definition.escape == "ignored"
                && r.definition.h == 0.
                && r.definition.role == "player"
                && !r.definition.absent
                && r.definition.rim.is_none()
                && r.definition.level == Some(0)
        })
        .unwrap();
    let mut world = World::new(&g, run);
    let mut car = car(&g, run, &world);
    let body = serde_json::to_value(&car).unwrap();
    let state = snapshot(&car, &world.objects);
    world.preflight = false;
    assert_eq!(
        car.move_body_in_world(
            &mut world,
            Role::Player,
            1. / 30.,
            Default::default(),
            false
        ),
        Err(MotionError::Unready)
    );
    assert_eq!(world.probes.get(), 0);
    assert_eq!(serde_json::to_value(&car).unwrap(), body);
    same(&snapshot(&car, &world.objects), &state);
    assert!(car.bridge().unwrap().fatal().is_none());
    world.preflight = true;
    world.fail_trunk = true;
    let fatal = MotionError::Bridge(bridge::Error::Fatal(bridge::Fault::Unready));
    assert_eq!(
        car.move_body_in_world(
            &mut world,
            Role::Player,
            1. / 30.,
            Default::default(),
            false
        ),
        Err(fatal)
    );
    let probes = world.probes.get();
    assert!(probes > 0);
    // The external owner must replace/reset this actor; dropping/recreating the
    // solver or clearing transient tree state is not an implicit retry.
    car.physical = None;
    car.tree_escape = None;
    assert_eq!(
        car.move_body_in_world(
            &mut world,
            Role::Player,
            1. / 30.,
            Default::default(),
            false
        ),
        Err(fatal)
    );
    assert_eq!(
        car.update_player_in_world(&mut world, Default::default())
            .unwrap_err(),
        fatal
    );
    assert_eq!(world.probes.get(), probes);
}

#[test]
fn transient_tree_references_are_omitted_on_restore_and_partial_world_cannot_silently_filter() {
    let g = load();
    let run = &g.runs[1]; // Source fresh/seeking ordering is qualified above.
    let mut world = World::new(&g, run);
    let mut car = car(&g, run, &world);
    if car.tree_escape.is_none() {
        car.tree_escape = Some(TreeEscape::default());
    }
    let encoded = serde_json::to_value(&car).unwrap();
    assert!(encoded.get("tree_escape").is_none());
    let restored: Car = serde_json::from_value(encoded).unwrap();
    assert!(restored.tree_escape.is_none());
    let before = snapshot(&car, &world.objects);
    assert_eq!(
        car.update_player(&mut world, Default::default())
            .unwrap_err(),
        MotionError::Unready
    );
    assert_eq!(
        car.move_body(&mut world, 1. / 30., Default::default(), false),
        Err(MotionError::Unready)
    );
    assert_eq!(world.probes.get(), 0);
    same(&snapshot(&car, &world.objects), &before);
}

#[test]
fn prepared_car_collision_filters_and_hits_allocate_nothing_per_step() {
    let g = load();
    for escape in ["ignored", "seeking"] {
        let run = g
            .runs
            .iter()
            .find(|r| {
                r.definition.kind == FourWheelClass::Hatch
                    && r.definition.method == "move"
                    && r.definition.escape == escape
                    && r.definition.h == 0.
                    && r.definition.role == "player"
                    && !r.definition.absent
                    && !r.definition.touch
                    && r.definition.rim.is_none()
                    && r.definition.level == Some(0)
            })
            .unwrap();
        let mut world = World::new(&g, run);
        let mut car = car(&g, run, &world);
        car.vx = 0.;
        car.vy = 0.;
        car.move_body_in_world(
            &mut world,
            Role::Player,
            1. / 60.,
            Default::default(),
            false,
        )
        .unwrap();
        ALLOCS.with(|n| n.set(0));
        TRACK.with(|t| t.set(true));
        for _ in 0..10000 {
            car.x = 0.61;
            car.y = 0.27;
            car.move_body_in_world(
                &mut world,
                Role::Player,
                1. / 60.,
                Default::default(),
                false,
            )
            .unwrap();
        }
        TRACK.with(|t| t.set(false));
        assert_eq!(ALLOCS.with(Cell::get), 0);
    }
}
