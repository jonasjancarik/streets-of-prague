//! Prepaid ownership for one genuine newly placed, empty Source mission car.
//! Reserve before constructor randomness; failed placement issues no actor ID.
use super::*;
use crate::city_identity::ActorCapacity;
pub struct SourceLooseReservation {
    ids: CityIds,
    capacity: ActorCapacity,
    allocation: OwnedAllocation,
    paint: String,
}
impl CityVehicle {
    pub fn reserve_source_loose(
        budget: &GraphBudget,
        ids: &CityIds,
    ) -> Result<SourceLooseReservation, NetworkError> {
        ids.source_loose_append_room(1)?;
        let allocation = budget.reserve_owned(0, 8192 + 64)?;
        let capacity = ids.reserve_capacity(1)?;
        let mut paint = String::new();
        paint
            .try_reserve_exact(64)
            .map_err(|_| NetworkError::Limit("placed car paint reserve"))?;
        if paint.capacity() > 64 {
            return Err(NetworkError::Limit("placed car paint capacity"));
        }
        Ok(SourceLooseReservation {
            ids: ids.clone(),
            capacity,
            allocation,
            paint,
        })
    }
}
impl SourceLooseReservation {
    pub fn finish(
        self,
        car: Car,
        support: Support,
        paint: &str,
    ) -> Result<CityVehicle, NetworkError> {
        if !car.four_wheel().is_some_and(|p| p.class.ordinary()) {
            return Err(NetworkError::Invalid("placed ordinary Source car"));
        }
        CityVehicle::validate_restored_four_wheel(&car, &support, paint)?;
        self.issue(car, support, paint, CabinProvenance::SourcePlaced)
    }
    pub(super) fn issue(mut self, car: Car, support: Support, paint: &str, cabin: CabinProvenance) -> Result<CityVehicle, NetworkError> {
        self.paint.push_str(paint);
        let identity = self.ids.allocate_reserved(&mut self.capacity)?;
        Ok(CityVehicle {
            identity,
            car,
            support,
            paint: Cow::Owned(self.paint),
            cabin,
            _allocation: self.allocation,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancel_and_refused_finish_preserve_the_unissued_city_lease_and_body_budget() {
        let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,1).unwrap();
        let before=budget.usage().bytes;
        let permit=CityVehicle::reserve_source_loose(&budget,&ids).unwrap();
        assert_eq!(ids.available(),0);assert_eq!(ids.active(),0);assert!(ids.allocate().is_err());
        drop(permit);assert_eq!(ids.available(),1);assert_eq!(budget.usage().bytes,before);
        let profile=crate::traffic::source_constructor_profile(FourWheelClass::Sedan,&mut||0.5).unwrap().0;
        let car=Car::from_profile(profile,1.,2.,0.).unwrap();
        let permit=CityVehicle::reserve_source_loose(&budget,&ids).unwrap();
        assert!(permit.finish(car,Support::default(),"bad").is_err());
        assert_eq!(ids.available(),1);assert_eq!(ids.active(),0);assert_eq!(budget.usage().bytes,before);
        let profile=crate::traffic::source_constructor_profile(FourWheelClass::Sedan,&mut||0.5).unwrap().0;
        let car=Car::from_profile(profile,1.,2.,0.).unwrap();
        let v=CityVehicle::reserve_source_loose(&budget,&ids).unwrap().finish(car,Support::default(),"#123456").unwrap();
        assert_eq!(v.id().generation(),1);assert!(v.has_empty_cabin());assert!(v.has_city_owner(&ids));assert_eq!(ids.active(),1);
        let key=v.id();let (car,support,owner)=v.into_parts();let v=owner.join(car,support);assert_eq!(v.id(),key);assert!(v.has_empty_cabin());
        drop(v);assert_eq!(ids.available(),1);assert_eq!(ids.active(),0);assert_eq!(budget.usage().bytes,before);
    }
}
