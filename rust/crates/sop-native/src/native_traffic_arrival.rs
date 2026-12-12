//! Source teleportTo's actual Traffic.release loop. Loose/current player bodies,
//! stock/rental owner, timers, city RNG and identity allocator are not replaced.
use super::*;
#[derive(Clone, Copy, serde::Serialize)]
pub(super) struct PopulationCancellation {
    initial: bool,
    remaining: usize,
    pending: bool,
    bus_refill:bool,
}
impl NativeTraffic {
    pub(crate) fn preflight_arrival_release(&self) -> Result<bool, NetworkError> {
        if let Some(e) = self.fault() {
            return Err(e);
        }
        // A staged candidate owns no ActorLease/Car/Look or constructor draws.
        // Source teleportTo releases the whole traffic population after loading
        // the destination. Its native unadopted staging is cancelled at that SAME
        // commit, not admitted, rerolled, or discarded merely to fit a new actor.
        // An unfinished linear post-contact step is a different owner obligation.
        Ok(self.initialized && self.pending_population.is_none())
    }
    pub(crate) fn release_agents_for_arrival(&mut self) -> Result<usize, NetworkError> {
        self.release_agents_with(|_|Ok(()))
    }
    pub(crate) fn release_agents_with(&mut self,mut retire:impl FnMut(sop_core::traffic::CityVehicle)->Result<(),NetworkError>)->Result<usize, NetworkError> {
        if !self.preflight_arrival_release()? {
            return Err(NetworkError::Invalid("unfinished population at arrival"));
        }
        if self.agents().len() > self.limits.events || self.agents().len() > self.events.capacity()
        {
            return Err(NetworkError::Limit("arrival release events"));
        }
        if self.pending.is_some() && self.batch.is_none()
            || self.batch.as_ref().is_some_and(|b| b.remaining == 0)
            || self.agents().iter().any(|a| {
                let id = a.vehicle().id();
                !(self.ids.contains(id)||self.ids.parked_pool().is_some_and(|p|p.contains(id))) || !self.ids.is_live(id)
            })
        {
            return Err(NetworkError::Invalid("arrival population ownership"));
        }
        // All fallible validation precedes the first mutation. No other owner
        // can change this private agent collection under this exclusive borrow.
        self.arrival_population_cancelled = self.batch.take().map(|b| PopulationCancellation {
            initial: matches!(b.kind, BatchKind::Initial),
            remaining: b.remaining,
            pending: self.pending.is_some() || b.selection.is_some(),
            bus_refill:self.bus_refill_pending,
        });
        if self.arrival_population_cancelled.is_some_and(|c| c.initial) {
            self.initial_cancelled = true;
        }
        self.bus_refill_pending=false;
        drop(self.pending.take()); // Releases its exact graph allocation/reference.
        self.events.clear();
        self.retired_mask.clear();
        let n = self.agents().len();
        while let Some(id) = self.traffic.agents().first().map(|a| a.vehicle().id()) {
            retire(
                self.traffic
                    .detach(id)
                    .expect("preflighted private arrival agent identity"),
            )?;
            self.retired_mask.insert(id);
            self.events.push(Event::ArrivalReleased { actor: id });
            if let Some(slot)=self.paint_slots.remove(&id){self.paint_cache[slot]=None;}
        }
        // Retain genuine non-agent circles (original Hatch, loose bodies, people,
        // props), removing only identities from the actual release loop above.
        self.snapshot.circles.retain(|c|!matches!(c.body,Some(BodyKey::City(id)) if self.retired_mask.contains(&id)));
        self.poses.clear();
        self.next_poses.clear();
        self.honk_origins.clear();
        self.cycle_honk_origins.clear();
        self.held_actors.clear();
        self.held_mask.clear();
        self.retire.clear();
        Ok(n)
    }
}
