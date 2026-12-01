//! Source teleportTo's actual Traffic.release loop. Loose/current player bodies,
//! stock/rental owner, timers, city RNG and identity allocator are not replaced.
use super::*;
impl NativeTraffic {
    pub(crate) fn preflight_arrival_release(&self) -> Result<bool, NetworkError> {
        if let Some(e) = self.fault() {
            return Err(e);
        }
        Ok(self.initialized
            && self.pending.is_none()
            && self.batch.is_none()
            && self.pending_population.is_none())
    }
    pub(crate) fn release_agents_for_arrival(&mut self) -> Result<usize, NetworkError> {
        if !self.preflight_arrival_release()? {
            return Err(NetworkError::Invalid("unfinished population at arrival"));
        }
        if self.agents().len() > self.limits.events {
            return Err(NetworkError::Limit("arrival release events"));
        }
        self.events.clear();
        self.retired_mask.fill(None);
        let n = self.agents().len();
        while let Some(id) = self.traffic.agents().first().map(|a| a.vehicle().id()) {
            drop(
                self.traffic
                    .detach(id)
                    .ok_or(NetworkError::Invalid("arrival agent identity"))?,
            );
            self.retired_mask[id.slot() as usize] = Some(id);
            self.events.push(Event::ArrivalReleased { actor: id });
            self.paint_cache[id.slot() as usize] = None;
        }
        // Retain genuine non-agent circles (original Hatch, loose bodies, people,
        // props), removing only identities from the actual release loop above.
        self.snapshot.circles.retain(|c|!matches!(c.body,Some(BodyKey::City(id)) if self.retired_mask.get(id.slot()as usize).copied().flatten()==Some(id)));
        self.poses.clear();
        self.next_poses.clear();
        self.cycle_poses.clear();
        self.next_cycle_poses.clear();
        self.honk_origins.clear();
        self.cycle_honk_origins.clear();
        self.held_actors.clear();
        self.held_mask.fill(None);
        self.retire.clear();
        Ok(n)
    }
}
