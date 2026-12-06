//! A short borrowed Dustman provider for the established shared person pass.
use super::*;
use crate::native_person_contacts::{ExternalKey, ExternalOwner, ExternalPeople, ExternalPerson};
pub(crate) struct People<'a, G: Ground> {
    pub owner: &'a mut State,
    pub world: &'a G,
}
impl<G: Ground> ExternalPeople for People<'_, G> {
    fn references_source_car(&self,id:CityActorId)->bool{self.owner.references(id)}
    fn namespace(&self) -> Option<&CityIds> {
        Some(self.owner.namespace())
    }
    #[cfg(feature = "rapier-physics")]
    fn rigid_contains(&self, id: CityActorId) -> bool {
        self.owner.rigid.contains(id)
    }
    #[cfg(feature = "rapier-physics")]
    fn prepare_rigid(
        &mut self,
        stamp: (u64, u64),
        selected: &dyn Fn(CityActorId) -> bool,
    ) -> Result<(), NetworkError> {
        self.owner.begin_r2_people(stamp, selected)
    }
    #[cfg(feature = "rapier-physics")]
    fn consume_rigid(
        &mut self,
        stamp: (u64, u64),
        key: ExternalKey,
        live: bool,
    ) -> Result<bool, NetworkError> {
        if key.owner != ExternalOwner::Dustman {
            return Err(NetworkError::Invalid("foreign Dustman witness owner"));
        }
        self.owner
            .rigid
            .consume(stamp, key.id, live)
            .map(|out| out == crate::native_crowd::rigid_contacts::Outcome::Live)
    }
    fn visit(
        &self,
        visitor: &mut dyn FnMut(ExternalKey) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        for person in self.owner.people() {
            visitor(ExternalKey {
                id: person.id,
                owner: ExternalOwner::Dustman,
            })?;
        }
        Ok(())
    }
    fn person(&self, key: ExternalKey) -> Option<ExternalPerson> {
        if key.owner != ExternalOwner::Dustman {
            return None;
        }
        let person = self.owner.people().find(|p| p.id == key.id)?;
        Some(ExternalPerson {
            point: person.policy.point,
            height: person.support.height?,
            down: person.policy.down,
            held: false,
        })
    }
    fn knock(&mut self, key: ExternalKey, velocity: Point) -> Result<(), NetworkError> {
        if key.owner != ExternalOwner::Dustman {
            return Err(NetworkError::Invalid("foreign Dustman knock owner"));
        }
        self.owner.knock(key.id, velocity)
    }
    fn push(&mut self, key: ExternalKey, to: Point) -> Result<(), NetworkError> {
        if key.owner != ExternalOwner::Dustman {
            return Err(NetworkError::Invalid("foreign Dustman push owner"));
        }
        self.owner.push(key.id, to, self.world)
    }
    fn hit_by_player(
        &mut self,
        _key: ExternalKey,
        _point: Point,
        _crowd: &crate::native_crowd::NativeCrowd,
    ) -> Result<(), NetworkError> {
        Err(NetworkError::Invalid(
            "Dustman crime requires actual composite Police authority",
        ))
    }
}
