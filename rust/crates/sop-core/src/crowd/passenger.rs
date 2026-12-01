//! Only the actual missions.ts Object.assign intents. Existing Crowd.update is
//! the sole Flee movement/collision/animation owner.
use super::*;
impl Crowd {
    /// A native future-person lease is capacity, not a rendered actor. Refusal
    /// leaves it with its caller; never consumes a foreign allocator's identity.
    pub fn admit_reserved(
        &mut self,
        ids: &CityIds,
        lease: &mut Option<ActorLease>,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<Option<CityActorId>, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let Some(p) = self.pending.as_ref() else {
            return Ok(None);
        };
        let Some(l) = lease.as_ref() else {
            return Err(Error::Invalid("missing reserved person lease"));
        };
        if !ids.owns(l) {
            return Err(Error::Invalid("foreign reserved person lease"));
        }
        if !ready(p) {
            return Ok(None);
        }
        if self.people.len() >= self.limits.people {
            return Err(Error::Limit("reserved person capacity"));
        }
        let lease = lease.take().expect("validated lease");
        let id = lease.id();
        self.pending_spawn = None;
        self.people.push(Civilian {
            lease,
            data: self.pending.take().expect("candidate"),
        });
        Ok(Some(id))
    }
    pub fn source_passenger_wait(
        &mut self,
        id: CityActorId,
        stand: [f64; 2],
        me: [f64; 2],
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !stand
            .into_iter()
            .chain(me)
            .all(|v| v.is_finite() && v.abs() < 1e8)
        {
            return Err(Error::Invalid("passenger waiting points"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("passenger actor"))?
            .data;
        if p.state == State::Down {
            return Err(Error::Invalid("waiting intent on down passenger"));
        }
        if distance(p.x - stand[0], p.y - stand[1]) > 3. {
            [p.x, p.y] = stand
        }
        p.state = State::Flee;
        p.time = 1.;
        p.vx = 0.;
        p.vy = 0.;
        p.heading = (me[1] - p.y).atan2(me[0] - p.x);
        Ok(())
    }
    pub fn source_passenger_approach(
        &mut self,
        id: CityActorId,
        car: [f64; 2],
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !car.into_iter().all(|v| v.is_finite() && v.abs() < 1e8) {
            return Err(Error::Invalid("passenger approach point"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("passenger actor"))?
            .data;
        let d = distance(car[0] - p.x, car[1] - p.y);
        if p.state == State::Down || d == 0. {
            return Err(Error::Invalid("passenger approach branch"));
        }
        p.state = State::Flee;
        p.time = 1.;
        p.vx = (car[0] - p.x) / d * 1.9;
        p.vy = (car[1] - p.y) / d * 1.9;
        Ok(())
    }
    pub fn source_passenger_depart(
        &mut self,
        id: CityActorId,
        velocity: [f64; 2],
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !velocity
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= 100.)
        {
            return Err(Error::Invalid("passenger departure velocity"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("passenger actor"))?
            .data;
        p.state = State::Flee;
        p.time = 2.5;
        [p.vx, p.vy] = velocity;
        Ok(())
    }
    /// Source pickUp.end releases a waiting actor back to its ordinary walk.
    /// It does not retire the person or revive/alter a Down actor.
    pub fn source_passenger_release(&mut self, id: CityActorId) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if let Some(p) = self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .map(|p| &mut p.data)
            && p.state == State::Flee
        {
            p.time = 0.
        }
        Ok(())
    }
    /// Only whole-scene/epoch teardown may abandon an unadmitted construction.
    /// Constructor serial/RNG are intentionally not rewound.
    pub fn abandon_pending_for_epoch(&mut self) {
        self.pending = None;
        self.pending_spawn = None;
    }
}
