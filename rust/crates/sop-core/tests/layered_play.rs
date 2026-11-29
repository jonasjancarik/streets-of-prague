use sop_core::{
    driving::{Car, Controls},
    play::{Game, Ground},
    support::Hint,
};
struct Bridge;
impl Ground for Bridge {
    fn height(&self, x: f64, _: f64) -> f64 {
        if x > 20. { 5. } else { 0. }
    }
    fn solid(&self, x: f64, _: f64) -> bool {
        (6.0..20.).contains(&x)
    }
    fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        if l == 0 {
            self.height(x, y)
        } else if l == 1 && (0.0..=24.).contains(&x) {
            (x / 2.).min(5.)
        } else {
            f64::NAN
        }
    }
    fn each_level(&self, x: f64, y: f64, f: &mut dyn FnMut(i32, f64)) {
        let h = self.level_height(x, y, 1);
        if h.is_finite() {
            f(1, h);
        }
    }
    fn has_levels(&self, _: f64, _: f64) -> bool {
        true
    }
    fn cell_at(&self, x: f64, y: f64, l: i32, _: f64) -> u8 {
        if l == 1 && self.level_height(x, y, 1).is_finite() {
            0
        } else {
            u8::from(self.solid(x, y)) * 255
        }
    }
}
fn game() -> Game {
    let mut g = Game::default();
    g.car = Car::new(-7., 8., 0.);
    g.walker.x = -2.;
    g.walker.y = 0.;
    g.walker.h = 0.;
    g
}
#[test]
fn walking_tracks_a_ramp_over_water_then_returns_to_ground() {
    let mut g = game();
    let mut deck = false;
    for _ in 0..600 {
        g.tick(
            &Bridge,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
        if (8.0..18.).contains(&g.walker.x) {
            assert_eq!(g.walker_support.level, Some(1));
            assert_eq!(g.walker_support.height, Some(5_f64.min(g.walker.x / 2.)));
            deck = true;
        }
    }
    assert!(deck && g.walker.x > 24.);
    assert_eq!(g.walker_support.level, Some(0));
    assert_eq!(g.walker_support.height, Some(5.));
}
#[test]
fn physical_car_and_exit_keep_the_selected_deck() {
    let mut g = game();
    g.car = Car::new(-3., 0., 0.);
    g.walker.x = -3.;
    g.walker.y = -2.;
    assert!(g.interact_quick(&Bridge));
    let mut deck = false;
    for _ in 0..600 {
        g.tick(
            &Bridge,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
        if (8.0..18.).contains(&g.car.x) {
            assert_eq!(g.car_support.level, Some(1));
            deck = true;
        }
        if g.car.x > 26. {
            break;
        }
    }
    assert!(deck && g.car.x > 24.);
    assert_eq!(g.car_support.level, Some(0));
    assert_eq!(g.collisions, 0);
    g.car = Car::new(12., 0., 0.);
    g.car_support = Default::default();
    g.car_support.hint = Some(Hint::Number(1));
    g.refresh_support(&Bridge);
    assert!(g.interact_quick(&Bridge));
    assert!(!g.driving);
    assert_eq!(g.walker_support.level, Some(1));
    assert_eq!(g.walker_support.height, Some(5.));
}
#[test]
fn timed_door_exit_inherits_deck_and_retires_hidden_walker_support_at_left_hook() {
    let mut g = game();
    g.car = Car::new(12., 0., 0.);
    g.car_support.hint = Some(Hint::Number(1));
    g.driving = true;
    g.refresh_support(&Bridge);
    assert_eq!(g.car_support.level, Some(1));
    assert!(g.interact(&Bridge));
    assert!(g.driving);
    for _ in 0..9 {
        g.tick(&Bridge, Controls::default(), 1. / 60.);
    }
    assert!(g.driving);
    g.tick(&Bridge, Controls::default(), 1. / 60.);
    assert!(!g.driving);
    assert_eq!(g.walker_support.level, Some(1));
    for _ in 0..30 {
        if !g.boarding.active() {
            break;
        }
        g.tick(&Bridge, Controls::default(), 1. / 60.);
        assert_eq!(g.walker_support.level, Some(1));
        assert_eq!(g.walker_support.height, Some(5.));
    }
    assert!(!g.boarding.active());
    assert!(!g.walker_support.view(&Bridge).solid(g.walker.x, g.walker.y));
}
struct Flyover;
impl Ground for Flyover {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
    fn level_height(&self, _: f64, _: f64, l: i32) -> f64 {
        match l {
            0 => 0.,
            1 => 8.,
            _ => f64::NAN,
        }
    }
    fn each_level(&self, _: f64, _: f64, f: &mut dyn FnMut(i32, f64)) {
        f(1, 8.);
    }
    fn has_levels(&self, _: f64, _: f64) -> bool {
        true
    }
}
#[test]
fn car_below_a_flyover_cannot_be_entered_or_block_a_walker_above() {
    let mut g = game();
    g.car = Car::new(0., 0., 0.);
    g.walker.x = -4.;
    g.walker_support.hint = Some(Hint::Number(1));
    assert!(!g.interact_quick(&Flyover));
    assert!(!g.driving);
    assert_eq!(g.car_support.level, Some(0));
    assert_eq!(g.walker_support.level, Some(1));
    for _ in 0..180 {
        g.tick(
            &Flyover,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    assert!(g.walker.x > 4.);
    assert_eq!(g.walker_support.level, Some(1));
    assert_eq!(g.car_support.level, Some(0));
}
#[test]
fn unloaded_actor_locations_do_not_initialize_support_or_allow_entry() {
    struct Unready;
    impl Ground for Unready {
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("unready height queried")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            panic!("unready collision queried")
        }
        fn ready(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let mut g = game();
    g.refresh_support(&Unready);
    assert!(g.car_support.level.is_none() && g.walker_support.level.is_none());
    assert!(!g.interact_quick(&Unready));
}
