use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::{
    damage::{DamageError, DentState},
    driving::{Car, Controls, VelocityError, motion::*},
    physical::{Landing, Physics},
    play::Ground,
    two_wheel::Kind,
    vehicle::{self, FourWheelClass},
};
use std::io::Read;
#[test]
fn normalized_saved_zero_depth_and_optional_array_version_are_valid_without_physics_state() {
    let blow = sop_core::damage::Blow {
        x: 1.,
        y: 0.5,
        z: -0.8,
        dx: -1.,
        dy: 0.,
        dz: 0.,
        depth: 0.,
        r: 0.3,
        landed: false,
    };
    let state = DentState::from_saved(Some(&[blow]), 15, false).unwrap();
    assert_eq!(state.version(), 1);
    assert_eq!(state.broken(), 15);
    assert_eq!(
        serde_json::from_value::<DentState>(serde_json::to_value(state).unwrap()).unwrap(),
        state
    );
    assert_eq!(DentState::from_saved(None, 0, false).unwrap().version(), 0);
    assert!(DentState::from_saved(None, 16, false).is_err());
    let mut car = Car::new(0., 0., 0.);
    car.restore_dents(state).unwrap();
    assert_eq!(car.damage_state().unwrap(), &state);
    assert!(car.physical.is_none());
}
#[derive(Deserialize)]
struct Golden {
    samples: Vec<Sequence>,
    runs: Vec<Run>,
}
#[derive(Deserialize)]
struct Sequence {
    kind: String,
    ram: bool,
    ops: Vec<Operation>,
}
#[derive(Deserialize)]
struct Operation {
    input: Input,
    state: Value,
    probes: Vec<Probe>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Input {
    Knock {
        x: f64,
        y: f64,
        force: f64,
        push: Option<[f64; 2]>,
    },
    Dent {
        along: f64,
        left: f64,
        levels: f64,
        push: Option<[f64; 2]>,
    },
    Landed {
        across: f64,
        up: f64,
        angle: f64,
        speed: f64,
    },
}
#[derive(Deserialize)]
struct Probe {
    point: [f64; 3],
    #[serde(rename = "move")]
    displacement: [f64; 3],
    bend: [f64; 3],
}
#[derive(Deserialize)]
struct Run {
    kind: String,
    setup: String,
    initial: Value,
    frames: Vec<Frame>,
}
#[derive(Deserialize)]
struct Frame {
    dt: f64,
    controls: Controls,
    landing: Option<Landing>,
    impact: f64,
    events: Vec<Value>,
    state: Vec<f64>,
    damage: Value,
    wheel_damage: [[f64; 3]; 4],
    bent_by: u64,
}
fn golden() -> Golden {
    const CAP: usize = 32 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/vehicle-damage.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= CAP);
    serde_json::from_slice(&bytes).unwrap()
}
fn close(a: f64, b: f64, label: &str) {
    assert!((a - b).abs() < 1e-7, "{label}: {a}!={b}");
}
fn values(a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            close(a.as_f64().unwrap(), b.as_f64().unwrap(), "source value")
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                values(a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{a:?} != {b:?}");
            for (k, a) in a {
                values(a, &b[k]);
            }
        }
        _ => assert_eq!(a, b),
    }
}
fn car(kind: &str) -> Car {
    match kind {
        "bike" => Car::from_two_wheel(Kind::Bike, 12.5, -18.25, 0.37).unwrap(),
        "moto" => Car::from_two_wheel(Kind::Moto, 12.5, -18.25, 0.37).unwrap(),
        k => {
            let kind: FourWheelClass = serde_json::from_value(json!(k)).unwrap();
            Car::from_profile(vehicle::profile(kind, None).unwrap(), 12.5, -18.25, 0.37).unwrap()
        }
    }
}
fn restore_dents(c: Car, state: Value) -> Car {
    let mut wire = serde_json::to_value(c).unwrap();
    wire["dents"] = state;
    serde_json::from_value(wire).unwrap()
}
#[test]
fn actual_source_bounded_records_merges_lamps_armour_displacement_and_wheel_bend() {
    let golden = golden();
    assert_eq!(golden.samples.len(), 13);
    let (mut operations, mut probes, mut zero_records) = (0, 0, 0);
    for sequence in golden.samples {
        let mut c = car(&sequence.kind);
        if sequence.ram {
            c = restore_dents(c, json!({"blows":[],"version":0,"broken":0,"ram":true}));
        }
        for operation in sequence.ops {
            operations += 1;
            match operation.input {
                Input::Knock { x, y, force, push } => c.knock_dent(x, y, force, push).unwrap(),
                Input::Dent {
                    along,
                    left,
                    levels,
                    push,
                } => c.dent_at(along, left, levels, push).unwrap(),
                Input::Landed {
                    across,
                    up,
                    angle,
                    speed,
                } => c.landed_dent(across, up, angle, speed).unwrap(),
            }
            let empty = DentState::default();
            let actual = c.damage_state().unwrap_or(&empty);
            values(&serde_json::to_value(actual).unwrap(), &operation.state);
            assert!(actual.blows().len() <= 8);
            if actual
                .blows()
                .iter()
                .any(|b| b.dx == 0. && b.dy == 0. && b.dz == 0.)
            {
                zero_records += 1;
            }
            for p in operation.probes {
                probes += 1;
                for (a, b) in actual
                    .displacement(p.point[0], p.point[1], p.point[2])
                    .into_iter()
                    .zip(p.displacement)
                {
                    close(a, b, "source displacement");
                }
                for (a, b) in actual
                    .wheel_bend(p.point[0], p.point[1], p.point[2])
                    .into_iter()
                    .zip(p.bend)
                {
                    close(a, b, "source wheel bend");
                }
            }
            let roundtrip: Car = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
            values(
                &serde_json::to_value(roundtrip.damage_state().unwrap_or(&empty)).unwrap(),
                &operation.state,
            );
        }
    }
    assert_eq!(operations, 717);
    assert_eq!(probes, 5264);
    assert_eq!(zero_records, 1);
}
struct World {
    bent: bool,
    frame: usize,
    events: Vec<Value>,
}
impl Ground for World {
    fn height(&self, x: f64, y: f64) -> f64 {
        10. + if self.bent {
            0.015 * x + 0.01 * y
        } else if self.frame >= 8 {
            -3.
        } else {
            0.
        }
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
impl MotionWorld for World {
    fn prepare(&mut self, _: &Car, _: f64) -> Result<(), MotionError> {
        Ok(())
    }
    fn has_height(&self) -> bool {
        true
    }
    fn at(&self, _: &Car, _: f64, _: f64) -> u8 {
        0
    }
    fn furniture(&mut self, _: &mut Car) {}
    fn glass(&mut self, _: &mut Car) {}
    fn posts(&mut self, _: &mut Car) -> f64 {
        0.
    }
    fn fences(&mut self, _: &mut Car) -> (f64, ImpactKind) {
        (0., ImpactKind::Fence)
    }
    fn tree_begin(&mut self, _: &mut Car, _: f64) {}
    fn tree_end(&mut self, _: &mut Car, _: f64) {}
    fn knock(&mut self, car: &mut Car, c: Contact) {
        self.events.push(json!({"kind":"knock","x":c.x,"y":c.y,"speed":c.speed,"normal":c.normal,"damage":car.damage,"version":car.damage_state().unwrap().version()}));
    }
    fn crash(&mut self, car: &Car, c: Impact) {
        let kind = match c.kind {
            ImpactKind::Car => "car",
            ImpactKind::Wall => "wall",
            ImpactKind::Post => "post",
            ImpactKind::Fence => "fence",
            ImpactKind::Hedge => "hedge",
            ImpactKind::Rail => "rail",
        };
        self.events.push(json!({"kind":"crash","speed":c.speed,"type":kind,"x":c.x,"y":c.y,"mass":c.mass,"damage":car.damage,"version":car.damage_state().unwrap().version()}));
    }
}
#[test]
fn actual_source_physical_landing_damage_dents_wheel_response_and_notification_order() {
    let golden = golden();
    assert_eq!(golden.runs.len(), 54);
    let (mut steps, mut hard) = (0, 0);
    for run in golden.runs {
        let mut car = restore_dents(car(&run.kind), run.initial);
        let mut world = World {
            bent: run.setup == "bent",
            frame: 0,
            events: Vec::new(),
        };
        for (frame, f) in run.frames.into_iter().enumerate() {
            steps += 1;
            world.frame = frame;
            world.events.clear();
            let step = car
                .update_player(
                    &mut world,
                    PlayerInput {
                        controls: f.controls,
                        dt: f.dt,
                        ..PlayerInput::default()
                    },
                )
                .unwrap();
            match (step.landing, f.landing) {
                (Some(a), Some(b)) => {
                    close(a.speed, b.speed, "landing speed");
                    close(a.x, b.x, "landing x");
                    close(a.y, b.y, "landing y");
                    if b.speed > 0.8 {
                        hard += 1;
                    }
                }
                (None, None) => {}
                (a, b) => panic!("source contact presence {a:?}!={b:?}"),
            }
            close(step.impact, f.impact, "combined actual landing/move impact");
            values(&json!(world.events), &json!(f.events));
            values(
                &serde_json::to_value(car.damage_state().unwrap()).unwrap(),
                &f.damage,
            );
            let mut actual = vec![car.x, car.y, car.h, car.vx, car.vy, car.w, car.damage];
            actual.extend(car.origin);
            for axis in car.axes {
                actual.extend(axis);
            }
            actual.push(car.steer);
            actual.extend(car.travel);
            actual.extend([car.skid_front, car.skid_back]);
            assert_eq!(actual.len(), f.state.len());
            for (a, b) in actual.into_iter().zip(f.state) {
                close(a, b, "actual source bent-wheel trajectory");
            }
            let ph = car.physical.as_ref().unwrap();
            assert_eq!(ph.bent_by(), Some(f.bent_by));
            for (a, b) in ph
                .wheel_damage()
                .into_iter()
                .flatten()
                .zip(f.wheel_damage.into_iter().flatten())
            {
                close(a, b, "actual wheel toe/grip/scrub");
            }
        }
    }
    assert_eq!((steps, hard), (11340, 26));
}
#[test]
fn bounded_damage_restore_counters_and_invalid_bends_reject_before_mutation() {
    let mut state = DentState::default();
    assert_eq!(
        state.dent(1e-308, 1., 1e-308, 0.5, 1., None),
        Err(DamageError::Invalid)
    );
    assert_eq!(
        state,
        DentState::default(),
        "nonfinite derived damage never commits"
    );
    let mut unsupported = serde_json::to_value(car("hatch")).unwrap();
    unsupported["dents"] = json!({"blows":[],"version":0,"broken":0,"ram":true});
    assert!(
        serde_json::from_value::<Car>(unsupported).is_err(),
        "no unavailable hatch_ram body"
    );
    let mut c = car("hatch");
    let original = serde_json::to_value(&c).unwrap();
    assert_eq!(
        c.knock_dent(f64::NAN, 0., 10., None),
        Err(DamageError::Invalid)
    );
    assert_eq!(serde_json::to_value(&c).unwrap(), original);
    let valid = json!({"blows":[],"version":u64::MAX,"broken":0,"ram":false});
    c = restore_dents(c, valid);
    let original = serde_json::to_value(&c).unwrap();
    assert_eq!(c.dent_at(1., 0., 1., None), Err(DamageError::VersionLimit));
    assert_eq!(serde_json::to_value(&c).unwrap(), original);
    let blow = json!({"x":0.,"y":0.5,"z":0.,"dx":1.,"dy":0.,"dz":0.,"depth":0.1,"r":0.5});
    for records in [
        json!(vec![blow.clone(); 9]),
        json!([{ "x":0.,"y":0.,"z":0.,"dx":2.,"dy":0.,"dz":0.,"depth":0.1,"r":0.5}]),
    ] {
        assert!(
            serde_json::from_value::<DentState>(json!({"blows":records,"version":1,"broken":0}))
                .is_err()
        );
    }
    let world = World {
        bent: false,
        frame: 0,
        events: Vec::new(),
    };
    let mut c = car("hatch");
    let mut ph = Physics::new(&mut c, &world).unwrap();
    let before = ph.wheel_damage();
    assert_eq!(
        ph.bend([[f64::NAN, 0., 0.]; 4], 1),
        Err(DamageError::Invalid)
    );
    assert_eq!(ph.wheel_damage(), before);
    assert!(ph.bent_by().is_none());
    let mut bad = serde_json::to_value(car("hatch")).unwrap();
    let mut enormous = blow;
    enormous["x"] = json!(1e308);
    bad["dents"] = json!({"blows":[enormous],"version":1,"broken":0});
    let mut bad: Car = serde_json::from_value(bad).unwrap();
    let before = serde_json::to_value(&bad).unwrap();
    assert_eq!(
        bad.velocity(Controls::default(), &world, 1. / 60.),
        Err(VelocityError::Damage(DamageError::Invalid))
    );
    assert!(bad.physical.is_none());
    assert_eq!(serde_json::to_value(bad).unwrap(), before);
}
