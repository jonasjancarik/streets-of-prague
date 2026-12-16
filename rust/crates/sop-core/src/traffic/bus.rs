//! Source Traffic.addBus. Actual Traffic remains the sole body/route owner.
use super::*;
impl Traffic {
    pub fn available_ids(&self) -> usize {
        self.ids.available()
    }
    pub(crate) fn owns_identity(&self, owner: &DriveGraphIdentity) -> bool {
        self.owner.same_graph(owner)
    }
    pub fn prepare_buses(&mut self, g: &DriveGraph) -> Result<(), NetworkError> {
        if !self.owns_graph(g) {
            return Err(NetworkError::Invalid("bus traffic owner"));
        }
        let work = self.controller.as_mut().ok_or(NetworkError::Invalid(
            "bus requires actual Traffic controller",
        ))?;
        if work.bus_detour.is_none() {
            work.bus_detour = Some(crate::buses::Detour::new(g)?);
        }
        if work.bus_options.is_none() {
            work.bus_options_memory = Some(
                g.budget()
                    .reserve_memory(128 * std::mem::size_of::<Arc<DriveEdge>>())?,
            );
            work.bus_options = Some(Vec::with_capacity(128));
        }
        Ok(())
    }
    pub fn preflight_bus(&self, g: &DriveGraph) -> Result<(), NetworkError> {
        if !self.owns_graph(g)
            || self
                .controller
                .as_ref()
                .is_none_or(|w| w.bus_detour.is_none())
        {
            return Err(NetworkError::Invalid("bus traffic/controller owner"));
        }
        if self.agents.len() >= self.limits.agents || self.ids.available() == 0 {
            return Err(NetworkError::Limit("bus actor/traffic capacity"));
        }
        Ok(())
    }
    /// Caller retains the exact selected Start while its actual model/caption and
    /// support resources prepare. This boundary is entered only after readiness;
    /// source Car's paint draw precedes Route's real null-pick fallback draws.
    pub fn add_bus(
        &mut self,
        g: &DriveGraph,
        start: crate::buses::Start,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<CityActorId, NetworkError> {
        self.preflight_bus(g)?;
        let mut run = start.prepare_run(g)?;
        if self.controller.as_ref().unwrap().bus_probe.is_none() {
            self.controller.as_mut().unwrap().bus_probe = Some(crate::buses::Run::new(
                start.line.clone(),
                start.along,
                g.budget(),
            )?);
        }
        let allocation = g.budget().reserve_owned(0, 8192)?;
        let class = if start.line.small() {
            FourWheelClass::Minibus
        } else {
            FourWheelClass::Bus
        };
        let profile = crate::vehicle::profile(class, None)
            .ok_or(NetworkError::Invalid("actual source bus profile"))?;
        let _paint = sample(random)?;
        let p = start.edge.path().at(start.station);
        let mut car = Car::from_profile(profile, p.x, p.y, p.ang)
            .ok_or(NetworkError::Invalid("actual source bus constructor"))?;
        let scratch = self
            .controller
            .as_mut()
            .unwrap()
            .bus_detour
            .as_mut()
            .unwrap();
        let route = Route::new_with_checked_pick(
            g,
            start.edge.clone(),
            start.station,
            &mut RouteChoice { random, pick: None },
            RouteOptions {
                main: true,
                lean: false,
            },
            SearchLimits::default(),
            &mut |e, opts| run.pick(g, e, opts, scratch),
        )?;
        controller::initialise_heavy_centre(&mut car, &route);
        let identity = self.ids.allocate()?;
        let mut support = Support::default();
        support.hint = Some(road_hint(&start.edge, start.station));
        let vehicle = CityVehicle {
            identity,
            car,
            support,
            paint: Cow::Borrowed("#c8102e"),
            cabin: CabinProvenance::Unknown,
            _allocation: allocation,
        };
        let id = vehicle.id();
        self.agents.push(Agent {
            vehicle,
            route,
            speed: start.edge.speed() * 0.6,
            cruise: 0.9,
            stuck: 0.,
            jam: 0.,
            ignore: 0.,
            off: 0.,
            off_v: None,
            notice: None,
            controller: Default::default(),
            kerb: None,
            bus: Some(run),
            hired: false,
            refuse:None,police_birth_step:false,
        });
        Ok(id)
    }
    /// Pure actor/RNG preflight at a real upcoming Route extension. The retained
    /// policy work area may change; actual BusRun/Car/Route and all timers do not.
    /// Every inspected outgoing node must have authoritative metadata receipts.
    pub fn preflight_bus_step(
        &mut self,
        g: &DriveGraph,
        id: CityActorId,
        dt: f64,
        ready: &mut dyn FnMut(&DriveEdge) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        if !dt.is_finite() || !(0. ..=1. / 60. + 1e-12).contains(&dt) || !self.owns_graph(g) {
            return Err(NetworkError::Invalid("bus controller preflight frame"));
        }
        let a = self
            .agents
            .iter()
            .find(|a| a.vehicle.id() == id)
            .ok_or(NetworkError::Invalid(
                "bus controller preflight actual agent",
            ))?;
        let Some(bus) = &a.bus else {
            return Ok(());
        };
        let front = &a.route.legs()[0];
        let on = front.end() - a.route.station();
        if on > (a.speed + 9. * dt) * dt {
            return Ok(());
        }
        let last = a
            .route
            .legs()
            .iter()
            .rev()
            .find_map(|l| l.edge())
            .ok_or(NetworkError::Invalid("bus actual route tail"))?;
        let work = self
            .controller
            .as_mut()
            .ok_or(NetworkError::Invalid("bus source controller work"))?;
        let probe = work
            .bus_probe
            .as_mut()
            .ok_or(NetworkError::Invalid("bus policy preflight work"))?;
        probe.copy_policy_from(bus)?;
        let scratch = work
            .bus_detour
            .as_mut()
            .ok_or(NetworkError::Invalid("bus detour preflight work"))?;
        ready(last)?;
        let opts = g.outgoing(&last.raw().v);
        let mut filtered = [const { None }; 128];
        if opts.len() > filtered.len() {
            return Err(NetworkError::Limit("bus preflight outgoing capacity"));
        }
        let mut n = 0;
        for f in opts {
            if Some(f.serial()) != last.twin() {
                filtered[n] = Some(f.clone());
                n += 1;
            }
        }
        // Reuse a retained vector for the exact Source options, not a second graph.
        let options = work
            .bus_options
            .as_mut()
            .ok_or(NetworkError::Invalid("bus outgoing preflight work"))?;
        options.clear();
        options.extend(filtered[..n].iter().flatten().cloned());
        let result = probe
            .pick_ready(g, last, options, scratch, ready)
            .map(|_| ());
        options.clear();
        result
    }
    pub fn preflight_bus_start(
        &mut self,
        g: &DriveGraph,
        start: &crate::buses::Start,
        ready: &mut dyn FnMut(&DriveEdge) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        self.preflight_bus(g)?;
        if self.controller.as_ref().unwrap().bus_probe.is_none() {
            self.controller.as_mut().unwrap().bus_probe = Some(start.prepare_run(g)?);
        }
        let work = self.controller.as_mut().unwrap();
        let initial = work.bus_probe.as_mut().unwrap();
        initial.reset_policy(start.line.clone(), start.along)?;
        let scratch = work.bus_detour.as_mut().unwrap();
        let options = work.bus_options.as_mut().unwrap();
        let mut edge = start.edge.clone();
        for left in (1..=3).rev() {
            ready(&edge)?;
            let all = g.outgoing(&edge.raw().v);
            if all.len() > options.capacity() {
                return Err(NetworkError::Limit("bus constructor outgoing work"));
            }
            options.clear();
            options.extend(
                all.iter()
                    .filter(|f| Some(f.serial()) != edge.twin())
                    .cloned(),
            );
            let next = initial.pick_ready(g, &edge, options, scratch, ready)?;
            options.clear();
            if let Some(next) = next {
                edge = next;
            } else {
                let mut spent = 0;
                return bus_fallback_ready(g, &edge, left, ready, &mut spent);
            }
        }
        Ok(())
    }
    pub fn bus_agent(&self, id: CityActorId) -> Option<&Agent> {
        self.agents
            .iter()
            .find(|a| a.vehicle.id() == id && a.bus.is_some())
    }
    pub fn agents_mut_bus(&mut self, id: CityActorId) -> Option<&mut crate::buses::Run> {
        self.agents
            .iter_mut()
            .find(|a| a.vehicle.id() == id)?
            .bus
            .as_mut()
    }
    pub fn set_bus_hired(&mut self, id: CityActorId, on: bool) -> Result<(), NetworkError> {
        let a = self
            .agents
            .iter_mut()
            .find(|a| a.vehicle.id() == id && a.bus.is_some())
            .ok_or(NetworkError::Invalid("bus passenger actual agent"))?;
        a.hired = on;
        if on {
            let run = a.bus.as_mut().unwrap();
            run.dwell = run.dwell.max(2.);
        }
        Ok(())
    }
}

fn bus_fallback_ready(
    g: &DriveGraph,
    e: &DriveEdge,
    depth: usize,
    ready: &mut dyn FnMut(&DriveEdge) -> Result<(), NetworkError>,
    spent: &mut usize,
) -> Result<(), NetworkError> {
    if depth == 0 {
        return Ok(());
    }
    *spent += 1;
    if *spent > 4096 {
        return Err(NetworkError::Limit("bus fallback constructor work"));
    }
    ready(e)?;
    for f in g.outgoing(&e.raw().v) {
        bus_fallback_ready(g, f, depth - 1, ready, spent)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bus_metadata_preflight_and_real_shared_controller_keep_constructor_identity() {
        let mut g = DriveGraph::default();
        let raw = serde_json::json!({"id":"bus-test-road","u":"a","v":"b","pts":[[0.,0.],[200.,0.]],"hw":"residential","width":8.,"oneway":true});
        let batch = g
            .add_batch(serde_json::from_value(vec![raw].into()).unwrap())
            .unwrap();
        let edge = g.get("bus-test-road").unwrap().clone();
        let ids = CityIds::new(g.budget(), 1024).unwrap();
        let mut t = Traffic::new(&g, ids.clone(), TrafficLimits::default()).unwrap();
        t.prepare_controller(&g, ControllerLimits::default())
            .unwrap();
        t.prepare_buses(&g).unwrap();
        let line = crate::buses::Line::prepare(
            "176".into(),
            "Source policy fixture".into(),
            edge.path().clone(),
            vec![
                crate::buses::Halt {
                    along: 100.,
                    name: "First".into(),
                    platform: None,
                },
                crate::buses::Halt {
                    along: 180.,
                    name: "Next".into(),
                    platform: None,
                },
            ],
            g.budget(),
        )
        .unwrap();
        let start = crate::buses::Start {
            line,
            edge,
            station: 6.,
            along: 6.,
        };
        let before = ids.available();
        assert!(
            t.preflight_bus_start(&g, &start, &mut |_| Err(NetworkError::Invalid(
                "missing metadata"
            )))
            .is_err()
        );
        assert!(t.agents().is_empty());
        assert_eq!(ids.available(), before);
        t.preflight_bus_start(&g, &start, &mut |_| Ok(())).unwrap();
        let draws = std::cell::Cell::new(0);
        let mut r = || {
            draws.set(draws.get() + 1);
            0.5
        };
        let id = t.add_bus(&g, start, &mut r).unwrap();
        assert_eq!(
            draws.get(),
            1,
            "fixed paint still consumes exactly Source Car's paint draw, no cruise draw"
        );
        assert_eq!(t.agents()[0].vehicle().id(), id);
        let a = &t.agents()[0];
        let rear = a.route.lookahead(0.).p;
        let front = a.route.lookahead(6.).p;
        let angle = if (front.x-rear.x).hypot(front.y-rear.y) > 3. {
            (front.y-rear.y).atan2(front.x-rear.x)
        } else { rear.ang };
        let initial = [a.vehicle.car.x, a.vehicle.car.y];
        assert!((initial[0]-rear.x-angle.cos()*2.52).hypot(initial[1]-rear.y-angle.sin()*2.52) < 1e-9);
        assert!(t.agents()[0].vehicle().car.physical.is_none());
        assert!(!CityVehicle::supported_player_four_wheel(
            &t.agents()[0].vehicle().car
        ));
        for step in 0..1800 {
            let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
            let mut input = ControllerInputs {
                near: &mut near,
                parked_cars:None, external_cars: &[],
                emergencies: &[],
                signals: SignalProvider::Absent,
            };
            t.update(&g, 1. / 60., &mut input, &mut r).unwrap();
            if step == 0 {
                let c = &t.bus_agent(id).unwrap().vehicle.car;
                assert!((c.x-initial[0]).hypot(c.y-initial[1]) < 0.5, "first tick must not turn placement into velocity");
            }
            if t.bus_agent(id).unwrap().bus().unwrap().dwell > 0. {
                break;
            }
        }
        let a = t.bus_agent(id).unwrap();
        assert!(a.bus().unwrap().dwell > 0.);
        assert_eq!(
            draws.get(),
            4,
            "Source notice draws twice, then the genuine dwell draw"
        );
        let at = [a.vehicle().car.x, a.vehicle().car.y];
        let mut ride = crate::buses::Ride::new(&g);
        assert_eq!(ride.boardable(&t, at).unwrap(), Some(id));
        struct Street;
        impl crate::play::Ground for Street {
            fn height(&self,_:f64,_:f64)->f64 {0.}
            fn solid(&self,_:f64,_:f64)->bool {false}
        }
        let mut game=crate::play::Game::default();
        [game.walker.x,game.walker.y]=at;
        assert!(ride.street_driver_permit(&t,id,&game,&Street).is_err());
        let dwell=t.bus_agent(id).unwrap().bus().unwrap().dwell;
        t.agents_mut_bus(id).unwrap().dwell=0.;
        let street=ride.street_driver_permit(&t,id,&game,&Street).unwrap();
        assert_eq!(street.id(),id);
        game.walker.x+=100.;
        assert!(ride.street_driver_permit(&t,id,&game,&Street).is_err());
        t.agents_mut_bus(id).unwrap().dwell=dwell;
        ride.board(&mut t, id, at).unwrap();
        assert!(street.release(&mut t).is_err(),"an intervening passenger owns this bus");
        assert!(t.bus_agent(id).unwrap().hired());
        ride.pick(&t, 1).unwrap();
        assert_eq!(ride.destination, Some(1));
        ride.pick(&t, -1).unwrap();
        assert_eq!(ride.destination, None);
        assert_eq!(
            ride.exit_at(t.bus_agent(id).unwrap().vehicle())
                .unwrap()
                .vehicle,
            id
        );
        let permit = ride.takeover_permit(&t).unwrap();
        assert_eq!(permit.id(), id);
        assert!(ride.takeover_permit(&t).unwrap().release(&mut t).is_err());
        ride.leave(&mut t).unwrap();
        assert!(!t.bus_agent(id).unwrap().hired());
        assert_eq!(t.agents().len(), 1);
        assert!(ride.takeover_permit(&t).is_err());
        let (vehicle, driver) = permit.release(&mut t).unwrap();
        assert_eq!(vehicle.id(), id);
        assert_eq!(driver.id(), id);
        assert!(t.bus_agent(id).is_none());
        assert!(vehicle.pending_bus_driver());
        assert!(!vehicle.has_empty_cabin());
        assert!(!vehicle.empty_source_bus());
        let (car, support, mut owner) = vehicle.into_parts();
        owner.release_bus_driver(driver).unwrap();
        let vehicle = owner.join(car, support);
        assert!(vehicle.empty_source_bus());
        assert_eq!(vehicle.id(), id);
        assert!(!CityVehicle::supported_player_four_wheel(&vehicle.car));
        assert_eq!(draws.get(), 4, "ownership did not invent constructor draws");
        drop(ride);
        drop(t);
        assert!(ids.is_live(id));
        drop(vehicle);
        assert_eq!(ids.available(), before);
        drop(ids);
        drop(batch);
    }
}
