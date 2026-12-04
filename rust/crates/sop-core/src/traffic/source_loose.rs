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
        mut self,
        car: Car,
        support: Support,
        paint: &str,
    ) -> Result<CityVehicle, NetworkError> {
        if !car.four_wheel().is_some_and(|p| p.class.ordinary()) {
            return Err(NetworkError::Invalid("placed ordinary Source car"));
        }
        CityVehicle::validate_restored_four_wheel(&car, &support, paint)?;
        self.paint.push_str(paint);
        let identity = self.ids.allocate_reserved(&mut self.capacity)?;
        Ok(CityVehicle {
            identity,
            car,
            support,
            paint: Cow::Owned(self.paint),
            cabin: CabinProvenance::SourcePlaced,
            _allocation: self.allocation,
        })
    }
}
