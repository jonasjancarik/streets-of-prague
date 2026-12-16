//! Source BusRide policy over the SAME Traffic-owned City vehicle. The host
//! performs shared Walker placement only after genuine landing support is ready.
use crate::{
    city_identity::CityActorId,
    network::{DriveGraph, DriveGraphIdentity, NetworkError},
    traffic::{Agent, CityVehicle, Traffic},
};
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub position: [f64; 2],
    pub heading: f64,
    pub velocity: [f64; 2],
}
#[derive(Clone, Copy, Debug)]
pub struct Exit {
    pub vehicle: CityActorId,
    pub position: [f64; 2],
    pub heading: f64,
}
pub struct Ride {
    owner: DriveGraphIdentity,
    pub vehicle: Option<CityActorId>,
    pub destination: Option<usize>,
    pub off: bool,
    pub held: f64,
    pub scale: f64,
    pub waiting: bool,
}
impl Ride {
    pub fn new(g: &DriveGraph) -> Self {
        Self {
            owner: g.identity(),
            vehicle: None,
            destination: None,
            off: false,
            held: 0.,
            scale: 1.,
            waiting: false,
        }
    }
    fn check(&self, t: &Traffic) -> Result<(), NetworkError> {
        if t.owns_identity(&self.owner) {
            Ok(())
        } else {
            Err(NetworkError::Invalid("bus ride traffic graph owner"))
        }
    }
    pub fn actual<'a>(&self, t: &'a Traffic) -> Result<&'a Agent, NetworkError> {
        self.check(t)?;
        let id = self
            .vehicle
            .ok_or(NetworkError::Invalid("no actual bus passenger"))?;
        t.bus_agent(id)
            .filter(|a| a.hired())
            .ok_or(NetworkError::Invalid(
                "bus passenger agent is no longer present",
            ))
    }
    /// Linear authority for Source F: only an actual hired passenger may select
    /// this exact scheduled body. Leaving the ride does not retarget this permit.
    pub fn takeover_permit(&self, t: &Traffic) -> Result<Takeover, NetworkError> {
        let a = self.actual(t)?;
        Ok(Takeover { owner: self.owner.clone(), id: a.vehicle().id() })
    }
    /// Street E reaches allCars only after passenger boarding has lost
    /// precedence. Bind the caller's winning car to this actual run. Never
    /// convert a class, loose vehicle or arbitrary actor key into a driver.
    pub fn street_driver_permit(
        &self, t:&Traffic, id:CityActorId, game:&crate::play::Game, ground:&impl crate::play::Ground,
    ) -> Result<Takeover,NetworkError> {
        self.check(t)?;
        if self.vehicle.is_some() || self.boardable(t,[game.walker.x,game.walker.y])?.is_some() {
            return Err(NetworkError::Invalid("bus passenger has priority"));
        }
        let v = t.bus_agent(id).filter(|a| !a.hired()).map(Agent::vehicle)
            .ok_or(NetworkError::Invalid("street bus agent"))?;
        if !CityVehicle::supported_bus_body(&v.car) || v.car.overturned()
            || !matches!(game.interaction_plan_for_car(&v.car,&v.support,ground),
                Some(crate::interaction::Plan::Enter{..})) {
            return Err(NetworkError::Invalid("street bus out of reach"));
        }
        Ok(Takeover { owner:self.owner.clone(), id })
    }
    pub fn boardable(
        &self,
        t: &Traffic,
        at: [f64; 2],
    ) -> Result<Option<CityActorId>, NetworkError> {
        self.check(t)?;
        if !at.into_iter().all(f64::is_finite) {
            return Err(NetworkError::Invalid("bus board actual person position"));
        }
        Ok(t.agents()
            .iter()
            .find(|a| {
                let Some(r) = a.bus() else {
                    return false;
                };
                if r.dwell <= 0.5 || r.lost {
                    return false;
                }
                let c = &a.vehicle().car;
                let d = c.dimensions();
                let dx = at[0] - c.x;
                let dy = at[1] - c.y;
                (dx * c.h.cos() + dy * c.h.sin()).abs() < d.length / 2. + 1.5
                    && (dx * c.h.sin() - dy * c.h.cos()).abs() < d.width / 2. + 6.
            })
            .map(|a| a.vehicle().id()))
    }
    pub fn board(
        &mut self,
        t: &mut Traffic,
        id: CityActorId,
        at: [f64; 2],
    ) -> Result<(), NetworkError> {
        if self.vehicle.is_some() || self.boardable(t, at)? != Some(id) {
            return Err(NetworkError::Invalid("bus boardability changed"));
        }
        t.set_bus_hired(id, true)?;
        self.vehicle = Some(id);
        self.destination = None;
        self.off = false;
        self.scale = 1.;
        self.held = 0.;
        self.waiting = false;
        Ok(())
    }
    pub fn at_stop(&self, t: &Traffic) -> Result<bool, NetworkError> {
        Ok(self.actual(t)?.bus().unwrap().dwell > 0.)
    }
    pub fn can_leave(&self, t: &Traffic) -> Result<bool, NetworkError> {
        Ok(self.at_stop(t)? || self.held > 10.)
    }
    /// Source runs this ONCE with unscaled real-frame dt, before scale selection.
    pub fn watch(&mut self, t: &Traffic, dt: f64) -> Result<(), NetworkError> {
        if !dt.is_finite() || !(0. ..=0.25).contains(&dt) {
            return Err(NetworkError::Invalid("bus real-frame dt"));
        }
        let a = self.actual(t)?;
        self.held = if a.speed() < 0.2 && a.bus().unwrap().dwell <= 0. {
            self.held + dt
        } else {
            0.
        };
        Ok(())
    }
    pub fn arrived(&self, t: &Traffic) -> Result<bool, NetworkError> {
        let r = self.actual(t)?.bus().unwrap();
        let getting = self.off || self.destination.is_some_and(|d| r.stop >= d);
        let close = r
            .line
            .stops
            .get(r.stop)
            .is_some_and(|s| s.along - r.along < 40.);
        Ok(getting && (r.dwell > 0. || (self.held > 3. && close)))
    }
    pub fn lost(&self, t: &Traffic) -> Result<bool, NetworkError> {
        self.check(t)?;
        Ok(self
            .vehicle
            .is_some_and(|id| t.bus_agent(id).is_none_or(|a| a.bus().unwrap().lost)))
    }
    pub fn upcoming(&self, t: &Traffic) -> Result<std::ops::Range<usize>, NetworkError> {
        let r = self.actual(t)?.bus().unwrap();
        let first = r.stop + usize::from(r.dwell > 0.);
        Ok(first..(first + 6).min(r.line.stops.len()))
    }
    /// Ordinary bus W is -1, S is +1; keep Tram's opposite binding independent.
    pub fn pick(&mut self, t: &Traffic, step: i32) -> Result<(), NetworkError> {
        if ![-1, 1].contains(&step) {
            return Err(NetworkError::Invalid("Source bus stop key"));
        }
        let list = self.upcoming(t)?;
        let i = self
            .destination
            .and_then(|d| list.clone().position(|v| v == d))
            .map_or(-1, |i| i as i32);
        let j = (i + step).clamp(-1, list.len() as i32 - 1);
        self.destination = if j < 0 {
            None
        } else {
            Some(list.start + j as usize)
        };
        Ok(())
    }
    pub fn select(&mut self, t: &Traffic, stop: usize) -> Result<(), NetworkError> {
        if !self.upcoming(t)?.contains(&stop) {
            return Err(NetworkError::Invalid("bus upcoming stop selection"));
        }
        self.destination = if self.destination == Some(stop) {
            None
        } else {
            Some(stop)
        };
        Ok(())
    }
    pub fn speed_up(
        &mut self,
        t: &Traffic,
        dt: f64,
        hold: bool,
        loaded: &mut impl FnMut(f64, f64) -> bool,
    ) -> Result<f64, NetworkError> {
        if !dt.is_finite() || dt < 0. {
            return Err(NetworkError::Invalid("bus unscaled acceleration dt"));
        }
        let a = self.actual(t)?;
        let r = a.bus().unwrap();
        let to = self
            .destination
            .and_then(|d| r.line.stops.get(d))
            .map_or(f64::INFINITY, |s| s.along - r.along);
        let want = hold || (self.destination.is_some() && !self.off && to > 200.);
        let mut ready = true;
        if want {
            let mut d = 0.;
            let reach = 150f64.max(a.speed() * 6. * 4.);
            while d <= reach {
                let p = a.route().lookahead(d).p;
                if !loaded(p.x, p.y) {
                    ready = false;
                    break;
                }
                d += 60.;
            }
        }
        self.waiting = want && !ready;
        let target = if want && !self.waiting { 6. } else { 1. };
        self.scale +=
            (target - self.scale) * (dt * if target > self.scale { 1.5 } else { 4. }).min(1.);
        if (self.scale - target).abs() < 0.02 {
            self.scale = target;
        }
        Ok(self.scale)
    }
    pub fn seat(&self, t: &Traffic) -> Result<Seat, NetworkError> {
        let c = &self.actual(t)?.vehicle().car;
        Ok(Seat {
            position: [c.x, c.y],
            heading: c.h,
            velocity: [c.vx * self.scale, c.vy * self.scale],
        })
    }
    pub fn exit_at(&self, v: &CityVehicle) -> Result<Exit, NetworkError> {
        if Some(v.id()) != self.vehicle || !matches!(v.car.body_key(), "bus" | "minibus") {
            return Err(NetworkError::Invalid("bus landing actual body identity"));
        }
        let c = &v.car;
        let d = c.dimensions();
        let f = d.length / 2. - 1.2;
        let side = d.width / 2. + 1.;
        Ok(Exit {
            vehicle: v.id(),
            position: [
                c.x + c.h.cos() * f + c.h.sin() * side,
                c.y + c.h.sin() * f - c.h.cos() * side,
            ],
            heading: c.h,
        })
    }
    /// Called after real nearestWalkable + actual World/person preflight. The host
    /// keeps a genuinely detached body pinned if a crash transferred it to Motion.
    pub fn leave(&mut self, t: &mut Traffic) -> Result<(), NetworkError> {
        self.check(t)?;
        if let Some(id) = self.vehicle
            && t.bus_agent(id).is_some()
        {
            t.set_bus_hired(id, false)?;
        }
        self.vehicle = None;
        self.destination = None;
        self.off = false;
        self.scale = 1.;
        self.held = 0.;
        self.waiting = false;
        Ok(())
    }
}

/// No Clone/public constructor: a numeric actor key is not a takeover authority.
pub struct Takeover {
    owner: DriveGraphIdentity,
    id: CityActorId,
}
impl Takeover {
    pub fn id(&self) -> CityActorId { self.id }
    pub fn release(self, t: &mut Traffic) -> Result<(CityVehicle, crate::traffic::BusDriver), NetworkError> {
        if !t.owns_identity(&self.owner) || t.bus_agent(self.id).is_none_or(|a| a.hired()) {
            return Err(NetworkError::Invalid("bus takeover requires the same unreserved scheduled agent"));
        }
        t.detach_passenger_bus(self.id)
    }
}
