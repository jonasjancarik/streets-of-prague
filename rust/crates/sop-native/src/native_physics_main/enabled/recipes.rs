//! Retain only uninstalled, immutable collision recipes. Every hit goes
//! through the ordinary source, Scene, shape and contact admission checks.
use super::*;
use sop_core::crowd::population::LIFE_RADIUS;
use sop_world::{ground_work::Profile, tile_job::physics_budget::WORKER_BYTES};

pub(super) const SLOTS: usize = 24;
pub(super) const ATTEMPTS: usize = crate::native_physics::NATIVE_R2_SOURCE_CHUNKS;
// The directory and counters fit inside the old three inline records.
// Charge each new heap header separately, including Box bookkeeping.
const _: () = assert!(ATTEMPTS <= u64::BITS as usize);
const _: () = assert!(
    size_of::<[Option<Box<Reusable>>; SLOTS]>() + (4 + ATTEMPTS) * size_of::<u64>()
        <= size_of::<[Option<Reusable>; 3]>()
);

pub(super) fn retained_bytes(cooked: &Cooked) -> Option<usize> {
    // A Weak keeps the Prepared allocation and its Arc counters alive after
    // eviction. Its World and layer buffers are dropped by the last owner.
    // Charge both the weak allocation and the boxed directory entry. The
    // worker's own Cooked header remains covered during handoff as well.
    cooked
        .owned_bytes_without_world()
        .ok()?
        .checked_add(size_of::<sop_world::physics_source::Prepared>() + SCENE_BOX_BYTES)?
        .checked_add(size_of::<Reusable>() + SCENE_BOX_BYTES)
}

// Keep a worker under both limits for distant and cold speculation.
fn fits(cache: &Cache<PreparedTile>, target: usize, additional: usize) -> bool {
    target.min(cache.cpu_limit()).checked_sub(WORKER_BYTES)
        .is_some_and(|limit| fits_after_return(cache, limit, additional, 0))
}

// Near a live car or walker, the complete quote still fits the accepted
// CPU target. The separate hard ceiling keeps a full worker free. On the
// east drive 63_67 had room for the entire quote and over 4 GiB free
// under the hard ceiling, yet the extra soft reserve barred its cook.
fn fits_live(cache: &Cache<PreparedTile>, target: usize, bytes: usize) -> bool {
    let limit = target.min(cache.cpu_limit().saturating_sub(WORKER_BYTES));
    fits_after_return(cache, limit, bytes, 0)
}

fn fits_after_return(cache: &Cache<PreparedTile>, target: usize, additional: usize, refund: usize) -> bool {
    let used = cache.cpu_limit().saturating_sub(cache.cpu_headroom()).saturating_sub(refund);
    used.saturating_add(additional) <= target.min(cache.cpu_limit())
}

// A paid recipe only has to fit the accepted CPU target, including all
// live jobs. Reserving another worker *under that target* even when the
// hard cap has several GiB free threw away eight streets in one frame
// and started cooking three of them again 20 ms later on the east drive.
// Keep a full worker under the hard cap. A single paid city build instead
// needs room for its retained result as it hands off the pin. New warmup
// work always reserves the full soft margin in fits() above.
fn covered_worker_limit(hard: usize, target: usize, bytes: usize) -> usize {
    let scratch = bytes.min(WORKER_BYTES).saturating_sub(sop_world::tile_job::physics_budget::RETAINED_BYTES);
    target.min(hard.saturating_sub(WORKER_BYTES - scratch))
}
fn retention_limit(cache: &Cache<PreparedTile>, target: usize, shared: Option<&TemporaryCpu>) -> usize {
    let hard = cache.cpu_limit();
    let steady = hard.saturating_sub(WORKER_BYTES);
    if target <= steady {
        return target;
    }
    let pending = cache.counts().pending_jobs;
    if pending == 0 && let Some(lane) = shared.filter(|p| cache.owns_temporary_cpu(p)) {
        // The direct worker already occupies part of the hard reserve.
        // Leave its full retained output untouched. Only the remainder
        // offsets the spare worker, never the soft target or an actual loan.
        return covered_worker_limit(hard, target, lane.bytes());
    }
    if pending == 1 && cache.residents().any(|r| {
        r.readiness == sop_world::streaming::Readiness::Loading && r.cpu_rejection.is_none()
    }) {
        let reserve = sop_world::tile_job::physics_budget::RETAINED_BYTES;
        return target.min(hard.saturating_sub(reserve));
    }
    steady
}

use crate::streaming::transient_load;

// A hit temporarily leaves the directory for installation. Treat the
// return like an existing entry in trim_recipes. The simultaneous copy
// must fit above the hard worker margin and cannot grow the steady loan.
fn return_paid_hit(
    cache: &Cache<PreparedTile>, target: usize, unpressured: bool, bytes: usize, refund: usize,
) -> bool {
    bytes <= refund && cache.cpu_headroom().saturating_sub(bytes) >= WORKER_BYTES
        && transient_load(cache, target, unpressured)
}

// Rank the actual closest edge, even for a partial tile. The player's
// position only orders optional work. Required support is always authoritative.
fn distance_squared([x, y]: [f64; 2], [x0, y0, x1, y1]: [f64; 4]) -> f64 {
    let dx = (x0 - x).max(x - x1).max(0.);
    let dy = (y0 - y).max(y - y1).max(0.);
    dx * dx + dy * dy
}

impl State {
    fn eviction_order(&self, cache: &Cache<PreparedTile>, player: [f64; 2])
        -> impl Iterator<Item = (bool, f64, usize)> + use<>
    {
        let mut order = [(false, 0., 0); SLOTS];
        let mut count = 0;
        for (i, entry) in self.reusable.iter().enumerate() {
            let Some(row) = entry else { continue };
            let id = row.ticket.tile;
            let required = self.required.iter().any(|d| d.tile == id);
            let distance = cache.resident(id).and_then(|r| r.payload.as_ref())
                .map_or(f64::INFINITY, |t| distance_squared(player, t.world.bounds));
            order[count] = (required, distance, i);
            count += 1;
        }
        order[..count].sort_unstable_by(|a, b| {
            a.0.cmp(&b.0).then_with(|| b.1.total_cmp(&a.1)).then(b.2.cmp(&a.2))
        });
        order.into_iter().take(count)
    }

    // A companion job may borrow only uninstalled, nonessential copies.
    // Do not discard any unless they cover the entire shortfall. The caller
    // rechecks the worker and the full ledger before reserving its own pin.
    pub(super) fn release_optional_recipes(&mut self, cache: &Cache<PreparedTile>,
        player: [f64; 2], needed: usize) -> bool {
        let mut slots = [0; SLOTS];
        let mut bytes = 0;
        for (n, (required, _, i)) in self.eviction_order(cache, player).enumerate() {
            if required { break; }
            let row = self.reusable[i].as_ref().unwrap();
            if !cache.owns_temporary_cpu(&row.loan) { return false; }
            bytes += row.loan.bytes();
            slots[n] = i;
            if bytes >= needed {
                for &slot in &slots[..=n] { self.reusable[slot] = None; }
                tracing::debug!(target:"sop_native::residency", needed, bytes, rows=n + 1, "collision loan released");
                return true;
            }
        }
        false
    }

    pub fn trim_recipes(
        &mut self,
        cache: &Cache<PreparedTile>,
        target: usize,
        player: [f64; 2],
        shared: Option<&TemporaryCpu>,
        allow_lookahead: bool,
        replacement_bytes: usize,
    ) {
        self.recipe_target = target;
        self.recipe_unpressured = allow_lookahead;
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
        let mut retention_target = retention_limit(cache, target, shared);
        // The old entry remains Ready while its replacement owns the
        // construction loan. Keep the retained output and the unpaid part
        // of a full worker free. Never spend the overlap on a new cook.
        if allow_lookahead && replacement_bytes != 0 && cache.counts().pending_jobs == 1
            && !cache.residents().any(|r| r.cpu_rejection.is_some())
        {
            retention_target = retention_target.max(
                covered_worker_limit(cache.cpu_limit(), target, replacement_bytes));
        }
        // A far street can have the newest ticket. Under pressure release
        // distant recipes first, keeping required and near support longest.
        // Only rank when another consumer actually needs space.
        if self.reusable.iter().any(Option::is_some)
            && !fits_after_return(cache, retention_target, 0, 0)
            && !transient_load(cache, target, allow_lookahead)
        {
            for (_, _, i) in self.eviction_order(cache, player) {
                tracing::debug!(target:"sop_native::residency", ticket=?self.reusable[i].as_ref().unwrap().ticket, target_bytes=target, limit=retention_target, headroom=cache.cpu_headroom(), pending=cache.counts().pending_jobs, replacement_bytes, allow_lookahead, "collision trim");
                self.reusable[i] = None;
                if fits_after_return(cache, retention_target, 0, 0) {
                    break;
                }
            }
        }
        if let Some(p) = self.pending.as_ref().filter(|p| p.lookahead.is_some())
            && (!allow_lookahead || target == 0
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

    /// A swept footprint at a corner can reach three new neighbors.
    /// Install only paid hits after unwinding the complete R2 preflight.
    /// Waiting a frame between hits can evict a still wanted camera page
    /// just to reserve a worker that none of the neighbors needs.
    /// No worker dispatch or time advance. The caller must recertify every
    /// source and rebuild all actor queries before admitting the step.
    pub fn reinstall_missing_support(&mut self, cache: &Cache<PreparedTile>) -> Result<bool> {
        if !self.r2_requested || !self.support_unready || self.before.is_none()
            || self.pending.as_ref().is_some_and(|p| p.lookahead.is_none()) || self.error.is_some()
        {
            return Ok(false);
        }
        for _ in 0..3 {
            let prior = self.reused;
            let work = self.plan_stream_cook(cache, false, None)?;
            ensure!(work.is_none(), "retained support dispatched a worker");
            if self.reused == prior { break; }
            if self.sources_ready(cache) { return Ok(true); }
        }
        Ok(false)
    }

    pub fn has_recipe(&self, ticket: Ticket) -> bool {
        self.reusable.iter().flatten().any(|r| r.ticket == ticket)
    }

    /// A changed street can already have a freshly cooked candidate for
    /// the live Scene. Save only its immutable inputs, before installation.
    /// Replace an existing slot only. Publication still owns the old recipe
    /// and its full charge until the new ticket is accepted.
    pub(crate) fn stage_changed_recipe(
        &self,
        cache: &Cache<PreparedTile>,
        old: Ticket,
        tile: &PreparedTile,
        cooked: &Cooked,
    ) -> Option<(crate::native_physics::CachedCook, TemporaryCpu)> {
        if !self.r2_requested { return None; }
        let source = tile.physics.as_ref().ok()?.as_ref()?;
        if source.capture_profile() != Profile::NativeFullCityCache49 { return None; }
        let prior = self.reusable.iter().flatten().find(|r| r.ticket == old)?;
        if !cache.owns_temporary_cpu(&prior.loan) { return None; }
        let bytes = retained_bytes(cooked)?;
        let limit = retention_limit(cache, self.recipe_target, None);
        if !fits_after_return(cache, limit, bytes, prior.loan.bytes()) { return None; }
        // The entire overlap must also fit now, including the reserved
        // replacement, the old Scene and the new shapes.
        let loan = cache.reserve_temporary_cpu(bytes)?;
        Some((cooked.copy_prepared()?.into_cached(source)?, loan))
    }

    /// Keep a private, already paid recipe across one checked publication.
    /// No Scene expectation, shape loan, actor or demand is transferred.
    pub fn refresh_recipe(
        &mut self,
        cache: &Cache<PreparedTile>,
        old: Ticket,
        next: Ticket,
        checked: Option<crate::native_physics::UnchangedCook>,
        staged: Option<(crate::native_physics::CachedCook, TemporaryCpu)>,
    ) {
        // A replacement bypasses ordinary retirement. Release the old
        // attempt bit even when the new page has different collision data.
        if old.tile != next.tile || old == next { return; }
        self.clear_approach(old);
        let Some(src) = cache.resident(next.tile)
            .filter(|r| r.ticket == next)
            .and_then(|r| r.payload.as_ref()?.physics.as_ref().ok()?.as_ref())
        else { return };
        let Some(r) = self.reusable.iter_mut().flatten().find(|r| r.ticket == old)
        else { return };
        if let Some((cooked, loan)) = staged {
            if cache.owns_temporary_cpu(&loan) && cooked.matches(src) {
                **r = Reusable { ticket: next, cooked, loan };
                tracing::debug!(target:"sop_native::residency", ?old, ?next, "collision replacement kept");
            }
        } else if let Some(checked) = checked
            && cache.owns_temporary_cpu(&r.loan)
            && r.cooked.accept_replacement(checked, src)
        {
            r.ticket = next;
            tracing::debug!(target:"sop_native::residency", ?old, ?next, "collision refreshed");
        }
    }

    fn retain_recipe(&mut self, recipe: Reusable) {
        let end = self
            .reusable
            .iter()
            .position(Option::is_none)
            .unwrap_or(SLOTS - 1);
        tracing::debug!(target:"sop_native::residency", ticket=?recipe.ticket, bytes=recipe.loan.bytes(), replaced=?self.reusable[end].as_ref().map(|r| r.ticket), "collision kept");
        self.reusable[..=end].rotate_right(1);
        self.reusable[0] = Some(Box::new(recipe));
    }

    pub(super) fn keep_recipe(&mut self, cache: &Cache<PreparedTile>, done: &Finished,
        idle: Option<&TemporaryCpu>) {
        if !self.r2_requested || done.source.capture_profile() != Profile::NativeFullCityCache49 {
            return;
        }
        let Ok(cooked) = &done.result else { return };
        let Some(bytes) = retained_bytes(cooked) else {
            return;
        };
        // Charge the steady state after publishing, without counting both
        // copies of a hit against the soft target. Only the private pin is
        // refunded, after any credit transferred to the live Scene. The
        // replacement must still fit beside the old one under the hard cap.
        let refund = match &done._pin {
            CookPin::Fresh { _permit: p } | CookPin::Retained { _permit: p }
                if cache.owns_temporary_cpu(p) => p.bytes(),
            _ => 0,
        };
        let shared = match &done._pin {
            CookPin::SharedWorker { _permit } => Some(_permit.as_ref()),
            _ => idle,
        };
        let limit = retention_limit(cache, self.recipe_target, shared);
        let fits = fits_after_return(cache, limit, bytes, refund);
        let returning = !fits && matches!(done._pin, CookPin::Retained { .. })
            && return_paid_hit(cache, self.recipe_target, self.recipe_unpressured, bytes, refund);
        if !fits && !returning {
            tracing::debug!(target:"sop_native::residency", ticket=?done.key.ticket,
                bytes, refund, limit, lane=shared.map_or(0, |p| p.bytes()), cap=cache.cpu_limit(), headroom=cache.cpu_headroom(),
                reason="retention", "collision discarded");
            return;
        }
        let Some(loan) = cache.reserve_temporary_cpu(bytes) else {
            tracing::debug!(target:"sop_native::residency", ticket=?done.key.ticket,
                bytes, refund, limit, cap=cache.cpu_limit(), headroom=cache.cpu_headroom(),
                reason="overlap", "collision discarded");
            return;
        };
        let Some(recipe) = cooked.copy_prepared().and_then(|c| c.into_cached(&done.source)) else {
            return;
        };
        if returning {
            tracing::debug!(target:"sop_native::residency", ticket=?done.key.ticket,
                bytes, refund, limit, "collision hit returned during temporary load");
        }
        self.retain_recipe(Reusable {
            ticket: done.key.ticket,
            cooked: recipe,
            loan,
        });
    }

    // Do not fill the cache with the far side of the streaming ring.
    // One speculative try in the half-tile approach band. If evicted or
    // cancelled, it gets one more try on entering the simulated area.
    // Holding still or leaving and re-entering never repeats a near cook.
    pub(super) fn approach_slot(&self, generation: u64, distance2: f64, tile: f64, closest2: f64) -> Option<(usize, bool)> {
        if closest2 > (LIFE_RADIUS + tile * 0.5).powi(2) {
            return None;
        }
        let near = distance2 <= LIFE_RADIUS * LIFE_RADIUS;
        if let Some(i) = self.warm_attempts.iter().position(|g| *g == generation) {
            return (near && self.warm_near & (1 << i) == 0).then_some((i, true));
        }
        Some((self.warm_attempts.iter().position(|g| *g == 0)?, near))
    }

    /// With every cold street delivered, use one idle worker while the
    /// adapter is still building the first picture. There is no live
    /// Scene or active simulation yet. Never wait for this on startup.
    pub fn plan_initial_recipe(
        &mut self, cache: &Cache<PreparedTile>, player: [f64; 2],
        scope: &Arc<MapScope>, target: usize,
    ) -> Option<Work> {
        if self.scene.is_some() || self.epoch != 0 || !self.native_full_city_cache49_selected()
            || self.pending.is_some() || self.error.is_some() || cache.counts().pending_jobs != 0
            || !scope.uses_cache(cache) || self.map_scope.as_ref().is_some_and(|s| !Arc::ptr_eq(s, scope))
            || self.reusable.iter().all(Option::is_some) || !fits(cache, target, 0)
        {
            return None;
        }
        self.map_scope.get_or_insert_with(|| scope.clone());
        self.recipe_target = target;
        self.next_recipe(cache, player, None, None)
    }

    pub fn plan_lookahead(
        &mut self, cache: &Cache<PreparedTile>, player: [f64; 2], ahead: Option<[f64; 2]>,
        peer: Option<&sop_world::streaming::Replacement>,
    ) -> Option<Work> {
        if !self.native_full_city_cache49_selected() || !self.ready()
            || self.pending.is_some() || self.error.is_some()
        {
            return None;
        }
        self.next_recipe(cache, player, ahead, peer)
    }

    fn next_recipe(
        &mut self, cache: &Cache<PreparedTile>, player: [f64; 2], ahead: Option<[f64; 2]>,
        peer: Option<&sop_world::streaming::Replacement>,
    ) -> Option<Work> {
        // The replacement already paid its full permit. Stay below the
        // soft goal and keep a complete worker under the hard ceiling.
        // Never cook its old street or make room by evicting data.
        let beside = if let Some(key) = peer {
            if cache.job_limit() < 2 || cache.counts().pending_jobs != 1
                || !cache.replacement_current(key)
            {
                return None;
            }
            Some(key.old())
        } else {
            None
        };
        let scene = self.scene.as_ref();
        let near_credit = scene.is_some() && self.recipe_unpressured
            && cache.counts().pending_jobs == 0;
        let room = |bytes, near| if beside.is_some() || (near && near_credit) {
            fits_live(cache, self.recipe_target, bytes)
        } else {
            fits(cache, self.recipe_target, bytes)
        };
        let near_only = !room(0, false);
        if near_only && !room(0, true) { return None; }
        let full = self.reusable.iter().all(Option::is_some);
        let (_, ticket, tile, source, slot, near) = cache
            .residents()
            .filter_map(|r| {
                if !r.gpu_requested() || beside == Some(r.ticket)
                    || self.required.iter().any(|d| d.tile == r.ticket.tile)
                    || self.reusable.iter().flatten().any(|v| v.ticket == r.ticket)
                {
                    return None;
                }
                let tile = r.payload.as_ref()?;
                let src = tile.physics.as_ref().ok()?.as_ref()?;
                let distance = distance_squared(player, tile.world.bounds);
                if (full || near_only || scene.is_none()) && distance > LIFE_RADIUS * LIFE_RADIUS {
                    return None;
                }
                // A service car can reach the forward edge before the player
                // reaches the half-tile band. Only the actual player position
                // can spend the second, near attempt.
                let closest = ahead.map_or(distance, |p| distance.min(distance_squared(p, tile.world.bounds)));
                let (slot, near) = self.approach_slot(r.ticket.generation, distance, tile.world.index.tile, closest)?;
                (src.capture_profile() == Profile::NativeFullCityCache49
                    && !scene.is_some_and(|s| s.matches_source(r.ticket, src)))
                .then_some((closest, r.ticket, tile, src, slot, near))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.generation.cmp(&b.1.generation)))?;
        if full {
            self.distant_spare(cache, player, tile.world.index.tile)?;
        }
        let CookQuote { source_bytes, conversion_bytes, limits, bytes } = self.cook_worker_quote(tile, source).ok()?;
        if !room(bytes, near) {
            return None;
        }
        let pin = cache.reserve_temporary_cpu(bytes)?;
        // Cold work pins its actual map and source but has no Scene
        // memory to retain. The prepaid Scene remains available for
        // configuration even if the last worker has yet to return.
        let charge = if scene.is_some() { Some(self._charge.clone()?) } else { None };
        let scope = self.map_scope.clone()?;
        let cancel = Arc::new(AtomicBool::new(false));
        self.sequence = self.sequence.checked_add(1)?;
        let key = Key {
            epoch: self.epoch,
            sequence: self.sequence,
            ticket,
        };
        tracing::debug!(target:"sop_native::residency", ?ticket, bytes, ?player, ?beside, near, target_bytes=self.recipe_target,
            hard_reserve_only=beside.is_none() && !fits(cache, self.recipe_target, bytes),
            cold=scene.is_none(), headroom=cache.cpu_headroom(), "collision lookahead");
        self.warm_attempts[slot] = ticket.generation;
        if near {
            self.warm_near |= 1 << slot;
        }
        self.pending = Some(Pending {
            lookahead: Some(player),
            finished: None,
            key,
            cancel: cancel.clone(),
            source_bytes,
            conversion_bytes,
            construction_bytes: limits.reservation_bytes,
            scene_reservation_bytes: charge.as_ref().map_or(0, |p| p.bytes()),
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

    // When the directory fills during a long drive, an old optional page
    // beyond the entire approach band should not prevent preparing a page
    // inside the live population. Never evict to finance speculative work.
    pub(super) fn distant_spare(&self, cache: &Cache<PreparedTile>, player: [f64; 2], side: f64) -> Option<usize> {
        let (required, distance, index) = self.eviction_order(cache, player).next()?;
        (!required && distance > (LIFE_RADIUS + side * 0.5).powi(2)).then_some(index)
    }

    pub(super) fn finish_lookahead(&mut self, cache: &Cache<PreparedTile>, done: Finished, player: [f64; 2]) {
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
        let Some(bytes) = retained_bytes(&cooked) else {
            return;
        };
        if !cache.owns_temporary_cpu(&loan) || loan.shrink_to(bytes).is_err() {
            return;
        }
        if !fits_after_return(cache, retention_limit(cache, self.recipe_target, None), 0, 0) {
            return;
        }
        let Some(cooked) = cooked.into_cached(&done.source) else { return };
        // Choose again after the worker finishes. Another support query can
        // change ownership or consume a retained hit while this job runs.
        if self.reusable.iter().all(Option::is_some) {
            if distance_squared(player, tile.world.bounds) > LIFE_RADIUS * LIFE_RADIUS { return; }
            let Some(i) = self.distant_spare(cache, player, tile.world.index.tile) else { return };
            self.reusable[i..].rotate_left(1);
        }
        self.retain_recipe(Reusable {
            ticket,
            cooked,
            loan,
        });
        self.warmed = self.warmed.saturating_add(1);
    }
}

#[cfg(test)]
#[test]
fn collision_cook_tolerates_only_transient_soft_pressure_from_a_live_load() {
    use sop_world::streaming::Budget;
    const MIB: usize = 1024 * 1024;
    let cap = 8069 * MIB;
    let target = 3392 * MIB;
    let mut cache = Cache::<PreparedTile>::new(Budget {
        tiles: 2, jobs: 2, cpu_bytes: cap, gpu_bytes: 1,
    }).unwrap();
    // Four recipes were dropped with 4598 MiB free, including (60,67)
    // needed 275 ms later. The in-flight world returned its spare first.
    cache.reconcile([Demand {
        tile: TileId(64, 68), priority: 0, cpu_required: false, required: false, gpu_requested: true,
    }]).unwrap();
    let load = cache.reserve_temporary_cpu(cap - 4598 * MIB).unwrap();
    assert!(!transient_load(&cache, target, true));
    assert!(!return_paid_hit(&cache, target, true, 28 * MIB, 28 * MIB));
    let ticket = cache.requests()[0];
    assert!(return_paid_hit(&cache, target, true, 28 * MIB, 28 * MIB));
    assert!(!return_paid_hit(&cache, target, true, 28 * MIB + 1, 28 * MIB));
    assert!(!return_paid_hit(&cache, target, false, 28 * MIB, 28 * MIB));
    assert!(transient_load(&cache, target, true));
    assert!(!fits(&cache, target, 0));
    assert!(!fits_after_return(&cache, retention_limit(&cache, target, None), 1, 0));
    assert!(!transient_load(&cache, target, false));
    assert!(!transient_load(&cache, 0, true));
    assert!(!transient_load(&cache, target - WORKER_BYTES, true));
    // The generated tile at (59,69) charged 325 MiB above High while
    // carrying its full loan. The old 288 MiB threshold retired 13 cooks.
    let extra = cache.reserve_temporary_cpu(246 * MIB).unwrap();
    assert!(transient_load(&cache, target, true));
    assert!(!fits(&cache, target, 0));
    drop(extra);
    let overlap = cache.reserve_temporary_cpu(cache.cpu_headroom() - WORKER_BYTES).unwrap();
    assert!(transient_load(&cache, cap - WORKER_BYTES, true));
    assert!(!return_paid_hit(&cache, cap - WORKER_BYTES, true, 1, 1));
    drop(overlap);
    let other = cache.reserve_temporary_cpu(cache.cpu_headroom() - WORKER_BYTES + 1).unwrap();
    assert!(!transient_load(&cache, cap - WORKER_BYTES, true));
    drop(other);
    assert!(cache.finish(ticket, Err(anyhow::anyhow!("cancelled load"))));
    assert!(!transient_load(&cache, target, true));
    drop(load);
    assert_eq!(cache.cpu_headroom(), cap);
}

#[cfg(test)]
#[test]
fn collision_cook_already_paid_city_build_protects_publication_without_trimming_a_second_worker() {
    use sop_world::streaming::Budget;
    use sop_world::tile_job::physics_budget::RETAINED_BYTES;

    const MIB: usize = 1024 * 1024;
    let cap = 3072 * MIB;
    let generated = sop_world::tile_job::physics_budget::WorkerBudget::Generated.bytes();
    let covered = covered_worker_limit(cap, cap, generated);
    assert_eq!(covered - generated, cap - WORKER_BYTES - RETAINED_BYTES);
    assert!(cap - 268 * MIB <= covered && cap - 268 * MIB > cap - WORKER_BYTES);
    assert_eq!(covered_worker_limit(cap, cap, 0), cap - WORKER_BYTES);
    assert_eq!(covered_worker_limit(cap, 0, generated), 0);
    let mut cache = Cache::<PreparedTile>::new(Budget {
        tiles: 2, jobs: 2, cpu_bytes: cap, gpu_bytes: 1,
    }).unwrap();
    let tile = TileId(64, 63);
    cache.reconcile([Demand {
        tile, priority: 0, cpu_required: false, required: false, gpu_requested: true,
    }]).unwrap();
    let ticket = cache.requests()[0];
    // liveLow18 had ten paid recipes removed with 204 MiB free while
    // this loading ticket occupied one of the two job slots.
    let used = cap - 204 * MIB;
    let load = cache.reserve_temporary_cpu(used).unwrap();
    let room = retention_limit(&cache, cap, None);
    assert_eq!(room, cap - RETAINED_BYTES);
    assert!(fits_after_return(&cache, room, 0, 0));
    assert!(!fits(&cache, cap, 1));
    assert!(!fits_after_return(&cache, retention_limit(&cache, used - 1, None), 0, 0));
    assert_eq!(retention_limit(&cache, 0, None), 0);
    let extra = cache.reserve_temporary_cpu(room - used + 1).unwrap();
    assert!(!fits_after_return(&cache, room, 0, 0));
    drop(extra);
    assert!(cache.finish(ticket, Err(anyhow::anyhow!("cancelled load"))));
    assert_eq!(retention_limit(&cache, cap, None), cap - WORKER_BYTES);
    drop(load);
    assert_eq!(cache.cpu_headroom(), cap);

    // All the existing memory fits the target, but adding a full new
    // worker to the same target would not. Keep the paid copy only.
    let target = cap - WORKER_BYTES - MIB;
    let used = target - 40 * MIB;
    let paid = cache.reserve_temporary_cpu(used).unwrap();
    assert!(fits_after_return(&cache, retention_limit(&cache, target, None), 0, 0));
    assert!(!fits(&cache, target, 1));
    assert!(!fits_after_return(&cache, retention_limit(&cache, used - 1, None), 0, 0));
    assert!(cache.cpu_headroom() >= WORKER_BYTES);
    drop(paid);
    assert_eq!(cache.cpu_headroom(), cap);

    // A hit on (59,63) was discarded with 197 MiB free, then requested
    // again within 0.4 s while an already charged lane held 300 MiB.
    let lane = cache.reserve_temporary_cpu(300 * MIB).unwrap();
    let scene = cache.reserve_temporary_cpu(cap - lane.bytes() - 197 * MIB).unwrap();
    let limit = retention_limit(&cache, cap, Some(&lane));
    assert_eq!(cap - limit + lane.bytes(), WORKER_BYTES + RETAINED_BYTES);
    assert!(fits_after_return(&cache, limit, 19 * MIB, 19 * MIB));
    assert!(!fits_after_return(&cache, retention_limit(&cache, cap, None), 19 * MIB, 19 * MIB));
    assert!(!fits(&cache, cap, 1));
    assert_eq!(retention_limit(&cache, 0, Some(&lane)), 0);
    let other = Cache::<PreparedTile>::new(Budget {
        tiles: 2, jobs: 2, cpu_bytes: cap, gpu_bytes: 1,
    }).unwrap();
    assert_eq!(retention_limit(&other, cap, Some(&lane)), cap - WORKER_BYTES);
    drop((lane, scene));
    assert_eq!(cache.cpu_headroom(), cap);
}
