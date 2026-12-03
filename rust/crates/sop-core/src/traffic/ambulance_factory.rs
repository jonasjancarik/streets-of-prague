//! Actual service dispatch constructor. A rejected road candidate has no city
//! lease; adoption follows genuine Source worldSamples and support readiness.
use super::*;

pub struct AmbulanceConstructor {
    car: Car,
    owner: DriveGraphIdentity,
    allocation: OwnedAllocation,
}
impl CityVehicle {
    pub const SOURCE_AMBULANCE_PAINT: &'static str = "#e6dc24";
    /// Canonical procedural Source body only; this does not certify vacancy,
    /// completed crew exit, renderer readiness or generic player admission.
    pub fn supported_ambulance_body(car: &Car) -> bool {
        car.burnt != Some(true)
            && car.four_wheel().is_some_and(|c| {
                c.class == FourWheelClass::Ambulance
                    && c.body_style == crate::vehicle::BodyStyle::Default
                    && c.variant.is_none()
            })
            && crate::vehicle::matches_car(car)
    }
}
impl AmbulanceConstructor {
    pub fn on_source_edge(
        graph: &DriveGraph,
        edge: &Arc<DriveEdge>,
        station: f64,
        heading: f64,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Self, NetworkError> {
        if !graph.owns_edge(edge)
            || edge.refs() == 0
            || edge.raw().bridge
            || edge.raw().tunnel
            || edge.path().length() < 14.
            || !station.is_finite()
            || !(0. ..edge.path().length()).contains(&station)
            || !heading.is_finite()
        {
            return Err(NetworkError::Invalid("ambulance Source spawn edge"));
        }
        let allocation = graph.budget().reserve_owned(0, 8192)?;
        // Car's paint pick precedes refit even for its fixed yellow paint.
        // Ambulance has no VARIANTS entry, so refit consumes no further draw.
        sample(random)?;
        let profile = crate::vehicle::profile(FourWheelClass::Ambulance, None)
            .ok_or(NetworkError::Invalid("canonical ambulance profile"))?;
        let point = edge.path().at(station);
        let car = Car::from_profile(profile, point.x, point.y, heading)
            .ok_or(NetworkError::Invalid("Source ambulance constructor"))?;
        Ok(Self {
            car,
            owner: graph.identity(),
            allocation,
        })
    }
    pub fn car(&self) -> &Car {
        &self.car
    }
    pub fn adopt(
        self,
        graph: &DriveGraph,
        ids: &CityIds,
        support: Support,
    ) -> Result<CityVehicle, NetworkError> {
        if !graph.owns_identity(&self.owner)
            || support.height.is_none_or(|h| !h.is_finite())
            || !CityVehicle::supported_ambulance_body(&self.car)
        {
            return Err(NetworkError::Invalid("ambulance Source adoption support"));
        }
        Ok(CityVehicle {
            identity: ids.allocate()?,
            car: self.car,
            support,
            paint: Cow::Borrowed(CityVehicle::SOURCE_AMBULANCE_PAINT),
            cabin: CabinProvenance::Unknown,
            _allocation: self.allocation,
        })
    }
}
