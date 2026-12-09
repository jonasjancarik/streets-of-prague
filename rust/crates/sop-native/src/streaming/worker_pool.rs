//! One bounded source-preparation lane. Required physics and missing Source
//! constructor support precede optional close work; unrelated unconfigured
//! restore searches do not retain an unused capture reservation.
use sop_world::streaming::{Cache, Replacement, TemporaryCpu};
use std::sync::{Arc, Weak};
const PHYSICS_BYTES: usize = sop_world::tile_job::physics_budget::WORKER_BYTES;

/// Fresh ordinary Source donors retain the entire rendered publication; only
/// their absent IR Collector differs. Refined/cache/country jobs keep the
/// original recipe. TileBytes additionally authenticates these preconditions.
pub(crate) fn source_budget(source_ground:bool,capture:bool,refined:bool,facade_cache:bool,country:bool)->sop_world::tile_job::physics_budget::WorkerBudget {
    use sop_world::tile_job::physics_budget::WorkerBudget;
    if source_ground&&!capture&&!refined&&!facade_cache&&!country {WorkerBudget::SourceGround}
    else {WorkerBudget::for_facade_cache(facade_cache)}
}

#[derive(Default)]
pub(crate) struct SourceWorkerPool {
    idle: Option<Arc<TemporaryCpu>>,
    optional: Weak<TemporaryCpu>,
    required: bool,
    bootstrap: bool,
    busy: bool,
    constructor: bool,
}
impl SourceWorkerPool {
    pub(crate) fn set_constructor(&mut self,required:bool)->bool {
        let changed=self.constructor!=required;self.constructor=required;
        if !self.priority(){self.release_idle();}changed
    }
    pub(crate) fn constructor_only(&self)->bool {self.constructor&&!self.required}
    pub(crate) fn set_phase(&mut self, required: bool, bootstrap: bool, busy: bool) -> bool {
        let changed = self.required != required || self.bootstrap != bootstrap;
        self.required = required;
        self.bootstrap = bootstrap;
        self.busy = busy;
        if !self.priority() {
            self.release_idle();
        }
        changed
    }
    pub(crate) fn priority(&self) -> bool {
        self.required && !self.bootstrap || self.constructor
    }
    pub(crate) fn lent(&self) -> bool {
        self.idle.as_ref().is_some_and(|p| Arc::strong_count(p) > 1)
    }
    fn release_idle(&mut self) {
        if !self.lent() {
            self.idle = None;
        }
    }
    pub(crate) fn optional_jobs(&self) -> usize {
        usize::from(self.optional.strong_count() > 0)
    }
    #[cfg(test)]
    pub(crate) fn restore<T>(&mut self, cache: &Cache<T>, other_busy: bool) {
        self.restore_with_budget(
            cache,
            other_busy,
            sop_world::tile_job::physics_budget::WorkerBudget::Maximum,
        );
    }
    pub(crate) fn restore_with_budget<T>(
        &mut self,
        cache: &Cache<T>,
        other_busy: bool,
        budget: sop_world::tile_job::physics_budget::WorkerBudget,
    ) {
        if self
            .idle
            .as_ref()
            .is_some_and(|p| p.bytes() != budget.bytes())
            && !self.lent()
        {
            self.idle = None;
        }
        if !self.priority() {
            self.release_idle();
            return;
        }
        if self.idle.is_none() && !self.busy && !other_busy && self.optional_jobs() == 0 {
            self.idle = cache.reserve_temporary_cpu(budget.bytes()).map(Arc::new);
        }
    }
    #[cfg(any(feature = "rapier-physics", test))]
    pub(crate) fn credit(&self) -> Option<&Arc<TemporaryCpu>> {
        self.idle.as_ref()
    }
    pub(crate) fn take(&mut self) -> Option<TemporaryCpu> {
        match Arc::try_unwrap(self.idle.take()?) {
            Ok(permit) => Some(permit),
            Err(lent) => {
                self.idle = Some(lent);
                None
            }
        }
    }
    /// An already joined replacement owns its own worker permit. If an idle
    /// next-worker reservation was restored meanwhile, release that exact
    /// unshared owner before testing whether the next worker can be funded.
    pub(crate) fn replacement_room<T>(&mut self, cache: &Cache<T>, key: &Replacement, bytes: usize, permit: &TemporaryCpu, room: usize) -> bool {
        if cache.replacement_leaves_temporary_room(key, bytes, permit, room) { return true; }
        drop(self.take());
        cache.replacement_leaves_temporary_room(key, bytes, permit, room)
    }
    pub(crate) fn give_back(&mut self, permit: TemporaryCpu) {
        debug_assert!(self.idle.is_none());
        self.idle = Some(Arc::new(permit));
        if !self.priority() {
            self.release_idle();
        }
    }
    /// Ask only after required planning and actual close row/material preflight.
    /// Arc must enter the inner worker AND its completion; Weak retains the
    /// shared slot after an outer task/caller is cancelled or reset.
    pub(crate) fn reserve_optional<T>(
        &mut self,
        cache: &Cache<T>,
        bytes: usize,
    ) -> Option<Arc<TemporaryCpu>> {
        if self.required
            || self.constructor
            || self.bootstrap
            || self.busy
            || self.lent()
            || self.optional_jobs() != 0
            || bytes > PHYSICS_BYTES
        {
            return None;
        }
        self.release_idle();
        let permit = Arc::new(cache.reserve_temporary_cpu(bytes)?);
        self.optional = Arc::downgrade(&permit);
        Some(permit)
    }
    /// Source tile cars are an actual startup dependency, after accepted
    /// World preparation and before population construction. Use the same one
    /// optional worker slot/Cache ledger; only its bootstrap exclusion differs.
    pub(crate) fn reserve_parking<T>(&mut self,cache:&Cache<T>,bytes:usize)->Option<Arc<TemporaryCpu>>{
        if self.required||self.constructor||self.busy||self.lent()||self.optional_jobs()!=0||bytes>PHYSICS_BYTES{return None;}
        self.release_idle();
        let permit=Arc::new(cache.reserve_temporary_cpu(bytes)?);
        self.optional=Arc::downgrade(&permit);Some(permit)
    }
    pub(crate) fn idle_bytes(&self) -> usize {
        if self.lent() {
            0
        } else {
            self.idle.as_ref().map_or(0, |p| p.bytes())
        }
    }
    pub(crate) fn lent_bytes(&self) -> usize {
        if self.lent() {
            self.idle.as_ref().map_or(0, |p| p.bytes())
        } else {
            0
        }
    }
    pub(crate) fn optional_bytes(&self) -> usize {
        self.optional.upgrade().map_or(0, |p| p.bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Demand, TileId};
    const MIB: usize = 1024 * 1024;
    #[test]
    fn completed_constructor_hands_the_same_lane_back_to_normal_capture_without_refunding_live_work() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let cache=cache();let held=cache.reserve_temporary_cpu(100*MIB).unwrap();
        let mut pool=SourceWorkerPool::default();pool.set_phase(false,true,false);pool.set_constructor(true);
        pool.restore_with_budget(&cache,false,WorkerBudget::SourceGround);
        let old_worker=pool.credit().unwrap().clone();let before=cache.counts().cpu_bytes;
        pool.set_constructor(false);pool.set_phase(true,false,false);
        pool.restore_with_budget(&cache,false,WorkerBudget::Generated);
        assert!(pool.take().is_none());assert_eq!(cache.counts().cpu_bytes,before);
        drop(old_worker);pool.restore_with_budget(&cache,false,WorkerBudget::Generated);
        assert_eq!(pool.idle_bytes(),WorkerBudget::Generated.bytes());
        assert_eq!(cache.counts().cpu_bytes,100*MIB+WorkerBudget::Generated.bytes());
        pool.set_phase(false,false,false);assert_eq!(pool.idle_bytes(),0);
        drop(held);assert_eq!(cache.counts().cpu_bytes,0);
    }
    #[test]
    fn continue_constructor_support_fits_actual_headroom_without_capturing_or_waiving_publication() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let mut cache=Cache::new(Budget{tiles:2,jobs:1,cpu_bytes:2*1024*MIB,gpu_bytes:1}).unwrap();
        let held=cache.reserve_temporary_cpu(1_769_433_313).unwrap();
        assert_eq!(cache.cpu_headroom(),378_050_335);
        assert!(cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).is_none());
        let recipe=source_budget(true,false,false,false,false);
        assert_eq!(recipe,WorkerBudget::SourceGround);
        assert_eq!(recipe.bytes(),WorkerBudget::Generated.bytes()-64*MIB);
        cache.reconcile([TileId(52,58),TileId(53,58)].map(|tile|Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false})).unwrap();
        let mut pool=SourceWorkerPool::default();pool.set_phase(false,true,false);
        assert!(!pool.priority(),"unrelated unconfigured search keeps its old policy");
        assert!(pool.set_constructor(true));assert!(pool.priority());
        pool.restore_with_budget(&cache,false,recipe);
        assert_eq!(pool.idle_bytes(),318_767_104);
        assert!(pool.reserve_optional(&cache,1).is_none());
        assert!(pool.reserve_parking(&cache,1).is_none());
        let detached=pool.credit().unwrap().clone();
        pool.set_constructor(false);pool.restore_with_budget(&cache,false,recipe);
        assert_eq!(pool.lent_bytes(),recipe.bytes(),"cancelled constructor cannot refund a live worker");
        drop(detached);pool.restore_with_budget(&cache,false,recipe);
        assert_eq!(cache.cpu_headroom(),378_050_335);
        pool.set_constructor(true);
        for bytes in [16_728_261,18_206_494] {
            pool.restore_with_budget(&cache,false,recipe);
            let permit=pool.take().expect("actual Source donor worker funded");
            let ticket=cache.requests_admitted(0,|_,_|true)[0];
            // Same conservative publication order: full worker remains paid
            // while Cache admits the complete measured retained payload.
            assert!(cache.finish(ticket,Ok(((),bytes))));drop(permit);
        }
        assert_eq!(cache.counts().collision_ready,2);
        assert_eq!(cache.counts().cpu_bytes,1_769_433_313+16_728_261+18_206_494);
        assert!(pool.set_constructor(false));assert!(!pool.priority());
        pool.restore_with_budget(&cache,false,recipe);assert_eq!(pool.idle_bytes(),0);
        cache.reconcile([]).unwrap();drop(held);assert_eq!(cache.counts().cpu_bytes,0);
        for flags in [(false,false,false,false,false),(true,true,false,false,false),(true,false,true,false,false),(true,false,false,false,true)] {
            assert_eq!(source_budget(flags.0,flags.1,flags.2,flags.3,flags.4),WorkerBudget::Generated);
        }
        assert_eq!(source_budget(true,false,false,true,false),WorkerBudget::Maximum);
        eprintln!("Continue actual Cache boundary: full={} ordinary={} missing_retained=[16728261,18206494] pool_metadata={}B",WorkerBudget::Generated.bytes(),recipe.bytes(),std::mem::size_of::<SourceWorkerPool>());
    }
    fn cache() -> Cache<()> {
        Cache::new(Budget {
            tiles: 3,
            jobs: 2,
            cpu_bytes: 768 * MIB,
            gpu_bytes: 1,
        })
        .unwrap()
    }
    #[test]
    fn joined_replacement_releases_only_unshared_duplicate_worker_credit() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let worker = WorkerBudget::Generated.bytes();
        let mut cache = Cache::new(Budget { tiles: 1, jobs: 1, cpu_bytes: worker * 2 + 64, gpu_bytes: 1 }).unwrap();
        cache.reconcile([Demand { tile: TileId(0,0), priority: 0, required: true, cpu_required: true, gpu_requested: true }]).unwrap();
        let old = cache.requests()[0];
        assert!(cache.finish(old, Ok(((), 32))));
        assert!(cache.coarse_ready(old, 0));
        let key = cache.begin_replacement(old, 0).unwrap();
        let candidate = cache.reserve_temporary_cpu(worker).unwrap();
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(true, false, false);
        pool.restore_with_budget(&cache, false, WorkerBudget::Generated);
        let loan = pool.credit().unwrap().clone();
        assert!(!pool.replacement_room(&cache, &key, 48, &candidate, worker + 32));
        assert_eq!(pool.lent_bytes(), worker, "a live owner cannot be refunded");
        drop(loan);
        assert!(pool.replacement_room(&cache, &key, 48, &candidate, worker + 32));
        assert_eq!(pool.idle_bytes(), 0);
        assert!(cache.replacement_leaves_temporary_room(&key, 48, &candidate, worker + 32), "includes retained old picture");
    }
    #[test]
    fn actual_bus_plain_credit_fits_and_old_loan_survives_recipe_change() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let cache = cache();
        let _actual = cache.reserve_temporary_cpu(417_493_446).unwrap();
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(true, false, false);
        pool.restore_with_budget(&cache, false, WorkerBudget::Generated);
        assert_eq!(pool.idle_bytes(), WorkerBudget::Generated.bytes());
        let loan = pool.credit().unwrap().clone();
        let held = cache.counts().cpu_bytes;
        pool.restore_with_budget(&cache, false, WorkerBudget::Maximum);
        assert!(pool.take().is_none());
        assert_eq!(cache.counts().cpu_bytes, held);
        drop(loan);
        pool.restore_with_budget(&cache, false, WorkerBudget::Maximum);
        assert_eq!(pool.idle_bytes(), 0);
        assert_eq!(cache.counts().cpu_bytes, 417_493_446);
        pool.set_phase(false, false, false);
        pool.restore_with_budget(&cache, false, WorkerBudget::Generated);
        assert_eq!(
            pool.idle_bytes(),
            0,
            "enabled physics alone cannot retain an idle capture recipe"
        );
    }
    #[test]
    fn restore_keeps_search_room_then_normal_retirement_returns_required_credit() {
        let mut cache = cache();
        let _scene = cache.reserve_temporary_cpu(96 * MIB).unwrap();
        let _other_actual_receipt = cache.reserve_temporary_cpu(248_163_882).unwrap();
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(false, true, false);
        pool.restore(&cache, false);
        assert_eq!(
            pool.idle_bytes(),
            0,
            "unconfigured restore must not preclaim384MiB"
        );
        cache
            .reconcile([
                Demand { cpu_required: false, gpu_requested: true,
                    tile: TileId(0, 0),
                    priority: 0,
                    required: true,
                },
                Demand { cpu_required: false, gpu_requested: true,
                    tile: TileId(1, 0),
                    priority: 2000,
                    required: false,
                },
            ])
            .unwrap();
        for ticket in cache.requests() {
            assert!(cache.finish(
                ticket,
                Ok((
                    (),
                    if ticket.tile == TileId(0, 0) {
                        24 * MIB
                    } else {
                        96 * MIB
                    }
                ))
            ));
        }
        pool.set_phase(true, false, false);
        pool.restore(&cache, false);
        assert!(
            pool.credit().is_none(),
            "required cook waits before real optional retirement"
        );
        let retired = cache
            .reconcile([Demand { cpu_required: false, gpu_requested: true,
                tile: TileId(0, 0),
                priority: 0,
                required: true,
            }])
            .unwrap();
        assert_eq!(retired.len(), 1);
        assert_eq!(retired[0].tile, TileId(1, 0));
        assert!(cache.resident(TileId(0, 0)).unwrap().payload.is_some());
        pool.restore(&cache, false);
        assert_eq!(pool.idle_bytes(), PHYSICS_BYTES);
        let escaped = pool.credit().unwrap().clone();
        let before = cache.counts().cpu_bytes;
        pool.set_phase(false, true, true);
        assert_eq!(pool.lent_bytes(), PHYSICS_BYTES);
        assert!(pool.take().is_none());
        assert_eq!(cache.counts().cpu_bytes, before);
        drop(escaped);
        pool.set_phase(false, true, false);
        assert_eq!(pool.idle_bytes(), 0);
        assert_eq!(cache.counts().cpu_bytes, before - PHYSICS_BYTES);
    }
    #[test]
    fn detached_optional_inner_worker_keeps_credit_and_blocks_required_reuse() {
        let cache = cache();
        let mut pool = SourceWorkerPool::default();
        let outer = pool.reserve_optional(&cache, 64 * MIB).unwrap();
        let inner = outer.clone();
        drop(outer);
        assert_eq!(pool.optional_jobs(), 1);
        assert_eq!(pool.optional_bytes(), 64 * MIB);
        assert!(pool.reserve_optional(&cache, 64 * MIB).is_none());
        pool.set_phase(true, false, false);
        pool.restore(&cache, false);
        assert!(
            pool.credit().is_none(),
            "unacknowledged inner work owns the shared lane"
        );
        assert_eq!(cache.counts().cpu_bytes, 64 * MIB);
        drop(inner);
        pool.restore(&cache, false);
        assert_eq!(pool.optional_jobs(), 0);
        assert_eq!(pool.idle_bytes(), PHYSICS_BYTES);
        let permit = pool.take().unwrap();
        assert_eq!(permit.bytes(), PHYSICS_BYTES);
        pool.give_back(permit);
        pool.set_phase(false, false, false);
        assert_eq!(cache.counts().cpu_bytes, 0);
        assert!(pool.reserve_optional(&cache, PHYSICS_BYTES + 1).is_none());
    }
    #[cfg(feature = "rapier-physics")]
    #[test]
    fn actual_police_restore_search_then_cook_releases_optional_worker_room() {
        use crate::native_physics_main::{DT, LegacyHatchRole, MapScope, State};
        use sop_world::{
            AssetSource, MapIndex,
            native_bins::Catalogue,
            streaming::{Coverage, NearbyTiles},
            tile_job::{PreparedTile, TileBytes},
            tile_sources::TileSources,
        };
        struct Files(std::path::PathBuf);
        impl AssetSource for Files {
            async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
                Ok(std::fs::read(self.0.join(path))?)
            }
        }
        fn ready<T>(f: impl std::future::Future<Output = T>) -> T {
            let mut f = std::pin::pin!(f);
            let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
            match f.as_mut().poll(&mut cx) {
                std::task::Poll::Ready(v) => v,
                _ => panic!("synchronous file source"),
            }
        }
        let files = Files(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"),
        );
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let coverage = Arc::new(Coverage::new(&index));
        let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let catalogue = Arc::new(
            Catalogue::decode(
                index.clone(),
                &ready(files.read("street-furniture.json")).unwrap(),
                &ready(files.read("lamps.bin.gz")).unwrap(),
            )
            .unwrap(),
        );
        let mut cache = Cache::<PreparedTile>::new(Budget {
            tiles: 49,
            jobs: 2,
            cpu_bytes: 768 * MIB,
            gpu_bytes: 512 * MIB,
        })
        .unwrap();
        let scope = MapScope::prepare(
            index.clone(),
            coverage.clone(),
            Some(sources.clone()),
            catalogue.clone(),
            &cache,
        )
        .unwrap();
        let _other_receipt = cache
            .reserve_temporary_cpu(248_163_882 - scope.bytes())
            .unwrap();
        let target = [-4191.708683119387, 2248.0276864637276];
        let car = sop_core::driving::Car::new(-4198.7807354, 2246.6927176, -1.53522);
        let home = coverage.at([car.x, car.y]).unwrap();
        assert_eq!(home, TileId(52, 61));
        let mut nearby = NearbyTiles::new(64).unwrap();
        coverage.around(target, 150., &mut nearby).unwrap();
        let search: Vec<_> = nearby
            .entries()
            .iter()
            .map(|(_, tile)| Demand { cpu_required: false, gpu_requested: true,
                tile: *tile,
                priority: 0,
                required: true,
            })
            .collect();
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(false, true, false);
        pool.restore(&cache, false);
        assert_eq!(pool.idle_bytes(), 0);
        cache.reconcile(search).unwrap();
        while !crate::native_restore_readiness::ready(&cache, &coverage, target, &mut nearby)
            .unwrap()
        {
            let requests = cache.requests();
            assert!(
                !requests.is_empty(),
                "actual restore search must progress within768MiB"
            );
            for ticket in requests {
                let bytes = ready(TileBytes::fetch(&files, &index, ticket.tile)).unwrap();
                let tile = if ticket.tile == home {
                    bytes.build_r1(
                        index.clone(),
                        Some(sources.clone()),
                        Some(catalogue.clone()),
                        || false,
                    )
                } else {
                    bytes.build_with_sources_and_coverage_and_bins(
                        index.clone(),
                        Some(sources.clone()),
                        &[],
                        Some(catalogue.clone()),
                        || false,
                    )
                }
                .unwrap();
                let cost = tile.cpu_budget_bytes;
                assert!(cache.finish(ticket, Ok((tile, cost))));
                assert!(
                    cache.resident(ticket.tile).unwrap().payload.is_some(),
                    "actual search World must fit before coarse acknowledgement"
                );
                assert!(cache.coarse_ready(ticket, 0));
            }
        }
        let search_bytes = cache.counts().cpu_bytes;
        assert!(
            search_bytes + PHYSICS_BYTES > 768 * MIB,
            "the old eager384MiB must genuinely prevent this actual search"
        );
        let world = cache
            .resident(home)
            .unwrap()
            .payload
            .as_ref()
            .unwrap()
            .world
            .clone();
        let matrix = sop_core::presentation::car_transform(
            &car,
            &sop_core::support::Support::default(),
            world.as_ref(),
        )
        .unwrap()
        .render_matrix_f64()
        .to_cols_array_2d();
        let mut state = State::new(true);
        assert!(!state.needs_cpu_preparation(&cache));
        state
            .configure(
                2,
                scope,
                Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap()),
                &car,
                LegacyHatchRole::NullControl,
                &cache,
            )
            .unwrap();
        state.refresh_demands(matrix).unwrap();
        assert!(state.needs_cpu_preparation(&cache));
        // Same live cache ticket path: required Scene/support owners survive;
        // search-only worlds retire before the cook's conservative384MiB.
        cache.reconcile(state.demands().iter().copied()).unwrap();
        pool.set_phase(true, false, false);
        pool.restore(&cache, false);
        assert_eq!(pool.idle_bytes(), PHYSICS_BYTES);
        let work = state
            .plan_with_worker_credit(&cache, 0, pool.credit())
            .unwrap()
            .unwrap();
        assert!(state.complete(&cache, work.prepare()).unwrap());
        state.synchronize(&cache).unwrap();
        assert!(state.ready());
        assert!(
            state
                .begin_fixed(2, DT, &car, LegacyHatchRole::NullControl, matrix, &cache)
                .unwrap()
        );
        assert!(
            state
                .finish_fixed(2, DT, &car, LegacyHatchRole::NullControl, matrix)
                .unwrap()
        );
        pool.set_phase(state.needs_cpu_preparation(&cache), false, false);
        assert_eq!(pool.idle_bytes(), 0);
        let close = pool.reserve_optional(&cache, 64 * MIB).unwrap();
        eprintln!(
            "actual R17 target {target:?}: search_tiles={} search_cpu={search_bytes}, prepared_cpu={}, close_credit={}, cook_credit=0, cap={}",
            nearby.entries().len(),
            cache.counts().cpu_bytes,
            close.bytes(),
            768 * MIB
        );
        assert!(cache.counts().cpu_bytes <= 768 * MIB);
    }
}
