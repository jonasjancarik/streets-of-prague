use serde::Deserialize;
use sop_core::{
    driving::Controls,
    player::{Clip, Walker, jump_height},
};
#[derive(Deserialize)]
struct State {
    dt: f64,
    input: Controls,
    knock: Option<[f64; 2]>,
    state: Walker,
    draw_height: f64,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    wall: Option<f64>,
    figure_size: f64,
    initial: serde_json::Value,
    states: Vec<State>,
}
#[derive(Deserialize)]
struct ClipInfo {
    duration: f64,
    r#loop: bool,
}
#[derive(Deserialize)]
struct Golden {
    clips: std::collections::BTreeMap<String, ClipInfo>,
    heights: Vec<[f64; 2]>,
    cases: Vec<Case>,
}
fn near(a: f64, b: f64, label: &str) {
    assert!((a - b).abs() < 1e-9, "{label}: {a} != {b}");
}
fn numbers(a: &serde_json::Value, b: &serde_json::Value, path: &str) {
    match (a, b) {
        (serde_json::Value::Number(a), serde_json::Value::Number(b)) => {
            near(a.as_f64().unwrap(), b.as_f64().unwrap(), path)
        }
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path} field count");
            for (key, a) in a {
                let b = b.get(key).unwrap_or_else(|| panic!("missing {path}.{key}"));
                numbers(a, b, &format!("{path}.{key}"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
#[test]
fn source_player_motion_jump_clock_knock_and_getup() {
    let bytes = include_bytes!("../../../tests/fixtures/player.json");
    let g: Golden = serde_json::from_slice(bytes).unwrap();
    for (name, info) in &g.clips {
        let clip: Clip = serde_json::from_value(serde_json::Value::String(name.clone())).unwrap();
        near(clip.duration(), info.duration, name);
        assert_eq!(clip.as_str(), name);
        assert_eq!(clip.looping(), info.r#loop);
    }
    for [t, h] in g.heights {
        near(jump_height(t, 1.1), h, "source jumpHeight");
    }
    for c in g.cases {
        let mut w: Walker = serde_json::from_value(c.initial).unwrap();
        for (i, e) in c.states.into_iter().enumerate() {
            if let Some([vx, vy]) = e.knock {
                w.knock(vx, vy);
            }
            w.update(e.dt, e.input, c.figure_size, |x, y| {
                [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
                    .iter()
                    .any(|p| {
                        c.wall
                            .is_some_and(|wall| x + p[0] >= wall || !y.is_finite())
                    })
            });
            let label = format!("{} step {i}", c.name);
            numbers(
                &serde_json::to_value(&w).unwrap(),
                &serde_json::to_value(&e.state).unwrap(),
                &label,
            );
            near(w.phase, w.animation.phase, &label);
            near(
                2. + 0.03 * w.x + 0.02 * w.y + w.visual_offset(),
                e.draw_height,
                &label,
            );
        }
    }
}

#[test]
fn game_jump_is_a_captured_arc_and_pause_preserves_action_state() {
    use sop_core::{
        driving::Car,
        play::{Game, Ground},
    };
    struct Flat;
    impl Ground for Flat {
        fn height(&self, _: f64, _: f64) -> f64 {
            4.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let mut g = Game::default();
    g.car = Car::new(30., 30., 0.);
    g.walker = Walker::default();
    g.tick(
        &Flat,
        Controls {
            jump: true,
            ..Default::default()
        },
        1. / 60.,
    );
    assert_eq!(g.walker.animation.name, Clip::Jump);
    assert_eq!(g.walker.z, 0.);
    let mut peak = 0_f64;
    let mut planted_before_done = false;
    for _ in 0..60 {
        g.tick(&Flat, Controls::default(), 1. / 60.);
        peak = peak.max(g.walker.z);
        planted_before_done |=
            g.walker.jumping() && g.walker.animation.t > 16. / 24. && g.walker.z == 0.;
    }
    assert!(peak > 1.09 && peak <= 1.1);
    assert!(planted_before_done);
    assert_eq!(g.walker.animation.name, Clip::Idle);
    g.walker.knock(4., -2.);
    g.paused = true;
    let before = serde_json::to_value(&g.walker).unwrap();
    g.tick(
        &Flat,
        Controls {
            jump: true,
            throttle: 1.,
            ..Default::default()
        },
        0.05,
    );
    assert_eq!(serde_json::to_value(&g.walker).unwrap(), before);
}

#[test]
fn camera_uses_source_view_specific_jump_and_perch_lift() {
    use sop_core::play::{Game, Ground, View};
    struct Flat;
    impl Ground for Flat {
        fn height(&self, _: f64, _: f64) -> f64 {
            4.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    for (view, lift) in [
        (View::Third, 0.4 + 0.35 * 0.9),
        (View::Eye, 1.3),
        (View::Overhead, 0.),
    ] {
        let mut a = Game::default();
        a.view = view;
        a.walker = Walker::default();
        let mut b = a.clone();
        b.walker.z = 0.9;
        b.walker.perch = 0.4;
        let floor = a.camera(&Flat, 0.);
        let jumped = b.camera(&Flat, 0.);
        near(jumped.eye[1] - floor.eye[1], lift, "camera lift");
        near(
            jumped.target[1] - floor.target[1],
            lift,
            "camera target lift",
        );
    }
}

#[test]
fn old_mvp_commands_and_walker_snapshots_keep_default_new_motion_fields() {
    let ctl: Controls =
        serde_json::from_str(r#"{"throttle":1,"steer":0,"run":true,"handbrake":false}"#).unwrap();
    assert!(!ctl.jump && !ctl.strafe && ctl.aim.is_none());
    let w: Walker = serde_json::from_str(r#"{"x":2,"y":3,"h":1,"speed":0,"phase":0}"#).unwrap();
    assert_eq!(w.visual_offset(), 0.);
    assert_eq!(w.animation.name, Clip::Idle);
}
