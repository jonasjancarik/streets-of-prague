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
    reserved: usize,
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
            reserved: 0,
            _allocation: allocation,
        }))))
    }
    pub fn available(&self) -> usize {
        let state = self.0.lock().expect("city identity lock");
        state.free.len() - state.reserved
    }
    /// Actual host population storage, including currently leased slots. This
    /// is not a local visibility/physics envelope and allocates no identity.
    pub fn capacity(&self) -> usize {
        self.0.lock().expect("city identity lock").slots.len()
    }
    pub fn allocate(&self) -> Result<ActorLease, NetworkError> {
        let mut state = self.0.lock().expect("city identity lock");
        if state.reserved != 0 && state.free.len() == state.reserved {
            return Err(NetworkError::Limit("city actor slots reserved"));
        }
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
    /// Capacity only: no slot is popped, identity issued or generation changed.
    pub fn reserve_capacity(&self, count: usize) -> Result<ActorCapacity, NetworkError> {
        let mut state = self.0.lock().expect("city identity lock");
        if count > state.free.len() - state.reserved {
            return Err(NetworkError::Limit("city identity capacity"));
        }
        state.reserved += count;
        Ok(ActorCapacity {
            owner: self.clone(),
            remaining: count,
        })
    }
    pub fn owns_capacity(&self, capacity: &ActorCapacity) -> bool {
        Arc::ptr_eq(&self.0, &capacity.owner.0)
    }
    /// The actual constructor/admission consumes its credit and issues the
    /// same next free identity atomically. Ordinary allocation cannot steal it.
    pub fn allocate_reserved(
        &self,
        capacity: &mut ActorCapacity,
    ) -> Result<ActorLease, NetworkError> {
        if !self.owns_capacity(capacity) || capacity.remaining == 0 {
            return Err(NetworkError::Invalid("foreign/exhausted city capacity"));
        }
        let mut state = self.0.lock().expect("city identity lock");
        let slot = *state
            .free
            .last()
            .ok_or(NetworkError::Limit("reserved city slot missing"))?;
        if state.reserved == 0 {
            return Err(NetworkError::Invalid("city capacity accounting"));
        }
        state.free.pop();
        state.reserved -= 1;
        capacity.remaining -= 1;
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
}
/// A count-only reservation on this existing pool. Drop releases unused
/// capacity, never an ActorLease; appearance/identity order is unchanged.
#[must_use]
pub struct ActorCapacity {
    owner: CityIds,
    remaining: usize,
}
impl ActorCapacity {
    pub fn remaining(&self) -> usize {
        self.remaining
    }
}
impl Drop for ActorCapacity {
    fn drop(&mut self) {
        let mut state = self.owner.0.lock().expect("city identity lock");
        debug_assert!(state.reserved >= self.remaining);
        state.reserved -= self.remaining;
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
    fn capacity_never_issues_or_retires_speculative_ids_and_consumes_atomically() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 3).unwrap();
        let usage = budget.usage().bytes;
        {
            let unused = ids.reserve_capacity(2).unwrap();
            assert_eq!(ids.available(), 1);
            assert_eq!(unused.remaining(), 2);
        }
        let first = ids.allocate().unwrap();
        assert_eq!(first.id().slot(), 0);
        assert_eq!(first.id().generation(), 1);
        let mut reserved = ids.reserve_capacity(1).unwrap();
        let ordinary = ids.allocate().unwrap();
        assert_eq!(ordinary.id().slot(), 1);
        assert!(ids.allocate().is_err());
        let foreign = CityIds::new(&budget, 1).unwrap();
        assert!(foreign.allocate_reserved(&mut reserved).is_err());
        assert_eq!(reserved.remaining(), 1);
        let actual = ids.allocate_reserved(&mut reserved).unwrap();
        assert_eq!(actual.id().slot(), 2);
        assert_eq!(actual.id().generation(), 1);
        assert!(ids.allocate_reserved(&mut reserved).is_err());
        drop(reserved);
        assert_eq!(ids.available(), 0);
        drop(actual);
        let next = ids.allocate().unwrap();
        assert_eq!(next.id().slot(), 2);
        assert_eq!(next.id().generation(), 2);
        assert_eq!(budget.usage().bytes, usage + 288);
    }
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
