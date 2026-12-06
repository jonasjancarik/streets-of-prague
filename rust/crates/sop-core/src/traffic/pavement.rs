//! Source PavementDrivers policy and the same-car Traffic.adopt boundary.
use super::*;
#[derive(Clone, Debug)]
pub struct PavementRun {
    pub edge: Arc<DriveEdge>,
    pub station: f64,
    pub run: f64,
    offset: f64,
    merge: f64,
    half: f64,
    length: f64,
}
impl PavementRun {
    /// One genuine Source run draw. The caller retains this exact choice on IO holds.
    pub fn choose(
        car: &Car,
        edge: Arc<DriveEdge>,
        station: f64,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Option<Self>, NetworkError> {
        if !station.is_finite()
            || !(0. ..=edge.path().length()).contains(&station)
            || car.two_wheel().is_some()
        {
            return Err(NetworkError::Invalid("pavement Source edge/station/body"));
        }
        let run = (10. + sample(random)? * 20.).min(edge.path().length() - station - 20. - 8.);
        let p = edge.path().at(station);
        if run < 6. || (car.h - p.ang).cos() < 0.9 {
            return Ok(None);
        }
        let offset = (car.x - p.x) * p.ang.sin() - (car.y - p.y) * p.ang.cos();
        let merge = clamp(offset.abs() * 3., 8., 20.);
        let d = car.dimensions();
        Ok(Some(Self {
            edge,
            station,
            run,
            offset,
            merge,
            half: d.width / 2.,
            length: d.length,
        }))
    }
    pub fn distance(&self) -> f64 {
        self.run + self.merge + self.length / 2.
    }
    pub fn half_width(&self) -> f64 {
        self.half
    }
    pub fn check_others_until(&self) -> f64 {
        self.length / 2. + self.run
    }
    /// Source centre and normal; neither this query nor admission moves the car.
    pub fn point(&self, distance: f64) -> ([f64; 2], [f64; 2]) {
        let p = self.edge.path().at(self.station + distance);
        let u = clamp((self.run + self.merge - distance) / self.merge, 0., 1.);
        let side = self.offset * u * u * (3. - 2. * u);
        let n = [p.ang.sin(), -p.ang.cos()];
        ([p.x + n[0] * side, p.y + n[1] * side], n)
    }
}
pub struct PavementAdoption {
    id: CityActorId,
    owner: DriveGraphIdentity,
    pose: [f64; 7],
    ids: CityIds,
    route: Route,
    cruise: f64,
    kerb: Kerb,
}
#[derive(Debug)]
pub struct PavementReturn {
    pub vehicle: CityVehicle,
    pub error: NetworkError,
}
impl Traffic {
    /// No identity/Car replacement. Route and its genuine RNG draws are complete
    /// before the host removes the car from its current linear owner.
    pub fn prepare_pavement(
        &self,
        g: &DriveGraph,
        ids: &CityIds,
        id: CityActorId,
        car: &Car,
        run: &PavementRun,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<PavementAdoption, NetworkError> {
        if !self.owns_graph(g)
            || !self.ids.same_namespace(ids)
            || !ids.is_parked_pool()
            || !ids.contains(id)
            || !ids.is_live(id)
            || !CityVehicle::supported_player_four_wheel(car)
            || !g.owns_edge(&run.edge)
            || run.edge.refs() == 0
            || self.agents.iter().any(|a| a.vehicle.id() == id)
        {
            return Err(NetworkError::Invalid(
                "actual pavement adoption owner/route",
            ));
        }
        if self.agents.len() == self.limits.agents {
            return Err(NetworkError::Limit("pavement Traffic capacity"));
        }
        let route = Route::new(
            g,
            run.edge.clone(),
            run.station,
            &mut RouteChoice { random, pick: None },
            RouteOptions::default(),
            SearchLimits::default(),
        )?;
        let cruise = 0.95 + sample(random)? * 0.25;
        Ok(PavementAdoption {
            id,
            owner: g.identity(),
            pose: [car.x, car.y, car.h, car.vx, car.vy, car.w, car.damage],
            ids: ids.clone(),
            route,
            cruise,
            kerb: Kerb {
                off: run.offset,
                left: run.run + run.merge,
                merge: run.merge,
            },
        })
    }
    #[allow(
        clippy::result_large_err,
        reason = "Refusal retains the same canonical car and linear lease"
    )]
    pub fn adopt_pavement(
        &mut self,
        mut vehicle: CityVehicle,
        prepared: PavementAdoption,
    ) -> Result<(), PavementReturn> {
        if !self.owner.same_graph(&prepared.owner)
            || [
                vehicle.car.x,
                vehicle.car.y,
                vehicle.car.h,
                vehicle.car.vx,
                vehicle.car.vy,
                vehicle.car.w,
                vehicle.car.damage,
            ] != prepared.pose
            || vehicle.id() != prepared.id
            || !vehicle.has_city_owner(&prepared.ids)
            || !vehicle.source_parked_origin()
            || !vehicle.has_empty_cabin()
            || self.agents.len() == self.limits.agents
            || self.agents.iter().any(|a| a.vehicle.id() == vehicle.id())
        {
            return Err(PavementReturn {
                vehicle,
                error: NetworkError::Invalid("pavement same-car adoption changed"),
            });
        }
        vehicle.car.remove_source_loose();
        vehicle.support.hint = Some(crate::support::Hint::Kind(crate::support::Kind::Ground));
        vehicle.cabin = match vehicle.cabin {
            CabinProvenance::SourceParkedReturned { epoch, sequence } => {
                CabinProvenance::SourcePavementDriverReturned { epoch, sequence }
            }
            _ => CabinProvenance::SourcePavementDriver,
        };
        self.agents.push(Agent {
            vehicle,
            route: prepared.route,
            speed: 0.,
            cruise: prepared.cruise,
            stuck: 0.,
            jam: 0.,
            ignore: 0.,
            off: 0.,
            off_v: None,
            notice: None,
            controller: Default::default(),
            kerb: Some(prepared.kerb),
            bus: None,
            hired: false,
            refuse: None,police_birth_step:false,
        });
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_source_pavement_adoption_preserves_parked_lease_and_driver_authority() {
        let source: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/traffic.json"))
                .unwrap();
        let mut graph = DriveGraph::default();
        let _batch = graph
            .add_batch(serde_json::from_value(source["raws"].clone()).unwrap())
            .unwrap();
        let edge = graph
            .edges()
            .iter()
            .find(|e| e.path().length() > 50.)
            .unwrap()
            .clone();
        let station = 10.;
        let p = edge.path().at(station);
        let ids = CityIds::new_with_parked_pool(graph.budget(), 1024, 2416, 1).unwrap();
        let pool = ids.parked_pool().unwrap();
        let mut count = pool.reserve_capacity(1).unwrap();
        let (profile, paint) =
            source_constructor_profile(FourWheelClass::Hatch, &mut || 0.5).unwrap();
        let car = Car::from_profile(
            profile,
            p.x + p.ang.sin() * 3.,
            p.y - p.ang.cos() * 3.,
            p.ang,
        )
        .unwrap();
        let mut support = Support::default();
        assert!(support.restore_surface(car.x,car.y,0,0.));
        let parked = ParkedCar::from_prepared(&pool, &mut count, car, support, paint).unwrap();
        let id = parked.id();
        assert!(id.slot() >= 3440);
        let pose = [parked.car().x, parked.car().y, parked.car().h];
        let mut draws = 0;
        let run = PavementRun::choose(parked.car(), edge.clone(), station, &mut || {
            draws += 1;
            0.
        })
        .unwrap()
        .unwrap();
        assert_eq!(draws, 1);
        assert_eq!(run.run, 10.);
        assert_eq!(run.merge, 9.);
        let (start, n) = run.point(0.);
        assert!((start[0] - pose[0]).hypot(start[1] - pose[1]) < 1e-10);
        let (end, _) = run.point(run.run + run.merge);
        let lane = edge.path().at(station + run.run + run.merge);
        assert!((end[0] - lane.x).hypot(end[1] - lane.y) < 1e-10);
        assert!((n[0] * n[0] + n[1] * n[1] - 1.).abs() < 1e-12);
        let mut traffic = Traffic::new(&graph, ids.clone(), Default::default()).unwrap();
        let proof = parked.prepare_activation(graph.budget()).unwrap();
        let adoption = traffic
            .prepare_pavement(&graph, &pool, id, parked.car(), &run, &mut || {
                draws += 1;
                0.5
            })
            .unwrap();
        let vehicle = parked
            .activate(proof)
            .unwrap_or_else(|_| panic!("actual lease activation"));
        traffic.adopt_pavement(vehicle, adoption).unwrap();
        let a = &traffic.agents()[0];
        assert_eq!(a.vehicle.id(), id);
        assert_eq!([a.vehicle.car.x, a.vehicle.car.y, a.vehicle.car.h], pose);
        assert_eq!(a.speed, 0.);
        assert_eq!(a.kerb.unwrap().left, 19.);
        assert!(!a.vehicle.has_empty_cabin());
        assert_eq!(pool.active(), 1);
        assert_eq!(ids.active(), 0);
        assert!(traffic.ordinary_driver_candidate(id));
        let (vehicle, driver) = traffic.detach_ordinary_driver(id).unwrap();
        assert_eq!(driver.id(), id);
        assert!(vehicle.pending_ordinary_driver());
        let (car, support, mut owner) = vehicle.into_parts();
        owner.release_ordinary_driver(driver).unwrap();
        let vehicle = owner.join(car, support);
        assert!(vehicle.has_empty_cabin());
        assert_eq!(vehicle.id(), id);
        drop(vehicle);
        assert_eq!(pool.active(), 0);
    }
}
