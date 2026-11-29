use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::{
    boarding::Boarding,
    driving::Car,
    player::{Clip, Walker},
};

struct Flat;
impl sop_core::play::Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn beside_game() -> sop_core::play::Game {
    let mut g = sop_core::play::Game::default();
    g.car = Car::new(0., 0., 0.);
    let [x, y] = g
        .car
        .interaction_vehicle()
        .beside(g.car.interaction_geometry.doors[0], 0.55);
    g.walker = Walker {
        x,
        y,
        ..Default::default()
    };
    g
}
#[test]
fn timed_host_flow_suppresses_controls_and_switches_occupancy_at_actual_hooks() {
    use sop_core::driving::Controls;
    let mut a = beside_game();
    let mut b = a.clone();
    assert!(a.interact(&Flat));
    assert!(b.interact(&Flat));
    assert!(a.boarding.walking());
    assert!(!a.driving);
    // The second E only cancels while walking, before the latch begins.
    let mut cancel = a.clone();
    assert!(cancel.interact(&Flat));
    assert!(!cancel.boarding.active());
    let input = Controls {
        throttle: 1.,
        steer: 1.,
        jump: true,
        run: true,
        ..Default::default()
    };
    for _ in 0..80 {
        a.tick(&Flat, input, 1. / 60.);
        b.tick(&Flat, Controls::default(), 1. / 60.);
        compare(
            &serde_json::to_value(&a.walker).unwrap(),
            &serde_json::to_value(&b.walker).unwrap(),
            "scripted input",
        );
        assert_eq!(a.car.vx, b.car.vx);
        assert_eq!(a.car.vy, b.car.vy);
        if !a.boarding.active() {
            break;
        }
        if !a.boarding.walking() {
            let p = serde_json::to_value(a.boarding.play).unwrap();
            assert!(a.interact(&Flat));
            assert_eq!(p, serde_json::to_value(a.boarding.play).unwrap());
        }
    }
    assert!(a.driving);
    assert!(!a.boarding.active());
    assert_eq!(a.walker.base_scale, 1.35);
    assert!(a.interact(&Flat));
    assert!(a.driving);
    assert!(a.boarding.active());
    for _ in 0..9 {
        a.tick(&Flat, input, 1. / 60.);
        assert!(a.driving);
    }
    a.tick(&Flat, input, 1. / 60.);
    assert!(!a.driving);
    assert_eq!(a.walker.base_scale, 1.);
    assert_eq!(a.walker.animation.name, Clip::Getin);
    // This step only changes the reverse clock; crossfade weight is source zero.
    a.tick(&Flat, input, 1. / 60.);
    assert_eq!(a.walker.animation.w, 0.);
    for _ in 0..30 {
        if !a.boarding.active() {
            break;
        }
        a.tick(&Flat, input, 1. / 60.);
    }
    assert!(!a.boarding.active());
    assert_eq!(a.walker.animation.name, Clip::Idle);
    assert_eq!(a.walker.animation.t, 0.);
    assert_eq!(a.walker.base_scale, 1.35);
    // Simulation does not advance cosmetic hinges; render advance does.
    assert!(a.car.door.is_some());
    let before = a.car.door;
    a.paused = true;
    a.tick(&Flat, input, 0.05);
    assert_eq!(a.car.door, before);
    a.advance_presentation(0.3);
    assert!(a.car.door.is_none());
}
#[test]
fn knock_streaming_wait_reset_and_old_save_defaults_preserve_transition_contract() {
    use sop_core::{
        driving::Controls,
        play::{Game, Ground},
    };
    struct MissingDoor;
    impl Ground for MissingDoor {
        fn ready(&self, _: f64, y: f64) -> bool {
            y < 1.
        }
        fn height(&self, _: f64, y: f64) -> f64 {
            assert!(y < 1.);
            0.
        }
        fn solid(&self, _: f64, y: f64) -> bool {
            assert!(y < 1.);
            false
        }
    }
    let mut g = beside_game();
    assert!(g.interact(&Flat));
    let before = serde_json::to_value(&g).unwrap();
    g.tick(&MissingDoor, Controls::default(), 0.05);
    assert_eq!(before, serde_json::to_value(&g).unwrap());
    g.tick(&Flat, Controls::default(), 0.05);
    assert!(g.boarding.active());
    // Knock cancels on the next source step; that step must not advance Fall.
    g.walker.knock(2., -1.);
    let down = g.walker.down;
    let time = g.walker.animation.t;
    g.tick(&Flat, Controls::default(), 0.05);
    assert!(!g.boarding.active());
    assert_eq!(g.walker.down, down);
    assert_eq!(g.walker.animation.t, time);
    assert_eq!(g.walker.base_scale, 1.35);
    let mut saved = serde_json::to_value(Game::default()).unwrap();
    saved.as_object_mut().unwrap().remove("boarding");
    saved["car"].as_object_mut().unwrap().remove("door");
    saved["walker"]
        .as_object_mut()
        .unwrap()
        .remove("base_scale");
    let old: Game = serde_json::from_value(saved).unwrap();
    assert!(!old.boarding.active());
    assert!(old.car.door.is_none());
    assert_eq!(old.walker.base_scale, 1.35);
    let mut restored: Game = serde_json::from_value(before).unwrap();
    assert!(restored.boarding.active());
    restored.reset();
    assert!(!restored.boarding.active());
    assert!(restored.car.door.is_none());
    assert_eq!(restored.walker.base_scale, 1.35);
}
#[derive(Deserialize)]
struct Golden {
    clips: Value,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    fps: f64,
    door: u8,
    driver: bool,
    shared: bool,
    out: bool,
    initial: Value,
    figure_size: f64,
    states: Vec<State>,
}
#[derive(Deserialize)]
struct State {
    change: Value,
    events: Vec<Value>,
    play: Value,
    entry_driver: bool,
    door_state: Option<[f32; 8]>,
    shut: u8,
    car: Value,
    walker: Walker,
}
fn compare(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-9,
            "{path}: {a} != {b}"
        ),
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (k, a) in a {
                compare(a, &b[k], &format!("{path}.{k}"));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{i}]"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
#[test]
fn source_getin_approach_actions_timing_hooks_cancellation_and_float32_doors() {
    let fixture: Golden =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/boarding.json")).unwrap();
    for (name, info) in fixture.clips.as_object().unwrap() {
        let clip: Clip = serde_json::from_value(json!(name)).unwrap();
        assert_eq!(clip.as_str(), name);
        assert_eq!(clip.duration(), info["duration"].as_f64().unwrap());
        assert_eq!(clip.looping(), info["loop"].as_bool().unwrap());
    }
    for c in fixture.cases {
        let mut initial =
            json!({"x":3.,"y":0.,"h":3.,"z":0.4,"speed":2.,"vx":2.,"vy":1.,"perch":0.3});
        initial
            .as_object_mut()
            .unwrap()
            .extend(c.initial.as_object().unwrap().clone());
        let mut w: Walker = serde_json::from_value(initial).unwrap();
        let mut car = Car::new(0., 0., 0.);
        let mut b = Boarding::default();
        if c.out {
            let door = car.interaction_geometry.doors[(c.door - 1) as usize];
            assert!(b.exit(&car, door));
            car.open_door(door.n, true);
        } else {
            b.enter(
                &w,
                car.interaction_geometry.doors[(c.door - 1) as usize],
                c.driver,
            );
        }
        for (i, s) in c.states.into_iter().enumerate() {
            if let Some(patch) = s.change.get("car") {
                let mut v = serde_json::to_value(&car).unwrap();
                v.as_object_mut()
                    .unwrap()
                    .extend(patch.as_object().unwrap().clone());
                car = serde_json::from_value(v).unwrap();
            }
            if let Some(knock) = s.change.get("knock") {
                w.knock(knock[0].as_f64().unwrap(), knock[1].as_f64().unwrap());
            }
            let previous = b.open_doors.clone();
            let e = if s.change["cancel"].as_bool() == Some(true) {
                b.cancel(&car, &mut w)
            } else {
                b.update(&mut car, &mut w, 1. / c.fps, c.figure_size, |_| c.shared)
            };
            for n in 1..=4 {
                let on = b.open_doors.contains(&n);
                if on != previous.contains(&n) {
                    car.open_door(n, on);
                }
            }
            let shut = car.swing_doors(1. / c.fps);
            let mut events = Vec::new();
            if let Some(pulled) = e.evicted {
                events.push(json!({"evicted":pulled}));
            }
            if e.seated {
                events.push(json!({"seated":true}));
            }
            if let Some(at) = e.left {
                events.push(json!({"left":at}));
            }
            let label = format!("{} step {i}", c.name);
            compare(&serde_json::to_value(b.play).unwrap(), &s.play, &label);
            assert_eq!(events, s.events, "{label}");
            assert_eq!(b.entry_driver, s.entry_driver, "{label}");
            assert_eq!(car.door, s.door_state, "{label}");
            assert_eq!(shut, s.shut, "{label}");
            compare(
                &json!({"x":car.x,"y":car.y,"h":car.h,"vx":car.vx,"vy":car.vy,"w":car.w}),
                &s.car,
                &label,
            );
            compare(
                &serde_json::to_value(&w).unwrap(),
                &serde_json::to_value(&s.walker).unwrap(),
                &label,
            );
        }
    }
}
