//! Source target reads the actual current body/support in either host.
use super::*;
pub fn target_body(
    game: &sop_core::play::Game,
    controlled: Option<(&Car, &Support)>,
    world: &impl Ground,
) -> Result<police::Target, NetworkError> {
    use sop_core::vehicle::FourWheelClass::{Ambulance, Fire};
    let (point, support, velocity, duty) = if game.driving {
        let (car, support) =
            controlled.ok_or(NetworkError::Invalid("police actual controlled target"))?;
        (
            [car.x, car.y],
            support,
            [car.vx, car.vy],
            matches!(car.four_wheel().map(|b| b.class), Some(Fire | Ambulance)),
        )
    } else {
        (
            [game.walker.x, game.walker.y],
            &game.walker_support,
            [game.walker.vx, game.walker.vy],
            false,
        )
    };
    if !world.ready(point[0], point[1]) {
        return Err(NetworkError::Invalid("police actual target World"));
    }
    let level = support
        .level
        .ok_or(NetworkError::Invalid("police actual target level"))?;
    let result = police::Target {
        point,
        z: support.view(world).height(point[0], point[1]),
        level,
        velocity,
        speed: velocity[0].hypot(velocity[1]),
        in_car: game.driving,
        air: game.walker.flight.is_some() || level == sop_core::support::ROOFTOP,
        riding: false,
        duty,armed:false,
    };
    result.validate()?;
    Ok(result)
}

#[test]
fn duty_uses_the_controlled_service_class() {
    use sop_core::vehicle::{FourWheelClass::*, profile};
    struct Street;
    impl Ground for Street {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let mut game = sop_core::play::Game::default();
    game.driving = true;
    let mut support = Support::default();
    support.track(&Street, 0., 0.);
    for (class, duty) in [
        (Police, false),
        (Taxi, false),
        (Fire, true),
        (Ambulance, true),
    ] {
        let car = Car::from_profile(profile(class, None).unwrap(), 0., 0., 0.).unwrap();
        let me = target_body(&game, Some((&car, &support)), &Street).unwrap();
        assert_eq!(me.duty, duty);
        assert!(me.in_car && !me.riding && !me.air);
    }
    game.driving = false;
    game.walker_support = support;
    assert!(!target_body(&game, None, &Street).unwrap().duty);
}
