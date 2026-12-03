//! Actual service dispatch constructor. A rejected road candidate has no city
//! lease; adoption follows genuine Source worldSamples and support readiness.
use super::*;

pub struct FireConstructor {
    car: Car,
    owner: DriveGraphIdentity,
    allocation: OwnedAllocation,
}
/// Service-specific authority obtained only with the genuine adopted car.
/// Releasing its crew requires all three actual global leases, not a vacant bool.
pub struct FireCrew {
    car: CityActorId,
    ids: CityIds,
}
impl FireCrew {
    pub fn release(
        &mut self,
        vehicle: &mut CityVehicle,
        people: [&ActorLease; 3],
    ) -> Result<(), NetworkError> {
        if self.car != vehicle.id()
            || !vehicle.has_city_owner(&self.ids)
            || !occupied_source_body(vehicle)
            || !matches!(vehicle.cabin, CabinProvenance::FireCrewAboard)
            || people
                .iter()
                .enumerate()
                .any(|(i, p)| people[..i].iter().any(|q| q.id() == p.id()))
            || people
                .iter()
                .any(|p| p.id() == self.car || !self.ids.owns(p) || !self.ids.is_live(p.id()))
        {
            return Err(NetworkError::Invalid(
                "fire actual three-person exit authority",
            ));
        }
        vehicle.cabin = CabinProvenance::SourceFireCrewReleased;
        Ok(())
    }
    /// Boarding only revokes the existing vacancy; it cannot grant control of
    /// an occupied/foreign car or invent a driver/cabin figure.
    pub fn board(&mut self, vehicle: &mut CityVehicle) -> Result<(), NetworkError> {
        if self.car != vehicle.id()
            || !vehicle.has_city_owner(&self.ids)
            || !occupied_source_body(vehicle)
        {
            return Err(NetworkError::Invalid("fire actual crew return authority"));
        }
        vehicle.cabin = CabinProvenance::FireCrewAboard;
        Ok(())
    }
}
fn occupied_source_body(vehicle:&CityVehicle)->bool{
    let c=&vehicle.car;
    c.four_wheel().is_some_and(|p|p.class==FourWheelClass::Fire&&p.body_style==crate::vehicle::BodyStyle::Default&&p.variant.is_none())&&crate::vehicle::matches_car(c)
        &&(c.burnt!=Some(true)||c.source_burn_owner().is_some_and(|(_,key)|key==crate::fire::Key::City(vehicle.id())))
}
impl CityVehicle {
    pub const SOURCE_FIRE_PAINT: &'static str = "#c4161c";
    /// Canonical procedural Source body only; this does not certify vacancy,
    /// completed crew exit, renderer readiness or generic player admission.
    pub fn supported_fire_body(car: &Car) -> bool {
        car.burnt != Some(true)
            && car.four_wheel().is_some_and(|c| {
                c.class == FourWheelClass::Fire
                    && c.body_style == crate::vehicle::BodyStyle::Default
                    && c.variant.is_none()
            })
            && crate::vehicle::matches_car(car)
    }
    pub fn empty_source_fire(&self) -> bool {
        Self::supported_fire_body(&self.car)
            && matches!(
                self.cabin,
                CabinProvenance::RestoredPlayer | CabinProvenance::SourceFireCrewReleased
            )
    }
}
impl FireConstructor {
    pub fn on_source_edge(
        graph: &DriveGraph,
        edge: &Arc<DriveEdge>,
        station: f64,
        heading: f64,
        target_level: i32,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Self, NetworkError> {
        if !graph.owns_edge(edge)
            || edge.refs() == 0
            || edge.raw().bridge
            || edge.raw().tunnel && target_level >= 0
            || edge.path().length() < 14.
            || !station.is_finite()
            || !(0. ..edge.path().length()).contains(&station)
            || !heading.is_finite()
        {
            return Err(NetworkError::Invalid("fire Source spawn edge"));
        }
        let allocation = graph.budget().reserve_owned(0, 8192)?;
        // Car's paint pick precedes refit even for its fixed red paint.
        // Fire has no VARIANTS entry, so refit consumes no further draw.
        sample(random)?;
        let profile = crate::vehicle::profile(FourWheelClass::Fire, None)
            .ok_or(NetworkError::Invalid("canonical fire profile"))?;
        let point = edge.path().at(station);
        let car = Car::from_profile(profile, point.x, point.y, heading)
            .ok_or(NetworkError::Invalid("Source fire constructor"))?;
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
    ) -> Result<(CityVehicle, FireCrew), NetworkError> {
        if !graph.owns_identity(&self.owner)
            || support.height.is_none_or(|h| !h.is_finite())
            || !CityVehicle::supported_fire_body(&self.car)
        {
            return Err(NetworkError::Invalid("fire Source adoption support"));
        }
        let vehicle = CityVehicle {
            identity: ids.allocate()?,
            car: self.car,
            support,
            paint: Cow::Borrowed(CityVehicle::SOURCE_FIRE_PAINT),
            cabin: CabinProvenance::FireCrewAboard,
            _allocation: self.allocation,
        };
        let crew = FireCrew {
            car: vehicle.id(),
            ids: ids.clone(),
        };
        Ok((vehicle, crew))
    }
}
