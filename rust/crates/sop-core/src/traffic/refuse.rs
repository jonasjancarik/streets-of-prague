//! Source Refuse's work flags on the existing Traffic route/car. No mover.
use super::*;
#[derive(Debug)]
pub(super) struct Collection {
    pub active: bool,
    // Only the authentic staged Refuse constructor may defer its first physical step.
    pub birth_step: bool,
    pub stop: Option<(Arc<DriveEdge>, f64)>,
}
/// Issued only for an actual canonical Garbage Traffic agent in this namespace.
#[derive(Debug)]
pub struct RefuseCart {
    id: CityActorId,
    namespace: CityIds,
}
impl RefuseCart {
    pub fn id(&self) -> CityActorId {
        self.id
    }
    pub fn current(&self, ids: &CityIds) -> bool {
        self.namespace.same_pool(ids)
    }
}
#[derive(Debug)]
pub struct RefuseDriver {
    id: CityActorId,
    namespace: CityIds,
}
impl RefuseDriver {
    pub fn id(&self) -> CityActorId {
        self.id
    }
    pub fn current(&self, ids: &CityIds) -> bool {
        self.namespace.same_pool(ids)
    }
}
pub struct RefuseFrame<'a> {
    pub car: &'a CityVehicle,
    pub route: &'a Route,
    pub speed: f64,
    pub left: f64,
}
impl Traffic {
    pub fn refuse_is_current(&self, token: &RefuseCart) -> bool {
        token.current(&self.ids)
    }

    pub fn configure_refuse(&mut self, id: CityActorId) -> Result<RefuseCart, NetworkError> {
        let a = self
            .agents
            .iter_mut()
            .find(|a| a.vehicle.id() == id)
            .ok_or(NetworkError::Invalid("actual Refuse Traffic agent"))?;
        if !CityVehicle::supported_heavy_road_body(&a.vehicle.car)
            || !a
                .vehicle
                .car
                .four_wheel()
                .is_some_and(|c| c.class == FourWheelClass::Garbage)
            || a.refuse.is_some()
        {
            return Err(NetworkError::Invalid("Refuse actual Garbage constructor"));
        }
        a.refuse = Some(Collection {
            active: true,
            birth_step: false,
            stop: None,
        });
        a.cruise = 1.;
        a.vehicle.car.bin_round = true;
        Ok(RefuseCart {
            id,
            namespace: self.ids.clone(),
        })
    }
    fn refuse_agent(&mut self, t: &RefuseCart) -> Result<&mut Agent, NetworkError> {
        if !t.current(&self.ids) {
            return Err(NetworkError::Invalid("Refuse foreign namespace"));
        }
        self.agents
            .iter_mut()
            .find(|a| a.vehicle.id() == t.id && a.refuse.is_some())
            .ok_or(NetworkError::Invalid("Refuse actual retained agent"))
    }
    pub fn refuse_frame(&self, t: &RefuseCart) -> Option<RefuseFrame<'_>> {
        if !t.current(&self.ids) {
            return None;
        }
        let a = self.agents.iter().find(|a| a.vehicle.id() == t.id)?;
        let w = a.refuse.as_ref()?;
        Some(RefuseFrame {
            car: &a.vehicle,
            route: &a.route,
            speed: a.speed,
            left: w.stop.as_ref().map_or(0., |(edge, s)| a.route.to(edge, *s)),
        })
    }
    pub fn stop_refuse(
        &mut self,
        g: &DriveGraph,
        t: &RefuseCart,
        edge: Arc<DriveEdge>,
        station: f64,
    ) -> Result<(), NetworkError> {
        if !self.owns_graph(g) || !g.owns_edge(&edge) || !station.is_finite() {
            return Err(NetworkError::Invalid("Refuse actual collection stop"));
        }
        let a = self.refuse_agent(t)?;
        if a.route.to(&edge, station) == f64::INFINITY {
            return Err(NetworkError::Invalid("Refuse stop outside actual route"));
        }
        a.refuse.as_mut().unwrap().stop = Some((edge, station));
        Ok(())
    }
    pub fn work_refuse(&mut self, t: &RefuseCart) -> Result<(), NetworkError> {
        let a = self.refuse_agent(t)?;
        a.speed = 0.;
        a.vehicle.car.working = true;
        Ok(())
    }
    pub fn resume_refuse(&mut self, t: &RefuseCart) -> Result<(), NetworkError> {
        let a = self.refuse_agent(t)?;
        a.refuse.as_mut().unwrap().stop = None;
        a.vehicle.car.working = false;
        Ok(())
    }
    pub fn abandon_refuse(&mut self, t: &RefuseCart) -> Result<(), NetworkError> {
        let a = self.refuse_agent(t)?;
        let w = a.refuse.as_mut().unwrap();
        w.active = false;
        w.birth_step = false;
        w.stop = None;
        a.vehicle.car.working = false;
        a.vehicle.car.bin_round = false;
        Ok(())
    }
    pub fn take_refuse(
        &mut self,
        t: &RefuseCart,
    ) -> Result<(CityVehicle, RefuseDriver), NetworkError> {
        self.abandon_refuse(t)?;
        let mut v = self
            .detach(t.id)
            .ok_or(NetworkError::Invalid("Refuse same body release"))?;
        v.cabin = CabinProvenance::RefuseDriverPending;
        Ok((
            v,
            RefuseDriver {
                id: t.id,
                namespace: self.ids.clone(),
            },
        ))
    }
}
impl CityVehicle {
    pub fn pending_refuse_driver(&self) -> bool {
        matches!(self.cabin, CabinProvenance::RefuseDriverPending)
            && self
                .car
                .four_wheel()
                .is_some_and(|c| c.class == FourWheelClass::Garbage)
            && Self::supported_heavy_road_body(&self.car)
    }
    pub fn source_refuse_driver_released(&self) -> bool {
        matches!(self.cabin, CabinProvenance::SourceRefuseDriverReleased)
            && Self::supported_heavy_road_body(&self.car)
    }
}
impl CityVehicleOwner {
    pub fn release_refuse_driver(&mut self, driver: RefuseDriver) -> Result<(), NetworkError> {
        if self.id() != driver.id
            || !driver.namespace.owns(&self.identity)
            || !matches!(self.cabin, CabinProvenance::RefuseDriverPending)
        {
            return Err(NetworkError::Invalid("Refuse actual driver release"));
        }
        self.cabin = CabinProvenance::SourceRefuseDriverReleased;
        Ok(())
    }
}
pub(super) fn advance(
    route: &mut Route,
    g: &DriveGraph,
    ds: f64,
    random: &mut dyn FnMut() -> f64,
) -> Result<PathPoint, NetworkError> {
    let cursor = std::cell::RefCell::new(random);
    let mut draw = || (*cursor.borrow_mut())();
    route.advance_with_checked_pick(
        g,
        ds,
        &mut RouteChoice {
            random: &mut draw,
            pick: None,
        },
        &mut |_, options| {
            let street = |e: &&Arc<DriveEdge>| {
                let r = e.raw();
                crate::refuse::street(&r.hw, r.bridge, r.tunnel)
            };
            let n = options.iter().filter(street).count();
            if n == 0 {
                return Ok(None);
            }
            let at = (sample(&mut **cursor.borrow_mut())? * n as f64).floor() as usize;
            Ok(options.iter().filter(street).nth(at).cloned())
        },
    )
}
