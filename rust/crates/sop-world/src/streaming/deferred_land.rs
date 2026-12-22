// A deferred tile already has its original collision and navigation.
// Only land triangles are absent. They cannot be quoted or uploaded until
// the same World's immutable inputs have produced the ordinary receipt.
use super::{Cache, Readiness, TemporaryCpu, Ticket};
use crate::{land_use, tile_job::PreparedTile};
use std::sync::{Arc, Weak};

pub struct DeferredLand {
    pub(crate) budget: land_use::Budget,
    pub(crate) extra_peak: usize,
    pub(crate) owner: Arc<()>,
}

pub struct LandJob {
    ticket: Ticket,
    owner: Weak<()>,
    world: Arc<crate::bounded::World>,
    chunks: Arc<Vec<crate::chunks::Chunk>>,
    digest: [u8; 32],
    budget: land_use::Budget,
    extra_peak: usize,
    permit: TemporaryCpu,
}

pub struct LandResult {
    ticket: Ticket,
    owner: Weak<()>,
    result: Result<land_use::Prepared, String>,
    permit: TemporaryCpu,
}

impl LandJob {
    pub fn run(self) -> LandResult {
        let cancelled = || self.owner.strong_count() == 0;
        let result = land_use::prepare(
            &self.world,
            &self.chunks,
            self.digest,
            self.budget,
            &cancelled,
        )
        .map(|mut p| {
            p.stats.preparation_peak = p.stats.preparation_peak.max(self.extra_peak);
            p
        })
        .map_err(|e| format!("{e:#}"));
        LandResult {
            ticket: self.ticket,
            owner: self.owner,
            result,
            permit: self.permit,
        }
    }
}
impl Cache<PreparedTile> {
    pub fn begin_land(&mut self, ticket: Ticket, external: usize) -> Option<LandJob> {
        if self.in_flight.len().saturating_add(external) >= self.job_limit()
            || self.in_flight.iter().any(|t| t.tile == ticket.tile)
        {
            return None;
        }
        let r = self.resident(ticket.tile)?;
        if r.ticket != ticket
            || r.readiness != Readiness::Collision
            || r.gpu_bytes != 0
            || !r.gpu_requested()
        {
            return None;
        }
        let p = r.payload.as_ref()?;
        let recipe = p.deferred_land.as_ref()?;
        // Reserve escaping Arc pins independently. The cache may retire
        // the complete resident while the worker is still winding down.
        let bytes = p
            .ground_world_pin_bytes()
            .checked_add(p.ground_chunks_pin_bytes())?
            .checked_add(recipe.budget.preparation_bytes)?
            .checked_add(65536)?;
        let permit = self.reserve_temporary_cpu(bytes)?;
        let job = LandJob {
            ticket,
            owner: Arc::downgrade(&recipe.owner),
            world: p.world.clone(),
            chunks: p.chunks.clone(),
            digest: p.source_digest,
            budget: recipe.budget,
            extra_peak: recipe.extra_peak,
            permit,
        };
        self.in_flight.insert(ticket);
        Some(job)
    }

    pub fn finish_land(&mut self, mut done: LandResult) -> bool {
        let t = done.ticket;
        if !self.owns_temporary_cpu(&done.permit) || !self.in_flight.remove(&t) {
            return false;
        }
        let Some(row) = self.resident(t.tile) else {
            return false;
        };
        if row.ticket != t
            || !row.gpu_requested()
            || row.gpu_bytes != 0
            || row.readiness != Readiness::Collision
        {
            return false;
        }
        let Some(p) = row.payload.as_ref() else {
            return false;
        };
        if !p
            .deferred_land
            .as_ref()
            .is_some_and(|r| done.owner.ptr_eq(&Arc::downgrade(&r.owner)))
        {
            return false;
        }
        let bytes = done
            .result
            .as_ref()
            .map_or_else(|e| e.capacity(), land_use::Prepared::heap_bytes);
        let Some(next) = p.cpu_budget_bytes.checked_add(bytes) else {
            return false;
        };
        if !self.add_fine_cpu_from_permit(t, bytes, &mut done.permit) {
            return false;
        }
        let p = self
            .entries
            .get_mut(&t.tile)
            .unwrap()
            .payload
            .as_mut()
            .unwrap();
        p.cpu_budget_bytes = next;
        p.land_use = done.result.map(Some);
        p.deferred_land = None;
        true
    }
}
