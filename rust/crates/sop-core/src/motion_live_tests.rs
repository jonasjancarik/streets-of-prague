use super::*;
use crate::{
    driving::{Controls, motion::Limits},
    physical::Physics,
    support::{self, Support},
    vehicle::{self, FourWheelClass},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{cell::RefCell, collections::VecDeque, io::Read, rc::Rc};
#[derive(Deserialize)]
struct Golden {
    runs: Vec<Run>,
}
#[derive(Deserialize)]
struct Run {
    definition: Definition,
    initial: Initial,
    frames: Vec<Frame>,
}
#[derive(Deserialize)]
struct Definition {
    kind: FourWheelClass,
    scene: String,
    dt: f64,
}
#[derive(Deserialize)]
struct Initial {
    bridge: bridge::Snapshot,
    body: [f64; 6],
}
#[derive(Deserialize)]
struct Frame {
    consumed: Consumed,
    controls: Controls,
    impact: f64,
    handoff: bool,
    summary: [f64; 6],
    probes: Vec<Probe>,
    calls: Value,
    events: Value,
    state: Value,
    damage: Value,
}
#[derive(Deserialize)]
struct Consumed {
    splashed: bool,
    dropped: f64,
}
#[derive(Deserialize)]
struct Probe {
    i: usize,
    kind: String,
    x: f64,
    y: f64,
    value: Value,
    over: Option<Overboard>,
    level: Option<i32>,
    gz: Option<f64>,
}
thread_local! {static MAX_ERROR:Cell<f64>=const{Cell::new(0.)};}
fn close(a: f64, b: f64) {
    MAX_ERROR.with(|m| m.set(m.get().max((a - b).abs())));
    assert!((a - b).abs() < 1e-7, "{a}!={b}");
}
fn same(a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => close(a.as_f64().unwrap(), b.as_f64().unwrap()),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                same(a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{a:?}/{b:?}");
            for (k, a) in a {
                same(a, &b[k]);
            }
        }
        _ => assert_eq!(a, b),
    }
}
#[derive(Default)]
struct Trace {
    count: usize,
    hash: u32,
    sx: f64,
    sy: f64,
    wx: f64,
    wy: f64,
    weight: usize,
    probes: VecDeque<Probe>,
}
impl Trace {
    fn reset(&mut self, probes: Vec<Probe>) {
        *self = Self {
            hash: 2166136261,
            probes: probes.into(),
            ..Default::default()
        };
    }
    fn record(
        &mut self,
        kind: &str,
        x: f64,
        y: f64,
        value: Value,
        actor: (Option<Overboard>, Option<i32>, Option<f64>),
    ) {
        let (over, level, gz) = actor;
        self.count += 1;
        let w = 1 + self.count % 17;
        self.sx += x;
        self.sy += y;
        self.wx += x * w as f64;
        self.wy += y * w as f64;
        self.weight += w;
        let tag = match kind {
            "height" => 0,
            "at" => 1,
            "water" => 2,
            _ => match value["kind"].as_str().unwrap() {
                "clear" => 3,
                "air" => 4,
                _ => 5,
            },
        };
        self.hash = self.hash.wrapping_mul(16777619) ^ tag;
        if let Some(p) = self.probes.pop_front_if(|p| p.i == self.count) {
            assert_eq!(kind, p.kind);
            close(x, p.x);
            close(y, p.y);
            same(&value, &p.value);
            same(
                &serde_json::to_value(over).unwrap(),
                &serde_json::to_value(p.over).unwrap(),
            );
            assert_eq!(level, p.level);
            match (gz, p.gz) {
                (Some(a), Some(b)) => close(a, b),
                (a, b) => assert_eq!(a, b),
            };
        }
    }
    fn summary(&self) -> [f64; 6] {
        [
            self.count as f64,
            self.hash as f64,
            self.sx / self.count as f64,
            self.sy / self.count as f64,
            self.wx / self.weight as f64,
            self.wy / self.weight as f64,
        ]
    }
}
#[derive(Clone, Copy)]
enum Scene {
    Dry,
    Wet,
    Handoff,
}
#[derive(Clone, Copy)]
struct Fields {
    scene: Scene,
}
fn deck(x: f64) -> f64 {
    8. + 0.9 * (x - 6.).clamp(0., 4.)
}
impl Ground for Fields {
    fn height(&self, x: f64, _: f64) -> f64 {
        if matches!(self.scene, Scene::Wet) && x >= 12. {
            -5.
        } else {
            0.
        }
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        if level == 0 {
            self.height(x, y)
        } else if level == 2 && x < 12. {
            deck(x)
        } else {
            f64::NAN
        }
    }
    fn each_level(&self, x: f64, _: f64, visit: &mut dyn FnMut(i32, f64)) {
        if x < 12. {
            visit(2, deck(x));
        }
    }
    fn has_levels(&self, _: f64, _: f64) -> bool {
        true
    }
    fn revision(&self, _: f64, _: f64) -> u64 {
        1
    }
}
struct Height {
    fields: Fields,
    level: Option<i32>,
    gz: Option<f64>,
    over: Option<Overboard>,
    trace: Rc<RefCell<Trace>>,
    invalid: bool,
    calls: Rc<Cell<usize>>,
}
impl Ground for Height {
    fn height(&self, x: f64, y: f64) -> f64 {
        self.calls.set(self.calls.get() + 1);
        let z = if self.invalid {
            f64::NAN
        } else {
            support::surface(&self.fields, x, y, self.level.unwrap_or(0))
        };
        self.trace
            .borrow_mut()
            .record("height", x, y, json!(z), (self.over, self.level, self.gz));
        z
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct World {
    fields: Fields,
    support: Support,
    trace: Rc<RefCell<Trace>>,
    calls: Vec<Value>,
    events: Vec<Value>,
    preflight: bool,
    fail_at: bool,
    fail_rim: bool,
    invalid_height: bool,
    missing_height: bool,
    height_present: bool,
    rim_present: bool,
    water_present: bool,
    missing_water: bool,
    height_calls: Rc<Cell<usize>>,
    prepare_calls: usize,
    track_calls: usize,
    at_calls: Cell<usize>,
    rim_calls: Cell<usize>,
    restores: usize,
}
impl World {
    fn new(scene: Scene) -> Self {
        let mut support = Support::default();
        support.level = Some(2);
        support.height = Some(8.);
        Self {
            fields: Fields { scene },
            support,
            trace: Default::default(),
            calls: Vec::new(),
            events: Vec::new(),
            preflight: true,
            fail_at: false,
            fail_rim: false,
            invalid_height: false,
            missing_height: false,
            height_present: true,
            rim_present: true,
            water_present: true,
            missing_water: false,
            height_calls: Default::default(),
            prepare_calls: 0,
            track_calls: 0,
            at_calls: Cell::new(0),
            rim_calls: Cell::new(0),
            restores: 0,
        }
    }
    fn record(&self, car: &Car, kind: &str, x: f64, y: f64, value: Value) {
        self.trace.borrow_mut().record(
            kind,
            x,
            y,
            value,
            (
                car.bridge().and_then(|b| b.snapshot().overboard),
                self.support.level,
                self.support.height,
            ),
        );
    }
    fn observe(&mut self, car: &Car, kind: &str) {
        self.calls.push(json!({"kind":kind,"over":car.bridge().unwrap().snapshot().overboard.is_some(),"physical":car.physical.is_some()}));
    }
}
impl Ground for World {
    fn height(&self, _: f64, _: f64) -> f64 {
        panic!("live path must use owned phase height/live actor query")
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        panic!("legacy ground collision must not run")
    }
}
impl MotionWorld for World {
    fn prepare(&mut self, _: &Car, _: f64) -> Result<(), MotionError> {
        panic!("legacy prepare must not run")
    }
    fn has_height(&self) -> bool {
        self.height_present
    }
    fn at(&self, _: &Car, _: f64, _: f64) -> u8 {
        panic!("legacy at must not run")
    }
    fn furniture(&mut self, c: &mut Car) {
        self.observe(c, "furniture");
    }
    fn glass(&mut self, c: &mut Car) {
        self.observe(c, "glass");
    }
    fn posts(&mut self, c: &mut Car) -> f64 {
        self.observe(c, "posts");
        0.
    }
    fn fences(&mut self, c: &mut Car) -> (f64, ImpactKind) {
        self.observe(c, "fences");
        (0., ImpactKind::Fence)
    }
    fn tree_begin(&mut self, _: &mut Car, _: f64) {
        panic!("ordinary Physical source does not begin a new TreeEscape")
    }
    fn tree_end(&mut self, _: &mut Car, _: f64) {
        panic!("ordinary Physical source does not end TreeEscape")
    }
    fn knock(&mut self, c: &mut Car, k: Contact) {
        self.events.push(json!({"kind":"knock","x":k.x,"y":k.y,"speed":k.speed,"normal":k.normal,"damage":c.damage,"version":c.damage_state().unwrap().version()}));
    }
    fn crash(&mut self, c: &Car, k: Impact) {
        self.events.push(json!({"kind":"crash","x":k.x,"y":k.y,"speed":k.speed,"mass":k.mass,"type":match k.kind{ImpactKind::Car=>"car",_=>"wall"},"damage":c.damage,"version":c.damage_state().unwrap().version()}));
    }
}
impl LiveMotionWorld for World {
    type Height = Height;
    fn prepare_live(&mut self, _: &Car, _: PlayerInput) -> Result<(), MotionError> {
        self.prepare_calls += 1;
        if self.preflight {
            Ok(())
        } else {
            Err(MotionError::Unready)
        }
    }
    fn track_live(&mut self, car: &Car, over: Option<Overboard>) -> Result<(), bridge::Error> {
        self.track_calls += 1;
        same(
            &serde_json::to_value(over).unwrap(),
            &serde_json::to_value(car.bridge().unwrap().snapshot().overboard).unwrap(),
        );
        self.support.overboard = over;
        self.support.track(&self.fields, car.x, car.y);
        Ok(())
    }
    fn physical_height(&mut self, car: &Car) -> Result<Option<Height>, bridge::Error> {
        if self.missing_height || !self.height_present {
            return Ok(None);
        }
        Ok(Some(Height {
            fields: self.fields,
            level: self.support.level,
            gz: self.support.height,
            over: car.bridge().unwrap().snapshot().overboard,
            trace: Rc::clone(&self.trace),
            invalid: self.invalid_height,
            calls: Rc::clone(&self.height_calls),
        }))
    }
    fn has_rim(&self) -> bool {
        self.rim_present
    }
    fn has_water(&self) -> bool {
        self.water_present
    }
    fn has_trunks(&self) -> bool {
        false
    } // Certified absent callback, not missing data.
    fn raw_at_live(&self, car: &Car, x: f64, y: f64) -> Result<u8, bridge::Error> {
        self.at_calls.set(self.at_calls.get() + 1);
        if self.fail_at {
            return Err(bridge::Error::Unready);
        }
        let v = if matches!(self.fields.scene, Scene::Handoff) || x >= 12. {
            255
        } else {
            0
        };
        self.record(car, "at", x, y, json!(v));
        Ok(v)
    }
    fn trunk_at_live(&self, _: &Car, _: f64, _: f64) -> Result<Option<&Trunk>, bridge::Error> {
        panic!("fixture certifies source trunkAt callback absent")
    }
    fn height_live(&self, car: &Car, x: f64, y: f64) -> Result<Option<f64>, bridge::Error> {
        if !self.height_present {
            return Ok(None);
        }
        let z = support::surface(&self.fields, x, y, self.support.level.unwrap_or(0));
        self.record(car, "height", x, y, json!(z));
        Ok(Some(z))
    }
    fn rim_live(&self, car: &Car, x: f64, y: f64) -> Result<Option<Rim>, bridge::Error> {
        self.rim_calls.set(self.rim_calls.get() + 1);
        if self.fail_rim {
            return Err(bridge::Error::Unready);
        }
        let over = car.bridge().unwrap().snapshot().overboard;
        let r = if over.is_some() || self.support.level.unwrap_or(0) > 0 {
            if x < 11.65 {
                Rim::Clear
            } else if x < 12.4 {
                Rim::Wall {
                    top: 12.7,
                    foot: 10.4,
                    nx: -1.,
                    ny: 0.,
                }
            } else {
                Rim::Air
            }
        } else {
            Rim::Clear
        };
        self.record(car, "rim", x, y, serde_json::to_value(r).unwrap());
        Ok(Some(r))
    }
    fn water_live(&self, car: &Car, x: f64, y: f64) -> Result<Option<f64>, bridge::Error> {
        if self.missing_water || !self.water_present {
            return Ok(None);
        }
        let z = if matches!(self.fields.scene, Scene::Wet) && x >= 12. {
            0.
        } else {
            f64::NAN
        };
        self.record(car, "water", x, y, json!(z));
        Ok(Some(z))
    }
    fn surface_live(&self, _: &Car) -> Result<bridge::Surface, bridge::Error> {
        Ok(bridge::Surface {
            level: self.support.level,
            gz: self.support.height,
        })
    }
    fn restore_shore_live(&mut self, car: &Car, shore: bridge::Shore) -> Result<(), bridge::Error> {
        assert!(car.bridge().unwrap().snapshot().overboard.is_none());
        self.support.overboard = None;
        assert!(
            self.support
                .restore_surface(shore.x, shore.y, shore.level, shore.gz)
        );
        self.restores += 1;
        Ok(())
    }
}
fn state(car: &Car, world: &World) -> Value {
    json!({"body":[car.x,car.y,car.h,car.vx,car.vy,car.w,car.damage,car.lean(),car.skid_front,car.skid_back],"braking":car.braking,"origin":car.physical.as_ref().map(|_|car.origin),"axes":car.physical.as_ref().map(|_|car.axes.into_iter().flatten().collect::<Vec<_>>()),"bridge":car.bridge().unwrap().snapshot(),"support":{"level":world.support.level,"gz":world.support.height},"physical":car.physical.is_some(),"roll":car.rollover().map(|r|r.snapshot())})
}
#[test]
fn actual_full_car_view_track_physical_fall_collision_bypass_and_exact_shore_restore() {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/live-motion.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= CAP);
    let golden: Golden = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(golden.runs.len(), 55);
    let (mut steps, mut queries, mut splashes, mut drops, mut handoffs) = (0, 0, 0, 0, 0);
    let mut probes = 0;
    for run in golden.runs {
        let def = run.definition;
        let scene = match def.scene.as_str() {
            "wet" => Scene::Wet,
            "handoff" => Scene::Handoff,
            _ => Scene::Dry,
        };
        let mut world = World::new(scene);
        let mut car =
            Car::from_profile(vehicle::profile(def.kind, None).unwrap(), 0., 0., 0.).unwrap();
        [car.x, car.y, car.h, car.vx, car.vy, car.w] = run.initial.body;
        if matches!(scene, Scene::Handoff) {
            let mut value = serde_json::to_value(&car).unwrap();
            value["bridge"] = serde_json::to_value(run.initial.bridge).unwrap();
            car = serde_json::from_value(value).unwrap();
            let mut ph = Physics::new(&mut car, &Eight).unwrap();
            ph.reference_tilt(std::f64::consts::FRAC_PI_2, 0.7);
            car.physical = Some(Box::new(ph));
        }
        for (frame, f) in run.frames.into_iter().enumerate() {
            let consumed = car.take_bridge_outcomes().unwrap();
            assert_eq!(consumed.splashed, f.consumed.splashed);
            close(consumed.dropped, f.consumed.dropped);
            probes += f.probes.len();
            world.trace.borrow_mut().reset(f.probes);
            world.calls.clear();
            world.events.clear();
            let actual = car
                .update_player_in_world(
                    &mut world,
                    PlayerInput {
                        controls: f.controls,
                        dt: def.dt,
                        ..Default::default()
                    },
                )
                .unwrap_or_else(|e| panic!("{:?} {} frame{frame}: {e:?}", def.kind, def.scene));
            close(actual.impact, f.impact);
            assert_eq!(actual.handed_to_rollover, f.handoff);
            let t = world.trace.borrow();
            assert!(t.probes.is_empty());
            let sum = t.summary();
            assert_eq!(
                &sum[..2],
                &f.summary[..2],
                "{:?} {} frame{frame}",
                def.kind,
                def.scene
            );
            for (a, b) in sum[2..].iter().zip(&f.summary[2..]) {
                close(*a, *b);
            }
            queries += t.count;
            drop(t);
            same(&json!(world.calls), &f.calls);
            same(&json!(world.events), &f.events);
            same(&state(&car, &world), &f.state);
            same(
                &serde_json::to_value(car.damage_state().unwrap()).unwrap(),
                &f.damage,
            );
            if let Some(step) = actual.bridge {
                splashes += usize::from(step.impact < 0.);
                drops += usize::from(step.impact > 0.);
            }
            handoffs += usize::from(actual.handed_to_rollover);
            steps += 1;
        }
        assert_eq!(world.prepare_calls, world.track_calls);
    }
    assert_eq!(
        (steps, queries, splashes, drops, handoffs),
        (18643, 12754498, 27, 9, 1)
    );
    MAX_ERROR.with(|m|eprintln!("Source full movement: {steps} steps/{queries} queries/{probes} probes, maximum compared numeric error {:e}",m.get()));
}
struct Eight;
impl Ground for Eight {
    fn height(&self, _: f64, _: f64) -> f64 {
        8.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
#[test]
fn live_preflight_caps_are_clean_and_unexpected_producer_failures_poison_the_car_owner() {
    let mut car = Car::new(0., 0., 0.);
    let before = serde_json::to_value(&car).unwrap();
    let mut world = World::new(Scene::Dry);
    world.preflight = false;
    assert_eq!(
        car.update_player_in_world(&mut world, Default::default())
            .unwrap_err(),
        MotionError::Unready
    );
    assert_eq!(serde_json::to_value(&car).unwrap(), before);
    assert_eq!((world.prepare_calls, world.track_calls), (1, 0));
    assert!(car.bridge().unwrap().fatal().is_none());
    let mut world = World::new(Scene::Dry);
    assert_eq!(
        car.update_player_in_world(
            &mut world,
            PlayerInput {
                limits: Limits {
                    rim_queries: 0,
                    ..Default::default()
                },
                ..Default::default()
            }
        )
        .unwrap_err(),
        MotionError::Limit
    );
    assert_eq!(serde_json::to_value(&car).unwrap(), before);
    assert_eq!(world.prepare_calls, 0);
    let profile = vehicle::profile(Default::default(), None).unwrap();
    let mut value = serde_json::to_value(&car).unwrap();
    value["rollover"] = serde_json::to_value(
        crate::rollover::Rollover::new(&profile, 1, 2.)
            .unwrap()
            .snapshot(),
    )
    .unwrap();
    let mut rolling: Car = serde_json::from_value(value).unwrap();
    let before_roll = serde_json::to_value(&rolling).unwrap();
    assert_eq!(
        rolling
            .update_player_in_world(
                &mut world,
                PlayerInput {
                    limits: Limits {
                        rollover_substeps: 0,
                        ..Default::default()
                    },
                    ..Default::default()
                }
            )
            .unwrap_err(),
        MotionError::Rollover(crate::rollover::Error::Limit)
    );
    assert_eq!(world.prepare_calls, 0);
    assert_eq!(serde_json::to_value(&rolling).unwrap(), before_roll);
    for mode in 0..4 {
        let mut world = World::new(Scene::Dry);
        let mut car = Car::new(0., 0., 0.);
        match mode {
            0 => world.fail_rim = true,
            1 => world.fail_at = true,
            2 => world.invalid_height = true,
            _ => world.missing_height = true,
        };
        let cause = if mode == 2 {
            bridge::Fault::Invalid
        } else {
            bridge::Fault::Unready
        };
        let expected = MotionError::Bridge(bridge::Error::Fatal(cause));
        assert_eq!(
            car.update_player_in_world(&mut world, Default::default())
                .unwrap_err(),
            expected
        );
        assert_eq!(car.bridge().unwrap().fatal(), Some(cause));
        if mode == 0 {
            assert_eq!(world.rim_calls.get(), 1);
        }
        if mode == 1 {
            assert_eq!(world.at_calls.get(), 1);
        }
        if mode == 2 {
            assert_eq!(world.height_calls.get(), 1);
            assert_eq!(world.rim_calls.get(), 0);
        }
        let counts = (
            world.prepare_calls,
            world.track_calls,
            world.at_calls.get(),
            world.rim_calls.get(),
            world.height_calls.get(),
        );
        car.physical = None;
        assert_eq!(
            car.update_player_in_world(&mut world, Default::default())
                .unwrap_err(),
            expected
        );
        assert_eq!(
            car.move_body_in_world(
                &mut world,
                Role::Player,
                1. / 60.,
                Default::default(),
                false
            ),
            Err(expected)
        );
        assert_eq!(
            car.velocity(Controls::default(), &Eight, 1. / 60.),
            Err(crate::driving::VelocityError::Bridge(bridge::Error::Fatal(
                cause
            )))
        );
        assert_eq!(
            counts,
            (
                world.prepare_calls,
                world.track_calls,
                world.at_calls.get(),
                world.rim_calls.get(),
                world.height_calls.get()
            )
        );
    }
    let mut bike = Car::from_two_wheel(crate::two_wheel::Kind::Bike, 0., 0., 0.).unwrap();
    let mut world = World::new(Scene::Dry);
    assert_eq!(
        bike.update_player_in_world(&mut world, Default::default())
            .unwrap_err(),
        MotionError::Bridge(bridge::Error::RequiresFourWheel)
    );
    assert_eq!(world.prepare_calls, 0);
    let mut car = Car::new(0., 0., 0.);
    let mut world = World::new(Scene::Dry);
    world.height_present = false;
    world.rim_present = false;
    world.water_present = false;
    car.update_player_in_world(&mut world, Default::default())
        .unwrap();
    assert!(car.bridge().unwrap().fatal().is_none());
    assert_eq!(world.height_calls.get(), 0);
    let mut car = Car::new(0., 0., 0.);
    let mut value = serde_json::to_value(&car).unwrap();
    value["bridge"] = json!({"overboard":{"level":2,"z":8.},"fall_peak":8.});
    car = serde_json::from_value(value).unwrap();
    car.physical = Some(Box::new(Physics::new(&mut car, &Eight).unwrap()));
    let mut world = World::new(Scene::Dry);
    world.missing_water = true;
    assert_eq!(
        car.update_player_in_world(&mut world, Default::default())
            .unwrap_err(),
        MotionError::Bridge(bridge::Error::Fatal(bridge::Fault::Unready))
    );
    assert!(car.bridge().unwrap().fatal().is_some());
}
#[test]
fn full_move_shares_position_owner_and_certifies_overboard_bypass_without_solver_work() {
    let mut car = Car::new(0., 0., 0.);
    let mut value = serde_json::to_value(&car).unwrap();
    value["bridge"] = json!({"overboard":{"level":2,"z":8.},"fall_peak":8.});
    car = serde_json::from_value(value).unwrap();
    car.vx = 1.;
    car.physical = Some(Box::new(Physics::new(&mut car, &Eight).unwrap()));
    let mut world = World::new(Scene::Dry);
    assert_eq!(
        car.move_body_in_world(
            &mut world,
            Role::Player,
            1. / 60.,
            Limits {
                rim_queries: 0,
                ..Default::default()
            },
            false
        ),
        Ok(0.)
    );
    close(car.x, 1. / 60.);
    assert!(world.calls.is_empty());
    assert_eq!(world.height_calls.get(), 0);
    assert_eq!(world.prepare_calls, 1);
    assert_eq!(world.track_calls, 1);
    assert!(world.support.overboard.is_some());
}
