//! One reuse of a startup donor after its live ticket retires.
//! Retain only the original cold payload on the same ledger. A hit
//! must still claim a new worker, ticket and normal publication.
use super::*;
use sop_world::{
    ground_work::Profile,
    streaming::{Resident, TemporaryCpu},
    tile_job::physics_budget::WORKER_BYTES,
};
use std::mem::size_of;

const SLOTS: usize = 12;
const LIMIT: usize = WORKER_BYTES / 2;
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
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("SOP_REUSE_STARTUP_DONORS").as_deref() == Some(std::ffi::OsStr::new("1"))
    })
}
impl Returns {
    pub(super) fn mark(&mut self, ticket: Ticket, profile: Profile) {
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
        if payload.deferred_land.is_some()
            || !matches!(&payload.physics, Ok(None))
            || payload.cpu_budget_bytes > row.cpu_bytes
            || !payload
                .world
                .tiles
                .first()
                .is_some_and(|m| TileId(m.metadata.i, m.metadata.j) == ticket.tile)
        {
            return;
        }
        let Some(bytes) = row.cpu_bytes.checked_add(size_of::<Saved>()) else {
            return;
        };
        if bytes > LIMIT || cache.cpu_headroom() < 2 * WORKER_BYTES + bytes {
            return;
        }
        while self
            .saved
            .iter()
            .flatten()
            .map(|s| s.credit.bytes())
            .sum::<usize>()
            > LIMIT - bytes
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
        let Some(credit) = cache.reserve_temporary_cpu(bytes) else {
            return;
        };
        tracing::debug!(target:"sop_native::scatter",?ticket,bytes,"returned startup donor");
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
        if row.profile != profile
            || row.at.elapsed() >= TTL
            || !loan.same_cache_as(&row.credit)
            || loan.bytes() < row.payload.cpu_budget_bytes
            || !Arc::ptr_eq(&row.payload.world.index, index)
        {
            return None;
        }
        tracing::debug!(target:"sop_native::scatter",?ticket,bytes=row.credit.bytes(),"reused startup donor");
        Some(row.payload)
    }
}
