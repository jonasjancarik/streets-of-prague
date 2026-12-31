//! Actual service dispatch constructor. A rejected road candidate has no city
//! lease; adoption follows genuine Source worldSamples and support readiness.
use super::*;

pub struct AmbulanceConstructor {
    car: Car,
    owner: DriveGraphIdentity,
    allocation: OwnedAllocation,
}
/// Service-specific authority obtained only with the genuine adopted car.
/// Releasing its crew requires both actual global leases, not a vacant bool.
pub struct AmbulanceCrew {
    car: CityActorId,
    ids: CityIds,
}
impl AmbulanceCrew {
    pub fn release(
        &mut self,
        vehicle: &mut CityVehicle,
        people: [&ActorLease; 2],
    ) -> Result<(), NetworkError> {
        if self.car != vehicle.id()
            || !vehicle.has_city_owner(&self.ids)
            || !CityVehicle::supported_ambulance_body(&vehicle.car)
            || !matches!(vehicle.cabin, CabinProvenance::AmbulanceCrewAboard)
            || people[0].id() == people[1].id()
            || people
                .iter()
                .any(|p| p.id() == self.car || !self.ids.owns(p) || !self.ids.is_live(p.id()))
        {
            return Err(NetworkError::Invalid(
                "ambulance actual two-person exit authority",
            ));
        }
        vehicle.cabin = CabinProvenance::SourceAmbulanceCrewReleased;
        Ok(())
    }
    /// Boarding only revokes the existing vacancy; it cannot grant control of
    /// an occupied/foreign car or invent a driver/cabin figure.
    pub fn board(&mut self, vehicle: &mut CityVehicle) -> Result<(), NetworkError> {
        // Medical confirms occupancy every tick, including while a wreck
        // awaits retirement. A fire on this very rig can preserve seated
        // crew. It can never let a crew board a burnt ambulance.
        let seated = matches!(vehicle.cabin, CabinProvenance::AmbulanceCrewAboard);
        if self.car != vehicle.id()
            || !vehicle.has_city_owner(&self.ids)
            || !CityVehicle::retained_ambulance_body(self.car, &vehicle.car)
            || (!seated && vehicle.car.burnt == Some(true))
        {
            return Err(NetworkError::Invalid(
                "ambulance actual crew return authority",
            ));
        }
        if !seated {
            vehicle.cabin = CabinProvenance::AmbulanceCrewAboard;
        }
        Ok(())
    }
}
impl CityVehicle {
    pub const SOURCE_AMBULANCE_PAINT: &'static str = "#e6dc24";
    /// Canonical procedural Source body only; this does not certify vacancy,
    /// completed crew exit, renderer readiness or generic player admission.
    pub fn supported_ambulance_body(car: &Car) -> bool {
        car.burnt != Some(true) && Self::canonical_ambulance(car)
    }
    /// Continuation of an existing city rig only. A burn must name this
    /// exact lease and still match the immutable vehicle profile.
    pub fn retained_ambulance_body(id: CityActorId, car: &Car) -> bool {
        Self::canonical_ambulance(car)
            && (car.burnt != Some(true)
                || car.source_burn_owner().is_some_and(|(_, key)| key == crate::fire::Key::City(id)))
    }
    fn canonical_ambulance(car: &Car) -> bool {
        car.four_wheel().is_some_and(|c| {
            c.class == FourWheelClass::Ambulance
                && c.body_style == crate::vehicle::BodyStyle::Default
                && c.variant.is_none()
        }) && crate::vehicle::matches_car(car)
    }
    pub fn empty_source_ambulance(&self) -> bool {
        Self::supported_ambulance_body(&self.car)
            && matches!(
                self.cabin,
                CabinProvenance::RestoredPlayer | CabinProvenance::SourceAmbulanceCrewReleased
            )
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
    ) -> Result<(CityVehicle, AmbulanceCrew), NetworkError> {
        if !graph.owns_identity(&self.owner)
            || support.height.is_none_or(|h| !h.is_finite())
            || !CityVehicle::supported_ambulance_body(&self.car)
        {
            return Err(NetworkError::Invalid("ambulance Source adoption support"));
        }
        let vehicle = CityVehicle {
            identity: ids.allocate()?,
            car: self.car,
            support,
            paint: Cow::Borrowed(CityVehicle::SOURCE_AMBULANCE_PAINT),
            cabin: CabinProvenance::AmbulanceCrewAboard,
            _allocation: self.allocation,
        };
        let crew = AmbulanceCrew {
            car: vehicle.id(),
            ids: ids.clone(),
        };
        Ok((vehicle, crew))
    }
}
