//! Host-lifetime identity. The non-Clone lease moves with one owned city actor.
use crate::network::{GraphBudget, NetworkError, OwnedAllocation};
use std::sync::{Arc, Mutex};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct CityActorId {
    slot: u32,
    generation: u32,
}
impl CityActorId {
    /// 1 and 2 remain reserved for existing foreground identities.
    pub fn encoded(self) -> u64 {
        ((self.generation as u64) << 32) | (self.slot as u64 + 3)
    }
    pub fn slot(self) -> u32 {
        self.slot
    }
    pub fn generation(self) -> u32 {
        self.generation
    }
}
#[derive(Debug)]
struct Slot {
    generation: u32,
    live: bool,
}
#[derive(Debug)]
struct State {
    slots: Vec<Slot>,
    free: Vec<u32>,
    _allocation: OwnedAllocation,
}
#[derive(Clone, Debug)]
pub struct CityIds(Arc<Mutex<State>>);
impl CityIds {
    pub fn new(budget: &GraphBudget, capacity: usize) -> Result<Self, NetworkError> {
        if capacity > 1_048_576 {
            return Err(NetworkError::Limit("city identity slots"));
        }
        let allocation = budget.reserve_owned(
            0,
            capacity
                .checked_mul(32)
                .and_then(|n| n.checked_add(256))
                .ok_or(NetworkError::Limit("city identity bytes"))?,
        )?;
        Ok(Self(Arc::new(Mutex::new(State {
            slots: (0..capacity)
                .map(|_| Slot {
                    generation: 1,
                    live: false,
                })
                .collect(),
            free: (0..capacity as u32).rev().collect(),
            _allocation: allocation,
        }))))
    }
    pub fn available(&self) -> usize {
        self.0.lock().expect("city identity lock").free.len()
    }
    pub fn allocate(&self) -> Result<ActorLease, NetworkError> {
        let mut state = self.0.lock().expect("city identity lock");
        let slot = state
            .free
            .pop()
            .ok_or(NetworkError::Limit("city actor slots"))?;
        let value = &mut state.slots[slot as usize];
        value.live = true;
        Ok(ActorLease {
            id: CityActorId {
                slot,
                generation: value.generation,
            },
            owner: self.clone(),
        })
    }
    pub fn is_live(&self, id: CityActorId) -> bool {
        self.0
            .lock()
            .expect("city identity lock")
            .slots
            .get(id.slot as usize)
            .is_some_and(|s| s.live && s.generation == id.generation)
    }
    pub fn owns(&self, lease: &ActorLease) -> bool {
        Arc::ptr_eq(&self.0, &lease.owner.0)
    }
}
#[derive(Debug)]
pub struct ActorLease {
    id: CityActorId,
    owner: CityIds,
}
impl ActorLease {
    pub fn id(&self) -> CityActorId {
        self.id
    }
}
impl Drop for ActorLease {
    fn drop(&mut self) {
        let mut state = self.owner.0.lock().expect("city identity lock");
        let slot = &mut state.slots[self.id.slot as usize];
        debug_assert!(slot.live && slot.generation == self.id.generation);
        slot.live = false;
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            state.free.push(self.id.slot);
        }
        // An exhausted generation is never recycled/aliased.
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::GraphLimits;
    #[test]
    fn leases_transfer_without_retiring_and_stale_or_exhausted_slots_never_alias() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let lease = ids.allocate().unwrap();
        let old = lease.id();
        assert!(old.encoded() > 2);
        assert_eq!(ids.available(), 0);
        assert!(ids.allocate().is_err());
        let transferred = lease;
        assert!(ids.is_live(old));
        assert!(ids.owns(&transferred));
        let foreign = CityIds::new(&budget, 1).unwrap();
        assert!(!foreign.owns(&transferred));
        drop(transferred);
        assert!(!ids.is_live(old));
        let new = ids.allocate().unwrap();
        assert_eq!(new.id().slot(), old.slot());
        assert_ne!(new.id(), old);
        drop(new);
        ids.0.lock().unwrap().slots[0].generation = u32::MAX;
        let last = ids.allocate().unwrap();
        let key = last.id();
        drop(last);
        assert_eq!(ids.available(), 0);
        assert!(!ids.is_live(key));
        drop(ids);
        drop(foreign);
        assert_eq!(budget.usage().bytes, 0);
    }
}
