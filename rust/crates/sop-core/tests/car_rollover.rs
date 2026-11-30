use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::{
    damage::DentState,
    driving::{Car, Controls, VelocityError, motion::*},
    play::Ground,
    rollover::{Snapshot, Step as RollStep},
    vehicle::{self, FourWheelClass},
};
use std::{cell::Cell, io::Read};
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
    setup: String,
    scene: String,
    side: Option<i8>,
    #[serde(default)]
    touch: bool,
}
#[derive(Deserialize)]
struct Initial {
    body: [f64; 11],
    braking: bool,
    roll: Option<Snapshot>,
    damage: DentState,
}
#[derive(Deserialize)]
struct Frame {
    dt: f64,
    controls: Controls,
    delta: Option<[f64; 2]>,
    impact: f64,
    rolled: Option<RollStep>,
    handoff: bool,
    height_calls: usize,
    at_calls: usize,
    events: Vec<Value>,
    body: [f64; 11],
    braking: bool,
    overturned: bool,
    roll: Option<Snapshot>,
    physical: Option<Physical>,
    damage_version: u64,
    broken: u8,
    damage: Option<DentState>,
}
#[derive(Deserialize)]
struct Physical {
    state: [f64; 5],
    tipped: bool,
    planted: bool,
    tumbling: bool,
    contacts: [bool; 4],
}
fn close(a: f64, b: f64, label: &str) {
    assert!((a - b).abs() < 1e-7, "{label}: {a}!={b}");
}
fn values(a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => close(
            a.as_f64().unwrap(),
            b.as_f64().unwrap(),
            "source notification",
        ),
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
        _ => assert_eq!(a, b),
    }
}
fn snapshot(a: Snapshot, b: Snapshot) {
    for (a, b) in [a.angle, a.rate, a.lift, a.pivot_x]
        .into_iter()
        .zip([b.angle, b.rate, b.lift, b.pivot_x])
    {
        close(a, b, "source owned rollover");
    }
    assert_eq!(a.moving, b.moving);
    assert_eq!(a.pivot, b.pivot);
}
struct World<'a> {
    d: &'a Definition,
    height_calls: Cell<usize>,
    at_calls: Cell<usize>,
    events: Vec<Value>,
}
impl Ground for World<'_> {
    fn height(&self, _: f64, y: f64) -> f64 {
        self.height_calls.set(self.height_calls.get() + 1);
        if self.d.setup == "natural" && self.d.side.unwrap() as f64 * y >= 3. {
            0.3
        } else {
            0.
        }
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        panic!("source at required")
    }
}
impl MotionWorld for World<'_> {
    fn prepare(&mut self, _: &Car, _: f64) -> Result<(), MotionError> {
        Ok(())
    }
    fn has_height(&self) -> bool {
        true
    }
    fn at(&self, _: &Car, x: f64, _: f64) -> u8 {
        self.at_calls.set(self.at_calls.get() + 1);
        if self.d.scene == "wall" && x >= 6. {
            255
        } else {
            0
        }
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
    fn knock(&mut self, c: &mut Car, e: Contact) {
        self.events.push(json!({"kind":"knock","x":e.x,"y":e.y,"speed":e.speed,"normal":e.normal,"damage":c.damage,"version":c.damage_state().unwrap().version()}));
    }
    fn crash(&mut self, c: &Car, e: Impact) {
        let kind = match e.kind {
            ImpactKind::Car => "car",
            ImpactKind::Wall => "wall",
            ImpactKind::Post => "post",
            ImpactKind::Fence => "fence",
            ImpactKind::Hedge => "hedge",
            ImpactKind::Rail => "rail",
        };
        self.events.push(json!({"kind":"crash","speed":e.speed,"type":kind,"x":e.x,"y":e.y,"mass":e.mass,"damage":c.damage,"version":c.damage_state().unwrap().version()}));
    }
}
#[test]
fn actual_car_physical_handoff_rolling_scrape_corner_damage_and_same_world_movement() {
    const CAP: usize = 32 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/car-rollover.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= CAP);
    let g: Golden = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(g.runs.len(), 243);
    let (mut steps, mut handoffs, mut corners) = (0, 0, 0);
    for run in g.runs {
        let d = run.definition;
        let b = run.initial.body;
        let car =
            Car::from_profile(vehicle::profile(d.kind, None).unwrap(), b[0], b[1], b[2]).unwrap();
        let mut wire = serde_json::to_value(car).unwrap();
        wire["rollover"] = json!(run.initial.roll);
        wire["dents"] = json!(run.initial.damage);
        wire["lean"] = json!(b[7]);
        wire["vx"] = json!(b[3]);
        wire["vy"] = json!(b[4]);
        wire["w"] = json!(b[5]);
        wire["braking"] = json!(run.initial.braking);
        let mut car: Car = serde_json::from_value(wire).unwrap();
        let mut expected_damage = run.initial.damage;
        let mut world = World {
            d: &d,
            height_calls: Cell::new(0),
            at_calls: Cell::new(0),
            events: Vec::new(),
        };
        for (frame, f) in run.frames.into_iter().enumerate() {
            steps += 1;
            if let Some([vx, vy]) = f.delta {
                car.vx += vx;
                car.vy += vy;
            }
            world.height_calls.set(0);
            world.at_calls.set(0);
            world.events.clear();
            let step = car
                .update_player(
                    &mut world,
                    PlayerInput {
                        controls: f.controls,
                        dt: f.dt,
                        touch_driving: d.touch,
                        ..PlayerInput::default()
                    },
                )
                .unwrap();
            close(
                step.impact,
                f.impact,
                &format!("{:?} {} frame{frame} source impact", d.kind, d.setup),
            );
            assert_eq!(step.handed_to_rollover, f.handoff);
            if f.handoff {
                handoffs += 1;
            }
            match (step.rollover, f.rolled) {
                (Some(a), Some(b)) => {
                    close(a.across, b.across, "source rolling side shift");
                    close(a.landing, b.landing, "source corner landing");
                    match (a.corner, b.corner) {
                        (Some(a), Some(b)) => {
                            corners += 1;
                            for (a, b) in a.into_iter().zip(b) {
                                close(a, b, "source landing corner");
                            }
                        }
                        (None, None) => {}
                        (a, b) => panic!("corner presence {a:?}!={b:?}"),
                    }
                }
                (None, None) => {}
                (a, b) => panic!("rolling phase {a:?}!={b:?}"),
            }
            let actual = [
                car.x,
                car.y,
                car.h,
                car.vx,
                car.vy,
                car.w,
                car.damage,
                car.lean(),
                car.sunk(),
                car.skid_front,
                car.skid_back,
            ];
            for (a, b) in actual.into_iter().zip(f.body) {
                close(
                    a,
                    b,
                    &format!("{:?} {} frame{frame} source body", d.kind, d.setup),
                );
            }
            assert_eq!(car.braking, f.braking);
            assert_eq!(car.overturned(), f.overturned);
            match (car.rollover(), f.roll) {
                (Some(a), Some(b)) => snapshot(a.snapshot(), b),
                (None, None) => {}
                _ => panic!("owned rollover presence"),
            };
            match (car.physical.as_ref(), f.physical) {
                (Some(a), Some(b)) => {
                    for (a, b) in [a.up(), a.still(), a.roll_angle(), a.speed(), a.spin()]
                        .into_iter()
                        .zip(b.state)
                    {
                        close(a, b, "source Physical handoff state");
                    }
                    assert_eq!(a.tipped(), b.tipped);
                    assert_eq!(a.planted(), b.planted);
                    assert_eq!(a.tumbling(), b.tumbling);
                    assert_eq!(a.contacts(), b.contacts);
                }
                (None, None) => {}
                _ => panic!("source Physics ownership"),
            }
            if let Some(state) = f.damage {
                expected_damage = state;
            }
            values(&json!(car.damage_state().unwrap()), &json!(expected_damage));
            assert_eq!(car.damage_state().unwrap().version(), f.damage_version);
            assert_eq!(car.damage_state().unwrap().broken(), f.broken);
            values(&json!(world.events), &json!(f.events));
            assert_eq!(
                world.height_calls.get(),
                f.height_calls,
                "source height ownership {:?} {} frame{frame}",
                d.kind,
                d.setup
            );
            assert_eq!(
                world.at_calls.get(),
                f.at_calls,
                "source grid ownership {:?} {} frame{frame}",
                d.kind,
                d.setup
            );
        }
    }
    assert_eq!((steps, handoffs, corners), (54810, 44, 270));
}
#[test]
fn velocity_only_helpers_refuse_owned_rollover_and_snapshot_shape_cannot_be_forged() {
    let c = Car::new(0., 0., 0.);
    let p = vehicle::profile(FourWheelClass::Hatch, None).unwrap();
    let r = sop_core::rollover::Rollover::lying(&p, 1.2).unwrap();
    let mut wire = serde_json::to_value(c).unwrap();
    wire["rollover"] = json!(r.snapshot());
    let mut car: Car = serde_json::from_value(wire.clone()).unwrap();
    struct NoQuery;
    impl Ground for NoQuery {
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("no new Physics on a rolling body")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let before = serde_json::to_value(&car).unwrap();
    assert_eq!(
        car.velocity(Controls::default(), &NoQuery, 1. / 60.),
        Err(VelocityError::RolloverActive)
    );
    assert_eq!(serde_json::to_value(car).unwrap(), before);
    wire["rollover"]["pivot"] = json!(6);
    assert!(serde_json::from_value::<Car>(wire).is_err());
    let c = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 0., 0., 0.).unwrap();
    let mut bike = serde_json::to_value(c).unwrap();
    bike["rollover"] = json!(r.snapshot());
    assert!(serde_json::from_value::<Car>(bike).is_err());
}
