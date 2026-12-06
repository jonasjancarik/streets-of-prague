//! Position in Source's loose array, attached to the same actual Car. This is
//! neither an actor identity nor a simulation clock. Only a committed loose.push
//! obtains a new position; promotion/handback preserve it, splice clears it.
use super::{CityIds, State};
use crate::network::NetworkError;
use std::{num::NonZeroU64, sync::{Arc, Mutex, Weak}};

#[derive(Clone, Debug, Default)]
pub struct SourceLoose {
    issuer: Weak<Mutex<State>>,
    position: Option<NonZeroU64>,
}
#[derive(Clone, Debug)]
pub struct SourceLooseScope {
    issuer: Weak<Mutex<State>>,
    limit: usize,
}
impl CityIds {
    pub fn source_loose_append_room(&self, count: usize) -> Result<(),NetworkError> {
        let count=u64::try_from(count).map_err(|_|NetworkError::Limit("Source loose append count"))?;
        self.0.state.lock().expect("city identity lock").loose_append.checked_add(count)
            .map(|_|()).ok_or(NetworkError::Limit("Source loose append overflow"))
    }
    /// Full genuine car union, independent of Crowd places or contact/draw rooms.
    /// The Original has no CityActorId; every other member uses a primary or
    /// accepted parked lease from this same namespace.
    pub fn source_loose_scope(&self) -> Result<SourceLooseScope, NetworkError> {
        let state = self.0.state.lock().expect("city identity lock");
        let limit = state.pools[0].capacity.checked_add(state.pools[2].capacity)
            .and_then(|n| n.checked_add(1)).ok_or(NetworkError::Limit("Source loose union"))?;
        Ok(SourceLooseScope { issuer: Arc::downgrade(&self.0.state), limit })
    }
    /// No append is consumed on a foreign namespace or overflow refusal.
    pub fn append_source_loose(&self, membership: &mut SourceLoose) -> Result<(), NetworkError> {
        let issuer = Arc::downgrade(&self.0.state);
        if membership.position.is_some() || membership.issuer.strong_count() != 0 && !membership.issuer.ptr_eq(&issuer) {
            return Err(NetworkError::Invalid("Source loose append membership"));
        }
        let mut state = self.0.state.lock().expect("city identity lock");
        let next = state.loose_append.checked_add(1).and_then(NonZeroU64::new)
            .ok_or(NetworkError::Limit("Source loose append overflow"))?;
        state.loose_append = next.get();
        membership.issuer = issuer;
        membership.position = Some(next);
        Ok(())
    }
}
impl SourceLoose {
    /// Before an ordinary action/fixed step, overflow refuses the transition
    /// before boarding, time, controls or Source callbacks can advance.
    pub fn append_ready(&self) -> bool {
        self.issuer.upgrade().is_none_or(|issuer| issuer.lock().expect("city identity lock").loose_append < u64::MAX)
    }
    /// Actual Source splice; retain the issuer so leaving the same controlled
    /// body can append without manufacturing a new identity or global owner.
    pub fn remove(&mut self) { self.position = None; }
    pub fn append_again(&mut self) -> Result<(), NetworkError> {
        if self.position.is_some() { return Err(NetworkError::Invalid("Source loose duplicate append")); }
        let issuer = self.issuer.upgrade().ok_or(NetworkError::Invalid("Source loose issuer absent"))?;
        let mut state = issuer.lock().expect("city identity lock");
        let next = state.loose_append.checked_add(1).and_then(NonZeroU64::new)
            .ok_or(NetworkError::Limit("Source loose append overflow"))?;
        state.loose_append = next.get(); self.position = Some(next); Ok(())
    }
    pub fn is_member(&self) -> bool { self.position.is_some() }
    pub fn is_bound(&self) -> bool { self.issuer.strong_count() != 0 }
}
impl SourceLooseScope {
    pub fn limit(&self) -> usize { self.limit }
    pub fn position(&self, membership: &SourceLoose) -> Result<Option<u64>, NetworkError> {
        // A genuine service/controlled car may never have belonged to loose.
        // That is known absence, unlike an expired/foreign former namespace.
        if self.issuer.strong_count()!=0 && membership.position.is_none() && membership.issuer.ptr_eq(&Weak::new()) {return Ok(None);}
        if !self.issuer.ptr_eq(&membership.issuer) || self.issuer.strong_count() == 0 {
            return Err(NetworkError::Invalid("foreign Source loose namespace"));
        }
        Ok(membership.position.map(NonZeroU64::get))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn foreign_duplicate_overflow_and_drop_never_issue_or_rewind_an_append() {
        let budget=crate::network::GraphBudget::new(Default::default());
        let ids=CityIds::new(&budget,1).unwrap();let foreign=CityIds::new(&budget,1).unwrap();
        let mut member=SourceLoose::default();ids.append_source_loose(&mut member).unwrap();
        assert!(ids.append_source_loose(&mut member).is_err());member.remove();
        assert!(foreign.append_source_loose(&mut member).is_err());
        member.append_again().unwrap();assert_eq!(ids.source_loose_scope().unwrap().position(&member).unwrap(),Some(2));
        let mut fresh=SourceLoose::default();ids.0.state.lock().unwrap().loose_append=u64::MAX;
        assert!(ids.append_source_loose(&mut fresh).is_err());assert!(!fresh.is_bound());
        assert!(!member.append_ready());assert!(ids.source_loose_append_room(1).is_err());
        member.remove();assert!(member.append_again().is_err());assert!(!member.is_member());
        drop(ids);assert!(member.append_again().is_err());
    }
}
