use serde::Deserialize;
use sop_core::{
    driving::{Car, Controls},
    play::{Game, Ground, View},
    player::Walker,
};
#[derive(Deserialize)]
struct Case {
    view: View,
    flight: bool,
    down: f64,
    yaw: f64,
    input: Controls,
    controls: Controls,
    h: f64,
    remaining_yaw: f64,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
#[test]
fn source_street_views_compose_aim_strafe_and_deferred_look() {
    let fixture: Golden = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/player-controls.json"
    ))
    .unwrap();
    for c in fixture.cases {
        let mut g = Game::default();
        g.view = c.view;
        g.walker.h = 0.7;
        g.walker.down = c.down;
        if c.flight {
            g.walker.flight = Some(sop_core::flight::Flight {
                helicopter:false,
                height: 10.,
                peak: 10.,
                vz: 1.,
                inflation: 0.,
                open: false,
                from_x: 0.,
                from_y: 0.,
                deck: 0,
            });
        }
        g.orbit(c.yaw, 0.);
        let actual = g.on_foot_controls(c.input);
        assert!((g.walker.h - c.h).abs() < 1e-12);
        let mut expected = serde_json::to_value(c.controls).unwrap();
        let mut actual = serde_json::to_value(actual).unwrap();
        for key in ["throttle", "steer"] {
            let a = actual[key].as_f64().unwrap();
            let b = expected[key].as_f64().unwrap();
            assert!((a - b).abs() < 1e-12);
            actual.as_object_mut().unwrap().remove(key);
            expected.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(actual, expected);
        // Consumed look affects the camera only when it has not already turned the body.
        let h = g.walker.h;
        g.walker.down = 0.;
        g.on_foot_controls(Controls::default());
        if c.view != View::Overhead {
            assert!((g.walker.h - h - c.remaining_yaw).abs() < 1e-12);
        }
    }
}
#[test]
fn tick_uses_the_shared_controller_and_preserves_driving_steering() {
    struct Flat;
    impl Ground for Flat {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    for view in [View::Third, View::Eye, View::Overhead] {
        let mut g = Game::default();
        g.view = view;
        g.walker = Walker::default();
        g.car = Car::new(30., 30., 0.);
        g.tick(
            &Flat,
            Controls {
                steer: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
        if view == View::Overhead {
            assert!(g.walker.h > 0.);
            assert_eq!(g.walker.side, 0.);
        } else {
            assert_eq!(g.walker.h, 0.);
            assert!(g.walker.y > 0.);
        }
    }
    let mut a = Game::default();
    a.driving = true;
    a.car = Car::new(0., 0., 0.);
    let mut b = a.clone();
    a.view = View::Third;
    b.view = View::Overhead;
    for _ in 0..60 {
        let input = Controls {
            throttle: 1.,
            steer: 0.3,
            ..Default::default()
        };
        a.tick(&Flat, input, 1. / 60.);
        b.tick(&Flat, input, 1. / 60.);
    }
    assert_eq!((a.car.x, a.car.y, a.car.h), (b.car.x, b.car.y, b.car.h));
}
