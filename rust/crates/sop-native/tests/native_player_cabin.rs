//! CPU owner admission, not renderer/save/native-device readiness.
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
use native_motion::{HostBodies, Key, NativeMotion};
use native_player_vehicle::{ControlPhase, NativePlayerVehicle};
use sop_core::{
    city_identity::CityIds,
    crowd::Look,
    driving::Car,
    network::{GraphBudget, GraphLimits},
    play::{Game, Ground},
    support::Support,
    traffic::CityVehicle,
    vehicle::{self, BodyStyle, FourWheelClass},
};
struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        2.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn sedan() -> Car {
    let profile = vehicle::profiles()
        .find(|p| {
            p.class == FourWheelClass::Sedan
                && p.body_style == BodyStyle::Default
                && p.variant.as_ref().is_some_and(|v| v.id == "sedan")
        })
        .unwrap();
    Car::from_profile(profile, 0., 0., 0.).unwrap()
}
#[test]
fn cold_sedan_adoption_keeps_actual_body_identity_original_hatch_and_self_role() {
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 8).unwrap();
    let mut car = sedan();
    car.damage = 0.25;
    let variant = car.four_wheel().unwrap().variant.clone();
    let vehicle =
        CityVehicle::from_restored_four_wheel(&budget, &ids, car, Support::default(), "#123456")
            .unwrap();
    let id = vehicle.id();
    let mut game = Game::default();
    game.walker.perch = 1.2;
    let original = serde_json::to_value(&game.car).unwrap();
    let mut player = NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    let motion = NativeMotion::new(Default::default()).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    player
        .adopt_restored_four_wheel(&mut game, transfer, &motion, &Flat, Look::SOURCE_SELF)
        .unwrap();
    assert!(game.driving);
    assert_eq!(game.walker.perch, 0.);
    assert_eq!(player.phase(), Some(ControlPhase::Seated));
    assert_eq!(player.controlled_key(), Key::City(id));
    assert_eq!(player.controlled_look(), Some(Look::SOURCE_SELF));
    assert_eq!(game.car.four_wheel().unwrap().variant, variant);
    assert_eq!(game.car.damage, 0.25);
    assert!(game.car.rider.is_none());
    assert_eq!(
        serde_json::to_value(&player.parked().unwrap().car).unwrap(),
        original
    );
    assert_eq!(motion.reserved_returns(), 1);
    assert!(ids.is_live(id));
    assert_eq!(ids.available(), 7);
    assert!(!player.contact_throw_required(&game));
    assert!(
        player
            .advance_presentation(&mut game, 0.01)
            .unwrap()
            .is_none()
    );
    let bodies = player.bodies(&mut game);
    assert!(bodies.controls(Key::City(id)));
    assert!(!bodies.controls(Key::Foreground));
    assert_eq!(bodies.keys().into_iter().flatten().count(), 2);
}
#[test]
fn cold_cabin_refusal_keeps_full_transfer_and_does_not_replace_original() {
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 8).unwrap();
    let vehicle = CityVehicle::from_restored_four_wheel(
        &budget,
        &ids,
        sedan(),
        Support::default(),
        "#123456",
    )
    .unwrap();
    let id = vehicle.id();
    let mut game = Game::default();
    let original = serde_json::to_value(&game.car).unwrap();
    let mut player = NativePlayerVehicle::default();
    let motion = NativeMotion::new(Default::default()).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    let refused = player
        .adopt_restored_four_wheel(&mut game, transfer, &motion, &Flat, Look::SOURCE_SELF)
        .unwrap_err();
    assert_eq!(refused.error, native_player_vehicle::Error::Unready);
    assert_eq!(refused.transfer.vehicle().id(), id);
    assert!(ids.is_live(id));
    assert!(player.city_id().is_none());
    assert_eq!(serde_json::to_value(&game.car).unwrap(), original);
    assert!(!game.driving);
    drop(refused);
    assert_eq!(motion.reserved_returns(), 0);
    assert_eq!(ids.available(), 8);
}
