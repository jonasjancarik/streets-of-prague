use super::*;
use serde_json::{Value, json};
use sop_core::{
    driving::{
        Controls,
        motion::{self, ImpactKind},
    },
    physical::Physics,
    play::Ground,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

// Test-only transparent allocator audit; the production adapter is safe Rust.
struct AuditAllocator;
thread_local! {static AUDIT:Cell<bool>=const{Cell::new(false)};static ALLOCS:Cell<usize>=const{Cell::new(0)};static FREES:Cell<usize>=const{Cell::new(0)};}
unsafe impl GlobalAlloc for AuditAllocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = AUDIT.try_with(|a| {
            if a.get() {
                ALLOCS.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let _ = AUDIT.try_with(|a| {
            if a.get() {
                FREES.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let _ = AUDIT.try_with(|a| {
            if a.get() {
                ALLOCS.with(|n| n.set(n.get() + 1));
                FREES.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: AuditAllocator = AuditAllocator;
fn no_heap(f: impl FnOnce()) {
    ALLOCS.with(|n| n.set(0));
    FREES.with(|n| n.set(0));
    AUDIT.with(|a| a.set(true));
    f();
    AUDIT.with(|a| a.set(false));
    assert_eq!(ALLOCS.with(Cell::get), 0);
    assert_eq!(FREES.with(Cell::get), 0);
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6 * b.abs().max(1.0), "{a} != {b}");
}
fn name(kind: ImpactKind) -> &'static str {
    match kind {
        ImpactKind::Car => "car",
        ImpactKind::Wall => "wall",
        ImpactKind::Post => "post",
        ImpactKind::Fence => "fence",
        ImpactKind::Hedge => "hedge",
        ImpactKind::Rail => "rail",
    }
}
fn valid() -> Impact {
    Impact {
        speed: 8.0,
        kind: ImpactKind::Wall,
        x: 3.0,
        y: 4.0,
        mass: 300.0,
    }
}
fn moving(key: u64) -> ListenerAtCall {
    ListenerAtCall {
        active: ActiveListener::MovingEmitter { occupied_key: key },
        cached_right: None,
    }
}
#[derive(Clone, Copy)]
struct High;
impl Ground for High {
    fn height(&self, _: f64, _: f64) -> f64 {
        8.0
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct FixtureWorld {
    wall: Option<f64>,
    actor: u64,
    contexts: Vec<ListenerAtCall>,
    records: Vec<Value>,
    audio_calls: usize,
    rejections: usize,
}
impl Ground for FixtureWorld {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn solid(&self, x: f64, _: f64) -> bool {
        self.wall.is_some_and(|wall| x >= wall)
    }
}
impl motion::MotionWorld for FixtureWorld {
    fn prepare(&mut self, _: &Car, _: f64) -> Result<(), motion::MotionError> {
        Ok(())
    }
    fn has_height(&self) -> bool {
        true
    }
    fn at(&self, _: &Car, x: f64, y: f64) -> u8 {
        if self.solid(x, y) { 255 } else { 0 }
    }
    // The actual source fixture has empty registered props. These functions are
    // confined to this analytic test scene, not a native/live readiness adapter.
    fn furniture(&mut self, _: &mut Car) {}
    fn glass(&mut self, _: &mut Car) {}
    fn posts(&mut self, _: &mut Car) -> f64 {
        0.0
    }
    fn fences(&mut self, _: &mut Car) -> (f64, ImpactKind) {
        (0.0, ImpactKind::Fence)
    }
    fn tree_begin(&mut self, _: &mut Car, _: f64) {
        panic!("not a two-wheel fixture")
    }
    fn tree_end(&mut self, _: &mut Car, _: f64) {
        panic!("not a two-wheel fixture")
    }
    fn knock(&mut self, _: &mut Car, _: motion::Contact) {} // notification after owned dent state
    fn crash(&mut self, car: &Car, impact: Impact) {
        let mut calls = Vec::new();
        for at in self.contexts.iter().copied() {
            let result=deliver(self.actor,car,impact,at,|e|{
                let dx=e.impact.x-e.listener.east;let dy=e.impact.y-e.listener.north;let d=sop_core::interaction::distance(dx,dy);let mine=e.occupied==Some(e.emitter);
                calls.push(json!({"listener":[e.listener.east,e.listener.north],"mine":mine,"east":dx,"north":dy,"distance":d,"pan":if mine{0.0}else{super::super::source_pan(dx,dy,d,30.0,e.listener.right,0.85)}}));
                self.audio_calls+=1;
                // A rejected audio sink must not turn this already-mutated car
                // callback into MotionError or prevent a subsequent impact.
                Err::<(),_>("explicit audio resource error")
            }).unwrap();
            assert_eq!(result, Some(Err("explicit audio resource error")));
            self.rejections += 1;
        }
        self.records.push(json!({"actor":self.actor,"impact":{"speed":impact.speed,"kind":name(impact.kind),"x":impact.x,"y":impact.y,"mass":impact.mass},"body":[car.x,car.y],"calls":calls}));
    }
}
fn compare(actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => close(a.as_f64().unwrap(), b.as_f64().unwrap()),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                compare(a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (k, a) in a {
                compare(a, &b[k]);
            }
        }
        _ => assert_eq!(actual, expected),
    }
}
#[test]
fn actual_source_motion_callbacks_and_main_listener_snapshots() {
    let f: Value = serde_json::from_str(include_str!(
        "../../../../../tests/fixtures/motion-impact-audio.json"
    ))
    .unwrap();
    let mut callbacks = 0;
    let mut doubles = 0;
    let mut pre_move_pose = false;
    for c in f["cases"].as_array().unwrap() {
        let def = &c["definition"];
        let actor = c["actor"].as_u64().unwrap();
        let contexts = f["contexts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| ListenerAtCall {
                active: if x["active"] == "emitter" {
                    ActiveListener::MovingEmitter {
                        occupied_key: actor,
                    }
                } else {
                    ActiveListener::Snapshot {
                        east: x["position"][0].as_f64().unwrap(),
                        north: x["position"][1].as_f64().unwrap(),
                        occupied: x["occupied"].as_u64(),
                    }
                },
                cached_right: x["right"].as_object().map(|_| EarRight {
                    x: x["right"]["x"].as_f64().unwrap(),
                    z: x["right"]["z"].as_f64().unwrap(),
                }),
            })
            .collect();
        let mut world = FixtureWorld {
            wall: def["wall"].as_f64(),
            actor,
            contexts,
            records: Vec::new(),
            audio_calls: 0,
            rejections: 0,
        };
        let mut car = Car::new(def["x"].as_f64().unwrap(), def["y"].as_f64().unwrap(), 0.0);
        car.vx = def["speed"].as_f64().unwrap();
        if def["move_only"] != true {
            assert_eq!(def["initial_height"], 8);
            car.physical = Some(Box::new(Physics::new(&mut car, &High).unwrap()));
        }
        for frame in c["frames"].as_array().unwrap() {
            world.records.clear();
            let dt = def["dt"].as_f64().unwrap();
            let impact = if def["move_only"] == true {
                car.move_body(&mut world, dt, Default::default(), false)
                    .unwrap()
            } else {
                car.update_player(
                    &mut world,
                    motion::PlayerInput {
                        controls: Controls::default(),
                        dt,
                        ..Default::default()
                    },
                )
                .unwrap()
                .impact
            };
            close(impact, frame["returned"].as_f64().unwrap());
            close(car.x, frame["after"][0].as_f64().unwrap());
            close(car.y, frame["after"][1].as_f64().unwrap());
            let source = frame["events"].as_array().unwrap();
            assert_eq!(world.records.len(), source.len(), "{}", c["name"]);
            if source.len() == 2 {
                assert_eq!(source[0]["phase"], "physical");
                assert_eq!(source[1]["phase"], "move");
                doubles += 1;
            }
            for (a, b) in world.records.iter().zip(source) {
                compare(a, b);
                callbacks += 1;
                if b["phase"] == "physical" && b["body"] != frame["after"] {
                    pre_move_pose = true;
                }
            }
        }
        assert_eq!(world.audio_calls, world.rejections);
    }
    assert_eq!(callbacks, 6);
    assert_eq!(doubles, 1);
    assert!(
        pre_move_pose,
        "landing listener cannot use final post-move actor pose"
    );
}
#[test]
fn exact_threshold_precedes_unavailable_values_and_identity_checks() {
    let mut car = Car::new(0.0, 0.0, 0.0);
    car.x = f64::NAN;
    let bad = ListenerAtCall {
        active: ActiveListener::MovingEmitter { occupied_key: 99 },
        cached_right: Some(EarRight {
            x: f64::INFINITY,
            z: f64::NAN,
        }),
    };
    for speed in [f64::NAN, f64::NEG_INFINITY, -1.0, 0.0, 1.2 - f64::EPSILON] {
        let i = Impact {
            speed,
            mass: f64::NAN,
            x: f64::NAN,
            ..valid()
        };
        let mut called = false;
        assert!(
            deliver(0, &car, i, bad, |_| called = true)
                .unwrap()
                .is_none()
        );
        assert!(!called);
    }
    assert_eq!(
        capture(
            0,
            &car,
            Impact {
                speed: f64::INFINITY,
                ..valid()
            },
            bad
        )
        .err(),
        Some(CaptureError::InvalidEvent)
    );
    for mass in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            capture(0, &car, Impact { mass, ..valid() }, moving(0)).err(),
            Some(CaptureError::InvalidEvent)
        );
    }
    car.x = 0.0;
    let exact = capture(
        0,
        &car,
        Impact {
            speed: 1.2,
            ..valid()
        },
        moving(0),
    )
    .unwrap()
    .unwrap();
    assert_eq!(exact.emitter, 0);
    assert_eq!(exact.other, None);
    assert_eq!(exact.impact.mass, 300.0);
    assert_ne!(exact.impact.mass, car.mass());
    assert_eq!(
        capture(0, &car, valid(), moving(1)).err(),
        Some(CaptureError::InconsistentActorBinding)
    );
    assert_eq!(
        capture(
            0,
            &car,
            valid(),
            ListenerAtCall {
                active: ActiveListener::Snapshot {
                    east: 0.0,
                    north: 0.0,
                    occupied: Some(0)
                },
                cached_right: None
            }
        )
        .err(),
        Some(CaptureError::InconsistentActorBinding)
    );
    assert_eq!(
        capture(
            0,
            &car,
            valid(),
            ListenerAtCall {
                active: ActiveListener::Snapshot {
                    east: 0.0,
                    north: 0.0,
                    occupied: None
                },
                cached_right: bad.cached_right
            }
        )
        .err(),
        Some(CaptureError::InvalidListener)
    );
    // The source on-foot listener does not read the emitting car's position.
    car.x = f64::NAN;
    assert!(
        capture(
            0,
            &car,
            valid(),
            ListenerAtCall {
                active: ActiveListener::Snapshot {
                    east: 0.0,
                    north: 0.0,
                    occupied: None
                },
                cached_right: None
            }
        )
        .unwrap()
        .is_some()
    );
}
#[test]
fn all_six_kinds_owned_snapshots_and_synchronous_sink_results_have_no_heap_work() {
    let mut car = Car::new(1.0, 2.0, 0.0);
    let key = (9u64 << 32) | 2;
    let old = capture(key, &car, valid(), moving(key)).unwrap().unwrap();
    car.x = 3.0;
    assert_eq!(old.listener.east, 1.0);
    assert!(old.listener.right.is_none());
    let mut calls = 0;
    no_heap(|| {
        for _ in 0..1024 {
            for kind in [
                ImpactKind::Car,
                ImpactKind::Wall,
                ImpactKind::Post,
                ImpactKind::Fence,
                ImpactKind::Hedge,
                ImpactKind::Rail,
            ] {
                let got = deliver(key, &car, Impact { kind, ..valid() }, moving(key), |e| {
                    calls += 1;
                    assert_eq!(e.impact.kind, kind);
                    assert_eq!(e.emitter, key);
                    assert_eq!(e.listener.east, 3.0);
                    Err::<(), _>(7)
                })
                .unwrap();
                assert_eq!(got, Some(Err(7)));
            }
        }
    });
    assert_eq!(calls, 6144);
    let moved = car.clone();
    assert_eq!(
        capture(key, &moved, valid(), moving(key))
            .unwrap()
            .unwrap()
            .emitter,
        key,
        "no identity from address, model or cloned scalar state"
    );
}
