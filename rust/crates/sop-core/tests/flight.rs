use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::{
    driving::Controls,
    flight::{Flight, FlightPose, MotionOptions, PlayerOutcomes},
    play::Ground,
    player::Walker,
    support::{ROOFTOP, Support},
};
#[derive(Deserialize)]
struct Region {
    r#box: [f64; 4],
    height: f64,
    #[serde(default)]
    level: i32,
}
#[derive(Deserialize)]
struct Surface {
    height: f64,
    deck: i32,
    wet: bool,
    roofs: Vec<Region>,
    walls: Vec<[f64; 4]>,
    levels: Vec<Region>,
}
fn on(b: [f64; 4], x: f64, y: f64) -> bool {
    x >= b[0] && y >= b[1] && x < b[2] && y < b[3]
}
impl Ground for Surface {
    fn height(&self, x: f64, _: f64) -> f64 {
        if self.deck == 0 && x < 0. {
            self.height
        } else {
            0.
        }
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.walls.iter().any(|b| on(*b, x, y)) || (self.wet && x >= 0.)
    }
    fn water_at(&self, x: f64, _: f64) -> Option<bool> {
        Some(self.wet && x >= 0.)
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        if self.wet && x >= 0. {
            -1.
        } else {
            self.height(x, y)
        }
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        self.roofs
            .iter()
            .filter(|r| on(r.r#box, x, y))
            .map(|r| r.height)
            .fold(f64::NEG_INFINITY, f64::max)
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        if level == 0 {
            self.height(x, y)
        } else if level == ROOFTOP {
            self.rooftop_at(x, y)
        } else {
            self.levels
                .iter()
                .find(|l| l.level == level && on(l.r#box, x, y))
                .map_or(f64::NAN, |l| l.height)
        }
    }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        for l in &self.levels {
            if on(l.r#box, x, y) {
                visit(l.level, l.height);
            }
        }
    }
    fn has_levels(&self, _: f64, _: f64) -> bool {
        !self.levels.is_empty()
    }
    fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        if level == ROOFTOP {
            return if (self.rooftop_at(x, y) - z).abs() <= 1.5 {
                0
            } else {
                255
            };
        }
        let base = self.base_cell(x, y);
        if level == 0 && base == 0 {
            return 0;
        }
        if self
            .levels
            .iter()
            .any(|l| on(l.r#box, x, y) && (l.height - z).abs() < 1.5)
        {
            return 0;
        }
        if level != 0 {
            return if base == 0 && (self.height(x, y) - z).abs() < 1.5 {
                0
            } else {
                255
            };
        }
        base
    }
}
#[derive(Deserialize)]
struct Case {
    name: String,
    fps: f64,
    data: Surface,
    initial: Value,
    states: Vec<State>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct State {
    input: Controls,
    knock: Option<[f64; 2]>,
    flight: Option<Flight>,
    pose: FlightPose,
    walker: Value,
    outcomes: PlayerOutcomes,
    draw_height: f64,
}
fn compare(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-9,
            "{path}: {a}!={b}"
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
fn source_ledge_flight_roofs_water_wing_pose_and_landing_outcomes() {
    let fixture: Golden =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/flight.json")).unwrap();
    let mut seen_splash = false;
    let mut separate_return = false;
    let mut seen_harm = false;
    let mut seen_roof = false;
    let mut seen_open = false;
    for c in fixture.cases {
        let mut w: Walker = serde_json::from_value(c.initial.clone()).unwrap();
        let mut support = Support::default();
        support.place(
            &c.data,
            w.x,
            w.y,
            c.initial["level"].as_i64().unwrap() as i32,
        );
        for (i, s) in c.states.into_iter().enumerate() {
            if let Some([vx, vy]) = s.knock {
                w.knock(vx, vy);
            }
            let collision = support.clone();
            let view = collision.view(&c.data);
            let origin = w.flight;
            let (outcomes, landing) = w.try_update_swept(
                1. / c.fps,
                s.input,
                &mut support,
                &c.data,
                |x, y| {
                    [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
                        .iter()
                        .any(|d| view.solid(x + d[0], y + d[1]))
                },
                MotionOptions {
                    figure_size: 1.,
                    allow_deploy: true,
                },
            ).unwrap();
            assert_eq!(landing.is_some(),outcomes.landed);
            if let Some(l)=landing {
                let f=origin.unwrap();
                assert_eq!(l.water,outcomes.splash);
                assert_eq!(l.flight.helicopter,f.helicopter);
                assert_eq!(outcomes.helicopter_landing.is_some(),f.helicopter);
                assert!(l.flight.height<=l.point[2]);
                if l.water && !f.helicopter {
                    assert_eq!([w.x,w.y],[f.from_x,f.from_y]);
                    separate_return |= (l.point[0]-w.x).hypot(l.point[1]-w.y)>1.;
                } else if !l.water {
                    assert_eq!([w.x,w.y],[l.point[0],l.point[1]]);
                }
            }
            let label = format!("{} step{i}", c.name);
            compare(
                &serde_json::to_value(w.flight).unwrap(),
                &serde_json::to_value(s.flight).unwrap(),
                &label,
            );
            compare(
                &serde_json::to_value(w.flight_pose).unwrap(),
                &serde_json::to_value(s.pose).unwrap(),
                &label,
            );
            compare(
                &serde_json::to_value(outcomes).unwrap(),
                &serde_json::to_value(s.outcomes).unwrap(),
                &label,
            );
            let mut actual = serde_json::to_value(&w).unwrap();
            for key in ["base_scale", "flight", "flight_pose"] {
                actual.as_object_mut().unwrap().remove(key);
            }
            actual["level"] = json!(support.level);
            actual["gz"] = json!(support.height);
            compare(&actual, &s.walker, &label);
            let height = support.view(&c.data).height(w.x, w.y) + w.visual_offset();
            assert!(
                (height - s.draw_height).abs() < 1e-9,
                "{label} draw {height} source{}",
                s.draw_height
            );
            seen_splash |= outcomes.splash;
            seen_harm |= outcomes.hurt_points > 0.;
            seen_roof |= support.level == Some(ROOFTOP);
            seen_open |= w.flight.is_some_and(|f| f.open);
        }
    }
    assert!(separate_return && seen_splash && seen_harm && seen_roof && seen_open);
}

struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
    fn water_at(&self, _: f64, _: f64) -> Option<bool> {
        Some(false)
    }
}
fn airborne(height: f64) -> Walker {
    let mut w = Walker {
        x: 0.,
        y: 0.,
        z: height,
        vx: 3.6,
        ..Default::default()
    };
    w.flight = Some(Flight {
        helicopter:false,
        height,
        peak: height,
        vz: 0.,
        inflation: 0.,
        open: false,
        from_x: -2.,
        from_y: 0.,
        deck: 0,
    });
    w.animation.play(sop_core::player::Clip::Jump, true, 0.06);
    w
}
#[test]
fn live_deployment_is_gated_and_landing_outcomes_do_not_replay() {
    use sop_core::{driving::Car, play::Game};
    let mut a = Game::default();
    a.car = Car::new(30., 30., 0.);
    a.walker = airborne(30.);
    let mut b = a.clone();
    assert!(!a.interact(&Flat));
    assert!(!a.interact_quick(&Flat));
    a.tick(
        &Flat,
        Controls {
            jump: true,
            ..Default::default()
        },
        0.05,
    );
    b.tick(&Flat, Controls::default(), 0.05);
    compare(
        &serde_json::to_value(&a.walker).unwrap(),
        &serde_json::to_value(&b.walker).unwrap(),
        "live deployment gate",
    );
    assert!(!a.walker.flight.unwrap().open);
    assert!(!a.walker.flight_pose.canopy_visible);
    let mut ready = b.clone();
    ready.tick_with_options(
        &Flat,
        Controls {
            jump: true,
            ..Default::default()
        },
        0.05,
        sop_core::play::PlayOptions {
            canopy_ready: true,
            ..Default::default()
        },
    );
    assert!(ready.walker.flight.unwrap().open);
    assert!(ready.walker.flight_pose.canopy_visible);
    for _ in 0..100 {
        if a.player_outcomes.landed {
            break;
        }
        a.tick(&Flat, Controls::default(), 0.05);
    }
    assert!(a.player_outcomes.landed);
    assert_eq!(a.player_outcomes.hurt_points, 100.);
    assert!(!a.player_outcomes.splash);
    assert!(a.walker.flight.is_none());
    assert_eq!(a.walker.z, 0.);
    a.tick(&Flat, Controls::default(), 0.05);
    assert!(!a.player_outcomes.landed);
    assert_eq!(a.player_outcomes.hurt_points, 0.);
    a.reset();
    assert!(a.walker.flight.is_none());
    assert!(!a.player_outcomes.landed);
}
#[test]
fn unready_flight_and_ledge_queries_rollback_without_sampling_absent_ground() {
    struct MissingAhead;
    impl Ground for MissingAhead {
        fn ready(&self, x: f64, _: f64) -> bool {
            x <= 0.
        }
        fn height(&self, x: f64, _: f64) -> f64 {
            assert!(x <= 0.);
            10.
        }
        fn solid(&self, x: f64, _: f64) -> bool {
            assert!(x <= 0.);
            false
        }
    }
    let options = MotionOptions {
        figure_size: 1.,
        allow_deploy: true,
    };
    let mut support = Support::default();
    support.place(&MissingAhead, 0., 0., 0);
    let mut w = airborne(30.);
    let before = serde_json::to_value(&w).unwrap();
    let event = w.update_world(
        0.05,
        Controls {
            jump: true,
            ..Default::default()
        },
        &mut support,
        &MissingAhead,
        |_, _| panic!("flight never uses ground blocker"),
        options,
    );
    assert_eq!(before, serde_json::to_value(&w).unwrap());
    assert!(!event.landed);
    assert_eq!(event.hurt_points, 0.);
    let mut w = airborne(10.);
    w.flight = None;
    w.x = -0.2;
    w.z = 0.9;
    w.speed = 3.6;
    w.animation.t = 0.4;
    support.place(&MissingAhead, w.x, w.y, 0);
    let before = serde_json::to_value(&w).unwrap();
    w.update_world(
        0.05,
        Controls {
            throttle: 1.,
            ..Default::default()
        },
        &mut support,
        &MissingAhead,
        |_, _| panic!("missing ledge probe stops step"),
        options,
    );
    assert_eq!(before, serde_json::to_value(&w).unwrap());
    struct MissingWaterHeight;
    impl Ground for MissingWaterHeight {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            true
        }
        fn water_at(&self, _: f64, _: f64) -> Option<bool> {
            Some(true)
        }
        // Default NaN explicitly marks unavailable water-side height.
    }
    let mut w = airborne(10.);
    let before = serde_json::to_value(&w).unwrap();
    w.update_world(
        0.05,
        Controls::default(),
        &mut support,
        &MissingWaterHeight,
        |_, _| false,
        options,
    );
    assert_eq!(before, serde_json::to_value(&w).unwrap());
}
#[test]
fn airborne_camera_uses_full_height_and_ignores_ground_walls_below() {
    use sop_core::play::{Game, View};
    struct WallBelow;
    impl Ground for WallBelow {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            true
        }
    }
    let mut game = Game::default();
    game.walker = airborne(10.);
    game.view = View::Third;
    let camera = game.camera(&WallBelow, 1. / 60.);
    assert!((camera.eye[0] + 3.6).abs() < 1e-9);
    assert!((camera.eye[1] - (10. + 1.75 + 0.035 + 0.79)).abs() < 1e-9);
    game.view = View::Eye;
    let camera = game.camera(&WallBelow, 1. / 60.);
    assert_eq!(camera.eye[1], 11.6);
    game.view = View::Overhead;
    let camera = game.camera(&WallBelow, 1. / 60.);
    assert_eq!(camera.eye[1], 110.);
}
