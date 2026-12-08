//! Source main.ts radio proximity over borrowed CURRENT cars. No retained car,
//! namespace, stream or timer authority is introduced here.
use sop_core::driving::Car;

// Source Warm excludes the occupied car, helicopter and tram. Native also
// retains its existing MVP flight exclusion after a helicopter bailout.
// Bus, ferry, boat and funicular do not add exclusions to Source's Warm gate.
pub fn near_eligible(driving: bool, flight: bool, air: bool, tram: bool) -> bool {
    !driving && !flight && !air && !tram
}

pub fn near(car: &Car, foot: [f64; 2]) -> bool {
    car.two_wheel().is_none()
        && car.burnt != Some(true)
        && car.interaction_vehicle().gap(foot) < 20.
}

// Source does not exclude burnt/two-wheel bodies from its existing linger
// reference: it asks only whether that SAME previously occupied car is near.
pub fn lingering(expected: u64, current: u64, car: &Car, foot: [f64; 2]) -> bool {
    expected == current && car.interaction_vehicle().gap(foot) < 30.
}

pub fn elapsed(dt: f64, paused: bool) -> f64 {
    if paused { 0. } else { dt }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{city_identity::CityIds, network::{GraphBudget, GraphLimits}};

    #[test]
    fn actual_car_gap_filters_and_full_identity_survive_transfer_not_retirement() {
        assert!(near_eligible(false, false, false, false));
        assert!(!near_eligible(true, false, false, false));
        assert!(!near_eligible(false, true, false, false));
        assert!(!near_eligible(false, false, true, false));
        assert!(!near_eligible(false, false, false, true));
        // Bailout: no occupied helicopter/car/tram, but still in flight.
        assert!(!near_eligible(false, true, false, false));
        let mut car = Car::new(0., 0., 0.);
        let half = car.interaction_vehicle().geometry.length / 2.;
        assert!(near(&car, [0., 20. + half - 0.001]));
        assert!(!near(&car, [0., 20. + half]));
        car.burnt = Some(true);
        assert!(!near(&car, [0., 0.]));
        assert!(lingering(7, 7, &car, [0., 0.]));
        for kind in [sop_core::two_wheel::Kind::Bike, sop_core::two_wheel::Kind::Moto] {
            let cycle = Car::from_two_wheel(kind, 0., 0., 0.).unwrap();
            assert!(!near(&cycle, [0., 0.]));
        }
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 3).unwrap();
        let first = ids.allocate().unwrap();
        let second = ids.allocate().unwrap();
        let third = ids.allocate().unwrap();
        let old = third.id();
        assert_eq!((old.slot(), old.generation()), (2, 1));
        assert_eq!(old.encoded(), (1u64 << 32) | 5);
        assert!(!lingering((1u64 << 32) | 2, old.encoded(), &car, [0., 0.]));
        let transferred = third;
        assert!(ids.is_live(old));
        assert!(lingering(old.encoded(), transferred.id().encoded(), &car, [0., 30. + half - 0.001]));
        assert!(!lingering(old.encoded(), transferred.id().encoded(), &car, [0., 30. + half]));
        drop(transferred);
        assert!(!ids.is_live(old));
        let replacement = ids.allocate().unwrap();
        assert_eq!(replacement.id().slot(), old.slot());
        assert!(!lingering(old.encoded(), replacement.id().encoded(), &car, [0., 0.]));
        assert_eq!(elapsed(1. / 60., true), 0.);
        assert_eq!(elapsed(1. / 60., false), 1. / 60.);
        drop((first, second, replacement));
    }
}
