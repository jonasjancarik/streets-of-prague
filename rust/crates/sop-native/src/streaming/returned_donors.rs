//! Reuse of CPU preparation after its live ticket retires.
//! Retain only eligible payloads on the same ledger. A hit
//! must still claim a new worker, ticket and normal publication.
use super::*;
use sop_world::{
    ground_work::Profile,
    streaming::{Resident, TemporaryCpu},
    tile_job::physics_budget::WORKER_BYTES,
};
use std::mem::size_of;

const SLOTS: usize = 12;
fn limit() -> usize {
    if people() { WORKER_BYTES } else { WORKER_BYTES / 2 }
}
pub(super) fn people() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("SOP_REUSE_PEOPLE_TILES").as_deref() == Some(std::ffi::OsStr::new("1"))
    })
}

// Mutable occupancy can change while a ticket is live. Never transfer those
// writes or turn a failed optional producer into a successful cache hit.
fn clean(p: &PreparedTile) -> bool {
    p.world.traffic_sign_revision() == 0
        && p.world.standing.as_ref().is_none_or(|s|
            s.revision() == 0 && s.occupancy_revision() == 0)
        && p.world.shelters.as_ref().is_none_or(|s| s.revision() == 0)
        && p.world.fence_sections.get().is_none_or(|s| s.count() == 0)
        && p.world.render_spacing.is_none()
        && p.shell.is_ok() && p.ground_relief.is_ok() && p.lamp_rails.is_ok()
        && p.land_use.is_ok() && p.mapped_fences.is_ok() && p.static_tram.is_ok()
        && p.facade_error.is_none() && p.navigation.is_ok() && p.parking.is_ok()
        && p.sound.is_ok() && p.wires.is_ok() && p.bins.is_ok() && p.benches.is_ok()
}
const TTL: Duration = Duration::from_secs(45);

struct Saved {
    tile: TileId,
    profile: Profile,
    at: Instant,
    payload: PreparedTile,
    credit: TemporaryCpu,
}

pub(super) struct Returns {
    origin: [Option<(Ticket, Profile)>; CPU_WORLDS],
    saved: [Option<Box<Saved>>; SLOTS],
}
impl Default for Returns {
    fn default() -> Self {
        Self {
            origin: [None; CPU_WORLDS],
            saved: Default::default(),
        }
    }
}
pub(super) fn enabled() -> bool {
    if people() { return true; }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("SOP_REUSE_STARTUP_DONORS").as_deref() == Some(std::ffi::OsStr::new("1"))
    })
}
impl Returns {
    pub(super) fn mark<T>(&mut self, ticket: Ticket, profile: Profile, cache: &Cache<T>) {
        let live = |t: Ticket| cache.resident(t.tile).is_some_and(|r| r.ticket == t);
        if !live(ticket) || self.origin.iter().flatten().any(|&(t, _)| t == ticket) {
            return;
        }
        // Replacement and unfenced eviction can bypass retire. Reclaim stale
        // origins before a long journey fills the table with obsolete tickets.
        if self.origin.iter().all(Option::is_some) {
            for slot in &mut self.origin {
                if slot.is_some_and(|(t, _)| !live(t)) {
                    *slot = None;
                }
            }
        }
        if let Some(slot) = self.origin.iter_mut().find(|r| r.is_none()) {
            *slot = Some((ticket, profile));
        }
    }
    pub(super) fn expire(&mut self, now: Instant, room: bool) {
        for slot in &mut self.saved {
            if slot
                .as_ref()
                .is_some_and(|p| !room || now.saturating_duration_since(p.at) >= TTL)
            {
                *slot = None;
            }
        }
    }
    // Only the original uncaptured CPU preparation can enter the bank.
    // The replacement can contain mutable Scene or neighbour state.
    pub(super) fn replacement_header(&self, cache: &Cache<PreparedTile>, old: Ticket) -> Option<usize> {
        if !people() || !self.origin.iter().flatten().any(|&(t, _)| t == old) {
            return None;
        }
        let row = cache.resident(old.tile)?;
        if row.ticket != old || row.gpu_requested() || row.gpu_bytes != 0
            || row.cpu_rejection.is_some() || row.error.is_some()
            || row.cpu_bytes.checked_add(size_of::<Saved>())? > limit()
        {
            return None;
        }
        Some(size_of::<Saved>())
    }

    pub(super) fn replaced(
        &mut self,
        cache: &Cache<PreparedTile>,
        ticket: Ticket,
        payload: PreparedTile,
        credit: TemporaryCpu,
    ) {
        let Some(slot) = self.origin.iter_mut().find(|o| o.is_some_and(|(t, _)| t == ticket)) else {
            return;
        };
        let Some((_, profile)) = slot.take() else { return };
        if !cache.owns_temporary_cpu(&credit) || cache.cpu_headroom() < 2 * WORKER_BYTES {
            return;
        }
        self.save(ticket, profile, payload, credit, Instant::now());
    }

    pub(super) fn retire(
        &mut self,
        cache: &Cache<PreparedTile>,
        row: Resident<PreparedTile>,
        room: bool,
        now: Instant,
    ) {
        let Some(slot) = self
            .origin
            .iter_mut()
            .find(|o| o.is_some_and(|(t, _)| t == row.ticket))
        else {
            return;
        };
        let Some((ticket, profile)) = slot.take() else {
            return;
        };
        if !room || row.cpu_rejection.is_some() || row.error.is_some() {
            return;
        }
        let Some(payload) = row.payload else { return };
        let Some(bytes) = row.cpu_bytes.checked_add(size_of::<Saved>()) else {
            return;
        };
        if bytes > limit() { return; }
        let Some(credit) = cache.reserve_background_cpu(bytes, 2 * WORKER_BYTES) else {
            return;
        };
        self.save(ticket, profile, payload, credit, now);
    }

    fn save(
        &mut self,
        ticket: Ticket,
        profile: Profile,
        payload: PreparedTile,
        credit: TemporaryCpu,
        now: Instant,
    ) {
        let bytes = credit.bytes();
        let cap = limit();
        if bytes > cap || !clean(&payload)
            || payload.deferred_land.is_some()
            || !matches!(&payload.physics, Ok(None))
            || payload.cpu_budget_bytes.checked_add(size_of::<Saved>()).is_none_or(|n| n > bytes)
            || !payload
                .world
                .tiles
                .first()
                .is_some_and(|m| TileId(m.metadata.i, m.metadata.j) == ticket.tile)
        {
            return;
        }
        // Never keep two reusable preparations for one map tile.
        for slot in &mut self.saved {
            if slot.as_ref().is_some_and(|p| p.tile == ticket.tile) { *slot = None; }
        }
        while self
            .saved
            .iter()
            .flatten()
            .map(|s| s.credit.bytes())
            .sum::<usize>()
            > cap - bytes
            || self.saved.iter().all(Option::is_some)
        {
            let Some(old) = self
                .saved
                .iter_mut()
                .filter(|s| s.is_some())
                .min_by_key(|s| s.as_ref().map(|p| p.at))
            else {
                return;
            };
            *old = None;
        }
        let Some(slot) = self.saved.iter_mut().find(|s| s.is_none()) else {
            return;
        };
        tracing::debug!(target:"sop_native::scatter",?ticket,bytes,"returned tile preparation");
        *slot = Some(Box::new(Saved {
            tile: ticket.tile,
            profile,
            at: now,
            payload,
            credit,
        }));
    }
    pub(super) fn take(
        &mut self,
        ticket: Ticket,
        profile: Profile,
        index: &Arc<MapIndex>,
        loan: &TemporaryCpu,
    ) -> Option<PreparedTile> {
        let row = self
            .saved
            .iter_mut()
            .find(|s| s.as_ref().is_some_and(|r| r.tile == ticket.tile))?
            .take()?;
        if !clean(&row.payload)
            || row.profile != profile
            || row.at.elapsed() >= TTL
            || !loan.same_cache_as(&row.credit)
            || loan.bytes() < row.payload.cpu_budget_bytes
            || !Arc::ptr_eq(&row.payload.world.index, index)
        {
            return None;
        }
        tracing::debug!(target:"sop_native::scatter",?ticket,bytes=row.credit.bytes(),"reused tile preparation");
        Some(row.payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::Demand;

    #[test]
    fn unfenced_churn_preserves_live_origins_and_rejects_stale_tickets() {
        let mut cache = Cache::new(Budget {
            tiles: 2, jobs: 2, cpu_bytes: 100, gpu_bytes: 100,
        }).unwrap();
        let demand = |x| Demand {
            tile: TileId(x, 0), priority: 1, required: false,
            cpu_required: true, gpu_requested: false,
        };
        let mut returns = Returns::default();
        cache.reconcile([demand(0)]).unwrap();
        let fixed = cache.requests()[0];
        returns.mark(fixed, Profile::Shared, &cache);
        assert!(cache.finish(fixed, Ok(((), 10))));
        for i in 0..(CPU_WORLDS * 2) {
            let x = if i % 2 == 0 { 1 } else { 2 };
            cache.reconcile([demand(0), demand(x)]).unwrap();
            let next = cache.requests()[0];
            for _ in 0..2 {
                returns.mark(next, Profile::Shared, &cache);
            }
            assert!(cache.finish(next, Ok(((), 10))));
            for t in [fixed, next] {
                assert_eq!(returns.origin.iter().flatten().filter(|r| r.0 == t).count(), 1);
            }
            cache.reconcile([demand(0)]).unwrap();
            let before = returns.origin;
            returns.mark(next, Profile::Shared, &cache);
            assert_eq!(returns.origin, before);
        }
    }
}
