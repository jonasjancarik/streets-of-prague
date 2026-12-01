use sop_core::{
    driving::Car,
    traffic::CityVehicle,
    vehicle::{self, FourWheelClass},
};

#[test]
fn actual_body_burnt_property_is_optional_and_independent_of_damage() {
    let profile = vehicle::profile(FourWheelClass::Sedan, None).unwrap();
    let mut car = Car::from_profile(profile, 1., 2., 0.).unwrap();
    assert_eq!(car.burnt, None);
    assert!(serde_json::to_value(&car).unwrap().get("burnt").is_none());
    for burnt in [None, Some(false), Some(true)] {
        car.burnt = burnt;
        let restored: Car = serde_json::from_value(serde_json::to_value(&car).unwrap()).unwrap();
        assert_eq!(restored.burnt, burnt);
        assert_eq!(restored.damage, 0.);
        assert_eq!(
            CityVehicle::supported_player_four_wheel(&restored),
            burnt != Some(true)
        );
    }
}
