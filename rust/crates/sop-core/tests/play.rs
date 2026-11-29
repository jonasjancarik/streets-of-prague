use sop_core::{
    driving::{Car, Controls},
    play::{Game, Ground},
};
struct Street;
impl Ground for Street {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, x: f64, _: f64) -> bool {
        x >= 4. || x < -10.
    }
}
#[test]
fn wall_collision_braking_and_safe_exit() {
    let mut g = Game::default();
    g.car = Car::new(0., 0., 0.);
    g.walker.x = 0.;
    g.walker.y = -2.;
    assert!(g.interact_quick(&Street));
    for _ in 0..180 {
        g.tick(
            &Street,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    assert!(g.collisions > 0);
    assert!(g.car.outline().all(|[x, y]| !Street.solid(x, y)));
    for _ in 0..300 {
        g.tick(
            &Street,
            Controls {
                handbrake: true,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    assert!(g.car.speed() < 1.);
    assert!(g.interact_quick(&Street));
    assert!(!Street.solid(g.walker.x, g.walker.y));
    let old = (g.car.x, g.car.y, g.elapsed);
    g.paused = true;
    g.tick(
        &Street,
        Controls {
            throttle: 1.,
            ..Default::default()
        },
        0.05,
    );
    assert_eq!((g.car.x, g.car.y, g.elapsed), old);
}
#[test]
fn orbit_and_entry_transition_do_not_put_camera_through_wall() {
    let mut g = Game::default();
    g.walker.x = 3.;
    g.walker.y = 0.;
    g.walker.h = 0.;
    g.car = Car::new(1., 0., 0.);
    for driving in [false, true] {
        g.driving = driving;
        g.orbit(std::f64::consts::PI, 0.);
        for _ in 0..60 {
            let c = g.camera(&Street, 1. / 60.);
            assert!(!Street.solid(c.eye[0], -c.eye[2]), "camera {:?}", c.eye);
            assert!(c.eye.iter().all(|v| v.is_finite()));
        }
    }
    g.driving = false;
    g.camera(&Street, 1. / 60.);
    assert!(g.interact_quick(&Street));
    for _ in 0..30 {
        let c = g.camera(&Street, 1. / 60.);
        assert!(!Street.solid(c.eye[0], -c.eye[2]));
    }
}
