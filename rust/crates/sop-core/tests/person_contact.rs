use sop_core::{
    driving::{Car, Controls},
    person_contact::Capsule,
    play::{Game, Ground, PlayOptions},
};
struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
#[test]
fn source_capsule_strict_edges_decks_zero_normal_and_exact_game_default_boundary() {
    let car = Car::new(0., 0., 0.);
    let c = Capsule::from_car(&car, Some(0.)).unwrap();
    let hit = c.hit([0., 0.], Some(0.), 0.35).unwrap().unwrap();
    assert_eq!(hit.normal, [-0., 1.]);
    assert_eq!(hit.target, [0., car.collision_radius() + 0.35]);
    assert!(
        c.hit([0., car.collision_radius() + 0.35], Some(0.), 0.35)
            .unwrap()
            .is_none()
    );
    assert!(c.hit([0., 0.], Some(3.0000001), 0.35).unwrap().is_none());
    assert!(c.hit([0., 0.], Some(3.), 0.35).unwrap().is_some());
    assert!(c.hit([f64::NAN, 0.], None, 0.35).is_err());
    let mut original = Game::default();
    original.car = car;
    original.walker.x = -3.;
    original.walker.y = 0.;
    original.walker.h = 0.;
    original.view = sop_core::play::View::Overhead;
    let mut external = original.clone();
    for _ in 0..80 {
        original.tick(
            &Flat,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
        external.tick_with_options(
            &Flat,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
            PlayOptions {
                external_person_contacts: true,
                ..Default::default()
            },
        );
    }
    assert!(original.walker.x < -2.);
    assert!(external.walker.x > original.walker.x + 1.);
    assert_eq!(original.walker.perch, 0.);
}
