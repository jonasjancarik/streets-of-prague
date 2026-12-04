//! Dustmen keep their real Source policy in the round and ONE shared City lease.
use sop_core::{
    city_identity::{ActorCapacity, ActorLease, CityActorId, CityIds},
    network::NetworkError,
    play::Ground,
    refuse::{Dustman, Job},
    support::Support,
};
pub(crate) struct Member {
    lease: Option<ActorLease>,
    pub support: Support,
    pub revision: u64,
}
impl Member {
    pub fn adopt(ids: &CityIds, capacity: &mut ActorCapacity) -> Result<Self, NetworkError> {
        Ok(Self {
            lease: Some(ids.allocate_reserved(capacity)?),
            support: Support::default(),
            revision: 1,
        })
    }
    pub fn id(&self) -> Option<CityActorId> {
        self.lease.as_ref().map(ActorLease::id)
    }
    pub fn prepare_support(
        &self,
        policy: &Dustman,
        world: &impl Ground,
    ) -> Result<Option<Support>, NetworkError> {
        if policy.gone || matches!(policy.job, Job::Ride | Job::In | Job::Out) {
            return Ok(None);
        }
        let [x, y] = policy.point;
        if !world.ready(x, y) {
            return Err(NetworkError::Invalid("Refuse actual chosen foot support"));
        }
        let mut support = self.support.clone();
        support.track(world, x, y);
        if support.height.is_none_or(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("Refuse actual chosen foot support"));
        }
        Ok(Some(support))
    }
    pub fn publish(&mut self, support: Option<Support>) -> Result<(), NetworkError> {
        if self.lease.is_none() {
            return Err(NetworkError::Invalid("Refuse retired dustman publish"));
        }
        if let Some(s) = support {
            self.support = s;
        }
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or(NetworkError::Limit("Refuse pose revision"))?;
        Ok(())
    }
    /// Mark the actual full-ID rigid witness BEFORE dropping this lease.
    pub fn retire(&mut self, witness: &mut impl FnMut(CityActorId)) {
        if let Some(lease) = self.lease.take() {
            witness(lease.id());
            drop(lease);
        }
    }
}
