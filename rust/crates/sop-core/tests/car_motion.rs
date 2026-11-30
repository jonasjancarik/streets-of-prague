use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::{
    driving::{Car, Controls, motion::*},
    play::Ground,
    two_wheel::{Kind, Tuning},
    vehicle::{self, FourWheelClass, RoadConditions},
};
use std::{cell::RefCell, collections::VecDeque, io::Read};
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    definition: Definition,
    initial: Snapshot,
    frames: Vec<Frame>,
}
#[derive(Deserialize)]
struct Definition {
    kind: String,
    scene: String,
    #[serde(default)]
    tuning: Tuning,
    #[serde(default)]
    wet: f64,
    #[serde(default)]
    snow: f64,
    #[serde(default)]
    street_snow: f64,
    #[serde(default)]
    r#move: bool,
}
#[derive(Deserialize)]
struct Snapshot {
    dents: Option<Value>,
    body: [f64; 9],
    braking: bool,
    lean: f64,
    pedaling: bool,
    fall: Option<sop_core::two_wheel::Fall>,
    tipped: Option<i8>,
    wheels: Option<Value>,
}
#[derive(Deserialize)]
struct Frame {
    dt: f64,
    controls: Controls,
    impact: f64,
    calls: Vec<String>,
    queries: Vec<(String, f64, f64, f64)>,
    crashes: Vec<Value>,
    knocks: Vec<Value>,
    state: Option<Snapshot>,
}
fn close(a: f64, b: f64, label: &str) {
    assert!((a - b).abs() < 1e-7, "{label}: {a}!={b}");
}
struct World {
    queries: RefCell<VecDeque<(String, f64, f64, f64)>>,
    calls: Vec<String>,
    crashes: Vec<Value>,
    knocks: Vec<Value>,
    height: bool,
    ready: bool,
}
impl World {
    fn query(&self, kind: &str, x: f64, y: f64) -> f64 {
        let (k, ex, ey, z) = self
            .queries
            .borrow_mut()
            .pop_front()
            .expect("no extra source query");
        assert_eq!(k, kind);
        close(x, ex, "query x");
        close(y, ey, "query y");
        z
    }
}
impl Ground for World {
    fn height(&self, x: f64, y: f64) -> f64 {
        self.query("height", x, y)
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        panic!("source at interface required")
    }
}
impl MotionWorld for World {
    fn prepare(&mut self, _: &Car, _: f64) -> Result<(), MotionError> {
        if self.ready {
            Ok(())
        } else {
            Err(MotionError::Unready)
        }
    }
    fn has_height(&self) -> bool {
        self.height
    }
    fn at(&self, _: &Car, x: f64, y: f64) -> u8 {
        self.query("at", x, y) as u8
    }
    fn furniture(&mut self, _: &mut Car) {
        self.calls.push("furniture".into());
    }
    fn glass(&mut self, _: &mut Car) {
        self.calls.push("glass".into());
    }
    fn posts(&mut self, _: &mut Car) -> f64 {
        self.calls.push("posts".into());
        0.
    }
    fn fences(&mut self, _: &mut Car) -> (f64, ImpactKind) {
        self.calls.push("fences".into());
        self.calls.push("grid".into());
        (0., ImpactKind::Fence)
    }
    fn tree_begin(&mut self, _: &mut Car, _: f64) {}
    fn tree_end(&mut self, _: &mut Car, _: f64) {}
    fn knock(&mut self, _: &mut Car, c: Contact) {
        self.knocks
            .push(json!({"x":c.x,"y":c.y,"speed":c.speed,"normal":c.normal}));
    }
    fn crash(&mut self, _: &Car, c: Impact) {
        let kind = match c.kind {
            ImpactKind::Car => "car",
            ImpactKind::Wall => "wall",
            ImpactKind::Post => "post",
            ImpactKind::Fence => "fence",
            ImpactKind::Hedge => "hedge",
            ImpactKind::Rail => "rail",
        };
        self.crashes
            .push(json!({"speed":c.speed,"kind":kind,"x":c.x,"y":c.y,"mass":c.mass}));
    }
}
fn snapshot(car: &Car, expected: &Snapshot, label: &str) {
    match (car.damage_state(), &expected.dents) {
        (Some(a), Some(b)) => values(&serde_json::to_value(a).unwrap(), b),
        (None, None) => {}
        _ => panic!("source owned damage presence {label}"),
    }
    for (a, b) in [
        car.x,
        car.y,
        car.h,
        car.vx,
        car.vy,
        car.w,
        car.damage,
        car.skid_front,
        car.skid_back,
    ]
    .into_iter()
    .zip(expected.body)
    {
        close(a, b, "{label}");
    }
    assert_eq!(car.braking, expected.braking, "{label}");
    let b = car.two_wheel();
    close(b.map_or(0., |s| s.lean), expected.lean, "{label}");
    assert_eq!(b.is_some_and(|s| s.pedaling), expected.pedaling, "{label}");
    assert_eq!(b.and_then(|s| s.fell), expected.fall, "{label}");
    assert_eq!(b.and_then(|s| s.tipped), expected.tipped, "{label}");
    match (b.and_then(|s| s.wheels), &expected.wheels) {
        (Some(a), Some(b)) => {
            let a = serde_json::to_value(a).unwrap();
            for k in ["lean", "slip", "squeeze", "bump"] {
                close(a[k].as_f64().unwrap(), b[k].as_f64().unwrap(), "{label}");
            }
        }
        (None, None) => {}
        _ => panic!("source controller presence {label}"),
    }
}
fn values(actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            close(a.as_f64().unwrap(), b.as_f64().unwrap(), "event")
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                values(a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len());
            for (k, a) in a {
                values(a, &b[k]);
            }
        }
        _ => assert_eq!(actual, expected),
    }
}
#[test]
fn actual_car_update_move_grid_damage_fall_retention_and_order() {
    let decoder = flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/car-motion.json.gz")[..],
    );
    let mut bytes = Vec::new();
    const CAP: usize = 64 * 1024 * 1024;
    decoder
        .take(CAP as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= CAP);
    let golden: Golden = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(golden.cases.len(), 65);
    let (mut steps, mut falls) = (0, 0);
    for c in golden.cases {
        let d = c.definition;
        let b = c.initial.body;
        let mut car = match d.kind.as_str() {
            "bike" => Car::from_two_wheel(Kind::Bike, b[0], b[1], b[2]).unwrap(),
            "moto" => Car::from_two_wheel(Kind::Moto, b[0], b[1], b[2]).unwrap(),
            kind => {
                let class: FourWheelClass = serde_json::from_value(json!(kind)).unwrap();
                Car::from_profile(vehicle::profile(class, None).unwrap(), b[0], b[1], b[2]).unwrap()
            }
        };
        car.vx = b[3];
        car.vy = b[4];
        snapshot(&car, &c.initial, "initial");
        for (frame, f) in c.frames.into_iter().enumerate() {
            steps += 1;
            let mut w = World {
                queries: RefCell::new(f.queries.into()),
                calls: Vec::new(),
                crashes: Vec::new(),
                knocks: Vec::new(),
                height: d.scene != "absent",
                ready: true,
            };
            let hit = if d.r#move {
                car.move_body(&mut w, f.dt, Limits::default(), false)
                    .unwrap()
            } else {
                car.update_player(
                    &mut w,
                    PlayerInput {
                        controls: f.controls,
                        dt: f.dt,
                        conditions: RoadConditions {
                            wet: d.wet,
                            snow: d.snow,
                            street_snow: d.street_snow,
                            driven: true,
                        },
                        tuning: d.tuning,
                        ..PlayerInput::default()
                    },
                )
                .unwrap()
                .impact
            };
            close(hit, f.impact, "source impact");
            assert!(
                w.queries.borrow().is_empty(),
                "all source queries consumed {} {frame}",
                d.kind
            );
            assert_eq!(w.calls, f.calls);
            values(&json!(w.crashes), &json!(f.crashes));
            values(&json!(w.knocks), &json!(f.knocks));
            if let Some(s) = f.state {
                snapshot(&car, &s, &format!("{} {} frame{}", d.kind, d.scene, frame));
                if s.fall.is_some() {
                    falls += 1;
                    assert_eq!(car.take_bike_fall(), s.fall);
                    assert!(car.take_bike_fall().is_none());
                }
            }
        }
    }
    assert_eq!((steps, falls), (19871, 11));
}

#[test]
fn missing_producers_and_resource_limits_hold_bike_state_before_movement() {
    for case in 0..6 {
        let mut car = Car::from_two_wheel(Kind::Moto, 0., 0., 0.).unwrap();
        let mut world = World {
            queries: RefCell::new(VecDeque::new()),
            calls: Vec::new(),
            crashes: Vec::new(),
            knocks: Vec::new(),
            height: false,
            ready: true,
        };
        let mut input = PlayerInput::default();
        let expected = match case {
            0 => {
                world.ready = false;
                MotionError::Unready
            }
            1 => {
                car.vx = 1e9;
                MotionError::Limit
            }
            2 => {
                input.dt = f64::MAX;
                MotionError::Limit
            }
            3 => {
                car.interaction_geometry.length = 1e100;
                MotionError::Limit
            }
            4 => {
                input.dt = 0.2;
                input.controls.throttle = 1.;
                input.limits.substeps = 1;
                MotionError::Limit
            }
            _ => {
                input.tuning.radius = 0.;
                MotionError::Controller
            }
        };
        let before = serde_json::to_value(&car).unwrap();
        assert_eq!(car.update_player(&mut world, input).unwrap_err(), expected);
        assert_eq!(
            serde_json::to_value(&car).unwrap(),
            before,
            "no partial controller commit {case}"
        );
        assert!(world.calls.is_empty() && world.crashes.is_empty() && world.knocks.is_empty());
    }
    let mut car = Car::from_two_wheel(Kind::Bike, 0., 0., 0.).unwrap();
    let mut world = World {
        queries: RefCell::new(VecDeque::from([
            ("height".into(), 1.15, 0., f64::NAN),
            ("height".into(), -1.15, 0., 0.),
        ])),
        calls: Vec::new(),
        crashes: Vec::new(),
        knocks: Vec::new(),
        height: true,
        ready: true,
    };
    let before = serde_json::to_value(&car).unwrap();
    assert_eq!(
        car.update_player(&mut world, PlayerInput::default())
            .unwrap_err(),
        MotionError::Unready
    );
    assert_eq!(serde_json::to_value(&car).unwrap(), before);
}
