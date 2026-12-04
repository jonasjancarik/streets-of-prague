//! Host-lifetime identity. The non-Clone lease moves with one owned city actor.
use crate::network::{GraphBudget, NetworkError, OwnedAllocation};
use std::sync::{Arc, Mutex, Weak};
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
    pools: [Pool; 2],
    crowd: Weak<Scope>,
    _allocation: OwnedAllocation,
}
#[derive(Debug)]
struct Pool { start: usize, capacity: usize, free: Vec<u32>, reserved: usize, active: usize }
#[derive(Clone, Debug)]
pub struct CityIds(Arc<Scope>);
#[derive(Debug)]
struct Scope { state: Arc<Mutex<State>>, pool: usize }
impl CityIds {
    pub fn new(budget: &GraphBudget, capacity: usize) -> Result<Self, NetworkError> {
        Self::new_with_crowd_pool(budget, capacity, 0)
    }
    /// One namespace with separately bounded vehicle/service and Crowd places.
    /// It issues the same full identities; pools never borrow each other's slots.
    pub fn new_with_crowd_pool(budget: &GraphBudget, primary: usize, crowd: usize) -> Result<Self, NetworkError> {
        let capacity = primary.checked_add(crowd).ok_or(NetworkError::Limit("city identity slots"))?;
        if capacity > 1_048_576 { return Err(NetworkError::Limit("city identity slots")); }
        let allocation = budget.reserve_owned(0, capacity.checked_mul(32)
            .and_then(|n| n.checked_add(std::mem::size_of::<State>() + 2 * (std::mem::size_of::<Scope>() + 2 * std::mem::size_of::<usize>()) + 64))
            .ok_or(NetworkError::Limit("city identity bytes"))?)?;
        let pool = |start: usize, capacity: usize| Pool { start, capacity,
            free: (start as u32..(start + capacity) as u32).rev().collect(), reserved: 0, active: 0 };
        let state = Arc::new(Mutex::new(State {
            slots: (0..capacity).map(|_| Slot { generation: 1, live: false }).collect(),
            pools: [pool(0, primary), pool(primary, crowd)], crowd: Weak::new(), _allocation: allocation,
        }));
        Ok(Self(Arc::new(Scope { state, pool: 0 })))
    }
    pub fn crowd_pool(&self) -> Option<Self> {
        let mut state = self.0.state.lock().expect("city identity lock");
        if state.pools[1].capacity == 0 { return None; }
        if self.0.pool == 1 { return Some(self.clone()); }
        if let Some(scope) = state.crowd.upgrade() { return Some(Self(scope)); }
        let scope = Arc::new(Scope { state: self.0.state.clone(), pool: 1 });
        state.crowd = Arc::downgrade(&scope);
        Some(Self(scope))
    }
    /// Same actual identity namespace and allocation pool, independent of ID bits.
    pub fn same_pool(&self,other:&Self)->bool{Arc::ptr_eq(&self.0.state,&other.0.state)&&self.0.pool==other.0.pool}
    pub fn namespace_capacity(&self) -> usize { self.0.state.lock().expect("city identity lock").slots.len() }
    pub fn active(&self) -> usize { self.0.state.lock().expect("city identity lock").pools[self.0.pool].active }
    pub fn contains(&self, id: CityActorId) -> bool {
        let state = self.0.state.lock().expect("city identity lock");
        let pool = &state.pools[self.0.pool];
        (pool.start..pool.start + pool.capacity).contains(&(id.slot as usize))
    }
    pub fn available(&self) -> usize {
        let state = self.0.state.lock().expect("city identity lock");
        state.pools[self.0.pool].free.len() - state.pools[self.0.pool].reserved
    }
    /// Actual host population storage, including currently leased slots. This
    /// is not a local visibility/physics envelope and allocates no identity.
    pub fn capacity(&self) -> usize {
        self.0.state.lock().expect("city identity lock").pools[self.0.pool].capacity
    }
    pub fn allocate(&self) -> Result<ActorLease, NetworkError> {
        let mut state = self.0.state.lock().expect("city identity lock");
        if state.pools[self.0.pool].reserved != 0 && state.pools[self.0.pool].free.len() == state.pools[self.0.pool].reserved {
            return Err(NetworkError::Limit("city actor slots reserved"));
        }
        let slot = state.pools[self.0.pool]
            .free
            .pop()
            .ok_or(NetworkError::Limit("city actor slots"))?;
        let value = &mut state.slots[slot as usize];
        value.live = true;
        let generation = value.generation;
        state.pools[self.0.pool].active += 1;
        Ok(ActorLease {
            id: CityActorId {
                slot,
                generation,
            },
            owner: self.clone(),
        })
    }
    pub fn is_live(&self, id: CityActorId) -> bool {
        self.0.state
            .lock()
            .expect("city identity lock")
            .slots
            .get(id.slot as usize)
            .is_some_and(|s| s.live && s.generation == id.generation)
    }
    pub fn owns(&self, lease: &ActorLease) -> bool {
        Arc::ptr_eq(&self.0.state, &lease.owner.0.state) && self.0.pool == lease.owner.0.pool
    }
    /// Capacity only: no slot is popped, identity issued or generation changed.
    pub fn reserve_capacity(&self, count: usize) -> Result<ActorCapacity, NetworkError> {
        let mut state = self.0.state.lock().expect("city identity lock");
        if count > state.pools[self.0.pool].free.len() - state.pools[self.0.pool].reserved {
            return Err(NetworkError::Limit("city identity capacity"));
        }
        state.pools[self.0.pool].reserved += count;
        Ok(ActorCapacity {
            owner: self.clone(),
            remaining: count,
        })
    }
    pub fn owns_capacity(&self, capacity: &ActorCapacity) -> bool {
        Arc::ptr_eq(&self.0.state, &capacity.owner.0.state) && self.0.pool == capacity.owner.0.pool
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
        let mut state = self.0.state.lock().expect("city identity lock");
        let slot = *state.pools[self.0.pool]
            .free
            .last()
            .ok_or(NetworkError::Limit("reserved city slot missing"))?;
        if state.pools[self.0.pool].reserved == 0 {
            return Err(NetworkError::Invalid("city capacity accounting"));
        }
        state.pools[self.0.pool].free.pop();
        state.pools[self.0.pool].reserved -= 1;
        capacity.remaining -= 1;
        let value = &mut state.slots[slot as usize];
        value.live = true;
        let generation = value.generation;
        state.pools[self.0.pool].active += 1;
        Ok(ActorLease {
            id: CityActorId {
                slot,
                generation,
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
        let mut state = self.owner.0.state.lock().expect("city identity lock");
        debug_assert!(state.pools[self.owner.0.pool].reserved >= self.remaining);
        state.pools[self.owner.0.pool].reserved -= self.remaining;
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
        let mut state = self.owner.0.state.lock().expect("city identity lock");
        let slot = &mut state.slots[self.id.slot as usize];
        debug_assert!(slot.live && slot.generation == self.id.generation);
        slot.live = false;
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            state.pools[self.owner.0.pool].free.push(self.id.slot);
        }
        state.pools[self.owner.0.pool].active -= 1;
        // An exhausted generation is never recycled/aliased.
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::GraphLimits;
    #[test]
    fn source_crowd_pool_keeps_car_slots_and_count_credits_separate_in_one_namespace() {
        let budget = GraphBudget::new(GraphLimits::default());
        let before = budget.usage().bytes;
        let ids = CityIds::new_with_crowd_pool(&budget, 1024, 2416).unwrap();
        let crowd = ids.crowd_pool().unwrap();
        assert!(ids.same_pool(&ids.clone()));assert!(!ids.same_pool(&crowd));
        {
            let first=CityIds::new(&budget,1).unwrap();let next=CityIds::new(&budget,1).unwrap();
            let a=first.allocate().unwrap();let b=next.allocate().unwrap();
            assert_eq!(a.id(),b.id(),"same numeric bits do not prove the same city");
            assert!(!first.same_pool(&next));assert!(!next.owns(&a));
        }
        assert_eq!((ids.capacity(), crowd.capacity(), ids.namespace_capacity()), (1024, 2416, 3440));
        let cars: Vec<_> = (0..1024).map(|_| ids.allocate().unwrap()).collect();
        assert!(ids.allocate().is_err());
        assert_eq!(crowd.available(), 2416);
        let mut held = crowd.reserve_capacity(2416).unwrap();
        assert!(ids.allocate_reserved(&mut held).is_err());
        let people: Vec<_> = (0..2416).map(|_| crowd.allocate_reserved(&mut held).unwrap()).collect();
        assert_eq!((ids.active(), crowd.active()), (1024, 2416));
        for person in &people {
            assert!(person.id().slot() >= 1024);
            assert!(crowd.owns(person));
            assert!(!ids.owns(person));
            assert!(ids.is_live(person.id()), "one shared generation table");
        }
        let old = people[0].id();
        drop(people);
        let fresh = crowd.allocate().unwrap();
        assert_ne!(fresh.id(), old);
        assert!(fresh.id().slot() >= 1024);
        assert!(ids.allocate().is_err(), "free Crowd places cannot become cars");
        drop((fresh, held, cars, crowd, ids));
        assert_eq!(budget.usage().bytes, before);
    }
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
        ids.0.state.lock().unwrap().slots[0].generation = u32::MAX;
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
