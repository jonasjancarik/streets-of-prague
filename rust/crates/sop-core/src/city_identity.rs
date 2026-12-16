//! Host-lifetime identity. The non-Clone lease moves with one owned city actor.
use crate::network::{GraphBudget, NetworkError, OwnedAllocation};
use std::sync::{Arc, Mutex, Weak};
mod source_loose;
pub use source_loose::{SourceLoose, SourceLooseScope};
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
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
    loose_append: u64,
    slots: Vec<Slot>,
    pools: [Pool; 3],
    crowd: Weak<Scope>,
    parked: Weak<Scope>,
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
        Self::new_with_parked_pool(budget,primary,crowd,0)
    }
    /// A separately counted Source parked-car cohort shares this SAME issuer
    /// and generation table. Native must derive parked from accepted recipes
    /// and prepay them; primary/service and Crowd ceilings stay unchanged.
    pub fn new_with_parked_pool(budget:&GraphBudget,primary:usize,crowd:usize,parked:usize)->Result<Self,NetworkError>{
        let capacity = primary.checked_add(crowd).and_then(|n|n.checked_add(parked)).ok_or(NetworkError::Limit("city identity slots"))?;
        if capacity > 1_048_576 { return Err(NetworkError::Limit("city identity slots")); }
        let allocation = budget.reserve_owned(0, capacity.checked_mul(32)
            .and_then(|n| n.checked_add(std::mem::size_of::<State>() + 3 * (std::mem::size_of::<Scope>() + 2 * std::mem::size_of::<usize>()) + 64))
            .ok_or(NetworkError::Limit("city identity bytes"))?)?;
        let pool = |start: usize, capacity: usize| Pool { start, capacity,
            free: (start as u32..(start + capacity) as u32).rev().collect(), reserved: 0, active: 0 };
        let state = Arc::new(Mutex::new(State {
            loose_append: 0,
            slots: (0..capacity).map(|_| Slot { generation: 1, live: false }).collect(),
            pools: [pool(0, primary), pool(primary, crowd),pool(primary+crowd,parked)], crowd: Weak::new(),parked:Weak::new(), _allocation: allocation,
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
    pub fn is_parked_pool(&self)->bool{self.0.pool==2}
    pub fn parked_pool(&self)->Option<Self>{
        let mut state=self.0.state.lock().expect("city identity lock");
        if state.pools[2].capacity==0{return None;}
        if self.0.pool==2{return Some(self.clone());}
        if let Some(scope)=state.parked.upgrade(){return Some(Self(scope));}
        let scope=Arc::new(Scope{state:self.0.state.clone(),pool:2});state.parked=Arc::downgrade(&scope);Some(Self(scope))
    }
    pub fn graph_budget(&self)->GraphBudget{self.0.state.lock().expect("city identity lock")._allocation.budget().clone()}
    pub fn same_namespace(&self,other:&Self)->bool{Arc::ptr_eq(&self.0.state,&other.0.state)}
    /// Extend ONLY the parked pool for an actual accepted new-tile shortfall.
    /// Existing vacant places are reused first. Reserve the complete new bank
    /// before allocation while the old bank remains charged; commit atomically
    /// under the existing issuer lock, with no identity/generation mutation.
    pub fn ensure_parked_available(&self,required:usize)->Result<(),NetworkError>{
        let mut state=self.0.state.lock().expect("city identity lock");
        let pool=&state.pools[2];let available=pool.free.len()-pool.reserved;
        if required<=available{return Ok(());}
        let added=required-available;
        let previous=state.slots.len();
        let total=previous.checked_add(added).filter(|n|*n<=1_048_576).ok_or(NetworkError::Limit("city identity slots"))?;
        let park_capacity=pool.capacity.checked_add(added).ok_or(NetworkError::Limit("parked identity slots"))?;
        let bytes=total.checked_mul(32).and_then(|n|n.checked_add(std::mem::size_of::<State>()+3*(std::mem::size_of::<Scope>()+2*std::mem::size_of::<usize>())+64)).ok_or(NetworkError::Limit("parked identity bytes"))?;
        let allocation=state._allocation.budget().reserve_owned(0,bytes)?;
        let mut slots=Vec::new();slots.try_reserve_exact(total).map_err(|_|NetworkError::Limit("parked slot allocation"))?;
        slots.extend(state.slots.iter().map(|s|Slot{generation:s.generation,live:s.live}));
        slots.extend((previous..total).map(|_|Slot{generation:1,live:false}));
        let mut free=Vec::new();free.try_reserve_exact(park_capacity).map_err(|_|NetworkError::Limit("parked free allocation"))?;
        free.extend((previous as u32..total as u32).rev());free.extend(state.pools[2].free.iter().copied());
        let old_slots=std::mem::replace(&mut state.slots,slots);
        let old_free=std::mem::replace(&mut state.pools[2].free,free);state.pools[2].capacity=park_capacity;
        let old_allocation=std::mem::replace(&mut state._allocation,allocation);
        drop(old_slots);drop(old_free);drop(old_allocation);Ok(())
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
    /// End of THIS pool address interval; unrelated later pools do not enlarge actor buffers.
    pub fn address_end(&self)->usize{let state=self.0.state.lock().expect("city identity lock");let pool=&state.pools[self.0.pool];pool.start+pool.capacity}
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
    /// Read-only current issuer metadata. No identity or lease is constructed.
    pub fn namespace_slot_state(&self,slot:u32)->Option<(u32,bool)>{
        self.0.state.lock().expect("city identity lock").slots.get(slot as usize).map(|s|(s.generation,s.live))
    }
    /// Resolve a current-namespace reference only while its full lease is live.
    /// The caller must discard encoded references when replacing the issuer.
    pub fn resolve_live(&self, key: u64) -> Option<CityActorId> {
        let slot = (key as u32).checked_sub(3)?;
        let (generation, live) = self.namespace_slot_state(slot)?;
        let id = CityActorId { slot, generation };
        (live && id.encoded() == key).then_some(id)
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
    pub(crate) fn owner(&self)->&CityIds{&self.owner}
    pub(crate) fn parked_origin(&self)->bool{self.owner.is_parked_pool()}
    /// Collision peers may belong to primary or genuine parked ownership,
    /// never Crowd or another issuer, even when numeric full IDs coincide.
    pub(crate) fn road_peer_owned(&self,primary:&CityIds)->bool{
        primary.0.pool==0 && matches!(self.owner.0.pool,0|2)
            && primary.same_namespace(&self.owner) && self.owner.contains(self.id) && primary.is_live(self.id)
    }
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
        assert_eq!(ids.namespace_slot_state(first.id().slot()),Some((1,true)));
        assert_eq!(ids.namespace_slot_state(3),None);
        let mut reserved = ids.reserve_capacity(1).unwrap();
        let ordinary = ids.allocate().unwrap();
        assert_eq!(ordinary.id().slot(), 1);
        assert!(ids.allocate().is_err());
        let before_foreign=budget.usage().bytes;
        let foreign = CityIds::new(&budget, 1).unwrap();
        let foreign_credit=budget.usage().bytes-before_foreign;
        assert!(foreign.allocate_reserved(&mut reserved).is_err());
        assert_eq!(reserved.remaining(), 1);
        let actual = ids.allocate_reserved(&mut reserved).unwrap();
        assert_eq!(actual.id().slot(), 2);
        assert_eq!(actual.id().generation(), 1);
        assert!(ids.allocate_reserved(&mut reserved).is_err());
        drop(reserved);
        assert_eq!(ids.available(), 0);
        drop(actual);
        assert_eq!(ids.namespace_slot_state(2),Some((2,false)));
        let next = ids.allocate().unwrap();
        assert_eq!(next.id().slot(), 2);
        assert_eq!(next.id().generation(), 2);
        assert_eq!(ids.namespace_slot_state(next.id().slot()),Some((2,true)));
        assert_eq!(budget.usage().bytes, usage + foreign_credit);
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
#[cfg(test)]
mod parked_tests {
    use super::*;
    #[test]
    fn parked_census_pool_reuses_vacancies_and_grows_same_issuer_without_primary_aliases() {
        let budget=GraphBudget::new(Default::default());let before=budget.usage().bytes;
        let ids=CityIds::new_with_parked_pool(&budget,2,3,2).unwrap();
        let crowd=ids.crowd_pool().unwrap();let parked=ids.parked_pool().unwrap();
        assert_eq!((ids.capacity(),crowd.capacity(),parked.capacity(),ids.namespace_capacity()),(2,3,2,7));
        assert!(ids.same_namespace(&parked)&&crowd.same_namespace(&parked));
        assert!(!ids.same_pool(&parked)&&!crowd.same_pool(&parked));
        let a=parked.allocate().unwrap();let b=parked.allocate().unwrap();let old=a.id();
        assert_eq!((a.id().slot(),b.id().slot()),(5,6));
        assert!(parked.owns(&a)&&!ids.owns(&a)&&!crowd.owns(&a));
        assert!(a.road_peer_owned(&ids)&&b.road_peer_owned(&ids));
        let primary=ids.allocate().unwrap();let person=crowd.allocate().unwrap();
        assert!(primary.road_peer_owned(&ids));assert!(!person.road_peer_owned(&ids));
        assert!(!a.road_peer_owned(&parked)&&!a.road_peer_owned(&crowd));
        drop((primary,person));
        drop(a);
        let block=budget.reserve_memory(budget.limits().bytes-budget.usage().bytes).unwrap();
        let full=budget.usage().bytes;
        assert!(ids.ensure_parked_available(3).is_err());
        assert_eq!(budget.usage().bytes,full);
        assert_eq!((ids.namespace_capacity(),parked.capacity(),parked.available()),(7,2,1));
        assert!(parked.is_live(b.id()));
        drop(block);
        ids.ensure_parked_available(3).unwrap();
        assert_eq!((ids.capacity(),crowd.capacity(),parked.capacity(),ids.namespace_capacity()),(2,3,4,9));
        let reused=parked.allocate().unwrap();assert_eq!(reused.id().slot(),old.slot());assert_ne!(reused.id().generation(),old.generation());
        let next=parked.allocate().unwrap();assert_eq!(next.id().slot(),7);
        assert!(parked.owns(&next)&&!ids.contains(next.id())&&!crowd.contains(next.id()));
        let unchanged=budget.usage().bytes;parked.ensure_parked_available(1).unwrap();assert_eq!(budget.usage().bytes,unchanged);
        assert!(parked.ensure_parked_available(1_048_577).is_err());
        assert!(parked.is_live(b.id()));
        drop((b,reused,next,parked,crowd,ids));assert_eq!(budget.usage().bytes,before);
    }
}
