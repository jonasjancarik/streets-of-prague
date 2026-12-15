//! Bus-specific actual graph/phase preflight and same-Traffic admission. No new
//! actor registry, mover, Source clock or construction RNG is introduced here.
use super::*;
use sop_core::network::{DriveGraphIdentity, GraphMemory};
pub const MISSING_ROADS: &str = "bus road receipts preparing";
pub(super) struct Guard {
    pub(super) owner: DriveGraphIdentity,
    pub(super) before: Option<(u64, f64)>,
    ids: Vec<CityActorId>,
    held: Vec<Option<CityActorId>>,
    errors: Vec<(CityActorId, NetworkError)>,
    _memory: GraphMemory,
}
impl Guard {
    fn new(g: &DriveGraph) -> Result<Self, NetworkError> {
        let bytes = std::mem::size_of::<Self>()
            + 1024
                * (std::mem::size_of::<CityActorId>()
                    + std::mem::size_of::<Option<CityActorId>>()
                    + std::mem::size_of::<(CityActorId, NetworkError)>());
        let memory = g.budget().reserve_memory(bytes)?;
        Ok(Self {
            owner: g.identity(),
            before: None,
            ids: Vec::with_capacity(1024),
            held: vec![None; 1024],
            errors: Vec::with_capacity(1024),
            _memory: memory,
        })
    }
    pub(super) fn holds(&self, id: CityActorId) -> bool {
        held(&self.held, id)
    }
    pub(super) fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.ids.capacity() * std::mem::size_of::<CityActorId>()
            + self.held.capacity() * std::mem::size_of::<Option<CityActorId>>()
            + self.errors.capacity() * std::mem::size_of::<(CityActorId, NetworkError)>()
    }
}

impl NativeTraffic {
    pub(crate) fn advance_bus_doors(&mut self, dt: f64) -> Result<(), NetworkError> {
        if !dt.is_finite() || dt < 0. {
            return Err(NetworkError::Invalid("bus actual render clock"));
        }
        for v in self
            .traffic
            .vehicles_mut()
            .filter(|v| matches!(v.car.body_key(), "bus" | "minibus"))
        {
            v.car.swing_doors(dt);
        }
        Ok(())
    }
    pub(crate) fn set_bus_passenger(
        &mut self,
        ride: Option<&sop_core::buses::Ride>,
    ) -> Result<(), NetworkError> {
        let id = ride.and_then(|r| r.vehicle);
        if let Some(r) = ride
            && id.is_some()
            && !r.lost(&self.traffic)?
        {
            r.actual(&self.traffic)?;
        }
        self.bus_passenger = id;
        Ok(())
    }
    pub(crate) fn prepare_buses(&mut self, g: &DriveGraph) -> Result<(), NetworkError> {
        self.traffic.prepare_buses(g)?;
        if self.bus_navigation.is_none() {
            self.bus_navigation = Some(Guard::new(g)?);
        }
        Ok(())
    }
    pub(crate) fn take_passenger_bus(&mut self,permit:sop_core::buses::Takeover)->Result<(sop_core::traffic::CityVehicle,sop_core::traffic::BusDriver),NetworkError>{permit.release(&mut self.traffic)}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn timetable_run(&mut self, id: CityActorId) -> Option<&mut sop_core::buses::Run> {
        self.traffic.agents_mut_bus(id)
    }
    pub(crate) fn core_traffic(&self) -> &Traffic {
        &self.traffic
    }
    pub(crate) fn board_bus(
        &mut self,
        ride: &mut sop_core::buses::Ride,
        id: CityActorId,
        at: [f64; 2],
    ) -> Result<(), NetworkError> {
        ride.board(&mut self.traffic, id, at)
    }
    pub(crate) fn leave_bus(
        &mut self,
        ride: &mut sop_core::buses::Ride,
    ) -> Result<(), NetworkError> {
        ride.leave(&mut self.traffic)
    }
    pub(crate) fn hold_waiting_bus(&mut self,id:CityActorId)->Result<(),NetworkError>{let a=self.traffic.agents_mut_bus(id).ok_or(NetworkError::Invalid("waiting actual bus"))?;a.dwell=a.dwell.max(2.);Ok(())}
    pub(crate) fn hold_bus(&mut self, id: CityActorId) -> Result<(), NetworkError> {
        let a = self
            .traffic
            .agents_mut_bus(id)
            .ok_or(NetworkError::Invalid("held actual ridden bus"))?;
        a.dwell = a.dwell.max(0.6);
        Ok(())
    }
    pub(crate) fn preflight_bus_frame(
        &mut self,
        g: &DriveGraph,
        dt: f64,
        ready: &mut dyn FnMut(CityActorId, &DriveEdge) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        let Some(work) = &mut self.bus_navigation else {
            if self.traffic.agents().iter().any(|a| a.bus().is_some()) {
                return Err(NetworkError::Invalid("bus navigation consumer absent"));
            }
            return Ok(());
        };
        if !g.owns_identity(&work.owner) || self.pending_population.is_some() {
            return Err(NetworkError::Invalid("bus navigation graph/phase owner"));
        }
        work.before = Some((self.steps, dt));
        work.held.fill(None);
        work.errors.clear();
        work.ids.clear();
        work.ids.extend(
            self.traffic
                .agents()
                .iter()
                .filter(|a| a.bus().is_some())
                .map(|a| a.vehicle().id()),
        );
        for id in &work.ids {
            match self
                .traffic
                .preflight_bus_step(g, *id, dt, &mut |e| ready(*id, e))
            {
                Ok(()) => {}
                Err(error @ NetworkError::Limit(_))
                | Err(error @ NetworkError::Invalid(MISSING_ROADS)) => {
                    work.held[id.slot() as usize] = Some(*id);
                    work.errors.push((*id, error));
                }
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
    pub(crate) fn preflight_bus_start(
        &mut self,
        g: &DriveGraph,
        start: &sop_core::buses::Start,
        ready: &mut dyn FnMut(&DriveEdge) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        self.traffic.preflight_bus_start(g, start, ready)
    }
    /// The Source selection/caption owner calls this after its actual GPU/World and
    /// protected-rider obligations are ready, before the next snapshot is frozen.
    pub(crate) fn admit_bus(
        &mut self,
        g: &DriveGraph,
        start: sop_core::buses::Start,
        world: &impl Ground,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<CityActorId, NetworkError> {
        if self.fault.is_some()
            || self.pending_population.is_some()
            || self.events.len() == self.limits.events
        {
            return Err(NetworkError::Invalid(
                "bus admission actual phase/event capacity",
            ));
        }
        let protected = self.mounted_riders()
            + self
                .external_bodies
                .iter()
                .filter(|b| b.mounted_rider)
                .count();
        if self.ids.available() <= protected {
            return Err(NetworkError::Limit(
                "bus protects actual mounted ejection identities",
            ));
        }
        let p = start.edge.path().at(start.station);
        if !traffic_footprint_ready_at(world, [p.x, p.y]) || world.base_cell(p.x, p.y) == 255 {
            return Err(NetworkError::Invalid(
                "bus actual spawn support unavailable",
            ));
        }
        let id = self.traffic.add_bus(g, start, random)?;
        let v = self
            .traffic
            .vehicle_mut(id)
            .ok_or(NetworkError::Invalid("bus actual adopted body"))?;
        v.support.track(world, v.car.x, v.car.y);
        self.event(Event::Spawned(id))?;
        self.extract(world)?;
        Ok(id)
    }
    pub(crate) fn bus_navigation_status(&self) -> serde_json::Value {
        self.bus_navigation.as_ref().map(|g|serde_json::json!({"prepared":true,"before_step":g.before.map(|v|v.0),"errors":g.errors.iter().map(|(id,e)|serde_json::json!({"id":id,"error":format!("{e}")})).collect::<Vec<_>>(),"bytes":g.bytes()})).unwrap_or(serde_json::Value::Null)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    struct Flat;
    impl Ground for Flat {
        fn height(&self, _x: f64, _y: f64) -> f64 {
            0.
        }
        fn solid(&self, _x: f64, _y: f64) -> bool {
            false
        }
    }
    fn bus_fixture(graph: &mut DriveGraph) -> (sop_core::network::DriveBatch, sop_core::buses::Start) {
        let raw = serde_json::json!([{"id":"native-bus-road","u":"a","v":"b","pts":[[0.,0.],[300.,0.]],"hw":"residential","width":8.,"oneway":true}]);
        let batch = graph
            .add_batch(serde_json::from_value(raw).unwrap())
            .unwrap();
        let edge = graph.get("native-bus-road").unwrap().clone();
        let line = sop_core::buses::Line::prepare(
            "176".into(),
            "Owned CPU lifecycle".into(),
            edge.path().clone(),
            vec![
                sop_core::buses::Halt {
                    along: 100.,
                    name: "Board".into(),
                    platform: None,
                },
                sop_core::buses::Halt {
                    along: 220.,
                    name: "Alight".into(),
                    platform: None,
                },
            ],
            graph.budget(),
        )
        .unwrap();
        let start = sop_core::buses::Start {
            line,
            edge,
            station: 6.,
            along: 6.,
        };
        (batch, start)
    }
    #[test]
    fn initial_bus_precedes_ordinary_traffic_and_does_not_spend_its_attempt() {
        let mut graph = DriveGraph::default();
        let (_batch, start) = bus_fixture(&mut graph);
        let ids = sop_core::city_identity::CityIds::new(graph.budget(), 1024).unwrap();
        let mut traffic = NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
        traffic.prepare_buses(&graph).unwrap();
        let before = ids.available();
        traffic.preflight_bus_start(&graph, &start, &mut |_| Ok(())).unwrap();
        let bus = traffic.admit_bus(&graph, start, &Flat, &mut || 0.5).unwrap();
        let edges = [graph.edges()[0].clone()];
        let mut frame = Frame {
            game: &Game::default(), dt: 0., clock: 0.,
            density: Density {
                graphics: 1. / f64::from(sop_core::traffic::traffic_wanted(0.).unwrap()),
                country: 1., quiet: false,
            },
            edges: Candidates::Constructor(&edges, [0., 0.]),
            offscreen: &mut |_, _| false,
            profile: Profile::NativeKnownActors,
        };
        let mut draws = 0;
        traffic.initialize(&graph, &Flat, &mut frame, &mut || { draws += 1; 0.5 }, &mut |_| true).unwrap();
        assert!(traffic.initial_complete());
        assert_eq!(traffic.initial_requested, 1);
        assert!(draws > 0);
        assert_eq!(traffic.agents().len(), 2);
        assert_eq!(traffic.agents()[0].vehicle().id(), bus);
        assert!(traffic.agents()[0].bus().is_some() && traffic.agents()[1].bus().is_none());
        assert_eq!(ids.available(), before - 2);
    }
    #[test]
    fn bus_native_owner_keeps_lease_render_pause_and_inspector_stop_without_new_body() {
        let mut graph = DriveGraph::default();
        let (batch, start) = bus_fixture(&mut graph);
        let ids = sop_core::city_identity::CityIds::new(graph.budget(), 1024).unwrap();
        let mut traffic = NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
        traffic.prepare_buses(&graph).unwrap();
        let before = ids.available();
        traffic
            .preflight_bus_start(&graph, &start, &mut |_| Ok(()))
            .unwrap();
        let id = traffic
            .admit_bus(&graph, start, &Flat, &mut || 0.5)
            .unwrap();
        assert_eq!(ids.available(), before - 1);
        assert_eq!(traffic.agents().len(), 1);
        assert_eq!(traffic.poses()[0].id, id);
        assert!(traffic.vehicle(id).unwrap().car.physical.is_none());
        // Source controller reaches its actual stop; no host car placement/injection.
        for _ in 0..1800 {
            let mut query = |_, _, _: &mut sop_core::traffic::ObstacleBuffer| Ok(());
            let mut input = sop_core::traffic::ControllerInputs {
                near: &mut query,
                parked_cars:None, external_cars: &[],
                emergencies: &[],
                signals: sop_core::traffic::SignalProvider::Absent,
            };
            traffic
                .traffic
                .update(&graph, 1. / 60., &mut input, &mut || 0.5)
                .unwrap();
            if traffic.traffic.bus_agent(id).unwrap().bus().unwrap().dwell > 1.6 {
                traffic
                    .traffic
                    .update(&graph, 1. / 60., &mut input, &mut || 0.5)
                    .unwrap();
                break;
            }
        }
        let at = {
            let c = &traffic.vehicle(id).unwrap().car;
            [c.x, c.y]
        };
        let mut ride = sop_core::buses::Ride::new(&graph);
        traffic.board_bus(&mut ride, id, at).unwrap();
        traffic.set_bus_passenger(Some(&ride)).unwrap();
        assert_eq!(traffic.bus_passenger, Some(id));
        let prior = traffic.vehicle(id).unwrap().car.door;
        traffic.advance_bus_doors(0.).unwrap();
        assert_eq!(traffic.vehicle(id).unwrap().car.door, prior);
        traffic.advance_bus_doors(0.25).unwrap();
        assert!(traffic.vehicle(id).unwrap().car.door.unwrap()[2] > 0.);
        assert_eq!(traffic.vehicle(id).unwrap().id(), id);
        assert_eq!(ids.available(), before - 1);
        traffic.traffic.agents_mut_bus(id).unwrap().dwell = 0.1;
        traffic.hold_bus(id).unwrap();
        assert_eq!(
            traffic.traffic.bus_agent(id).unwrap().bus().unwrap().dwell,
            0.6
        );
        traffic.leave_bus(&mut ride).unwrap();
        traffic.set_bus_passenger(Some(&ride)).unwrap();
        assert_eq!(traffic.bus_passenger, None);
        assert!(!traffic.traffic.bus_agent(id).unwrap().hired());
        assert_eq!(traffic.agents().len(), 1);
        drop(ride);
        drop(traffic);
        assert_eq!(ids.available(), before);
        drop(batch);
    }
}