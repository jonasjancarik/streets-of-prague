//! The one actual standAtStart Bike constructor. Cold readiness is host-owned.
use super::*;

/// A preallocated constructor reservation, without an issued ID or random draw.
/// Dropping an uncommitted candidate preserves the real ID and RNG ordering.
pub struct StartupBike {
    car: Car,
    support: Support,
    kept: bool,
    allocation: OwnedAllocation,
    capacity: crate::city_identity::ActorCapacity,
}
impl StartupBike {
    pub fn prepare(
        budget: &GraphBudget,
        ids: &CityIds,
        car: Car,
        support: Support,
        kept: bool,
    ) -> Result<Self, NetworkError> {
        CityVehicle::validate_restored_cycle(&car, &support, BIKE_PAINT[0])?;
        if car.kind() != VehicleKind::TwoWheel(crate::two_wheel::Kind::Bike)
            || car.share.is_some()
            || kept && support.level.is_none_or(|level|level<0||level==crate::support::ROOFTOP)
            || kept && support.height.is_none_or(|h| !h.is_finite())
        {
            return Err(NetworkError::Invalid("startup Bike kind"));
        }
        Ok(Self {
            car,
            support,
            kept,
            allocation: budget.reserve_owned(0, 8192)?,
            capacity: ids.reserve_capacity(usize::from(kept))?,
        })
    }
    pub fn construct(
        mut self,
        ids: &CityIds,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Option<CityVehicle>, NetworkError> {
        if !ids.owns_capacity(&self.capacity) {
            return Err(NetworkError::Invalid("foreign startup Bike reservation"));
        }
        // Source constructs and samples paint even when its footprint/owned
        // cleanup subsequently omits this Bike. Omission never issues an ID.
        let paint = BIKE_PAINT[(sample(random)? * BIKE_PAINT.len() as f64) as usize];
        if !self.kept {
            return Ok(None);
        }
        let identity = ids.allocate_reserved(&mut self.capacity)?;
        Ok(Some(CityVehicle {
            identity,
            car: self.car,
            support: self.support,
            paint: Cow::Borrowed(paint),
            cabin: CabinProvenance::SourceStartupBike,
            _allocation: self.allocation,
        }))
    }
}
impl CityVehicle {
    pub fn is_source_startup_bike(&self) -> bool {
        matches!(self.cabin, CabinProvenance::SourceStartupBike)
            && self.car.kind() == VehicleKind::TwoWheel(crate::two_wheel::Kind::Bike)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{network::GraphLimits, random::SessionRandom};
    #[test]
    fn source_constructor_omission_draws_once_without_issuing_a_speculative_id() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 4).unwrap();
        let car = || Car::from_two_wheel(crate::two_wheel::Kind::Bike, 3., 0., 0.).unwrap();
        let mut support = Support::default();
        assert!(support.restore_surface(3., 0., 0, 12.));
        let mut random = SessionRandom::default();
        let prepared = StartupBike::prepare(&budget, &ids, car(), Support::default(), false).unwrap();
        assert_eq!(random.draws(), 0);
        assert_eq!(ids.available(), 4);
        assert!(
            prepared
                .construct(&ids, &mut || random.draw())
                .unwrap()
                .is_none()
        );
        assert_eq!(random.draws(), 1);
        assert_eq!(ids.available(), 4);
        let prepared = StartupBike::prepare(&budget, &ids, car(), support, true).unwrap();
        assert_eq!(ids.available(), 3);
        assert_eq!(random.draws(), 1);
        let actual = prepared
            .construct(&ids, &mut || random.draw())
            .unwrap()
            .unwrap();
        assert!(actual.is_source_startup_bike());
        assert_eq!(random.draws(), 2);
        assert_eq!((actual.id().slot(), actual.id().generation()), (0, 1));
        assert!(BIKE_PAINT.contains(&actual.paint()));
        assert!(actual.car.rider.is_none());
        assert!(actual.car.share.is_none());
        drop(actual);
        assert_eq!(ids.available(), 4);
    }
    #[test]
    fn foreign_constructor_refuses_before_real_paint_or_id_mutation() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let foreign = CityIds::new(&budget, 1).unwrap();
        let car = Car::from_two_wheel(crate::two_wheel::Kind::Bike, 0., 0., 0.).unwrap();
        let mut support = Support::default();
        assert!(support.restore_surface(0., 0., 0, 12.));
        let prepared = StartupBike::prepare(&budget, &ids, car, support, true).unwrap();
        let mut random = SessionRandom::default();
        assert!(prepared.construct(&foreign, &mut || random.draw()).is_err());
        assert_eq!(random.draws(), 0);
        assert_eq!(ids.available(), 1);
        assert_eq!(foreign.available(), 1);
    }
    #[test]
    fn cold_starter_negative_roof_and_unknown_support_refuse_before_id_reservation(){
        let budget=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&budget,4).unwrap();
        for level in [None,Some(-1),Some(crate::support::ROOFTOP)]{
            let car=Car::from_two_wheel(crate::two_wheel::Kind::Bike,0.,0.,0.).unwrap();
            let mut support=Support::default();if let Some(l)=level{assert!(support.restore_surface(0.,0.,l,16.));}
            assert!(StartupBike::prepare(&budget,&ids,car,support,true).is_err());assert_eq!(ids.available(),4);
        }
    }
}
