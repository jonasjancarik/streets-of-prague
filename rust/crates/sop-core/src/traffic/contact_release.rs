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

// A side impact on a two-way street can leave a driver between the
// two lane centres. Only recover to the right on the same surveyed
// carriageway, well inside the link, with a matching opposite lane.
fn displaced_left(edge: &DriveEdge, car: &Car, p: crate::network::Projection) -> bool {
    let raw = edge.raw();
    if p.d > 3.5 || (p.ang - car.h).cos() < 0.98
        || p.s < car.dimensions().length || p.s + car.dimensions().length > edge.path().length()
        || !edge.two_way() || raw.park != Some([Some(ParkingOrientation::No); 2])
        || raw.source_lane.as_ref().and_then(|l| l.width).is_none()
    {
        return false;
    }
    let at = edge.path().at(p.s);
    let left = (car.y - at.y) * p.ang.cos() - (car.x - at.x) * p.ang.sin();
    // A car can already be within the normal two-metre projection
    // of its own lane, yet straddle the centre line with a quarter of
    // its width. Only the opposing-tram check needs this case. Require
    // both lane projections to agree on the position of the centre.
    let half = car.dimensions().width / 2.;
    let straddling = p.d <= 2. && left > half
        && (edge.relative_at(p.s) - left).abs() <= half / 2.;
    if left <= 2. && !straddling {
        return false;
    }
    let Some(twin) = edge.twin_edge() else { return false };
    let path = twin.path();
    let q = project(path, car.x, car.y, 0., path.length());
    let other = path.at(q.s);
    let between = (car.y - other.y) * q.ang.cos() - (car.x - other.x) * q.ang.sin();
    twin.refs() > 0 && !twin.raw().bridge && !twin.raw().tunnel
        && q.s > 0. && q.s < path.length() && between > 0.
        && (if straddling { (between - left).abs() <= half } else { q.d <= 2. })
        && (p.ang - q.ang).cos() < -0.98 && level_on_lane(&twin, q.s).unwrap_or(0) == 0
}

/// Identify a lane under the stopped vehicle. Never take a crossing,
/// an opposing lane or a different deck. At a junction the two map
/// centrelines may be offset by a lane width (e.g. Vodičkova). Only
/// continue across that gap via a connected, forward road.
fn return_lane(graph: &DriveGraph, car: &Car) -> Option<(Arc<DriveEdge>, f64)> {
    let street = |e: &DriveEdge| e.refs() > 0 && !e.raw().bridge && !e.raw().tunnel;
    graph.edges().iter()
        .filter(|e| street(e))
        .filter_map(|edge| {
            let path = edge.path();
            let p = project(path, car.x, car.y, 0., path.length());
            if p.d > 3.5 || p.s < 0.5 || (p.ang - car.h).cos() < 0.935
                || level_on_lane(edge, p.s).unwrap_or(0) != 0
                || (p.d > 2. && !displaced_left(edge, car, p))
            {
                return None;
            }
            if p.s + 2. <= path.length() {
                return Some((edge, p.s, p.d));
            }
            // The rear is still on the incoming lane. Require the
            // centre to have passed the start of the exit and leave
            // room for the entire vehicle to re-enter that lane.
            graph.outgoing(&edge.raw().v).iter()
                .filter(|e| Some(e.serial()) != edge.twin() && street(e))
                .filter_map(|next| {
                    let path = next.path();
                    let q = project(path, car.x, car.y, 0., path.length());
                    (q.s > 0. && q.s <= 4. && q.s + car.dimensions().length <= path.length()
                        && q.d <= 3.5 && (q.ang - p.ang).cos() > 0.97
                        && (q.ang - car.h).cos() > 0.96
                        && level_on_lane(next, q.s).unwrap_or(0) == 0)
                        .then_some((next, q.s, q.d))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(edge, s, _)| (edge.clone(), s))
}

// A bridge has its own support even where a second road runs beneath it.
// Require the whole car on one mapped deck and already aligned inside
// the lane. This is a return to the controller, never a reversal or a
// transfer over a ramp or to the ground graph.
fn bridge_lane(graph: &DriveGraph, vehicle: &CityVehicle) -> Option<(Arc<DriveEdge>, f64)> {
    let c = &vehicle.car;
    let support = &vehicle.support;
    let level = support.level?;
    if level <= 0 || !support.height.is_some_and(f64::is_finite)
        || support.overboard.is_some() || support.road_level.is_some_and(|z| z != level)
    {
        return None;
    }
    let body = c.dimensions();
    graph.edges().iter().filter_map(|edge| {
        let raw = edge.raw();
        if edge.refs() == 0 || !raw.bridge || raw.tunnel || raw.deck.is_none()
            || !edge.allows_ordinary(false)
        {
            return None;
        }
        let path = edge.path();
        let p = project(path, c.x, c.y, 0., path.length());
        let half = 0.5 * body.length;
        if p.d > 0.75 || p.s < half + 1. || p.s + half + 1. > path.length() {
            return None;
        }
        let aligned = [p.s - half, p.s, p.s + half].into_iter().all(|s| {
            level_on_lane(edge, s) == Some(level) && (path.at(s).ang - c.h).cos() > 0.994
        });
        aligned.then_some((edge, p.s, p.d))
    }).min_by(|a, b| a.2.total_cmp(&b.2)).map(|(edge, s, _)| (edge.clone(), s))
}

impl CityVehicle {
    pub fn can_resume_on_bridge(&self, graph: &DriveGraph) -> bool {
        self.car.four_wheel().is_some_and(|p| p.class.ordinary() && p.class != FourWheelClass::Taxi)
            && bridge_lane(graph, self).is_some()
    }

    /// An opposing tram may only prompt a return away from its own track.
    pub fn can_return_right(&self, graph: &DriveGraph) -> bool {
        return_lane(graph, &self.car).is_some_and(|(edge, _)| {
            let path = edge.path();
            let p = project(path, self.car.x, self.car.y, 0., path.length());
            displaced_left(&edge, &self.car, p)
        })
    }
}

impl Traffic {
    /// A seated driver obstructing a tram in a shared lane can resume the
    /// usual route controller. No constructor, replacement ID or pose write.
    /// On any refusal the host gets back the exact original loose occupant.
    #[allow(clippy::result_large_err, reason = "The existing vehicle owns a linear city lease")]
    pub fn rejoin_shared_lane(
        &mut self,
        graph: &DriveGraph,
        mut vehicle: CityVehicle,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), CityVehicle> {
        let c = &vehicle.car;
        if !self.owns_graph(graph) || !self.ids.owns(&vehicle.identity)
            || self.agents.len() >= self.limits.agents
            || self.agents.iter().any(|a| a.vehicle.id() == vehicle.id())
            || !vehicle.crashed_driver() || vehicle.source_parked_origin()
            || !c.source_loose().is_member() || c.burnt == Some(true) || c.damage >= 35.
            || c.speed() > 0.15 || c.w.abs() > 0.08
            || !c.four_wheel().is_some_and(|p| p.class.ordinary() && p.class != FourWheelClass::Taxi)
        {
            return Err(vehicle);
        }
        let level = vehicle.support.level.or(vehicle.support.road_level).unwrap_or(0);
        let lane = if level > 0 { bridge_lane(graph, &vehicle) }
            else if level == 0 { return_lane(graph, c) } else { None };
        let Some((edge, station)) = lane else {
            return Err(vehicle);
        };
        let hint = if level > 0 {
            crate::network::road_hint(&edge, station)
        } else {
            crate::support::Hint::Kind(crate::support::Kind::Ground)
        };
        let p = edge.path().at(station);
        let offset = (c.x - p.x) * p.ang.sin() - (c.y - p.y) * p.ang.cos();
        let Ok(route) = Route::new(
            graph, edge, station, &mut RouteChoice { random, pick: None },
            RouteOptions::default(), SearchLimits::default(),
        ) else {
            return Err(vehicle);
        };
        // Already on the road, not emerging from a parking bay.
        // Keep the measured offset so that bumper checks, tram
        // priority and crossing reservations apply from tick one.
        vehicle.car.remove_source_loose();
        vehicle.cabin = CabinProvenance::Unknown;
        vehicle.support.hint = Some(hint);
        self.agents.push(Agent {
            vehicle, route, speed: 0., cruise: 1., stuck: 0., jam: 0., ignore: 0.,
            off: offset, off_v: Some(0.), notice: None, controller: Default::default(),
            bus: None, hired: false, refuse: None, police_birth_step: false,
            kerb: None,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn with_agent(kind: &str, run: impl FnOnce(&mut Traffic, CityActorId, &CityIds)) {
        with_graph(kind, |t, id, ids, _| run(t, id, ids));
    }
    fn with_graph(kind: &str, run: impl FnOnce(&mut Traffic, CityActorId, &CityIds, &DriveGraph)) {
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
        run(&mut traffic, id, &ids, &graph);
    }
    #[test]
    fn only_a_released_driver_with_a_matching_live_lane_can_rejoin() {
        with_graph("mini", |traffic, id, ids, graph| {
            let mut v = traffic.detach_after_body_contact(id).unwrap();
            let p = graph.edges()[0].path().at(30.);
            v.car.x = p.x;
            v.car.y = p.y;
            v.car.h = p.ang;
            v.car.vx = 0.;
            v.car.vy = 0.;
            v.publish_source_loose().unwrap();
            let mut never = || panic!("refusing a return consumed a route draw");
            let mut v = traffic.rejoin_shared_lane(graph, v, &mut never).unwrap_err();
            assert!(v.complete_source_contact_release());
            v.car.h = p.ang + 1.;
            let mut v = traffic.rejoin_shared_lane(graph, v, &mut never).unwrap_err();
            v.car.h = p.ang;
            v.car.damage = 40.;
            let mut v = traffic.rejoin_shared_lane(graph, v, &mut never).unwrap_err();
            v.car.damage = 2.;
            v.car.y = p.y + 0.6;
            let position = (v.car.x, v.car.y, v.car.h, v.car.damage);
            assert!(traffic.rejoin_shared_lane(graph, v, &mut || 0.5).is_ok());
            let driver = &traffic.agents()[0];
            assert!(driver.kerb.is_none());
            let v = driver.vehicle();
            assert_eq!(v.id(), id);
            assert_eq!(ids.available(), 0);
            assert_eq!((v.car.x, v.car.y, v.car.h, v.car.damage), position);
            assert!(!v.crashed_driver() && !v.has_empty_cabin());
            assert!(!v.car.source_loose().is_member());
            assert!(traffic.ordinary_driver_candidate(id));
        });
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
