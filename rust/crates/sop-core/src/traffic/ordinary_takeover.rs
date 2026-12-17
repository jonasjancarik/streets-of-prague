//! Source ordinary E releases one actual Traffic agent before GetIn. Its driver
//! is still aboard until the existing eviction callback publishes that person.
use super::*;

/// Not a vacant-body flag: this capability came from the actual Traffic owner.
/// Namespace membership is checked as well as all full-ID bits; a fresh city's
/// numerically equal ID cannot release an old or foreign driver.
#[derive(Debug)]
pub struct OrdinaryDriver {
    id: CityActorId,
    ids: CityIds,
}
impl OrdinaryDriver {
    pub fn id(&self) -> CityActorId {
        self.id
    }
}
#[derive(Debug)]
pub struct OrdinaryDriverReturn {
    pub error: NetworkError,
    pub driver: OrdinaryDriver,
}
impl Traffic {
    /// Read-only admission. No constructor, random draw, person or lease is
    /// created. The caller must preflight its actual door, driver and return.
    pub fn ordinary_driver_candidate(&self, id: CityActorId) -> bool {
        self.agents
            .iter()
            .find(|a| a.vehicle.id() == id)
            .is_some_and(|a| {
                CityVehicle::supported_player_four_wheel(&a.vehicle.car)
                    && a.vehicle
                        .car
                        .four_wheel()
                        .is_some_and(|p| p.class.ordinary())
                    && (self.ids.owns(&a.vehicle.identity)||self.ids.parked_pool().is_some_and(|p|p.owns(&a.vehicle.identity)))
            })
    }
    pub fn detach_ordinary_driver(
        &mut self,
        id: CityActorId,
    ) -> Result<(CityVehicle, OrdinaryDriver), NetworkError> {
        if !self.ordinary_driver_candidate(id) {
            return Err(NetworkError::Invalid("actual ordinary Traffic driver"));
        }
        let mut vehicle = self.detach(id).expect("validated actual Traffic owner");
        vehicle.cabin = CabinProvenance::OrdinaryDriverPending;
        let ids=if self.ids.owns(&vehicle.identity){self.ids.clone()}else{self.ids.parked_pool().expect("validated actual parked driver pool")};
        Ok((vehicle,OrdinaryDriver{id,ids}))
    }
}
impl CityVehicle {
    pub fn crashed_road_driver(&self)->bool{
        self.crashed_driver() && (Self::supported_player_four_wheel(&self.car)||Self::supported_heavy_road_body(&self.car))
    }
    pub fn take_crashed_road_driver(&mut self)->Option<OrdinaryDriver>{
        if !self.crashed_road_driver(){return None;}
        self.cabin=CabinProvenance::OrdinaryDriverPending;
        Some(OrdinaryDriver{id:self.id(),ids:self.identity.owner().clone()})
    }
    pub fn pending_ordinary_driver(&self) -> bool {
        matches!(self.cabin, CabinProvenance::OrdinaryDriverPending)
            && (Self::supported_player_four_wheel(&self.car)||Self::supported_heavy_road_body(&self.car))
    }
}
impl CityVehicleOwner {
    /// Successful publication consumes the actual eviction authority. A refusal
    /// retains it, and mutates neither provenance nor the existing linear owner.
    pub fn release_ordinary_driver(
        &mut self,
        driver: OrdinaryDriver,
    ) -> Result<(), OrdinaryDriverReturn> {
        if self.id() != driver.id
            || !driver.ids.owns(&self.identity)
            || !matches!(self.cabin, CabinProvenance::OrdinaryDriverPending)
        {
            return Err(OrdinaryDriverReturn {
                error: NetworkError::Invalid("ordinary driver release full owner"),
                driver,
            });
        }
        self.cabin = CabinProvenance::SourceOrdinaryDriverReleased;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawn(graph: &DriveGraph, ids: &CityIds, kind: &str) -> Traffic {
        let mut traffic = Traffic::new(graph, ids.clone(), Default::default()).unwrap();
        let sampler = SpawnSampler::new(
            graph,
            vec![graph.edges()[0].clone()],
            SpawnKind::Explicit(kind.into()),
        )
        .unwrap();
        let candidate = traffic
            .prepare_candidate(graph, &sampler, &mut || 0.5, &mut |_, _, _| true)
            .unwrap()
            .unwrap();
        assert!(matches!(
            traffic
                .admit_vehicle(
                    graph,
                    candidate,
                    &mut |_| true,
                    &mut || 0.5,
                    crate::crowd::Wardrobe::default()
                )
                .unwrap(),
            SpawnOutcome::Spawned(_)
        ));
        traffic
    }
    #[test]
    fn actual_ordinary_driver_transfer_keeps_car_and_lease_until_eviction() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/traffic.json"))
                .unwrap();
        let mut graph = DriveGraph::default();
        let _batch = graph
            .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
            .unwrap();
        for kind in [
            "sedan", "hatch", "van", "suv", "estate", "taxi", "coupe", "pickup", "mini", "mpv", "smallvan", "classic",
        ] {
            let ids = CityIds::new(graph.budget(), 1).unwrap();
            let mut traffic = spawn(&graph, &ids, kind);
            let id = traffic.agents()[0].vehicle.id();
            let before = serde_json::to_value(&traffic.agents()[0].vehicle.car).unwrap();
            let (vehicle, driver) = traffic.detach_ordinary_driver(id).unwrap();
            assert!(traffic.agents().is_empty());
            assert_eq!(vehicle.id(), driver.id());
            assert!(vehicle.pending_ordinary_driver());
            assert!(!vehicle.has_empty_cabin());
            assert_eq!(serde_json::to_value(&vehicle.car).unwrap(), before);
            let (car, support, mut owner) = vehicle.into_parts();
            assert_eq!(ids.available(), 0);
            owner.release_ordinary_driver(driver).unwrap();
            let returned = owner.join(car, support);
            assert!(returned.has_empty_cabin());
            assert!(!returned.pending_ordinary_driver());
            assert_eq!(returned.id(), id);
            assert_eq!(serde_json::to_value(&returned.car).unwrap(), before);
            drop(returned);
            assert_eq!(ids.available(), 1);
        }
    }
    #[test]
    fn numerically_equal_foreign_driver_cannot_release_another_cabin() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/traffic.json"))
                .unwrap();
        let mut graph = DriveGraph::default();
        let _batch = graph
            .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
            .unwrap();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let foreign_ids = CityIds::new(graph.budget(), 1).unwrap();
        let mut traffic = spawn(&graph, &ids, "hatch");
        let mut other = spawn(&graph, &foreign_ids, "hatch");
        let id = traffic.agents()[0].vehicle.id();
        assert_eq!(id, other.agents()[0].vehicle.id());
        let (vehicle, driver) = traffic.detach_ordinary_driver(id).unwrap();
        let (foreign, foreign_driver) = other.detach_ordinary_driver(id).unwrap();
        let (car, support, mut owner) = vehicle.into_parts();
        let (foreign_car, foreign_support, mut foreign_owner) = foreign.into_parts();
        let refused = foreign_owner.release_ordinary_driver(driver).unwrap_err();
        assert_eq!(refused.driver.id(), id);
        owner.release_ordinary_driver(refused.driver).unwrap();
        foreign_owner
            .release_ordinary_driver(foreign_driver)
            .unwrap();
        assert!(owner.join(car, support).has_empty_cabin());
        assert!(
            foreign_owner
                .join(foreign_car, foreign_support)
                .has_empty_cabin()
        );
    }
}
