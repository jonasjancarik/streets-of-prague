//! Source passenger F and on-foot E release the SAME scheduled car and its actual driver.
//! Generic player admission stays narrow; this provenance is not inferred from
//! class, loose mode, missing cabin geometry, or absent Rider Look.
use super::*;
#[derive(Debug)]
pub struct BusDriver {
    id: CityActorId,
}
impl BusDriver {
    pub fn id(&self) -> CityActorId {
        self.id
    }
}
impl Traffic {
    pub(crate) fn detach_passenger_bus(
        &mut self,
        id: CityActorId,
    ) -> Result<(CityVehicle, BusDriver), NetworkError> {
        if self
            .bus_agent(id)
            .is_none_or(|a| a.hired() || !CityVehicle::supported_bus_body(&a.vehicle().car))
        {
            return Err(NetworkError::Invalid("actual unreserved scheduled bus"));
        }
        let mut v = self
            .detach(id)
            .ok_or(NetworkError::Invalid("scheduled bus owner"))?;
        v.cabin = CabinProvenance::BusDriverPending;
        Ok((v, BusDriver { id }))
    }
}
impl CityVehicle {
    pub const SOURCE_BUS_PAINT: &'static str = "#c8102e";
    /// Genuine procedural Source bodies only. This does not certify vacancy.
    pub fn supported_bus_body(car: &Car) -> bool {
        car.burnt != Some(true)
            && car.four_wheel().is_some_and(|c| {
                matches!(c.class, FourWheelClass::Bus | FourWheelClass::Minibus)
                    && c.variant.is_none()
                    && c.body_style == crate::vehicle::BodyStyle::Default
            })
            && crate::vehicle::matches_car(car)
    }
    pub fn take_crashed_bus_driver(&mut self)->Option<BusDriver>{
        if !self.crashed_driver() || !Self::supported_bus_body(&self.car){return None;}
        self.cabin=CabinProvenance::BusDriverPending;
        Some(BusDriver{id:self.id()})
    }
    pub fn pending_bus_driver(&self) -> bool {
        matches!(self.cabin, CabinProvenance::BusDriverPending)
            && Self::supported_bus_body(&self.car)
    }
    pub fn empty_source_bus(&self) -> bool {
        matches!(self.cabin, CabinProvenance::SourceBusDriverReleased)
            && Self::supported_bus_body(&self.car)
    }
}
impl CityVehicleOwner {
    /// Consume the actual driver's token when its Source eviction hook publishes.
    pub fn release_bus_driver(&mut self, driver: BusDriver) -> Result<(), NetworkError> {
        if self.id() != driver.id || !matches!(self.cabin, CabinProvenance::BusDriverPending) {
            return Err(NetworkError::Invalid("bus driver release owner"));
        }
        self.cabin = CabinProvenance::SourceBusDriverReleased;
        Ok(())
    }
}
