//! Actual Police.spawn's Car constructor boundary, without Traffic's Route/cruise
//! draws. This value has no actor lease until the Source world-sample test passes.
use super::*;
pub struct PoliceConstructor {
    car: Car,
    paint: &'static str,
    owner: DriveGraphIdentity,
    _allocation: OwnedAllocation,
}
#[derive(Debug)]
pub struct PoliceReturnError {
    pub vehicle: CityVehicle,
    pub error: NetworkError,
}
impl Traffic {
    /// Source Police.rejoin -> Traffic.adopt(run=0). This consumes the SAME
    /// car/lease only on success. A partial route/RNG failure returns that real
    /// owner for the host's fused fault path; it cannot be retried as a new car.
    #[allow(
        clippy::result_large_err,
        reason = "Failure returns the exact linear body without allocating during the Source ownership transition"
    )]
    pub fn adopt_police(
        &mut self,
        g: &DriveGraph,
        mut vehicle: CityVehicle,
        edge: Arc<DriveEdge>,
        station: f64,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), PoliceReturnError> {
        let run = (|| -> Result<(), NetworkError> {
            if !self.owns_graph(g)
                || !self.ids.owns(&vehicle.identity)
                || vehicle.police_body_key().is_none()
                || !g.owns_edge(&edge)
                || edge.refs() == 0
                || !station.is_finite()
                || !(0. ..=edge.path().length()).contains(&station)
                || self.agents.iter().any(|a| a.vehicle.id() == vehicle.id())
            {
                return Err(NetworkError::Invalid("police return owner"));
            }
            if self.agents.len() == self.limits.agents {
                return Err(NetworkError::Limit("police return traffic capacity"));
            }
            vehicle.support.hint = Some(crate::support::Hint::Kind(crate::support::Kind::Ground));
            Ok(())
        })();
        if let Err(error) = run {
            return Err(PoliceReturnError { vehicle, error });
        }
        let p = edge.path().at(station);
        let offset = (vehicle.car.x - p.x) * p.ang.sin() - (vehicle.car.y - p.y) * p.ang.cos();
        let merge = clamp(offset.abs() * 3., 8., 20.);
        let route = match Route::new(
            g,
            edge,
            station,
            &mut RouteChoice { random, pick: None },
            RouteOptions::default(),
            SearchLimits::default(),
        ) {
            Ok(route) => route,
            Err(error) => return Err(PoliceReturnError { vehicle, error }),
        };
        let cruise = match sample(random) {
            Ok(r) => 0.95 + r * 0.25,
            Err(error) => return Err(PoliceReturnError { vehicle, error }),
        };
        self.agents.push(Agent {
            vehicle,
            route,
            speed: 0.,
            cruise,
            stuck: 0.,
            jam: 0.,
            ignore: 0.,
            off: 0.,
            off_v: None,
            notice: None,
            controller: Default::default(),
            bus:None,hired:false,
            kerb: Some(Kerb {
                off: offset,
                left: merge,
                merge,
            }),
        });
        Ok(())
    }
}
/// Complete bounded constructor credits are acquired before any livery/armour draw.
pub struct RoadblockConstructors {
    owner: DriveGraphIdentity,
    credits: [Option<OwnedAllocation>; 4],
    next: usize,
}
impl RoadblockConstructors {
    pub fn reserve(g: &DriveGraph, count: usize) -> Result<Self, NetworkError> {
        if count == 0 || count > 4 { return Err(NetworkError::Invalid("Source roadblock constructor count")); }
        let mut credits = std::array::from_fn(|_| None);
        for credit in &mut credits[..count] { *credit = Some(g.budget().reserve_owned(0,8192)?); }
        Ok(Self {owner:g.identity(),credits,next:0})
    }
    pub fn construct(&mut self, g:&DriveGraph, placed:crate::police::roadblock::Placed, random:&mut dyn FnMut()->f64) -> Result<PoliceConstructor,NetworkError> {
        if !g.owns_identity(&self.owner) || !placed.point.into_iter().chain([placed.heading]).all(f64::is_finite) { return Err(NetworkError::Invalid("Source roadblock constructor owner/position")); }
        let allocation=self.credits.get_mut(self.next).and_then(Option::take).ok_or(NetworkError::Invalid("Source roadblock constructor exhausted"))?;
        self.next+=1;
        let livery=if sample(random)?<0.65{crate::police::Livery::Silver}else{crate::police::Livery::City};
        let profile=crate::vehicle::profile_with_style(FourWheelClass::Police,livery.style(),None).ok_or(NetworkError::Invalid("Source police profile"))?;
        let car=Car::from_profile(profile,placed.point[0],placed.point[1],placed.heading).ok_or(NetworkError::Invalid("Source police constructor"))?;
        Ok(PoliceConstructor {car,paint:livery.paint(),owner:g.identity(),_allocation:allocation})
    }
}
impl PoliceConstructor {
    pub fn at_roadblock(g:&DriveGraph,placed:crate::police::roadblock::Placed,random:&mut dyn FnMut()->f64)->Result<Self,NetworkError>{
        if !placed.point.into_iter().chain([placed.heading]).all(f64::is_finite){return Err(NetworkError::Invalid("Source roadblock constructor position"));}
        let allocation=g.budget().reserve_owned(0,8192)?;
        let livery=if sample(random)?<0.65{crate::police::Livery::Silver}else{crate::police::Livery::City};
        let profile=crate::vehicle::profile_with_style(FourWheelClass::Police,livery.style(),None).ok_or(NetworkError::Invalid("Source police profile"))?;
        let car=Car::from_profile(profile,placed.point[0],placed.point[1],placed.heading).ok_or(NetworkError::Invalid("Source police constructor"))?;
        Ok(Self{car,paint:livery.paint(),owner:g.identity(),_allocation:allocation})
    }
    pub fn adopt_reserved(self,g:&DriveGraph,ids:&CityIds,support:Support,capacity:&mut crate::city_identity::ActorCapacity)->Result<CityVehicle,NetworkError>{
        if !g.owns_identity(&self.owner)||!ids.owns_capacity(capacity)||support.height.is_none_or(|h|!h.is_finite()){return Err(NetworkError::Invalid("Source roadblock adoption owner/support"));}
        let identity=ids.allocate_reserved(capacity)?;
        Ok(CityVehicle{identity,car:self.car,support,paint:Cow::Borrowed(self.paint),cabin:CabinProvenance::Unknown,_allocation:self._allocation})
    }
    pub fn on_source_edge(
        g: &DriveGraph,
        edge: &Arc<DriveEdge>,
        station: f64,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Self, NetworkError> {
        if !g.owns_edge(edge)
            || edge.refs() == 0
            || edge.raw().bridge
            || edge.raw().tunnel
            || edge.path().length() < 12.
            || !station.is_finite()
            || !(0. ..edge.path().length()).contains(&station)
        {
            return Err(NetworkError::Invalid("police source spawn edge"));
        }
        let allocation = g.budget().reserve_owned(0, 8192)?;
        let livery = if sample(random)? < 0.65 {
            crate::police::Livery::Silver
        } else {
            crate::police::Livery::City
        };
        let profile =
            crate::vehicle::profile_with_style(FourWheelClass::Police, livery.style(), None)
                .ok_or(NetworkError::Invalid("source police profile"))?;
        let p = edge.path().at(station);
        let car = Car::from_profile(profile, p.x, p.y, p.ang)
            .ok_or(NetworkError::Invalid("source police constructor"))?;
        Ok(Self {
            car,
            paint: livery.paint(),
            owner: g.identity(),
            _allocation: allocation,
        })
    }
    pub fn car(&self) -> &Car {
        &self.car
    }
    /// Only after real Source worldSamples + aggregate resource readiness. No
    /// paint/variant/Route RNG, replacement body or vacant-cabin claim occurs.
    pub fn adopt(
        self,
        g: &DriveGraph,
        ids: &CityIds,
        support: Support,
    ) -> Result<CityVehicle, NetworkError> {
        if !g.owns_identity(&self.owner) || support.height.is_none_or(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("police source adoption support"));
        }
        let identity = ids.allocate()?;
        Ok(CityVehicle {
            identity,
            car: self.car,
            support,
            paint: Cow::Borrowed(self.paint),
            cabin: CabinProvenance::Unknown,
            _allocation: self._allocation,
        })
    }
}
