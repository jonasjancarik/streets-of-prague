//! A sealed same-rig proof; a loose mode or absent driver picture is not
//! ambulance vacancy. The linear body is returned only after genuine getOut.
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
    pub fn prepare_takeover<E: Environment>(
        &self,
        id: CityActorId,
        f: &Frame<'_, E>,
    ) -> Result<Option<Takeover>, NetworkError> {
        if self.credit.is_some() {
            return Ok(None);
        }
        let Some(index) = self.rigs.iter().position(|r| r.vehicle.id() == id) else {
            return Ok(None);
        };
        let rig = &self.rigs[index];
        if !f.navigation.drive.owns_identity(&self.owner) || !rig.vehicle.has_city_owner(&self.ids)
        {
            return Err(NetworkError::Invalid("medical takeover Source owner"));
        }
        if !f.environment.pictures_ready(
            &self.assets,
            self.crew.len() + usize::from(rig.policy.crew_aboard) * 2,
        )? || !f.environment.scope(
            [rig.vehicle.car.x, rig.vehicle.car.y],
            [rig.vehicle.car.x, rig.vehicle.car.y],
            8.,
        )? {
            return Ok(None);
        }
        if rig.policy.crew_aboard
            && (!f
                .environment
                .scope(rig.patient.point, rig.patient.point, 2.)?
                || self.ids.available() < f.protected_ids + 2
                || self.crew.len() + 2 > self.crew.capacity())
        {
            return Ok(None);
        }
        Ok(Some(Takeover {
            id,
            index,
            owner: self.owner.clone(),
            crew: rig.policy.crew_aboard,
        }))
    }
    pub fn take_vehicle<E: Environment>(
        &mut self,
        proof: Takeover,
        f: &Frame<'_, E>,
    ) -> Result<CityVehicle, NetworkError> {
        if self.credit.is_some()
            || !f.navigation.drive.owns_identity(&proof.owner)
            || self
                .rigs
                .get(proof.index)
                .is_none_or(|r| r.vehicle.id() != proof.id || r.policy.crew_aboard != proof.crew)
        {
            return Err(NetworkError::Invalid("stale medical takeover proof"));
        }
        if proof.crew {
            self.get_out(proof.index, f)?;
        }
        let memo = self.memo(proof.index)?;
        for person in self.crew.iter_mut().filter(|m| m.memo.car.id == proof.id) {
            person.memo = memo;
            person.policy.taken();
        }
        let rig = self.rigs.remove(proof.index);
        if !rig.vehicle.empty_source_ambulance() {
            return Err(NetworkError::Invalid("medical actual crew release absent"));
        }
        self.event(Event::Taken { car: proof.id })?;
        // The SAME finite body now moves to the existing owned slot. This is
        // deliberately not a physical retirement or a new car/lease.
        Ok(rig.vehicle)
    }
}
