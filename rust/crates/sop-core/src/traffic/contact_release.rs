//! Source main.ts ordinary high-closing body-contact release. Active Traffic E
//! still needs driver eviction; generic detach does not authorize empty entry.
use super::*;

fn eligible(car: &Car) -> bool {
    car.four_wheel().is_some()
}
impl Traffic {
    /// Called only by the actual source high-closing active/standing body pass,
    /// after its resource/support checks, in place of its ordinary release.
    /// Removal alone is NOT empty-cabin proof: the owned pair must complete.
    /// Two-wheelers keep their existing unknown state.
    pub fn detach_after_body_contact(&mut self, id: CityActorId) -> Option<CityVehicle> {
        let mut vehicle = self.detach(id)?;
        if eligible(&vehicle.car) {
            vehicle.cabin = CabinProvenance::ContactReleasePending;
        }
        Some(vehicle)
    }
}
impl CityVehicle {
    /// Traffic.release(agent, true) leaves the driver seated, independently
    /// of loose body ownership. Never infer occupancy from the vehicle class.
    pub fn crashed_driver(&self) -> bool {
        matches!(self.cabin, CabinProvenance::CrashedDriver)
    }
    pub fn fire_driver_departed(&mut self) {
        if self.crashed_driver() {
            self.cabin = if Self::supported_bus_body(&self.car) {
                CabinProvenance::SourceBusDriverReleased
            } else {
                CabinProvenance::SourceOrdinaryDriverReleased
            };
        }
    }
    /// Seal only the private pending release, AFTER successful pair resolution,
    /// source smash and actual pose publication. It cannot certify an arbitrary
    /// loose/manual/retired body. Repeated calls and two-wheelers do nothing.
    /// This adds no person, eviction, crime handling or mutation of the Car.
    pub fn complete_source_contact_release(&mut self) -> bool {
        if matches!(self.cabin, CabinProvenance::ContactReleasePending) && eligible(&self.car) {
            self.cabin = CabinProvenance::CrashedDriver;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn with_agent(kind: &str, run: impl FnOnce(&mut Traffic, CityActorId, &CityIds)) {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/traffic.json"))
                .unwrap();
        let mut graph = DriveGraph::default();
        let _batch = graph
            .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
            .unwrap();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let mut traffic = Traffic::new(&graph, ids.clone(), Default::default()).unwrap();
        let sampler = SpawnSampler::new(
            &graph,
            vec![graph.edges()[0].clone()],
            SpawnKind::Explicit(kind.into()),
        )
        .unwrap();
        let candidate = traffic
            .prepare_candidate(&graph, &sampler, &mut || 0.5, &mut |_, _, _| true)
            .unwrap()
            .unwrap();
        let SpawnOutcome::Spawned(id) = traffic
            .admit_vehicle(
                &graph,
                candidate,
                &mut |_| true,
                &mut || 0.5,
                crate::crowd::Wardrobe::default(),
            )
            .unwrap()
        else {
            panic!("source constructor admission");
        };
        run(&mut traffic, id, &ids);
    }
    #[test]
    fn completed_contact_retains_driver_until_actual_departure() {
        for kind in ["van", "hatch"] {
            with_agent(kind, |traffic, id, ids| {
                assert!(!traffic.agents()[0].vehicle().has_empty_cabin());
                let mut v = traffic.detach_after_body_contact(id).unwrap();
                assert!(!v.has_empty_cabin(), "detach is pending, not completed");
                let before = serde_json::to_value(&v.car).unwrap();
                assert!(v.complete_source_contact_release());
                assert_eq!(serde_json::to_value(&v.car).unwrap(), before);
                assert!(!v.has_empty_cabin() && v.crashed_driver());
                assert!(!v.complete_source_contact_release(), "no replay");
                let (car, support, owner) = v.into_parts();
                let mut v = owner.join(car, support);
                assert!(v.crashed_driver());
                v.fire_driver_departed();
                assert_eq!(v.id(), id);
                assert!(v.has_empty_cabin());
                assert_eq!(ids.available(), 0);
                drop(v);
                assert_eq!(ids.available(), 1);
            });
        }
    }
    #[test]
    fn generic_detach_two_wheel_and_other_classes_never_gain_contact_vacancy() {
        with_agent("van", |traffic, id, ids| {
            let mut v = traffic.detach(id).unwrap();
            assert!(!v.complete_source_contact_release());
            assert!(!v.has_empty_cabin());
            drop(v);
            assert_eq!(ids.available(), 1);
        });
        for kind in ["bike", "moto"] {
            with_agent(kind, |traffic, id, ids| {
                let mut v = traffic.detach_after_body_contact(id).unwrap();
                assert!(!v.complete_source_contact_release());
                assert!(!v.has_empty_cabin());
                drop(v);
                assert_eq!(ids.available(), 1);
            });
        }
    }
}
