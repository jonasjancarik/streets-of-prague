//! Source main.ts radio proximity over borrowed CURRENT cars. No retained car,
//! namespace, stream or timer authority is introduced here.
use sop_core::driving::Car;

// main.ts tests inCar, inHeli and ride.on. A walker after bailout has
// already left the helicopter. It uses the same horizontal gap as on foot.
pub fn near_eligible(driving: bool, air: bool, tram: bool) -> bool {
    !driving && !air && !tram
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

/// A resting hash entry can still belong to its parking home. Borrow that
/// owner only when the current active providers have no car for the same key.
pub fn resolve<'a>(
    active: Option<&'a Car>,
    id: Option<sop_core::city_identity::CityActorId>,
    parked: Option<&'a dyn crate::native_motion::RestingBodies>,
) -> Result<Option<&'a Car>, sop_core::network::NetworkError> {
    let (None, Some(id), Some(parked)) = (active, id, parked) else { return Ok(active) };
    parked.resting_body(id)
        .map(|body| body.map(|b| b.car))
        .map_err(|_| sop_core::network::NetworkError::Invalid("radio parked owner"))
}

pub fn elapsed(dt: f64, paused: bool, photo_entry: Option<bool>) -> f64 {
    if photo_entry.unwrap_or(paused) { 0. } else { dt }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{city_identity::CityIds, network::{GraphBudget, GraphLimits}};

    #[test]
    fn resting_radio_borrows_the_live_owner_and_yields_to_a_transfer() {
        use crate::native_motion::{Body, Error, RestingBodies};
        use sop_core::{city_identity::CityActorId, support::Support};
        struct Home(CityActorId, Car, Support);
        impl RestingBodies for Home {
            fn resting_body(&self, id: CityActorId) -> Result<Option<Body<'_>>, Error> {
                if id != self.0 { return Err(Error::Provider); }
                Ok(Some(Body { car: &self.1, support: &self.2, held: false, transform: None }))
            }
        }
        let budget = GraphBudget::new(GraphLimits::default());
        let pool = CityIds::new_with_parked_pool(&budget, 1, 0, 1).unwrap().parked_pool().unwrap();
        let lease = pool.allocate().unwrap();
        let id = lease.id();
        let home = Home(id, Car::new(1., 2., 0.), Support::default());
        let current = resolve(None, Some(id), Some(&home)).unwrap().unwrap();
        assert!(std::ptr::eq(current, &home.1) && near(current, [0., 0.]));
        assert!(resolve(None, None, Some(&home)).unwrap().is_none());
        let moved = Car::new(80., 2., 0.);
        assert!(!near(resolve(Some(&moved), Some(id), Some(&home)).unwrap().unwrap(), [0., 0.]));
        drop(lease);
        let fresh = pool.allocate().unwrap();
        assert!(resolve(None, Some(fresh.id()), Some(&home)).is_err());
    }

    #[test]
    fn actual_car_gap_filters_and_full_identity_survive_transfer_not_retirement() {
        for mask in 0..8 {
            assert_eq!(near_eligible(mask&1!=0,mask&2!=0,mask&4!=0),mask==0);
        }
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
        assert_eq!(elapsed(1. / 60., true, None), 0.);
        assert_eq!(elapsed(1. / 60., false, None), 1. / 60.);
        assert_eq!(elapsed(0.05, true, Some(false)), 0.05);
        assert_eq!(elapsed(0.05, true, Some(true)), 0.);
        drop((first, second, replacement));
    }
}
