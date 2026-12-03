//! E takes the SAME dispatched engine only after its genuine three-person exit.
//! No vacant boolean, fake driver, replacement body or new City lease.
use super::*;
pub(crate) struct Takeover {
    id: CityActorId,
    index: usize,
    owner: DriveGraphIdentity,
    crew: bool,
}
impl Takeover {
    pub fn id(&self) -> CityActorId {
        self.id
    }
}
impl State {
    pub fn prepare_takeover<E: Environment, T: Targets>(
        &self,
        id: CityActorId,
        f: &Frame<'_, E, T>,
    ) -> Result<Option<Takeover>, NetworkError> {
        if self.credit.is_some() {
            return Ok(None);
        }
        let Some(index) = self.rigs.iter().position(|r| r.vehicle.id() == id) else {
            return Ok(None);
        };
        let r = &self.rigs[index];
        if !f.navigation.drive.owns_identity(&self.owner) || !r.vehicle.has_city_owner(&self.ids) {
            return Err(NetworkError::Invalid("fire actual takeover owner"));
        }
        let p = [r.vehicle.car.x, r.vehicle.car.y];
        if !f.environment.pictures_ready(
            &self.assets,
            self.crew.len() + usize::from(r.policy.crew_aboard) * 3,
        )? || !f.environment.scope(p, p, 8.)?
            || r.policy.crew_aboard
                && (!f.environment.scope(r.target.point, r.target.point, 6.)?
                    || self.crew.len() + 3 > self.crew.capacity())
        {
            return Ok(None);
        }
        Ok(Some(Takeover {
            id,
            index,
            owner: self.owner.clone(),
            crew: r.policy.crew_aboard,
        }))
    }
    pub fn take_vehicle<E: Environment, T: Targets>(
        &mut self,
        proof: Takeover,
        f: &Frame<'_, E, T>,
    ) -> Result<CityVehicle, NetworkError> {
        if self.credit.is_some()
            || !f.navigation.drive.owns_identity(&proof.owner)
            || self
                .rigs
                .get(proof.index)
                .is_none_or(|r| r.vehicle.id() != proof.id || r.policy.crew_aboard != proof.crew)
        {
            return Err(NetworkError::Invalid("stale fire actual takeover proof"));
        }
        if proof.crew {
            self.get_out(proof.index, f)?;
        }
        let memo = self.memo(proof.index)?;
        for person in self.crew.iter_mut().filter(|m| m.memo.car.id == proof.id) {
            person.memo = memo;
            person.policy.taken();
        }
        if !self.rigs[proof.index].vehicle.empty_source_fire() {
            return Err(NetworkError::Invalid("fire actual crew release absent"));
        }
        self.event(Event::Taken { car: proof.id })?;
        Ok(self.rigs.remove(proof.index).vehicle)
    }
}
