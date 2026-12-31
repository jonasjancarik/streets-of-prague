//! Full-city accounting ceilings. The fixed renderer carve, worker, shape,
//! render and job limits remain independent of CPU-only support metadata.
mod memory;
#[derive(Clone, Copy)]
pub(super) enum Profile {
    Historical,
    FullCity(memory::Plan),
}
impl Profile {
    pub(super) fn detect(r2: bool, adapter: Option<&wgpu::Adapter>) -> Self {
        if r2 {
            Self::FullCity(memory::Plan::detect(adapter))
        } else {
            Self::Historical
        }
    }
    pub(super) fn evidence(self) -> serde_json::Value {
        match self {
            Self::Historical => serde_json::Value::Null,
            Self::FullCity(p) => serde_json::json!(p),
        }
    }
    pub(super) const fn cpu(self) -> usize {
        match self {
            Self::Historical => 768 * 1024 * 1024,
            Self::FullCity(p) => p.cpu,
        }
    }
    pub(super) const fn bytes(self) -> usize {
        match self {
            Self::Historical => 1024 * 1024 * 1024,
            Self::FullCity(p) => p.gpu,
        }
    }
    pub(super) const fn tag(self) -> &'static str {
        match self {
            Self::Historical => "native_1024mib",
            Self::FullCity(_) => "native_full_city_adaptive_v1",
        }
    }
}
use sop_app::persistence::graphics::{Choice, Effective, Tier};
use sop_world::streaming::{Cache, Counts};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub(super) struct Demand {
    choice: Choice,
    tier: Tier,
    view: f64,
    half: bool,
    detail: u8,
    shadows: [u32; 2],
    population: [f64; 2],
    limit_gib: u8,
}
impl Demand {
    pub(super) fn accepted(choice: Choice, s: &Effective, half: bool, chip: u8) -> Self {
        let detail = [
            s.clutter,
            s.roofs,
            s.close_relief,
            s.street_detail,
            s.canopy,
            s.probe,
            s.ground_fine <= 2.,
        ]
        .into_iter()
        .filter(|v| *v)
        .count() as u8;
        Self {
            choice,
            tier: s.tier,
            view: s.view,
            half,
            detail,
            shadows: [s.shadow_size, s.lamp_map],
            population: [s.crowd, s.traffic],
            limit_gib: if choice == Choice::Custom {
                [0, 2, 3, 4, 6].get(chip as usize).copied().unwrap_or(0)
            } else {
                0
            },
        }
    }
    // The accepted view and detail already determine which streets the
    // renderer asks for. Only an explicit user choice limits their reuse.
    fn targets(self, plan: memory::Plan) -> [usize; 2] {
        let cap = match self.limit_gib {
            0 => usize::MAX,
            gib => usize::from(gib).saturating_mul(1 << 30),
        };
        [plan.cpu.min(cap), plan.graphics_target().min(cap)]
    }
}

// Keep normal work from restarting the instant a few bytes retire.
const RECOVERY_BYTES: usize = 128 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub(super) struct Pressure {
    cpu: bool,
    gpu: bool,
}

impl Pressure {
    fn any(self) -> bool { self.cpu || self.gpu }

    fn active(was: bool, held: usize, target: usize) -> bool {
        held.saturating_add(if was { RECOVERY_BYTES } else { 0 }) >= target
    }
}

// Reservations and actual allocations differ. Keep the whole reservation
// for admission, but never add unused loans back to the OS free counters.
#[derive(Clone, Copy, Default)]
pub(super) struct Reservations {
    pub idle_cpu: usize,
    pub unused_gpu: usize,
    pub paid_worker: usize,
    pub requested_gpu: usize,
}
impl Reservations {
    pub(super) fn backed(self, held: [usize; 2]) -> [usize; 2] {
        [held[0].saturating_sub(self.idle_cpu), held[1].saturating_sub(self.unused_gpu)]
    }
}

#[derive(Default, serde::Serialize)]
pub(super) struct Governor {
    #[serde(skip)]
    reservations: Reservations,
    demand: Option<Demand>,
    targets: [usize; 2],
    #[serde(rename = "pressure_by_resource")]
    pressure: Pressure,
    resize_wait: Pressure,
    refresh_requested: bool,
    pending: Option<memory::Plan>,
    #[serde(skip)]
    sampled: Option<Instant>,
    #[serde(skip)]
    measured: Option<Instant>,
    #[serde(skip)]
    pub(super) cold_adapter: Option<wgpu::Adapter>,
}
impl Governor {
    pub(super) fn charged(c: Counts, carve: usize) -> [usize; 2] {
        [
            c.cpu_bytes,
            c.gpu_bytes
                .saturating_add(c.external_gpu_bytes)
                .saturating_add(carve),
        ]
    }
    pub(super) fn evidence(&self) -> serde_json::Value {
        let mut value = serde_json::json!(self);
        // Keep the aggregate for older diagnostics. Scheduling uses the
        // specific resource(s) each operation needs.
        value["pressure"] = self.pressure().into();
        value
    }

    pub(super) fn pressures(&self) -> Pressure { self.pressure }
    pub(super) fn pressure(&self) -> bool { self.pressure.any() }
    pub(super) fn cpu_pressure(&self) -> bool { self.pressure.cpu }
    pub(super) fn gpu_pressure(&self) -> bool { self.pressure.gpu }

    // Startup donors, collision lookahead and companions are CPU-only.
    pub(super) fn auto_expansion(&self) -> bool {
        self.demand.is_some_and(|d| d.choice == Choice::Auto && d.tier == Tier::High)
            && !self.cpu_pressure()
    }
    // A funded street may finish its input during a soft overage. Only
    // a CPU resize waiting on live owners suspends that path.
    pub(super) fn accepted_view(&self) -> Option<f64> {
        self.demand.filter(|_| !self.resize_wait.cpu).map(|d| d.view)
            .filter(|radius| radius.is_finite() && *radius > 0.)
    }
    pub(super) fn collision_lookahead(&self) -> Option<f64> {
        self.accepted_view().filter(|_| !self.cpu_pressure())
    }
    #[cfg(feature = "rapier-physics")]
    pub(super) fn collision_cpu_target(&self) -> usize {
        // A pending change stops new background work in collision_lookahead.
        // Existing collision data uses the smaller target during the change.
        self.demand.map_or(0, |_| self.targets[0])
    }
    pub(super) fn background_cpu_target(&self) -> usize {
        if self.cpu_pressure() { 0 } else { self.targets[0] }
    }
    pub(super) fn below_cpu_target(&self, counts: Counts) -> bool {
        counts.cpu_bytes < self.targets[0]
    }

    // Retire against the smaller envelope while a resize is pending. A
    // producer can return scratch, but the limit cannot actually change
    // until the final charges fit with a full worker in reserve.
    pub(super) fn retained_cpu_limit<T>(
        &self, cache: &Cache<T>, loan: Option<&sop_world::streaming::TemporaryCpu>,
        building: usize, settling: bool,
    ) -> usize {
        let target = if let Some(next) = self.pending.filter(|next| next.cpu < cache.cpu_limit()) {
            self.targets[0].min(next.cpu.saturating_sub(sop_world::tile_job::physics_budget::WORKER_BYTES))
        } else if (self.cpu_pressure() && !settling) || cache.residents().any(|r| r.cpu_rejection.is_some()) {
            self.targets[0]
        } else {
            cache.cpu_limit()
        };
        super::worker_pool::retained_limit(cache, target, loan, building)
    }
    pub(super) fn needs_cpu_room<T>(&self, cache: &Cache<T>, limit: usize) -> bool {
        (self.cpu_pressure() || self.demand.is_some())
            && (cache.counts().cpu_bytes > limit || cache.residents().any(|r| r.cpu_rejection.is_some()))
    }

    // New optional pages must fit alongside the live set. Paid uploads
    // and required pages use their ordinary owner/claim checks instead.
    pub(super) fn optional_image_fits(&self, held: usize, bytes: usize) -> bool {
        self.demand.is_none() || (!self.gpu_pressure()
            && held.checked_add(bytes).is_some_and(|n| n < self.targets[1]))
    }

    // The device ledger already checks every fine upload. Only a smaller
    // target needs an extra headroom calculation. Leave the primary page
    // budget intact when an optional bank cannot use its turn.
    pub(super) fn projection_bytes(
        &self, frame: usize, hard: usize, held: impl FnOnce() -> usize,
    ) -> usize {
        if self.gpu_pressure() { return 0; }
        if self.demand.is_none() || self.targets[1] >= hard { return frame; }
        frame.min(self.targets[1].saturating_sub(held()).saturating_sub(1))
    }

    // Use the recovery margin for speculative pictures only. An image
    // the player has already seen yields only to a real shortfall.
    pub(super) fn above_gpu_target(&self, held: impl FnOnce() -> usize) -> bool {
        self.gpu_pressure() && held() > self.targets[1]
    }

    pub(super) fn needs_image_room(&self, held: impl FnOnce() -> usize) -> bool {
        self.gpu_pressure() && Pressure::active(true, held(), self.targets[1])
    }

    // The first worker is already charged, including when it borrowed the
    // idle permit. A second simultaneous decode must not itself trigger the
    // pressure pass that retires its own projection receivers.
    pub(super) fn companion_fits(&self, counts: Counts, extra: usize) -> bool {
        !self.cpu_pressure() && counts.cpu_bytes.saturating_add(extra) < self.targets[0]
    }
    /// A device admitted at ColdAdapter can have workers, images and
    /// active CPU owners before Ready. Re-sample it like a live device:
    /// preserve live owners while applying each independent change.
    pub(super) fn publish_cold<T>(
        &mut self,
        profile: &mut Profile,
        cache: &mut Cache<T>,
        next: Profile,
        reservations: Reservations,
        now: Instant,
    ) -> bool {
        let (Some(demand), Profile::FullCity(plan)) = (self.demand, next) else {
            return false;
        };
        self.pending = Some(plan);
        self.reservations = reservations;
        self.sampled = Some(now);
        self.measured = None;
        self.refresh_requested = false;
        self.update_with(profile, cache, demand, now, |_| plan);
        true
    }

    pub(super) fn update<T>(
        &mut self,
        profile: &mut Profile,
        cache: &mut Cache<T>,
        adapter: &wgpu::Adapter,
        reservations: Reservations,
        demand: Demand,
        now: Instant,
    ) {
        self.reservations = reservations;
        self.update_with(profile, cache, demand, now, |held| {
            memory::Plan::sample(Some(adapter), held, reservations.requested_gpu)
        });
    }

    fn update_with<T>(
        &mut self,
        profile: &mut Profile,
        cache: &mut Cache<T>,
        demand: Demand,
        now: Instant,
        sample: impl FnOnce([u64; 2]) -> memory::Plan,
    ) {
        let Profile::FullCity(plan) = profile else {
            return;
        };
        // Settings take effect immediately. Coalesce repeated edits before
        // querying DXGI or the kernel again, even if Auto changes every frame.
        let changed = self.demand.is_some_and(|old| old != demand);
        self.refresh_requested |= changed;
        let interval = if self.refresh_requested || self.pressure() {
            Duration::from_secs(1)
        } else {
            Duration::from_secs(5)
        };
        let due = self.sampled.is_some_and(|then| now.saturating_duration_since(then) >= interval);
        // A queue callback or worker can change the ledger between OS
        // samples. Check local charges independently, including retirement
        // while a smaller pair of ceilings is pending.
        let early = self.demand == Some(demand) && self.measured.is_some_and(|then| {
            now.saturating_duration_since(then) < Duration::from_millis(250)
        });
        if !due && early { return; }
        let limits = (cache.cpu_limit(), cache.gpu_capacity());
        let carve = plan
            .gpu
            .checked_sub(cache.gpu_capacity())
            .expect("fixed renderer carve");
        let held = Self::charged(cache.counts(), carve);
        if due {
            self.pending = Some(sample(self.reservations.backed(held).map(|n| n as u64)));
            self.refresh_requested = false;
        }
        // Preserve the next required worker and real queue owners. On a
        // discrete device a delayed shrink must not freeze the other pool.
        // On UMA keep both active limits together until the transfer fits.
        if let Some(next) = self.pending {
            self.resize_wait = Pressure {
                cpu: next.cpu == 0 || (next.cpu < limits.0
                    && held[0] > super::worker_pool::project(next.cpu, next.cpu, 0)),
                gpu: next.gpu <= carve || held[1] > next.gpu,
            };
            let ready = if !self.resize_wait.any() {
                Some(next)
            } else if plan.shared || next.shared {
                None
            } else {
                match (self.resize_wait.cpu, self.resize_wait.gpu) {
                    (true, false) => Some(plan.with_discrete_gpu(next)),
                    (false, true) => Some(next.with_discrete_gpu(*plan)),
                    _ => None,
                }
            };
            if let Some(active) = ready {
                // All acquisitions require the cache. Other threads can
                // only release existing charges between the two readings.
                cache.set_memory_limits(active.cpu, active.gpu - carve)
                    .expect("checked live owners before publishing memory limits");
                *plan = active;
                if !self.resize_wait.any() {
                    self.pending = None;
                }
            }
        }
        if due || self.sampled.is_none() {
            self.sampled = Some(now);
        }
        self.demand = Some(demand);
        let next = demand.targets(self.pending.unwrap_or(*plan));
        self.targets = [next[0].min(plan.cpu), next[1].min(plan.graphics_target())];
        self.measured = Some(now);
        // Detect a real refusal or a missing worker slot even if an
        // all-or-nothing allocation never pushes the counter to its limit.
        let worker_limit = super::worker_pool::project(plan.cpu, plan.cpu, self.reservations.paid_worker);
        self.pressure = Pressure {
            cpu: self.resize_wait.cpu || held[0] > worker_limit
                || Pressure::active(self.pressure.cpu, held[0], self.targets[0])
                || cache.residents().any(|r| r.cpu_rejection.is_some()),
            gpu: self.resize_wait.gpu || self.reservations.requested_gpu > self.reservations.unused_gpu
                || Pressure::active(self.pressure.gpu, held[1], self.targets[1]),
        };
    }
}

impl Profile {
    /// Map and actor setup can take seconds before GPU creation even
    /// starts. Sample the shared pool again at that boundary. Only CPU
    /// owners are live. Never credit uncreated images against RAM.
    pub(super) fn before_renderer<T>(&mut self, cache: &mut Cache<T>, reservations: Reservations) {
        self.before_renderer_with(cache, reservations, |held| memory::Plan::sample(None, held, 0));
    }

    fn before_renderer_with<T>(
        &mut self,
        cache: &mut Cache<T>,
        reservations: Reservations,
        sample: impl FnOnce([u64; 2]) -> memory::Plan,
    ) {
        let Self::FullCity(old) = self else { return };
        let paid = reservations.backed([cache.counts().cpu_bytes, 0]);
        let next = sample(paid.map(|n| n as u64));
        let Some(carve) = old.gpu.checked_sub(cache.gpu_capacity()) else { return };
        if next.cpu >= old.cpu && next.gpu >= old.gpu
            && cache.set_memory_limits(next.cpu, next.gpu - carve).is_ok()
        {
            *old = next;
        }
    }

    pub(super) fn rebind(adapter: &wgpu::Adapter, held: [usize; 2], reservations: Reservations) -> Self {
        Self::FullCity(memory::Plan::sample(
            Some(adapter), reservations.backed(held).map(|n| n as u64), reservations.requested_gpu,
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Cache};
    #[test]
    fn auto_expansion_only_uses_accepted_high_before_pressure() {
        let mut g = Governor::default();
        for (choice, tier, eligible) in [
            (Choice::High, Tier::High, false),
            (Choice::Auto, Tier::Ultra, false),
            (Choice::Auto, Tier::High, true),
        ] {
            g.demand = Some(Demand::accepted(choice, &tier.settings(), false, 0));
            assert_eq!(g.auto_expansion(), eligible);
        }
        g.pressure.gpu = true;
        assert!(g.auto_expansion());
        g.pressure.cpu = true;
        assert!(!g.auto_expansion());
        g.pending = Some(memory::Plan::fallback());
        assert!(!g.auto_expansion());
    }

    #[test]
    fn presets_control_interest_and_only_explicit_settings_cap_memory() {
        let mib = 1usize << 20;
        let mut plan = memory::Plan::fallback();
        plan.cpu = 6000 * mib;
        plan.gpu = 5000 * mib;
        let settings = Tier::High.settings();
        let high = Demand::accepted(Choice::High, &settings, false, 0);
        let lean = Demand { view: 50., detail: 0, half: true, shadows: [512; 2], ..high };
        let custom = Demand::accepted(Choice::Custom, &settings, false, 2);
        let [cpu, gpu] = high.targets(plan);
        assert_eq!(cpu, plan.cpu);
        assert_eq!(lean.targets(plan)[0], cpu);
        assert_eq!(lean.targets(plan)[1], gpu);
        assert_eq!(gpu, plan.gpu);
        assert_eq!(super::super::worker_pool::project(plan.cpu, cpu, 0)
            + sop_world::tile_job::physics_budget::WORKER_BYTES, plan.cpu);
        for (chip, gib) in [(1, 2), (2, 3), (3, 4), (4, 6)] {
            let demand = Demand::accepted(Choice::Custom, &settings, false, chip);
            let limit = gib * 1024 * mib;
            assert_eq!(demand.targets(plan), [plan.cpu.min(limit), gpu.min(limit)]);
        }
        assert_eq!(custom.targets(plan)[0], 3072 * mib);
        plan.cpu = 2900 * mib;
        assert_eq!(high.targets(plan), [plan.cpu, gpu]);
        assert_eq!(custom.targets(plan)[0], plan.cpu);
    }

    #[test]
    fn a_known_city_build_can_finish_without_funding_its_own_cancellation() {
        use sop_world::streaming::{Demand as TileDemand, TileId};
        let mib = 1usize << 20;
        let mut plan = memory::Plan::fallback();
        plan.cpu = 6000 * mib;
        plan.gpu = 5000 * mib;
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu, gpu_bytes: plan.gpu, ..Default::default()
        }).unwrap();
        // Exercise a soft overage under the explicit 4 GiB user target
        // while the actual 6,000 MiB cache can still lend the worker.
        let d = Demand::accepted(Choice::Custom, &Tier::High.settings(), false, 3);
        let mut g = Governor::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let no_probe = |_| panic!("unexpected hardware sample");
        g.update_with(&mut profile, &mut cache, d, start, no_probe);
        let tile = TileId(59, 69);
        cache.reconcile([TileDemand { tile, priority: 1, cpu_required: true,
            required: false, gpu_requested: false }]).unwrap();
        let ticket = cache.requests()[0];
        let base = cache.reserve_temporary_cpu(g.targets[0] - 100 * mib).unwrap();
        let scratch = cache.reserve_temporary_cpu(349 * mib).unwrap();
        for ms in [250, 500, 750, 1000] {
            g.update_with(&mut profile, &mut cache, d, at(ms), |_| plan);
            assert!(g.pressure());
            assert!(!g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, scratch.bytes(), false)));
            assert!(g.collision_lookahead().is_none() && g.accepted_view().is_some());
            assert!(!g.companion_fits(cache.counts(), 1));
        }
        // Once the worker has joined any remaining excess is real.
        g.update_with(&mut profile, &mut cache, d, at(1250), no_probe);
        assert!(g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, 0, false)));
        drop((base, scratch));
        assert!(cache.finish(ticket, Ok(((), 1))));
    }

    #[test]
    fn temporary_work_does_not_remove_paid_support_or_grant_another_job() {
        use sop_world::tile_job::physics_budget::WORKER_BYTES;
        let mib = 1 << 20;
        let cache = Cache::<()>::new(Budget { cpu_bytes: 5908*mib, gpu_bytes: 128, ..Default::default() }).unwrap();
        let mut g = Governor { pressure: Pressure { cpu: true, gpu: false }, targets: [3776*mib, 128], ..Default::default() };
        // One paid replacement overlaps initial and typed parking inputs.
        let standing = cache.reserve_temporary_cpu(3628*mib).unwrap();
        let replacement = cache.reserve_temporary_cpu(368*mib).unwrap();
        let parking = cache.reserve_temporary_cpu(73*mib).unwrap();
        let extra = cache.reserve_temporary_cpu(102*mib).unwrap();
        let limit = g.retained_cpu_limit(&cache, None, replacement.bytes(), true);
        assert!(!g.needs_cpu_room(&cache, limit));
        assert!(!g.needs_image_room(|| 128));
        assert!(!g.companion_fits(cache.counts(), 1));
        assert!(g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, replacement.bytes(), false)));
        drop((parking, extra));
        assert!(!g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, replacement.bytes(), false)));
        drop(replacement);
        let parking = cache.reserve_temporary_cpu(WORKER_BYTES).unwrap();
        let limit = g.retained_cpu_limit(&cache, None, 0, true);
        assert_eq!(limit, cache.cpu_limit() - WORKER_BYTES);
        let other = cache.reserve_temporary_cpu(cache.cpu_headroom() - WORKER_BYTES + 1).unwrap();
        assert!(g.needs_cpu_room(&cache, limit));
        g.pending = Some(memory::Plan::fallback());
        let smaller = g.retained_cpu_limit(&cache, None, 0, true);
        assert_eq!(smaller, memory::Plan::fallback().cpu - WORKER_BYTES);
        assert!(g.needs_cpu_room(&cache, smaller));
        drop((standing, parking, other));
        assert_eq!(cache.cpu_headroom(), cache.cpu_limit());
    }

    #[test]
    fn one_worker_cannot_force_both_recipe_and_world_eviction_for_its_scratch() {
        use sop_world::tile_job::physics_budget::WORKER_BYTES;
        let target = 3 * WORKER_BYTES;
        let budget = Budget { cpu_bytes: 6 * WORKER_BYTES, gpu_bytes: 128, ..Default::default() };
        let cache = Cache::<()>::new(budget).unwrap();
        let other = Cache::<()>::new(budget).unwrap();
        let g = Governor { pressure: Pressure { cpu: true, gpu: false }, targets: [target, 128], ..Default::default() };
        let _city = cache.reserve_temporary_cpu(target - 1).unwrap();
        let worker = cache.reserve_temporary_cpu(WORKER_BYTES).unwrap();
        let foreign = other.reserve_temporary_cpu(WORKER_BYTES).unwrap();
        assert!(g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, 0, false)));
        assert!(g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, Some(&foreign), 0, false)));
        assert!(!g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, Some(&worker), 0, false)));
        assert!(!g.needs_image_room(|| 128));
        assert!(!g.companion_fits(cache.counts(), 1));
        let _over = cache.reserve_temporary_cpu(2).unwrap();
        assert!(g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, Some(&worker), 0, false)));
    }

    #[test]
    fn worker_projection_depends_on_its_live_charge_instead_of_sampling_intervals() {
        use sop_world::streaming::{Demand as TileDemand, TileId};
        let mib = 1usize << 20;
        let mut plan = memory::Plan::fallback();
        plan.cpu = 6000 * mib;
        plan.gpu = 5000 * mib;
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu, gpu_bytes: plan.gpu, ..Default::default()
        }).unwrap();
        // Exercise a soft overage under the explicit 4 GiB user target
        // while the actual 6,000 MiB cache can still lend the worker.
        let d = Demand::accepted(Choice::Custom, &Tier::High.settings(), false, 3);
        let mut g = Governor::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let no_probe = |_| panic!("unexpected hardware sample");
        g.update_with(&mut profile, &mut cache, d, start, no_probe);
        let tile = TileId(59, 69);
        cache.reconcile([TileDemand { tile, priority: 1, cpu_required: true,
            required: false, gpu_requested: false }]).unwrap();
        let ticket = cache.requests()[0];
        let base = cache.reserve_temporary_cpu(g.targets[0] - 100 * mib).unwrap();
        let scratch = std::sync::Arc::new(cache.reserve_temporary_cpu(349 * mib).unwrap());
        let build = super::super::worker_pool::Building::new(&cache, &scratch);
        let full = cache.counts().cpu_bytes;
        g.update_with(&mut profile, &mut cache, d, at(250), no_probe);
        assert!(g.pressure());
        assert!(g.collision_lookahead().is_none() && !g.companion_fits(cache.counts(), 1));
        assert_eq!(cache.counts().cpu_bytes, full);
        assert!(!g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, build.bytes(), false)));
        // Joining takes the loan exclusively. Without a real worker the
        // same exact excess must be visible even before another OS sample.
        let mut joined = std::sync::Arc::try_unwrap(scratch).ok().unwrap();
        assert_eq!(build.bytes(), 0);
        assert!(g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, build.bytes(), false)));
        joined.shrink_to(96 * mib).unwrap();
        assert!(!g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, build.bytes(), false)));
        drop(joined);
        g.update_with(&mut profile, &mut cache, d, at(500), no_probe);
        assert!(!g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, build.bytes(), false)));
        let again = cache.reserve_temporary_cpu(349 * mib).unwrap();
        g.update_with(&mut profile, &mut cache, d, at(750), no_probe);
        assert!(g.pressure());
        g.update_with(&mut profile, &mut cache, d, at(1000), |_| plan);
        assert!(g.pressure());
        assert!(g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, 0, false)));
        drop(again);
        // The soft shortage can be repaid during the same frame.
        // Keep the 128 MiB hysteresis for new work only.
        assert!(!g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, 0, false)));
        g.update_with(&mut profile, &mut cache, d, at(1250), no_probe);
        assert!(g.pressure() && !g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, 0, false)));
        drop(base);
        g.update_with(&mut profile, &mut cache, d, at(1500), no_probe);
        assert!(!g.pressure());

        // On the eastbound drive, a new OS probe followed the first
        // pressure measurement after just 11 ms. It may not pay the
        // same 41 MiB excess with a four-recipe trim AND 17 worlds.
        let small = cache.reserve_temporary_cpu(g.targets[0] - 159 * mib).unwrap();
        let work = cache.reserve_temporary_cpu(200 * mib).unwrap();
        g.update_with(&mut profile, &mut cache, d, at(2300), no_probe);
        assert!(g.pressure());
        let mut probed = false;
        g.update_with(&mut profile, &mut cache, d, at(2311), |_| { probed = true; plan });
        assert!(probed && g.pressure());
        assert!(!g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, work.bytes(), false)));
        g.update_with(&mut profile, &mut cache, d, at(2549), no_probe);
        assert!(g.pressure());
        g.update_with(&mut profile, &mut cache, d, at(2550), no_probe);
        assert!(!g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, work.bytes(), false)));
        assert!(g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, 0, false)));
        drop((work, small));
        g.update_with(&mut profile, &mut cache, d, at(2800), no_probe);
        assert!(!g.pressure());

        // A smaller CPU limit on the next OS probe takes effect at once.
        let small = cache.reserve_temporary_cpu(g.targets[0] + 41 * mib).unwrap();
        g.update_with(&mut profile, &mut cache, d, at(3600), no_probe);
        assert!(g.pressure());
        let mut smaller = plan;
        smaller.cpu -= 100 * mib;
        g.update_with(&mut profile, &mut cache, d, at(3611), |_| smaller);
        assert_eq!(cache.cpu_limit(), smaller.cpu);
        assert!(g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, 0, false)));
        drop(small);
        assert!(cache.finish(ticket, Ok(((), 1))));
    }

    #[test]
    fn real_gpu_pressure_cannot_be_paid_by_releasing_idle_cpu_rows() {
        let cache = Cache::<()>::new(Budget::default()).unwrap();
        let g = Governor { pressure: Pressure { cpu: true, gpu: false }, targets: [100, 100], ..Default::default() };
        let _loan = cache.reserve_temporary_cpu(109).unwrap();
        assert!(g.needs_cpu_room(&cache, 100));
        assert!(!g.needs_cpu_room(&cache, 109));
        assert!(!g.needs_image_room(|| 100));
        let g = Governor { pressure: Pressure { cpu: false, gpu: true }, ..g };
        assert!(g.needs_image_room(|| 100));
        assert!(!g.needs_cpu_room(&cache, 109));
    }

    #[test]
    fn companion_respects_live_cpu_target_before_next_pressure_sample() {
        let mib = 1usize << 20;
        let cache = Cache::<()>::new(Budget { cpu_bytes: 4096*mib, ..Default::default() }).unwrap();
        let mut g = Governor { targets: [2776*mib, 0], ..Default::default() };
        let _first_and_world = cache.reserve_temporary_cpu(2408*mib).unwrap();
        assert!(!g.companion_fits(cache.counts(), 368*mib));
        assert!(g.companion_fits(cache.counts(), 368*mib-1));
        g.targets[0] = 3200*mib;
        assert!(g.companion_fits(cache.counts(), 368*mib));
        g.pressure.cpu = true;
        assert!(!g.companion_fits(cache.counts(), 368*mib));
    }
    #[test]
    fn probe_excludes_idle_claims_and_real_shortages_need_not_fill_the_ledger() {
        let mib = 1usize << 20;
        let plan = memory::Plan::fallback();
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu, gpu_bytes: plan.gpu, ..Default::default()
        }).unwrap();
        let cpu = cache.reserve_temporary_cpu(plan.cpu - 200 * mib).unwrap();
        let gpu = cache.reserve_temporary_gpu(700 * mib).unwrap();
        let mut g = Governor::default();
        let d = Demand::accepted(Choice::High, &Tier::High.settings(), false, 0);
        let at = Instant::now();
        g.update_with(&mut profile, &mut cache, d, at, |_| unreachable!());
        assert!(g.cpu_pressure() && !g.gpu_pressure());
        g.reservations = Reservations {
            idle_cpu: 300 * mib, unused_gpu: 128 * mib, paid_worker: 300 * mib, requested_gpu: 129 * mib,
        };
        g.update_with(&mut profile, &mut cache, d, at + Duration::from_secs(1), |observed| {
            assert_eq!(observed, [1548 << 20, 572 << 20]);
            plan
        });
        assert!(!g.cpu_pressure() && g.gpu_pressure());
        assert!(!g.needs_image_room(|| gpu.bytes()));
        assert_eq!(cache.counts().cpu_bytes, cpu.bytes());
        assert_eq!(cache.counts().external_gpu_bytes, gpu.bytes());
        assert_eq!(g.collision_lookahead(), Some(d.view));
        assert_eq!(g.projection_bytes(mib, plan.gpu, || unreachable!()), 0);
        g.reservations.requested_gpu = g.reservations.unused_gpu;
        g.update_with(&mut profile, &mut cache, d, at + Duration::from_millis(1250), |_| unreachable!());
        assert!(!g.pressure());
        assert_eq!(g.projection_bytes(mib, plan.gpu, || unreachable!()), mib);
    }

    #[test]
    fn funding_a_turn_does_not_immediately_readmit_displaced_history() {
        let mib = 1usize << 20;
        let plan = memory::Plan::fallback();
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu, gpu_bytes: plan.gpu, ..Default::default()
        }).unwrap();
        let mut g = Governor::default();
        let demand = Demand::accepted(Choice::High, &Tier::High.settings(), false, 0);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let no_probe = |_| panic!("unexpected hardware sample");
        let base = cache.reserve_temporary_gpu(plan.gpu - 40 * mib).unwrap();
        let history = cache.reserve_temporary_gpu(36 * mib).unwrap();
        assert!(cache.reserve_temporary_gpu(11 * mib).is_none());
        g.reservations.requested_gpu = 11 * mib;
        g.update_with(&mut profile, &mut cache, demand, start, no_probe);
        assert!(g.gpu_pressure() && !g.cpu_pressure());
        drop(history);
        let visible = cache.reserve_temporary_gpu(11 * mib).unwrap();
        g.reservations.requested_gpu = g.reservations.unused_gpu;
        for ms in [250, 500] {
            g.update_with(&mut profile, &mut cache, demand, at(ms), no_probe);
            // While recovery is pending even a smaller page stays deferred.
            assert!(g.gpu_pressure() && !g.cpu_pressure());
            assert!(!g.optional_image_fits(base.bytes() + visible.bytes(), mib));
            assert!(!g.above_gpu_target(|| base.bytes() + visible.bytes()));
        }
        drop(base);
        g.update_with(&mut profile, &mut cache, demand, at(750), no_probe);
        assert!(g.optional_image_fits(visible.bytes(), 36 * mib));
    }

    #[test]
    fn before_renderer_rechecks_only_paid_cpu_and_preserves_the_fixed_carve() {
        let mib = 1usize << 20;
        let mut plan = memory::Plan::fallback();
        plan.cpu = 777 * mib;
        plan.gpu = 518 * mib;
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu,
            gpu_bytes: plan.gpu - 128 * mib,
            ..Default::default()
        }).unwrap();
        let held = cache.reserve_temporary_cpu(767 * mib).unwrap();
        let unbuilt = cache.reserve_temporary_gpu(160 * mib).unwrap();
        assert!(cache.reserve_temporary_cpu(32 * mib).is_none());
        let reservations = Reservations { idle_cpu: 128 * mib, ..Default::default() };
        profile.before_renderer_with(&mut cache, reservations, |paid| {
            assert_eq!(paid, [(639 * mib) as u64, 0]);
            memory::Plan::fallback()
        });
        assert!(cache.reserve_temporary_cpu(32 * mib).is_some());
        assert_eq!(profile.bytes() - cache.gpu_capacity(), 128 * mib);
        assert!(cache.owns_temporary_cpu(&held) && cache.owns_temporary_gpu(&unbuilt));
    }

    #[test]
    fn smaller_sample_reclaims_only_the_outstanding_balance() {
        use sop_world::tile_job::physics_budget::{RETAINED_BYTES, WORKER_BYTES};
        let mib = 1 << 20;
        let mut plan = memory::Plan::fallback();
        plan.cpu = 4096 * mib;
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu, gpu_bytes: plan.gpu, ..Default::default()
        }).unwrap();
        let mut g = Governor::default();
        let start = Instant::now();
        let demand = Demand::accepted(Choice::High, &Tier::High.settings(), false, 0);
        let no_probe = |_| panic!("unexpected hardware sample");
        g.update_with(&mut profile, &mut cache, demand, start, no_probe);
        let mut next = plan;
        next.cpu = 2691 * mib;
        let mut standing = cache.reserve_temporary_cpu(next.cpu - WORKER_BYTES).unwrap();
        let mut building = cache.reserve_temporary_cpu(368 * mib).unwrap();
        let at = |ms| start + Duration::from_millis(ms);
        g.update_with(&mut profile, &mut cache, demand, at(5000), |_| next);
        assert!(g.pressure() && g.pending.is_some());
        assert!(g.accepted_view().is_none() && g.collision_lookahead().is_none());
        assert!(!g.companion_fits(cache.counts(), 1));
        assert_eq!(cache.cpu_limit(), plan.cpu);
        let limit = g.retained_cpu_limit(&cache, None, building.bytes(), false);
        assert_eq!(limit, cache.counts().cpu_bytes);
        assert!(!g.needs_cpu_room(&cache, limit));
        let extra = cache.reserve_temporary_cpu(1).unwrap();
        assert!(g.needs_cpu_room(&cache, limit));
        drop(extra);
        g.update_with(&mut profile, &mut cache, demand, at(5250), no_probe);
        assert!(g.pending.is_some());
        // Once the worker has joined the remaining output is a real
        // charge. The allowance vanishes, and the resize must still wait.
        building.shrink_to(RETAINED_BYTES).unwrap();
        g.update_with(&mut profile, &mut cache, demand, at(5500), no_probe);
        assert!(g.pending.is_some());
        let limit = g.retained_cpu_limit(&cache, None, 0, false);
        assert_eq!(cache.counts().cpu_bytes - limit, RETAINED_BYTES);
        assert!(g.needs_cpu_room(&cache, limit));
        standing.shrink_to(standing.bytes() - RETAINED_BYTES).unwrap();
        g.update_with(&mut profile, &mut cache, demand, at(5750), no_probe);
        assert_eq!(cache.cpu_limit(), next.cpu);
        assert_eq!(cache.cpu_headroom(), WORKER_BYTES);
        assert!(g.pending.is_none() && cache.owns_temporary_cpu(&standing));
    }

    #[test]
    fn shrinking_around_live_owners_preserves_the_next_physical_step() {
        use sop_world::tile_job::physics_budget::WORKER_BYTES;
        let mut plan = memory::Plan::fallback();
        plan.cpu = 4096 << 20;
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu, gpu_bytes: plan.gpu, ..Default::default()
        }).unwrap();
        let mut g = Governor::default();
        let start = Instant::now();
        let demand = Demand::accepted(Choice::High, &Tier::High.settings(), false, 0);
        let no_probe = |_| panic!("unexpected hardware sample");
        g.update_with(&mut profile, &mut cache, demand, start, no_probe);
        // Old Town at tick 11089. A 112,990,715 byte contact request
        // arrived after the system reduced available room to 72,652,947.
        let mut next = plan;
        next.cpu = 3_269_459_968;
        let base = cache.reserve_temporary_cpu(next.cpu - WORKER_BYTES).unwrap();
        let retiring = cache.reserve_temporary_cpu(WORKER_BYTES - 72_652_947).unwrap();
        let at = |ms| start + Duration::from_millis(ms);
        g.update_with(&mut profile, &mut cache, demand, at(5000), |_| next);
        assert_eq!(cache.cpu_limit(), plan.cpu);
        assert!(g.pending.is_some() && g.pressure());
        assert_eq!(g.targets[0], next.cpu);
        assert!(g.collision_lookahead().is_none());
        let solve = cache.reserve_temporary_cpu(112_990_715).unwrap();
        assert!(cache.reserve_temporary_cpu(cache.cpu_headroom() + 1).is_none());
        drop(retiring);
        g.update_with(&mut profile, &mut cache, demand, at(5250), no_probe);
        assert!(g.pending.is_some());
        drop(solve);
        g.update_with(&mut profile, &mut cache, demand, at(5500), no_probe);
        assert!(g.pending.is_none());
        assert_eq!(cache.cpu_limit(), next.cpu);
        assert_eq!(cache.cpu_headroom(), WORKER_BYTES);
        assert!(cache.owns_temporary_cpu(&base));
    }

    #[test]
    fn cold_publication_defers_a_smaller_sample_until_the_worker_returns() {
        let mib = 1usize << 20;
        let mut plan = memory::Plan::fallback();
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu,
            gpu_bytes: plan.gpu - 128 * mib,
            ..Default::default()
        }).unwrap();
        let start = Instant::now();
        let mut g = Governor::default();
        let no_probe = |_| panic!("unexpected hardware sample");
        let demand = Demand::accepted(Choice::High, &Tier::High.settings(), false, 0);
        let next = start + Duration::from_millis(8);
        assert!(!g.publish_cold(&mut profile, &mut cache, Profile::FullCity(plan), Reservations::default(), start));
        g.update_with(&mut profile, &mut cache, demand, start, no_probe);
        let loan = cache.reserve_temporary_cpu(1792 * mib).unwrap();
        let image = cache.reserve_temporary_gpu(160 * mib).unwrap();
        plan.cpu = 1536 * mib;
        plan.gpu = 1024 * mib;
        assert!(g.publish_cold(&mut profile, &mut cache, Profile::FullCity(plan), Reservations::default(), next));
        assert!(g.pressure() && g.pending.is_some() && g.collision_lookahead().is_none());
        assert_eq!((cache.cpu_limit(), cache.gpu_capacity()), (2048 * mib, 1152 * mib));
        assert!(cache.owns_temporary_cpu(&loan) && cache.owns_temporary_gpu(&image));
        assert!(cache.reserve_temporary_cpu(257 * mib).is_none());
        drop(loan);
        g.update_with(&mut profile, &mut cache, demand, next + Duration::from_millis(250), no_probe);
        assert_eq!((cache.cpu_limit(), cache.gpu_capacity()), (plan.cpu, plan.gpu - 128 * mib));
        assert!(cache.owns_temporary_gpu(&image));
        assert!(g.pending.is_none() && !g.pressure());
    }

    #[test]
    fn unified_transfer_cannot_spend_unreturned_graphics_memory() {
        let mib = 1 << 20;
        let old = memory::Plan::fallback();
        let mut profile = Profile::FullCity(old);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: old.cpu, gpu_bytes: old.gpu, ..Default::default()
        }).unwrap();
        let mut g = Governor::default();
        let d = Demand::accepted(Choice::High, &Tier::High.settings(), false, 0);
        let at = Instant::now();
        let fence = cache.reserve_temporary_gpu(1100 * mib).unwrap();
        g.update_with(&mut profile, &mut cache, d, at, |_| unreachable!());
        let mut next = old;
        next.cpu += 400 * mib;
        next.gpu -= 400 * mib;
        g.update_with(&mut profile, &mut cache, d, at + Duration::from_secs(5), |_| next);
        assert!(g.gpu_pressure() && !g.cpu_pressure());
        assert_eq!(g.targets, [old.cpu, next.gpu]);
        assert_eq!((cache.cpu_limit(), cache.gpu_capacity()), (old.cpu, old.gpu));
        assert!(cache.reserve_temporary_cpu(old.cpu + 1).is_none());
        assert!(g.companion_fits(cache.counts(), 384 * mib));
        drop(fence);
        g.update_with(&mut profile, &mut cache, d, at + Duration::from_millis(5250), |_| unreachable!());
        assert!(!g.pressure());
        assert_eq!((cache.cpu_limit(), cache.gpu_capacity()), (next.cpu, next.gpu));
        assert_eq!(cache.cpu_limit() + cache.gpu_capacity(), old.cpu + old.gpu);
    }

    #[test]
    fn local_pressure_and_queue_retirement_between_hardware_samples() {
        let mib = 1usize << 20;
        let mut plan = memory::Plan::fallback();
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu,
            gpu_bytes: plan.gpu - 128 * mib,
            ..Default::default()
        }).unwrap();
        let mut g = Governor::default();
        let demand = Demand::accepted(Choice::High, &Tier::High.settings(), false, 0);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let no_probe = |_| panic!("unexpected hardware sample");
        g.update_with(&mut profile, &mut cache, demand, start, no_probe);
        assert!(!g.pressure());
        assert_eq!(g.collision_lookahead(),Some(demand.view));
        let queued = cache.reserve_temporary_gpu(1152 * mib).unwrap();
        g.update_with(&mut profile, &mut cache, demand, at(250), no_probe);
        assert!(g.pressure());
        assert_eq!(g.collision_lookahead(), Some(demand.view));
        assert!(g.gpu_pressure() && !g.cpu_pressure());
        #[cfg(feature = "rapier-physics")]
        assert_eq!(g.collision_cpu_target(), cache.cpu_limit());
        plan.cpu = 1536 * mib;
        plan.gpu = 1024 * mib;
        g.update_with(&mut profile, &mut cache, demand, at(1000), |held| {
            assert_eq!(held, [0, (1280 * mib) as u64]);
            plan
        });
        assert!(g.pending.is_some() && g.pressure());
        assert_eq!(g.collision_lookahead(), Some(demand.view));
        assert!(g.gpu_pressure() && !g.cpu_pressure());
        #[cfg(feature = "rapier-physics")]
        assert_eq!(g.collision_cpu_target(), plan.cpu);
        assert_eq!(g.accepted_view(), Some(demand.view));
        assert!(g.needs_image_room(|| 1280 * mib));
        assert!(!g.needs_cpu_room(&cache, g.retained_cpu_limit(&cache, None, 0, false)));
        assert!(g.companion_fits(cache.counts(), 384 * mib));
        assert_eq!(cache.cpu_limit(), 2048 * mib);
        assert_eq!(cache.gpu_capacity(), 1152 * mib);
        drop(queued);
        g.update_with(&mut profile, &mut cache, demand, at(1249), no_probe);
        assert!(g.pending.is_some());
        g.update_with(&mut profile, &mut cache, demand, at(1250), no_probe);
        assert!(g.pending.is_none() && !g.pressure());
        assert_eq!(g.collision_lookahead(),Some(demand.view));
        assert_eq!(cache.cpu_limit(), 1536 * mib);
        assert_eq!(cache.gpu_capacity(), 896 * mib);
        assert_eq!(profile.bytes() - cache.gpu_capacity(), 128 * mib);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn discrete_resize_waits_only_for_the_debtor_and_replays_both_active_samples() {
        let gib = 1usize << 30;
        let old = memory::Plan::discrete(16, 16);
        let mut profile = Profile::FullCity(old);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: old.cpu, gpu_bytes: old.gpu - gib, ..Default::default()
        }).unwrap();
        let mut g = Governor::default();
        let demand = Demand::accepted(Choice::Auto, &Tier::High.settings(), false, 0);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let no_probe = |_| panic!("unexpected hardware sample");
        let mut worker = cache.reserve_temporary_cpu(10 * gib).unwrap();
        let fence = cache.reserve_temporary_gpu(11 * gib).unwrap();
        g.update_with(&mut profile, &mut cache, demand, start, no_probe);
        assert!(g.auto_expansion() && !g.pressure());

        g.update_with(&mut profile, &mut cache, demand, at(5000), |held| {
            assert_eq!(held, [10 << 30, 12 << 30]);
            memory::Plan::discrete(32, 8)
        });
        assert_eq!(profile.evidence(), serde_json::json!(memory::Plan::discrete(32, 16)));
        assert_eq!((cache.cpu_limit(), cache.gpu_capacity()), (32 * gib, 15 * gib));
        assert_eq!(g.targets, [32 * gib, 8 * gib]);
        assert!(g.gpu_pressure() && !g.cpu_pressure() && g.auto_expansion());
        assert_eq!(g.collision_lookahead(), Some(demand.view));
        assert!(g.companion_fits(cache.counts(), 3 * gib));
        assert!(!g.optional_image_fits(0, 1));
        assert!(cache.owns_temporary_gpu(&fence));
        assert_eq!(g.evidence()["pressure_by_resource"], serde_json::json!({"cpu":false,"gpu":true}));

        // The next probe can reverse the direction even before a queue
        // acknowledgement. GPU growth must not wait on a CPU worker.
        g.update_with(&mut profile, &mut cache, demand, at(6000), |_| memory::Plan::discrete(6, 24));
        assert_eq!(profile.evidence(), serde_json::json!(memory::Plan::discrete(32, 24)));
        assert_eq!((cache.cpu_limit(), cache.gpu_capacity()), (32 * gib, 23 * gib));
        assert_eq!(g.targets, [6 * gib, 24 * gib]);
        assert!(!g.gpu_pressure() && g.cpu_pressure() && !g.auto_expansion());
        assert!(g.collision_lookahead().is_none() && g.accepted_view().is_none());
        assert!(g.optional_image_fits(12 * gib, gib));
        assert!(cache.owns_temporary_cpu(&worker) && cache.owns_temporary_gpu(&fence));

        worker.shrink_to(5 * gib).unwrap();
        g.update_with(&mut profile, &mut cache, demand, at(6250), no_probe);
        assert_eq!(profile.evidence(), serde_json::json!(memory::Plan::discrete(6, 24)));
        assert_eq!((cache.cpu_limit(), cache.gpu_capacity()), (6 * gib, 23 * gib));
        assert!(g.pending.is_none() && !g.pressure());
        drop((fence, worker));
        assert_eq!(cache.cpu_headroom(), cache.cpu_limit());
        assert_eq!(cache.gpu_limit(), cache.gpu_capacity());
    }

    #[test]
    fn soft_pressure_recovers_independently_without_reopening_overpriced_uploads() {
        let mib = 1 << 20;
        let mut plan = memory::Plan::fallback();
        plan.cpu = 3500 * mib;
        plan.gpu = 3000 * mib;
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu, gpu_bytes: plan.gpu, ..Default::default()
        }).unwrap();
        let mut g = Governor::default();
        let d = Demand::accepted(Choice::Custom, &Tier::High.settings(), false, 1);
        let start = Instant::now();
        let mut cpu = cache.reserve_temporary_cpu(2200 * mib).unwrap();
        let graphics = cache.reserve_temporary_gpu(2250 * mib).unwrap();
        let mut step = |ms, g: &mut Governor| {
            g.update_with(&mut profile, &mut cache, d, start + Duration::from_millis(ms),
                |_| panic!("unexpected hardware sample"));
        };
        step(0, &mut g);
        assert!(g.cpu_pressure() && g.gpu_pressure());
        assert!(g.above_gpu_target(|| graphics.bytes()));
        assert!(g.needs_image_room(|| 2040 * mib));
        assert!(!g.above_gpu_target(|| 2040 * mib));
        assert_eq!(g.projection_bytes(mib, plan.gpu, || unreachable!()), 0);
        drop(graphics);
        cpu.shrink_to(2000 * mib).unwrap();
        step(250, &mut g);
        assert!(g.cpu_pressure() && !g.gpu_pressure());
        // CPU pressure defers new cooks while already prepared uploads
        // can finish within both the frame and graphics targets.
        assert_eq!(g.projection_bytes(mib, plan.gpu, || 2000 * mib), mib);
        assert_eq!(g.projection_bytes(mib, plan.gpu, || 2048 * mib - 99), 98);
        assert_eq!(g.projection_bytes(mib, plan.gpu, || 2100 * mib), 0);
        assert!(g.optional_image_fits(2000 * mib, 47 * mib));
        assert!(!g.optional_image_fits(2000 * mib, 48 * mib));
        assert!(!g.optional_image_fits(usize::MAX, 1));
        cpu.shrink_to(1919 * mib).unwrap();
        step(500, &mut g);
        assert!(!g.pressure());
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn large_ledger_retirement_and_recovery() {
        let gib = 1usize << 30;
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: 8 * gib,
            gpu_bytes: 7 * gib,
            ..Default::default()
        })
        .unwrap();
        let cpu = cache.reserve_temporary_cpu(5 * gib).unwrap();
        let held = cache.reserve_temporary_gpu(3 * gib).unwrap();
        let retiring = cache.reserve_temporary_gpu(2 * gib).unwrap();
        assert_eq!(Governor::charged(cache.counts(), gib), [5 * gib, 6 * gib]);
        assert!(cache.reserve_temporary_gpu(usize::MAX).is_none());
        assert!(cache.reserve_temporary_cpu(usize::MAX).is_none());
        assert!(cache.set_memory_limits(6 * gib, 4 * gib).is_err());
        assert_eq!(cache.cpu_limit(), 8 * gib);
        drop(retiring);
        cache.set_memory_limits(6 * gib, 4 * gib).unwrap();
        assert_eq!(cache.gpu_limit(), gib);
        drop((cpu, held));
        cache.set_memory_limits(8 * gib, 7 * gib).unwrap();
        assert_eq!(cache.gpu_limit(), 7 * gib);
    }
    #[test]
    fn device_rebind_keeps_both_ledgers_and_rejects_partial_updates() {
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: 256,
            gpu_bytes: 192,
            ..Default::default()
        })
        .unwrap();
        let cpu = cache.reserve_temporary_cpu(150).unwrap();
        let queued = cache.reserve_temporary_gpu(175).unwrap();
        for (c, g) in [(149, 512), (512, 174), (0, 0)] {
            assert!(cache.set_memory_limits(c, g).is_err());
            assert_eq!((cache.cpu_limit(), cache.gpu_capacity()), (256, 192));
        }
        cache.set_memory_limits(150, 175).unwrap();
        assert!(cache.owns_temporary_cpu(&cpu) && cache.owns_temporary_gpu(&queued));
        assert!(cache.reserve_temporary_cpu(1).is_none());
        assert!(cache.reserve_temporary_gpu(1).is_none());
        cache.set_memory_limits(300, 400).unwrap();
        assert_eq!((cache.cpu_headroom(), cache.gpu_limit()), (150, 225));
        drop((cpu, queued));
        assert_eq!((cache.cpu_headroom(), cache.gpu_limit()), (300, 400));
    }

    #[test]
    fn actual_r201_shadow_overlap_retains_every_owner_inside_named_native_profile() {
        // Immutable R201 F11 capture: full current cohort, real four RGBA16F
        // 2048 lamp maps, candidate aux and target. Sun/close maps are reused.
        const CARVE: usize = 124_339_780;
        const CURRENT: usize = 905_471_832;
        const LAMPS: usize = 85_983_232;
        const AUX: usize = 4_915_760;
        const TARGET: usize = 35_534_560;
        let old = Profile::Historical;
        assert_eq!((old.tag(), old.bytes()), ("native_1024mib", 1_073_741_824));
        let historical = Cache::<()>::new(Budget {
            gpu_bytes: old.bytes() - CARVE,
            ..Default::default()
        })
        .unwrap();
        let kept = historical.reserve_temporary_gpu(CURRENT).unwrap();
        assert!(historical.reserve_temporary_gpu(LAMPS).is_none());
        assert_eq!(
            kept.bytes(),
            CURRENT,
            "refusal never refunds the accepted scene"
        );
        let profile = Profile::FullCity(memory::Plan::fallback());
        assert_eq!(
            (profile.tag(), profile.bytes()),
            ("native_full_city_adaptive_v1", 1_342_177_280)
        );
        let capacity = profile.bytes() - CARVE;
        assert_eq!(capacity, 1_217_837_500);
        let cache = Cache::<()>::new(Budget {
            gpu_bytes: capacity,
            ..Default::default()
        })
        .unwrap();
        let current = cache.reserve_temporary_gpu(CURRENT).unwrap();
        let maps = cache.reserve_temporary_gpu(LAMPS).unwrap();
        let aux = cache.reserve_temporary_gpu(AUX).unwrap();
        let target = cache.reserve_temporary_gpu(TARGET).unwrap();
        assert_eq!(cache.gpu_limit(), 185_932_116);
        assert!(cache.reserve_temporary_gpu(cache.gpu_limit() + 1).is_none());
        // An unresolved submission retains all its actual owners. Cancellation
        // only returns them after the production Queue/lost-device path drops.
        let unresolved = (maps, aux, target);
        assert_eq!(cache.gpu_limit(), capacity - CURRENT - LAMPS - AUX - TARGET);
        drop(unresolved);
        assert_eq!(cache.gpu_limit(), capacity - CURRENT);
        assert_eq!(current.bytes(), CURRENT);
        drop(current);
        assert_eq!(cache.gpu_limit(), capacity);
    }
}
