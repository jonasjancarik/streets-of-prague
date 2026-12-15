//! Retain only uninstalled, immutable collision recipes. Every hit goes
//! through the ordinary source, Scene, shape and contact admission checks.
use super::*;
use sop_world::{ground_work::Profile, tile_job::physics_budget::WORKER_BYTES};

pub(super) const SLOTS: usize = 24;
pub(super) const ATTEMPTS: usize = crate::native_physics::NATIVE_R2_SOURCE_CHUNKS;
// The directory and counters fit inside the old three inline records.
// Charge each new heap header separately, including Box bookkeeping.
const _: () = assert!(
    size_of::<[Option<Box<Reusable>>; SLOTS]>() + (3 + ATTEMPTS) * size_of::<u64>()
        <= size_of::<[Option<Reusable>; 3]>()
);

fn retained_bytes(source: usize, cooked: &Cooked) -> Option<usize> {
    cooked
        .owned_bytes_without_world()
        .ok()?
        .checked_add(source)?
        .checked_add(size_of::<Reusable>() + SCENE_BOX_BYTES)
}

// Even on a large machine, allow a full worker to enter without chasing
// speculative loans. The active preset may be smaller than the hard limit.
fn fits(cache: &Cache<PreparedTile>, target: usize, additional: usize) -> bool {
    let used = cache.cpu_limit().saturating_sub(cache.cpu_headroom());
    used.saturating_add(additional).saturating_add(WORKER_BYTES) <= target.min(cache.cpu_limit())
}

impl State {
    pub fn trim_recipes(&mut self, cache: &Cache<PreparedTile>, target: usize) {
        self.recipe_target = target;
        for entry in &mut self.reusable {
            if let Some(old) = entry
                && (target == 0
                    || !cache.owns_temporary_cpu(&old.loan)
                    || !cache
                        .resident(old.ticket.tile)
                        .is_some_and(|r| r.ticket == old.ticket))
            {
                *entry = None;
            }
        }
        // Prefer recent support when another consumer needs space.
        for entry in self.reusable.iter_mut().rev() {
            if entry.is_none() {
                continue;
            }
            if fits(cache, target, 0) {
                break;
            }
            *entry = None;
        }
        if let Some(p) = self.pending.as_ref().filter(|p| p.lookahead)
            && (target == 0
                || self.required.iter().any(|d| {
                    d.tile != p.key.ticket.tile
                        && !self.scene.as_ref().is_some_and(|scene| {
                            cache.resident(d.tile).is_some_and(|r| {
                                r.payload
                                    .as_ref()
                                    .and_then(|v| v.physics.as_ref().ok()?.as_ref())
                                    .is_some_and(|src| scene.matches_source(r.ticket, src))
                            })
                        })
                }))
        {
            p.cancel.store(true, Ordering::Release);
        }
    }

    /// One resident recipe only, after unwinding the complete R2 preflight.
    /// No worker dispatch or time advance. The caller must recertify every
    /// source and rebuild all actor queries before admitting the step.
    pub fn reinstall_missing_support(&mut self, cache: &Cache<PreparedTile>) -> Result<bool> {
        if !self.r2_requested || !self.support_unready || self.before.is_none()
            || self.pending.is_some() || self.error.is_some()
        {
            return Ok(false);
        }
        let prior = self.reused;
        let work = self.plan_stream_cook(cache, false, None)?;
        ensure!(work.is_none(), "retained support dispatched a worker");
        Ok(self.reused != prior && self.sources_ready(cache))
    }

    fn retain_recipe(&mut self, recipe: Reusable) {
        let end = self
            .reusable
            .iter()
            .position(Option::is_none)
            .unwrap_or(SLOTS - 1);
        self.reusable[..=end].rotate_right(1);
        self.reusable[0] = Some(Box::new(recipe));
    }

    pub(super) fn keep_recipe(&mut self, cache: &Cache<PreparedTile>, done: &Finished) {
        if !self.r2_requested || done.source.capture_profile() != Profile::NativeFullCityCache49 {
            return;
        }
        let Some(p) = cache
            .resident(done.key.ticket.tile)
            .and_then(|r| r.payload.as_ref())
        else {
            return;
        };
        let Ok(cooked) = &done.result else { return };
        let Some(bytes) = retained_bytes(p.cpu_budget_bytes, cooked) else {
            return;
        };
        if !fits(cache, self.recipe_target, bytes) {
            return;
        }
        let Some(loan) = cache.reserve_temporary_cpu(bytes) else {
            return;
        };
        let Some(recipe) = cooked.copy_prepared() else {
            return;
        };
        self.retain_recipe(Reusable {
            ticket: done.key.ticket,
            source: done.source.clone(),
            cooked: recipe,
            loan,
        });
    }

    // One idle worker, same queue and cancellation owner as a required cook.
    // Resident tickets can gain a physics source or GPU interest out of order.
    // Remember each attempted generation until retirement, including cancelled
    // jobs. A full table skips optional work only. Generation zero is unused.
    // A skipped or failed ticket is still cooked normally on demand.
    pub fn plan_lookahead(&mut self, cache: &Cache<PreparedTile>) -> Option<Work> {
        if !self.native_full_city_cache49_selected()
            || !self.ready()
            || self.pending.is_some()
            || self.error.is_some()
            || self.reusable.iter().all(Option::is_some)
            || !fits(cache, self.recipe_target, 0)
        {
            return None;
        }
        let slot = self.warm_attempts.iter().position(|g| *g == 0)?;
        let scene = self.scene.as_ref()?;
        let (ticket, tile, source) = cache
            .residents()
            .filter_map(|r| {
                if self.warm_attempts.contains(&r.ticket.generation)
                    || !r.gpu_requested()
                    || self.required.iter().any(|d| d.tile == r.ticket.tile)
                    || self.reusable.iter().flatten().any(|v| v.ticket == r.ticket)
                {
                    return None;
                }
                let tile = r.payload.as_ref()?;
                let src = tile.physics.as_ref().ok()?.as_ref()?;
                (src.capture_profile() == Profile::NativeFullCityCache49
                    && !scene.matches_source(r.ticket, src))
                .then_some((r.ticket, tile, src))
            })
            .min_by_key(|row| row.0.generation)?;
        let bytes = cook_worker_bytes(tile, source).ok()?;
        if !fits(cache, self.recipe_target, bytes) {
            return None;
        }
        let conversion_bytes = Cooked::conversion_bytes(source).ok()?;
        let limits = CookLimits::for_source(source);
        let pin = cache.reserve_temporary_cpu(bytes)?;
        let charge = self._charge.clone()?;
        let scope = self.map_scope.clone()?;
        let cancel = Arc::new(AtomicBool::new(false));
        self.sequence = self.sequence.checked_add(1)?;
        let key = Key {
            epoch: self.epoch,
            sequence: self.sequence,
            ticket,
        };
        self.warm_attempts[slot] = ticket.generation;
        self.pending = Some(Pending {
            lookahead: true,
            finished: None,
            key,
            cancel: cancel.clone(),
            source_bytes: tile.cpu_budget_bytes,
            conversion_bytes,
            construction_bytes: limits.reservation_bytes,
            scene_reservation_bytes: charge.bytes(),
        });
        Some(Work {
            key,
            source: source.clone(),
            limits,
            conversion_bytes,
            cancel,
            _pin: CookPin::Fresh { _permit: pin },
            _scene_charge: charge,
            _map_scope: scope,
        })
    }

    pub(super) fn finish_lookahead(&mut self, cache: &Cache<PreparedTile>, done: Finished) {
        let ticket = done.key.ticket;
        let Some(tile) = cache
            .resident(ticket.tile)
            .filter(|r| r.ticket == ticket)
            .and_then(|r| r.payload.as_ref())
        else {
            return;
        };
        if !tile
            .physics
            .as_ref()
            .ok()
            .and_then(Option::as_ref)
            .is_some_and(|src| Arc::ptr_eq(src, &done.source))
            || !fits(cache, self.recipe_target, 0)
        {
            return;
        }
        let cooked = match done.result {
            Ok(c) => c,
            Err(error) => {
                tracing::warn!(?ticket, %error, "optional collision preparation failed");
                return;
            }
        };
        let CookPin::Fresh { _permit: mut loan } = done._pin else {
            return;
        };
        let Some(bytes) = retained_bytes(tile.cpu_budget_bytes, &cooked) else {
            return;
        };
        if !cache.owns_temporary_cpu(&loan) || loan.shrink_to(bytes).is_err() {
            return;
        }
        self.retain_recipe(Reusable {
            ticket,
            source: done.source,
            cooked,
            loan,
        });
        self.warmed = self.warmed.saturating_add(1);
    }
}
