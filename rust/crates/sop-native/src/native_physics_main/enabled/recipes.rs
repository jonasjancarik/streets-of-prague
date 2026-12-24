//! Retain only uninstalled, immutable collision recipes. Every hit goes
//! through the ordinary source, Scene, shape and contact admission checks.
use super::*;
use crate::streaming::{WorkerRoom, retained_limit};
use sop_core::crowd::population::LIFE_RADIUS;
use sop_world::ground_work::Profile;
#[cfg(test)]
use sop_world::tile_job::physics_budget::WORKER_BYTES;

use sop_world::streaming::NATIVE_CPU_WORLDS;

// One entry per resident CPU source. A recipe still pays the whole
// uninstalled shape invoice. No second count limit decides its lifetime.
pub(super) type Directory = arrayvec::ArrayVec<Box<Reusable>, NATIVE_CPU_WORLDS>;
// The original host category includes three inline records. Charge any
// additional directory bytes inside the existing Scene record limit.
pub(super) const DIRECTORY_GROWTH: usize = (size_of::<Directory>()
    + size_of::<Option<Ticket>>() + 4 * size_of::<u64>())
    .saturating_sub(size_of::<[Option<Reusable>; 3]>());

// Rank the actual closest edge, even for a partial tile. The player's
// position only orders optional work. Required support is always authoritative.
fn distance_squared([x, y]: [f64; 2], [x0, y0, x1, y1]: [f64; 4]) -> f64 {
    let dx = (x0 - x).max(x - x1).max(0.);
    let dy = (y0 - y).max(y - y1).max(0.);
    dx * dx + dy * dy
}

impl State {
    pub(crate) fn eviction_distance(&self, player: [f64; 2], bounds: [f64; 4]) -> f64 {
        self.scene.iter().flat_map(|scene| scene.contact_centres())
            .fold(distance_squared(player, bounds), |d, p| d.min(distance_squared(p, bounds)))
    }

    // A companion loan is all-or-nothing and must spare current demands.
    // Pressure can reclaim every uninstalled recipe, required ones last.
    pub(super) fn reclaim_recipes(&mut self, cache: &Cache<PreparedTile>,
        player: [f64; 2], needed: usize, loan: bool) -> bool {
        if needed == 0 || self.reusable.is_empty() { return needed == 0; }
        let mut order = arrayvec::ArrayVec::<_, NATIVE_CPU_WORLDS>::new();
        for (i, row) in self.reusable.iter().enumerate() {
            if !cache.owns_temporary_cpu(&row.loan) { return false; }
            let id = row.ticket.tile;
            let required = self.required.iter().any(|d| d.tile == id);
            if required && loan { continue; }
            let distance = cache.resident(id).and_then(|r| r.payload.as_ref())
                .map_or(f64::INFINITY, |t| self.eviction_distance(player, t.world.bounds));
            order.push((required, distance, i));
        }
        // Oldest first on ties. Insertion order survives removals.
        order.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0).then_with(|| b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2))
        });
        let mut discard = [false; NATIVE_CPU_WORLDS];
        let mut bytes = 0;
        for (_, _, i) in order {
            discard[i] = true;
            bytes += self.reusable[i].loan.bytes();
            if bytes >= needed { break; }
        }
        if loan && bytes < needed { return false; }
        let mut flags = discard.into_iter();
        self.reusable.retain(|r| {
            let removed = flags.next().unwrap();
            if removed {
                tracing::debug!(target:"sop_native::residency", ticket=?r.ticket, needed, bytes, loan, "collision trim");
            }
            !removed
        });
        bytes >= needed
    }

    pub fn trim_recipes(
        &mut self,
        cache: &Cache<PreparedTile>,
        target: usize,
        player: [f64; 2],
        retention_target: usize,
        allow_lookahead: bool,
    ) {
        self.recipe_target = target;
        if target == 0 && let Some(scene) = self.scene.as_deref_mut() {
            scene.release_cook_copies();
        }
        self.reusable.retain(|r| target != 0 && cache.owns_temporary_cpu(&r.loan)
            && cache.resident(r.ticket.tile).is_some_and(|a| a.ticket == r.ticket));
        let excess = cache.counts().cpu_bytes.saturating_sub(retention_target);
        self.reclaim_recipes(cache, player, excess, false);
        if let Some(p) = self.pending.as_ref().filter(|p| p.lookahead)
            && (!allow_lookahead || target == 0
                || self.required.iter().any(|d|
                    d.tile != p.key.ticket.tile && !self.source_present(cache, d.tile, true)))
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
    pub fn end_rejected_preflight(&mut self, retry: Option<&Cache<PreparedTile>>) -> Result<bool> {
        // This anchor never reached the solver. It cannot be allowed to
        // reject a staged street at the next streaming boundary. The Scene
        // owns any solved receipt independently of this preflight marker.
        let (Some(_), Some(cache)) = (self.before.take(), retry) else { return Ok(false) };
        if !self.r2_requested || !self.support_unready
            || self.pending.as_ref().is_some_and(|p| !p.lookahead) || self.error.is_some()
        {
            return Ok(false);
        }
        for _ in 0..3 {
            let prior = self.reused;
            let work = self.plan_stream_cook(cache, false, &mut None)?;
            ensure!(work.is_none(), "retained support dispatched a worker");
            if self.reused == prior { break; }
            if self.sources_ready(cache) { return Ok(true); }
        }
        Ok(false)
    }

    pub fn has_recipe(&self, ticket: Ticket) -> bool {
        self.reusable.iter().any(|r| r.ticket == ticket)
    }

    /// Keep a private, already paid recipe across one checked publication.
    /// No Scene expectation, shape loan, actor or demand is transferred.
    pub fn refresh_recipe(
        &mut self,
        cache: &Cache<PreparedTile>,
        old: Ticket,
        next: Ticket,
        checked: Option<crate::native_physics::UnchangedCook>,
    ) {
        if old.tile != next.tile || old == next { return; }
        let Some(src) = cache.resident(next.tile)
            .filter(|r| r.ticket == next)
            .and_then(|r| r.payload.as_ref()?.physics.as_ref().ok()?.as_ref())
        else { return };
        let Some(r) = self.reusable.iter_mut().find(|r| r.ticket == old)
        else { return };
        if let Some(checked) = checked
            && cache.owns_temporary_cpu(&r.loan)
            && r.cooked.accept_replacement(checked, src)
        {
            r.ticket = next;
            tracing::debug!(target:"sop_native::residency", ?old, ?next, "collision refreshed");
        }
    }

    pub(super) fn retain_recipe(&mut self, cache: &Cache<PreparedTile>, recipe: Box<Reusable>) -> bool {
        let ticket = recipe.ticket;
        if !cache.resident(ticket.tile).is_some_and(|r| r.ticket == ticket)
            || !cache.owns_temporary_cpu(&recipe.loan) { return false; }
        self.reusable.retain(|r| r.ticket.tile != ticket.tile);
        let bytes = recipe.loan.bytes();
        if self.reusable.try_push(recipe).is_err() { return false; }
        tracing::debug!(target:"sop_native::residency", ?ticket, bytes, entries=self.reusable.len(), "collision kept");
        true
    }

    pub(super) fn approaching(&self, ticket: Ticket, closest2: f64, tile: f64) -> bool {
        self.deferred_recipe != Some(ticket) && closest2 <= (LIFE_RADIUS + tile * 0.5).powi(2)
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
            || WorkerRoom::new(cache, target).background() == 0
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
        // Take one snapshot for selection, admission and reporting. Once
        // reserved, checking the same quote again would count it twice.
        let room = WorkerRoom::new(cache, self.recipe_target);
        // Nearby traffic and lamps can need a street before the player
        // enters it. One working-set test and one protected worker apply
        // throughout the approach. Startup still reserves its first build.
        let limit = if scene.is_some() { room.live() } else { room.background() };
        if limit == 0 { return None; }
        let (_, ticket, tile, source, near) = cache
            .residents()
            .filter_map(|r| {
                // A paid Source within reach can be useful on either side
                // of a camera change. Its CPU identity and proximity decide.
                if beside == Some(r.ticket)
                    || self.required.iter().any(|d| d.tile == r.ticket.tile)
                    || self.reusable.iter().any(|v| v.ticket == r.ticket)
                {
                    return None;
                }
                let tile = r.payload.as_ref()?;
                let src = tile.physics.as_ref().ok()?.as_ref()?;
                let distance = distance_squared(player, tile.world.bounds);
                if scene.is_none() && distance > LIFE_RADIUS * LIFE_RADIUS {
                    return None;
                }
                // A service car can reach the forward edge first.
                let closest = ahead.map_or(distance, |p| distance.min(distance_squared(p, tile.world.bounds)));
                (self.approaching(r.ticket, closest, tile.world.index.tile)
                    && src.capture_profile() == Profile::NativeFullCityCache49
                    && !scene.is_some_and(|s| s.matches_source(r.ticket, src)))
                .then_some((closest, r.ticket, tile, src, distance <= LIFE_RADIUS * LIFE_RADIUS))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.generation.cmp(&b.1.generation)))?;
        let quote = self.cook_worker_quote(tile, source).ok()?;
        let bytes = quote.bytes;
        if bytes > limit { return None; }
        let pin = cache.reserve_temporary_cpu(bytes)?;
        let cold = scene.is_none();
        let key = self.cook_key(ticket).ok()?;
        let work = self.start_cook(key, source, quote, pin, true).ok()?;
        tracing::debug!(target:"sop_native::residency", ?ticket, bytes, ?player, ?beside, near, target_bytes=self.recipe_target,
            hard_reserve_only=beside.is_none() && bytes > room.background(),
            cold, headroom=cache.cpu_headroom(), "collision lookahead");
        Some(work)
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
        let mut loan = done.pin;
        let Some(bytes) = cooked.recipe_bytes() else {
            return;
        };
        if !cache.owns_temporary_cpu(&loan) || loan.shrink_to(bytes).is_err() {
            return;
        }
        if cache.counts().cpu_bytes > retained_limit(cache, self.recipe_target, None, 0) {
            return;
        }
        let Some(cooked) = cooked.into_cached(&done.source) else { return };
        if self.retain_recipe(cache, Box::new(Reusable { ticket, cooked, loan })) {
            self.warmed = self.warmed.saturating_add(1);
        }
    }
}

#[cfg(test)]
#[test]
fn one_paid_worker_uses_the_reserve_once_and_never_admits_another_job() {
    use sop_world::streaming::Budget;
    const MIB: usize = 1024 * 1024;
    let cap = 8069 * MIB;
    let target = 3392 * MIB;
    let cache = Cache::<PreparedTile>::new(Budget {
        tiles: 2, jobs: 2, cpu_bytes: cap, gpu_bytes: 1,
    }).unwrap();
    let load = cache.reserve_temporary_cpu(target).unwrap();
    let lane = cache.reserve_temporary_cpu(368 * MIB).unwrap();
    let used = cache.counts().cpu_bytes;
    assert_eq!(retained_limit(&cache, target, None, 0), target);
    assert_eq!(retained_limit(&cache, target, None, lane.bytes()), used);
    assert_eq!(retained_limit(&cache, target, Some(&lane), lane.bytes()), used);
    assert_eq!(retained_limit(&cache, 0, Some(&lane), lane.bytes()), 0);
    assert_eq!(WorkerRoom::new(&cache, target).live(), 0);
    assert_eq!(WorkerRoom::new(&cache, target).background(), 0);
    let extra = cache.reserve_temporary_cpu(1).unwrap();
    assert!(cache.counts().cpu_bytes > retained_limit(&cache, target, None, lane.bytes()));
    drop((extra, load, lane));
    assert_eq!(cache.cpu_headroom(), cap);
}

#[cfg(test)]
#[test]
fn collision_cook_already_paid_city_build_protects_publication_without_trimming_a_second_worker() {
    use sop_world::streaming::Budget;

    const MIB: usize = 1024 * 1024;
    let cap = 3072 * MIB;
    let generated = sop_world::tile_job::physics_budget::WorkerBudget::Generated.bytes();
    let covered = crate::streaming::projected_worker_limit(cap, cap, generated);
    assert_eq!(covered - generated, cap - WORKER_BYTES);
    assert!(cap - 268 * MIB <= covered && cap - 268 * MIB > cap - WORKER_BYTES);
    assert_eq!(crate::streaming::projected_worker_limit(cap, cap, 0), cap - WORKER_BYTES);
    assert_eq!(crate::streaming::projected_worker_limit(cap, 0, generated), 0);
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
    // A ticket doesn't prove which worker is paid. Use the actual
    // generated charge. The unspent part of a maximum worker stays free.
    assert_eq!(retained_limit(&cache, cap, None, 0), cap - WORKER_BYTES);
    let room = retained_limit(&cache, cap, None, generated);
    assert_eq!(room, cap - WORKER_BYTES + generated);
    assert!(cache.counts().cpu_bytes <= room);
    assert_eq!(WorkerRoom::new(&cache, cap).background(), 0);
    assert!(cache.counts().cpu_bytes > retained_limit(&cache, used - 1, None, 0));
    assert_eq!(retained_limit(&cache, 0, None, 0), 0);
    let extra = cache.reserve_temporary_cpu(room - used + 1).unwrap();
    assert!(cache.counts().cpu_bytes > room);
    drop(extra);
    assert!(cache.finish(ticket, Err(anyhow::anyhow!("cancelled load"))));
    assert_eq!(retained_limit(&cache, cap, None, 0), cap - WORKER_BYTES);
    drop(load);
    assert_eq!(cache.cpu_headroom(), cap);

    // All the existing memory fits the target, but adding a full new
    // worker to the same target would not. Keep the paid copy only.
    let target = cap - WORKER_BYTES - MIB;
    let used = target - 40 * MIB;
    let paid = cache.reserve_temporary_cpu(used).unwrap();
    assert!(cache.counts().cpu_bytes <= retained_limit(&cache, target, None, 0));
    assert_eq!(WorkerRoom::new(&cache, target).background(), 0);
    assert!(cache.counts().cpu_bytes > retained_limit(&cache, used - 1, None, 0));
    assert!(cache.cpu_headroom() >= WORKER_BYTES);
    drop(paid);
    assert_eq!(cache.cpu_headroom(), cap);

    // On the bridge an idle 368 MiB permit forced eviction even with
    // several GiB free. It is already on this ledger. Keeping a paid hit
    // must not grant a second job or count its temporary bytes twice.
    let large = Cache::<PreparedTile>::new(Budget {
        tiles: 2, jobs: 2, cpu_bytes: 8069 * MIB, gpu_bytes: 1,
    }).unwrap();
    let soft = 3392 * MIB;
    let lane = large.reserve_temporary_cpu(368 * MIB).unwrap();
    let paid = large.reserve_temporary_cpu(soft).unwrap();
    let covered = retained_limit(&large, soft, Some(&lane), 0);
    assert!(large.counts().cpu_bytes <= covered);
    assert!(large.counts().cpu_bytes + 1 > covered);
    assert!(large.counts().cpu_bytes > retained_limit(&large, soft, None, 0));
    assert_eq!(WorkerRoom::new(&large, soft).background(), 0);
    drop((lane, paid));
    assert_eq!(large.cpu_headroom(), large.cpu_limit());

    // A hit on (59,63) was discarded with 197 MiB free, then requested
    // again within 0.4 s while an already charged lane held 300 MiB.
    let lane = cache.reserve_temporary_cpu(300 * MIB).unwrap();
    let scene = cache.reserve_temporary_cpu(cap - lane.bytes() - 197 * MIB).unwrap();
    let limit = retained_limit(&cache, cap, Some(&lane), 0);
    assert_eq!(cap - limit + lane.bytes(), WORKER_BYTES);
    assert!(cache.counts().cpu_bytes <= limit);
    assert!(cache.counts().cpu_bytes > retained_limit(&cache, cap, None, 0));
    assert_eq!(WorkerRoom::new(&cache, cap).background(), 0);
    assert_eq!(retained_limit(&cache, 0, Some(&lane), 0), 0);
    let other = Cache::<PreparedTile>::new(Budget {
        tiles: 2, jobs: 2, cpu_bytes: cap, gpu_bytes: 1,
    }).unwrap();
    assert_eq!(retained_limit(&other, cap, Some(&lane), 0), cap - WORKER_BYTES);
    drop((lane, scene));
    assert_eq!(cache.cpu_headroom(), cap);
}
