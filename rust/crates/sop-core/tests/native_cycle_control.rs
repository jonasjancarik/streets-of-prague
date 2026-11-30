//! Reuse the existing actual TS Car.update corpus; this qualifies NativeKnown
//! unobstructed movement, not the missing full source collision registry.
use sop_core::{
    driving::{Car, Controls},
    play::{Game, Ground, native_car},
    support::Support,
    two_wheel::{Kind, Tuning},
    vehicle::RoadConditions,
};
use std::io::Read;
struct Plane {
    grade: f64,
    level: f64,
}
impl Ground for Plane {
    fn height(&self, x: f64, _: f64) -> f64 {
        self.grade * x + self.level
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a}!={b}");
}
#[test]
fn native_controlled_cycles_reuse_actual_source_velocity_and_plane_travel() {
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../tests/fixtures/car-motion.json.gz")[..])
        .read_to_end(&mut bytes)
        .unwrap();
    let f: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let mut cases = 0;
    for case in f["cases"].as_array().unwrap() {
        let d = &case["definition"];
        if d["scene"] != "plane" || !matches!(d["kind"].as_str(), Some("bike" | "moto")) {
            continue;
        }
        let kind = if d["kind"] == "bike" {
            Kind::Bike
        } else {
            Kind::Moto
        };
        let initial = &case["initial"]["body"];
        let mut car = Car::from_two_wheel(
            kind,
            initial[0].as_f64().unwrap(),
            initial[1].as_f64().unwrap(),
            initial[2].as_f64().unwrap(),
        )
        .unwrap();
        car.vx = initial[3].as_f64().unwrap();
        car.vy = initial[4].as_f64().unwrap();
        car.w = initial[5].as_f64().unwrap();
        let plane = Plane {
            grade: d["grade"].as_f64().unwrap_or(0.),
            level: d["level"].as_f64().unwrap_or(0.),
        };
        let mut support = Support::default();
        support.track(&plane, car.x, car.y);
        let conditions = RoadConditions {
            wet: d["wet"].as_f64().unwrap_or(0.),
            snow: d["snow"].as_f64().unwrap_or(0.),
            street_snow: d["street_snow"].as_f64().unwrap_or(0.),
            driven: true,
        };
        let tuning = d
            .get("tuning")
            .map(|v| serde_json::from_value::<Tuning>(v.clone()).unwrap())
            .unwrap_or_default();
        for frame in case["frames"].as_array().unwrap() {
            let controls: Controls = serde_json::from_value(frame["controls"].clone()).unwrap();
            let step = native_car::advance_on(
                &mut car,
                &mut support,
                &plane,
                Some(controls),
                frame["dt"].as_f64().unwrap(),
                conditions,
                tuning,
            )
            .unwrap();
            assert!(car.physical.is_none() && car.four_wheel().is_none());
            if let Some(state) = frame.get("state") {
                for (value, expected) in [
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
                .zip(state["body"].as_array().unwrap())
                {
                    close(value, expected.as_f64().unwrap());
                }
                close(car.lean(), state["lean"].as_f64().unwrap());
                assert_eq!(car.braking, state["braking"].as_bool().unwrap());
                assert_eq!(
                    car.two_wheel().unwrap().pedaling,
                    state["pedaling"].as_bool().unwrap()
                );
                assert_eq!(serde_json::to_value(step.fall).unwrap(), state["fall"]);
            }
        }
        // The next actual null-control source update clears the riding solver.
        native_car::advance(&mut car, &mut support, &plane, None, 1. / 60.).unwrap();
        assert!(car.two_wheel().unwrap().wheels.is_none());
        assert!(!car.two_wheel().unwrap().pedaling);
        cases += 1;
    }
    assert_eq!(cases, 20);
}
#[test]
fn game_dispatches_tagged_cycle_and_rejects_bad_or_missing_support_cleanly() {
    let plane = Plane {
        grade: 0.,
        level: 4.,
    };
    let mut game = Game::default();
    game.car = Car::from_two_wheel(Kind::Bike, 0., 0., 0.).unwrap();
    game.driving = true;
    game.refresh_support(&plane);
    for _ in 0..60 {
        game.tick(
            &plane,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    assert!(game.car.x > 0. && game.car.physical.is_none());
    assert!(game.car.two_wheel().unwrap().wheels.is_some());
    let before = serde_json::to_value(&game.car).unwrap();
    assert_eq!(
        native_car::advance_on(
            &mut game.car,
            &mut game.car_support,
            &plane,
            Some(Controls {
                cap: Some(f64::NAN),
                ..Default::default()
            }),
            1. / 60.,
            Default::default(),
            Default::default()
        )
        .unwrap_err(),
        native_car::Error::Invalid
    );
    assert_eq!(serde_json::to_value(&game.car).unwrap(), before);
    struct Missing;
    impl Ground for Missing {
        fn ready(&self, _: f64, _: f64) -> bool {
            false
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("missing support sampled")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            panic!("missing collision sampled")
        }
    }
    assert_eq!(
        native_car::advance_on(
            &mut game.car,
            &mut game.car_support,
            &Missing,
            Some(Controls::default()),
            1. / 60.,
            Default::default(),
            Default::default()
        )
        .unwrap_err(),
        native_car::Error::Unready
    );
    assert_eq!(serde_json::to_value(&game.car).unwrap(), before);
}
#[test]
fn opted_in_onfoot_actor_continues_while_only_distant_original_car_is_held() {
    struct Local;
    impl Ground for Local {
        fn ready(&self, x: f64, _: f64) -> bool {
            x < 10.
        }
        fn height(&self, x: f64, _: f64) -> f64 {
            assert!(x < 10., "held car sampled missing support");
            4.
        }
        fn solid(&self, x: f64, _: f64) -> bool {
            assert!(x < 10., "held car sampled missing collision");
            false
        }
    }
    let flat = Plane {
        grade: 0.,
        level: 4.,
    };
    let mut game = Game::default();
    game.car = Car::new(100., 0., 0.);
    game.walker.x = 0.;
    game.walker.y = 0.;
    game.walker.h = 0.;
    game.refresh_support(&flat);
    game.car.vx = 2.;
    let car_pose = (game.car.x, game.car.y, game.car.origin, game.car.axes);
    let support = serde_json::to_value(&game.car_support).unwrap();
    let options = sop_core::play::PlayOptions {
        actor_local_parked_car: true,
        ..Default::default()
    };
    assert!(!game.step_ready(&Local, 1. / 60.));
    game.tick(
        &Local,
        Controls {
            throttle: 1.,
            ..Default::default()
        },
        1. / 60.,
    );
    assert_eq!(game.elapsed, 0.);
    assert_eq!(game.car.vx, 2.);
    assert!(game.step_ready_with_options(&Local, 1. / 60., options));
    game.tick_with_options(
        &Local,
        Controls {
            throttle: 1.,
            ..Default::default()
        },
        1. / 60.,
        options,
    );
    assert!(game.walker.x > 0. && game.elapsed > 0. && game.car_held);
    assert_eq!(
        (game.car.x, game.car.y, game.car.origin, game.car.axes),
        car_pose
    );
    assert_eq!(serde_json::to_value(&game.car_support).unwrap(), support);
    assert_eq!((game.car.vx, game.car.vy, game.car.w), (0., 0., 0.));
    game.driving = true;
    assert!(game.requires_car_support(options));
    assert!(!game.step_ready_with_options(&Local, 1. / 60., options));
    game.driving = false;
    game.tick_with_options(&flat, Controls::default(), 1. / 60., options);
    assert!(!game.car_held);
    game.car.h = f64::NAN;
    assert!(
        !game.step_ready_with_options(&Local, 1. / 60., options),
        "invalid body is not a streaming hold"
    );
    game.paused = true;
    struct NoQueries;
    impl Ground for NoQueries {
        fn ready(&self, _: f64, _: f64) -> bool {
            panic!("paused legacy admission queried world")
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!()
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            panic!()
        }
    }
    assert!(!game.step_ready(&NoQueries, 1. / 60.));
}
