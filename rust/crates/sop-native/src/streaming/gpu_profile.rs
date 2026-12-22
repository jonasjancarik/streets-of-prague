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
    // Working-set estimates in MiB, never allocation authority. Include
    // worker and city owners before scaling the optional camera ring.
    fn targets(self, plan: memory::Plan) -> [usize; 2] {
        let distance = ((self.view / 100.).powi(2).clamp(0., 100.) * 32.) as u64;
        let actors = (self.population.iter().sum::<f64>().clamp(0., 20.) * 96.) as u64;
        let maps = self
            .shadows
            .map(|n| u64::from(n.min(8192)).pow(2) * 4 / (1 << 20));
        let base = distance + u64::from(self.detail) * 64;
        let cpu = 2304 + base + actors;
        let gpu = 1280 + base + actors / 2 + maps[0] + maps[1] + if self.half { 128 } else { 512 };
        let target = |n: u64, max: usize| {
            let cap = if self.limit_gib == 0 {
                8192
            } else {
                u64::from(self.limit_gib) * 1024
            };
            (n.min(cap) * (1 << 20)).min(max as u64) as usize
        };
        [target(cpu, plan.cpu), target(gpu, plan.gpu)]
    }
}
// A tile in flight can briefly cross the soft target. This affects
// eviction timing only. Keep the full worker margin under the hard cap.
pub(crate) fn transient_load<T>(cache: &Cache<T>, target: usize, unpressured: bool) -> bool {
    use sop_world::tile_job::physics_budget::WORKER_BYTES;
    let free = cache.cpu_headroom();
    // The full temporary loan counts until publication, even for an
    // in-place replacement whose old image is still Ready. Pause new
    // speculation, then check the actual retained size on join. This
    // never grants credit or removes the spare worker under the hard cap.
    unpressured && target != 0 && free >= WORKER_BYTES
        && cache.cpu_limit().saturating_sub(free).saturating_sub(target) <= WORKER_BYTES
        && cache.counts().pending_jobs != 0
        && !cache.residents().any(|r| r.cpu_rejection.is_some())
}

#[derive(Default, serde::Serialize)]
pub(super) struct Governor {
    demand: Option<Demand>,
    targets: [usize; 2],
    pressure: bool,
    checking_cpu: bool,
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
    // Only the accepted graphics demand can spend discretionary credit.
    // While the memory envelope is being resized, keep the mandatory path.
    pub(super) fn auto_expansion(&self) -> bool {
        self.demand.is_some_and(|d| d.choice == Choice::Auto && d.tier == Tier::High)
            && !self.pressure && self.pending.is_none()
    }
    pub(super) fn collision_lookahead(&self) -> Option<f64> {
        self.demand.filter(|_| !self.pressure && self.pending.is_none())
            .map(|d| d.view)
            .filter(|radius| radius.is_finite() && *radius > 0.)
    }
    #[cfg(feature = "rapier-physics")]
    pub(super) fn collision_cpu_target(&self) -> usize {
        // GPU queue pressure and hysteresis pause speculation. They do
        // not consume CPU bytes. A resident hit or a required cook can
        // still use the accepted CPU target. Wait out any pending resize.
        self.demand.filter(|d| self.pending.is_none() && d.view.is_finite() && d.view > 0.)
            .map_or(0, |_| self.targets[0])
    }
    pub(super) fn below_targets(&self,counts:Counts,carve:usize)->bool {
        Self::charged(counts,carve).into_iter().zip(self.targets).all(|(held,target)|held<target)
    }
    // A worker reservation can cross the soft target between samples. Only
    // CPU-only retirements can pay that excess, never GPU or pending pressure.
    pub(super) fn scatter_release(&self, counts: Counts, carve: usize) -> Option<usize> {
        let [cpu, gpu] = Self::charged(counts, carve);
        if !self.auto_expansion() || gpu >= self.targets[1] {
            return None;
        }
        Some(cpu.saturating_sub(self.targets[0].checked_sub(1)?))
    }
    pub(super) fn pressure(&self) -> bool {
        self.pressure
    }
    // The collision pass may already have returned the missing bytes.
    // Keep speculation paused through the usual hysteresis without
    // evicting whole worlds merely to pay the same shortage twice.
    pub(super) fn needs_world_room<T>(&self, cache: &Cache<T>, carve: usize) -> bool {
        self.release_pressure() && (self.pending.is_some()
            || !self.below_targets(cache.counts(), carve)
            || cache.cpu_headroom() < sop_world::tile_job::physics_budget::WORKER_BYTES
            || cache.residents().any(|r| r.cpu_rejection.is_some()))
    }
    pub(super) fn release_pressure(&self) -> bool {
        self.pressure && !self.checking_cpu
    }
    #[cfg(feature = "rapier-physics")]
    pub(super) fn checking_cpu(&self) -> bool { self.checking_cpu }
    // The first worker is already charged, including when it borrowed the
    // idle permit. A second simultaneous decode must not itself trigger the
    // pressure pass that retires its own projection receivers.
    pub(super) fn companion_fits(&self, counts: Counts, extra: usize) -> bool {
        !self.pressure && self.pending.is_none()
            && counts.cpu_bytes.saturating_add(extra) < self.targets[0]
    }
    /// A device admitted at ColdAdapter can have workers, images and
    /// active CPU owners before Ready. Re-sample it like a live device:
    /// keep both ledgers unchanged until a reduced pair of limits fits.
    pub(super) fn publish_cold<T>(
        &mut self,
        profile: &mut Profile,
        cache: &mut Cache<T>,
        next: Profile,
        now: Instant,
    ) -> bool {
        let (Some(demand), Profile::FullCity(plan)) = (self.demand, next) else {
            return false;
        };
        self.pending = Some(plan);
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
        demand: Demand,
        now: Instant,
    ) {
        self.update_with(profile, cache, demand, now, |held| {
            memory::Plan::sample(Some(adapter), held)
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
        let interval = if self.refresh_requested || self.pressure {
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
        let previous = self.targets;
        let limits = (cache.cpu_limit(), cache.gpu_capacity());
        let carve = plan
            .gpu
            .checked_sub(cache.gpu_capacity())
            .expect("fixed renderer carve");
        let held = Self::charged(cache.counts(), carve);
        if due {
            self.pending = Some(sample(held.map(|n| n as u64)));
            self.refresh_requested = false;
        }
        if let Some(next) = self.pending
            && let Some(cap) = next.gpu.checked_sub(carve)
            && cache.set_memory_limits(next.cpu, cap).is_ok()
        {
            *plan = next;
            self.pending = None;
        }
        if due || self.sampled.is_none() {
            self.sampled = Some(now);
        }
        self.demand = Some(demand);
        self.targets = demand.targets(self.pending.unwrap_or(*plan));
        // Hysteresis prevents a just-retired optional page from being
        // immediately reloaded. Required pages always use normal admission.
        // Stop speculation immediately. Before discarding paid CPU worlds
        // and collision recipes, give one active load a single local sample
        // (250 ms) to return its scratch. Never delay a resize, a GPU shortfall,
        // a real admission failure or a second high sample.
        // Pressure shortens the OS probe interval. A probe due on the
        // next redraw must still apply a resize or a GPU shortfall now,
        // but is not a second local sample of the same paid tile load.
        if early && self.checking_cpu && self.pending.is_none()
            && cache.cpu_limit() >= limits.0 && cache.gpu_capacity() >= limits.1
            && self.targets[0] >= previous[0] && self.targets[1] >= previous[1]
            && held[0] >= self.targets[0] && held[1] < self.targets[1]
            && transient_load(cache, self.targets[0], true)
        {
            return;
        }
        self.measured = Some(now);
        let margin = if self.release_pressure() { 128 << 20 } else { 0 };
        self.checking_cpu = !self.pressure && !changed && self.pending.is_none()
            && held[0] >= self.targets[0] && held[1] < self.targets[1]
            && transient_load(cache, self.targets[0], true);
        if self.checking_cpu {
            tracing::debug!(target:"sop_native::residency", held=held[0], target=self.targets[0],
                "checking tile scratch before eviction");
        }
        self.pressure = self.pending.is_some()
            || held
                .iter()
                .zip(self.targets)
                .any(|(n, t)| n.saturating_add(margin) >= t);
    }
}

impl Profile {
    /// Map and actor setup can take seconds before GPU creation even
    /// starts. Sample the shared pool again at that boundary. Only CPU
    /// owners are live. Never credit uncreated images against RAM.
    pub(super) fn before_renderer<T>(&mut self, cache: &mut Cache<T>) {
        self.before_renderer_with(cache, |held| memory::Plan::sample(None, held));
    }

    fn before_renderer_with<T>(
        &mut self,
        cache: &mut Cache<T>,
        sample: impl FnOnce([u64; 2]) -> memory::Plan,
    ) {
        let Self::FullCity(old) = self else { return };
        let next = sample([cache.counts().cpu_bytes as u64, 0]);
        let Some(carve) = old.gpu.checked_sub(cache.gpu_capacity()) else { return };
        if next.cpu >= old.cpu && next.gpu >= old.gpu
            && cache.set_memory_limits(next.cpu, next.gpu - carve).is_ok()
        {
            *old = next;
        }
    }

    pub(super) fn rebind(adapter: &wgpu::Adapter, held: [usize; 2]) -> Self {
        Self::FullCity(memory::Plan::sample(Some(adapter), held.map(|n| n as u64)))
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
        g.pressure = true;
        assert!(!g.auto_expansion());
        g.pressure = false;
        g.pending = Some(memory::Plan::fallback());
        assert!(!g.auto_expansion());
    }

    #[test]
    fn active_load_gets_one_sample_before_evicting_paid_worlds() {
        use sop_world::streaming::{Demand as TileDemand, TileId};
        let mib = 1usize << 20;
        let mut plan = memory::Plan::fallback();
        plan.cpu = 6000 * mib;
        plan.gpu = 5000 * mib;
        let mut profile = Profile::FullCity(plan);
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: plan.cpu, gpu_bytes: plan.gpu, ..Default::default()
        }).unwrap();
        let d = Demand::accepted(Choice::High, &Tier::High.settings(), false, 0);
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
        let full = cache.counts().cpu_bytes;
        g.update_with(&mut profile, &mut cache, d, at(250), no_probe);
        assert!(g.pressure() && !g.release_pressure());
        assert!(g.collision_lookahead().is_none() && !g.companion_fits(cache.counts(), 1));
        assert_eq!(cache.counts().cpu_bytes, full);
        drop(scratch);
        g.update_with(&mut profile, &mut cache, d, at(500), no_probe);
        assert!(!g.pressure());
        let again = cache.reserve_temporary_cpu(349 * mib).unwrap();
        g.update_with(&mut profile, &mut cache, d, at(750), no_probe);
        assert!(g.pressure() && !g.release_pressure());
        g.update_with(&mut profile, &mut cache, d, at(1000), |_| plan);
        assert!(g.release_pressure());
        assert!(g.needs_world_room(&cache, 0));
        drop(again);
        // The soft shortage can be repaid during the same frame.
        // Keep the 128 MiB hysteresis for new work only.
        assert!(!g.needs_world_room(&cache, 0));
        g.update_with(&mut profile, &mut cache, d, at(1250), no_probe);
        assert!(g.release_pressure() && !g.needs_world_room(&cache, 0));
        drop(base);
        g.update_with(&mut profile, &mut cache, d, at(1500), no_probe);
        assert!(!g.pressure());

        // On the eastbound drive, a new OS probe followed the first
        // pressure measurement after just 11 ms. It may not pay the
        // same 41 MiB excess with a four-recipe trim AND 17 worlds.
        let small = cache.reserve_temporary_cpu(g.targets[0] + 41 * mib).unwrap();
        g.update_with(&mut profile, &mut cache, d, at(2300), no_probe);
        assert!(g.pressure() && !g.release_pressure());
        let mut probed = false;
        g.update_with(&mut profile, &mut cache, d, at(2311), |_| { probed = true; plan });
        assert!(probed && g.pressure() && !g.release_pressure());
        g.update_with(&mut profile, &mut cache, d, at(2549), no_probe);
        assert!(g.pressure() && !g.release_pressure());
        g.update_with(&mut profile, &mut cache, d, at(2550), no_probe);
        assert!(g.needs_world_room(&cache, 0));
        drop(small);
        g.update_with(&mut profile, &mut cache, d, at(2800), no_probe);
        assert!(!g.pressure());

        // A smaller CPU limit on the next OS probe takes effect at once.
        let small = cache.reserve_temporary_cpu(g.targets[0] + 41 * mib).unwrap();
        g.update_with(&mut profile, &mut cache, d, at(3600), no_probe);
        assert!(g.pressure() && !g.release_pressure());
        let mut smaller = plan;
        smaller.cpu -= 100 * mib;
        g.update_with(&mut profile, &mut cache, d, at(3611), |_| smaller);
        assert_eq!(cache.cpu_limit(), smaller.cpu);
        assert!(g.needs_world_room(&cache, 0));
        drop(small);
        assert!(cache.finish(ticket, Ok(((), 1))));
    }

    #[test]
    fn scatter_keeps_strict_targets_and_cannot_pay_gpu_pressure_with_cpu() {
        let cache = Cache::<()>::new(Budget::default()).unwrap();
        let mut g = Governor {
            demand: Some(Demand::accepted(Choice::Auto, &Tier::High.settings(), false, 0)),
            targets: [100, 100],
            ..Default::default()
        };
        let _loan = cache.reserve_temporary_cpu(109).unwrap();
        assert_eq!(g.scatter_release(cache.counts(), 99), Some(10));
        assert_eq!(g.scatter_release(cache.counts(), 100), None);
        g.pressure = true;
        assert_eq!(g.scatter_release(cache.counts(), 0), None);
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
        g.pressure = true;
        assert!(!g.companion_fits(cache.counts(), 368*mib));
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
        profile.before_renderer_with(&mut cache, |paid| {
            assert_eq!(paid, [(767 * mib) as u64, 0]);
            memory::Plan::fallback()
        });
        assert!(cache.reserve_temporary_cpu(32 * mib).is_some());
        assert_eq!(profile.bytes() - cache.gpu_capacity(), 128 * mib);
        assert!(cache.owns_temporary_cpu(&held) && cache.owns_temporary_gpu(&unbuilt));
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
        assert!(!g.publish_cold(&mut profile, &mut cache, Profile::FullCity(plan), start));
        g.update_with(&mut profile, &mut cache, demand, start, no_probe);
        let loan = cache.reserve_temporary_cpu(1792 * mib).unwrap();
        let image = cache.reserve_temporary_gpu(160 * mib).unwrap();
        plan.cpu = 1536 * mib;
        plan.gpu = 1024 * mib;
        assert!(g.publish_cold(&mut profile, &mut cache, Profile::FullCity(plan), next));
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
        assert!(g.collision_lookahead().is_none());
        #[cfg(feature = "rapier-physics")]
        assert_eq!(g.collision_cpu_target(), cache.cpu_limit());
        plan.cpu = 1536 * mib;
        plan.gpu = 1024 * mib;
        g.update_with(&mut profile, &mut cache, demand, at(1000), |held| {
            assert_eq!(held, [0, (1280 * mib) as u64]);
            plan
        });
        assert!(g.pending.is_some() && g.pressure());
        assert!(g.collision_lookahead().is_none());
        #[cfg(feature = "rapier-physics")]
        assert_eq!(g.collision_cpu_target(), 0);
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
