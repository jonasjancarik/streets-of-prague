//! Precompute parking-ground donors during cold renderer initialization.
//! Neighbours are hints, never World residents. Only the normal admission
//! path may ask for one, on its own ticket, after the renderer is ready.
use super::*;
use sop_world::{
    ground_work::Profile,
    streaming::{Demand, Preparation, TemporaryCpu},
    tile_job::physics_budget::WORKER_BYTES,
};
use std::mem::size_of;

const MAX: usize = CPU_WORLDS - 9; // at least nine initial homes, never additional residents
pub(crate) struct Finished {
    pub job: Preparation,
    pub result: Result<PreparedTile, String>,
    pub worker: TemporaryCpu,
    pub map: Option<Arc<crate::native_physics_main::MapScope>>,
    pub work: Profile,
}

type Staged = [Option<Box<Finished>>; MAX];

pub(super) struct Donors {
    active: bool,
    handoff: Option<Instant>,
    wanted: [Option<TileId>; MAX],
    staged: Staged,
}

impl Default for Donors {
    fn default() -> Self {
        Self {
            active: false,
            handoff: None,
            wanted: [None; MAX],
            staged: [const { None }; MAX],
        }
    }
}

impl Donors {
    pub(super) fn plan(
        &mut self,
        coverage: &Coverage,
        index: &MapIndex,
        ring: &[Demand],
        point: [f64; 2],
        limit: usize,
        radius: f64,
    ) {
        // No wider search when the accepted preset only supports the
        // mandatory ring. Prioritize neighbours shared by multiple homes.
        if ring.len() <= 9 || ring.len() > 25 {
            return;
        }
        self.active = true;
        let mut rows = [(TileId(0, 0), 0u8); MAX];
        let mut len = 0;
        for home in ring {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let (Some(i), Some(j)) =
                        (home.tile.0.checked_add(dx), home.tile.1.checked_add(dy))
                    else {
                        continue;
                    };
                    let tile = TileId(i, j);
                    if !coverage.contains_tile(tile) || ring.iter().any(|r| r.tile == tile) {
                        continue;
                    }
                    if let Some((_, count)) = rows[..len].iter_mut().find(|r| r.0 == tile) {
                        *count += 1;
                    } else if len < rows.len() {
                        rows[len] = (tile, 1);
                        len += 1;
                    }
                }
            }
        }
        rows[..len].sort_unstable_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| index.source_tile_order(point, a.0, b.0))
        });
        // An actor just beyond a visible tile can need that tile's
        // neighbour as well. Use only the extra CPU-world capacity. The
        // original support list stays first and is unchanged for every
        // cache size. These are private loans, never new actor interests.
        let first = len;
        if limit > 49
            && first < limit.saturating_sub(ring.len())
            && radius.is_finite()
            && radius > 0.
        {
            for n in 0..first {
                let home = rows[n].0;
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        let (Some(i), Some(j)) = (home.0.checked_add(dx), home.1.checked_add(dy))
                        else {
                            continue;
                        };
                        let tile = TileId(i, j);
                        let centre = [
                            (f64::from(i) + 0.5) * index.tile - index.origin[0],
                            (f64::from(j) + 0.5) * index.tile - index.origin[1],
                        ];
                        if len == rows.len()
                            || !coverage.contains_tile(tile)
                            || ring.iter().any(|r| r.tile == tile)
                            || rows[..len].iter().any(|r| r.0 == tile)
                            || !worker_pool::near_source(
                                point,
                                centre,
                                // Match the footprint of a current or predicted city actor.
                                index.tile + 2. * CITY_SUPPORT_HALF,
                                radius + 2. * index.tile,
                            )
                        {
                            continue;
                        }
                        rows[len] = (tile, 0);
                        len += 1;
                    }
                }
            }
            rows[first..len].sort_unstable_by(|a, b| index.source_tile_order(point, a.0, b.0));
        }
        for (slot, row) in self
            .wanted
            .iter_mut()
            .zip(rows[..len].iter().take(limit.saturating_sub(ring.len())))
        {
            *slot = Some(row.0);
        }
    }
    pub(super) fn more(&self) -> bool {
        self.wanted.iter().any(Option::is_some)
    }
    pub(super) fn next(&mut self) -> Option<TileId> {
        self.wanted.iter_mut().find_map(Option::take)
    }
    // The parking ring expands just after the first picture. Give already
    // paid results one bounded window for those normal live requests.
    // Never dispatch more speculative work or renew the window on a hit.
    fn handoff(
        &mut self,
        now: Instant,
        room: bool,
        auto_expansion: bool,
        retire: impl FnOnce(Staged),
    ) {
        if !self.active {
            return;
        }
        self.wanted.fill(None);
        let start = *self.handoff.get_or_insert(now);
        let elapsed = now.saturating_duration_since(start).as_secs();
        // Memory pressure needs the credit now. Natural expiry only needs
        // to make the sources unavailable before the next request.
        if !room {
            self.clear();
            return;
        }
        if elapsed >= 45 || (elapsed >= 8 && !auto_expansion) {
            retire(std::mem::take(self).staged);
            return;
        }
        // Auto can finish measuring High well after the first parking pass.
        // Keep only already-paid work within one worker's worth of spare
        // capacity, in the original shared-neighbour priority order.
        if elapsed >= 8 {
            let mut left = WORKER_BYTES;
            let mut excess = None;
            for (index, slot) in self.staged.iter_mut().enumerate() {
                if let Some(done) = slot {
                    if let Some(rest) = left.checked_sub(done.worker.bytes()) {
                        left = rest;
                    } else {
                        let batch = excess.get_or_insert_with(|| [const { None }; MAX]);
                        batch[index] = slot.take();
                    }
                }
            }
            if let Some(batch) = excess {
                retire(batch);
            }
        }
        if self.staged.iter().all(Option::is_none) {
            self.clear();
        }
    }
    // The first shared neighbours have the highest reuse probability.
    // Return only as many completed loans as the shortfall needs. A
    // transient reserve must not discard every already-captured street.
    fn trim_for_workers<T>(&mut self, cache: &Cache<T>) -> usize {
        let start = cache.cpu_headroom();
        for row in self.staged.iter_mut().rev() {
            if cache.cpu_headroom() >= 2 * WORKER_BYTES { break; }
            *row = None;
        }
        // Do not refill the just-released slots in this startup.
        self.wanted.fill(None);
        if self.staged.iter().all(Option::is_none) { self.clear(); }
        cache.cpu_headroom().saturating_sub(start)
    }

    pub(super) fn clear(&mut self) {
        if self.active {
            *self = Self::default();
        }
    }
    pub(super) fn captured(&self, id: TileId) -> bool {
        self.active && self.staged.iter().flatten().any(|row| {
            row.job.ticket().tile == id && row.result.as_ref()
                .is_ok_and(|tile| tile.physics.as_ref().is_ok_and(Option::is_some))
        })
    }
    pub(super) fn take(
        &mut self,
        id: TileId,
        profile: Profile,
        index: &Arc<MapIndex>,
        loan: &TemporaryCpu,
    ) -> Option<PreparedTile> {
        let row = self
            .staged
            .iter_mut()
            .find(|s| s.as_ref().is_some_and(|s| s.job.ticket().tile == id))?
            .take()?;
        let p = row.result.ok()?;
        if row.work != profile
            || !loan.same_cache_as(&row.worker)
            || loan.bytes() < p.cpu_budget_bytes
            || !Arc::ptr_eq(&p.world.index, index)
        {
            return None;
        }
        // The freshly reserved live worker now covers the whole output.
        Some(p)
    }
}
impl Streaming {
    pub(super) fn trim_cold_support(&mut self) {
        if self.donors.active && self.cache.cpu_headroom() < 2 * WORKER_BYTES {
            let released = self.donors.trim_for_workers(&self.cache);
            self.source.trace.span("cold_support_release", Instant::now(), Some(released));
        }
    }

    pub(super) fn donor_room(&self) -> bool {
        self.memory.collision_lookahead().is_some()
            && self.cache.cpu_headroom() >= 2 * WORKER_BYTES
            && self.memory.below_targets(
                self.cache.counts(),
                self.gpu_profile
                    .bytes()
                    .saturating_sub(self.cache.gpu_capacity()),
            )
            && !self.cache.residents().any(|r| r.cpu_rejection.is_some())
    }

    pub(crate) fn handoff_donors(
        &mut self,
        now: Instant,
        game: &sop_core::play::Game,
        runtime: &tokio::runtime::Runtime,
    ) {
        if self.donors.active {
            self.trim_cold_support();
            let room = self.donor_room();
            let auto = self.memory.auto_expansion();
            // The first trim brings the sum below WORKER_BYTES. Live handoff
            // never appends more entries, so the trial runs at most once.
            static DRIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if room && auto && game.driving && !self.scatter_pending && self.load_now_target.is_none()
                && *DRIVE.get_or_init(|| std::env::var_os("SOP_DRIVE_DONORS").as_deref() == Some(std::ffi::OsStr::new("1")))
                && self.donors.handoff.is_some_and(|start|
                    (8..45).contains(&now.saturating_duration_since(start).as_secs()))
                && self.donors.staged.iter().flatten().map(|r| r.worker.bytes()).sum::<usize>() > WORKER_BYTES
            {
                let p = [game.car.x, game.car.y];
                if let Some(q) = drive_retention::project(p, [game.car.vx, game.car.vy], self.index.tile)
                    && let (Some(a), Some(b)) = (self.coverage.at(p), self.coverage.at(q))
                    && a != b
                {
                    drive_retention::prefer(&mut self.donors.staged, [a.0,a.1], [b.0,b.1], |row| {
                        let id = row.as_ref()?.job.ticket().tile;
                        Some([id.0,id.1])
                    });
                    tracing::debug!(target:"sop_native::road",from=?a,to=?b,"driving startup cache trim");
                }
            }
            self.donors.handoff(now, room, auto, |expired| {
                let count = expired.iter().flatten().count();
                if count == 0 { return; }
                let bytes: usize = expired.iter().flatten().map(|t| t.worker.bytes()).sum();
                // Each result owns its original CPU loan until its final drop.
                // Share the single retirement slot with normal tile releases.
                let busy = self.reclaim_job.as_ref().is_some_and(|job| !job.is_finished());
                let charge = size_of::<Staged>() + 2048;
                if !busy && let Some(meta) = self.cache.reserve_temporary_cpu(charge) {
                    tracing::debug!(target:"sop_native::residency", count, bytes, "startup tiles retired");
                    self.reclaim_job = Some(runtime.spawn_blocking(move || {
                        let _release = crate::native_cpu_phase("release_startup");
                        drop(expired);
                        drop(meta);
                    }));
                } else {
                    tracing::debug!(target:"sop_native::residency", count, bytes, "startup tiles retired inline");
                    drop(expired);
                }
            });
        }
    }

    pub(super) fn check_live_donors(
        &mut self,
        now: Instant,
        game: &sop_core::play::Game,
        runtime: &tokio::runtime::Runtime,
    ) {
        if self.donors.handoff.is_some() {
            self.handoff_donors(now, game, runtime);
        }
    }

    pub(crate) fn complete_donor(&mut self, mut row: Box<Finished>, pending: bool) {
        let t = row.job.ticket();
        if !self.cache.owns_temporary_cpu(&row.worker) || !self.cache.finish_preparation(&row.job) {
            return;
        }
        self.physics_jobs.remove(&t);
        if pending
            && self.donors.active
            && self.donors.handoff.is_none()
            && self.memory.collision_lookahead().is_some()
            && self.cache.resident(t.tile).is_none()
            && let Some(map) = &row.map
            && self.map_scope.as_ref().is_some_and(|s| Arc::ptr_eq(s, map))
            && let Ok(p) = &row.result
            && Arc::ptr_eq(&self.index, &p.world.index)
            && p.world
                .tiles
                .first()
                .is_some_and(|m| TileId(m.metadata.i, m.metadata.j) == t.tile)
            && let Some(bytes) = p.cpu_budget_bytes.checked_add(size_of::<Finished>())
            && bytes <= row.worker.bytes()
            && row.worker.shrink_to(bytes).is_ok()
            && self.cache.cpu_headroom() >= 2 * WORKER_BYTES
            && self.memory.below_targets(
                self.cache.counts(),
                self.gpu_profile.bytes() - self.cache.gpu_capacity(),
            )
            && let Some(slot) = self.donors.staged.iter_mut().find(|s| s.is_none())
        {
            *slot = Some(row);
        } else {
            drop(row);
        }
        self.restore_r1_worker();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::AssetSource;
    use std::{
        path::PathBuf,
        task::{Context, Poll, Waker},
    };
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(p))?)
        }
        async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
            match std::fs::read(self.0.join(p)) {
                Ok(v) => Ok(Some(v)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        }
    }
    fn ready<F: std::future::Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(v) => v,
            _ => panic!("local files"),
        }
    }
    fn city() -> (Files, Arc<MapIndex>) {
        let files =
            Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        (files, index)
    }
    #[test]
    fn lidicka_initial_homes_stay_separate_from_private_support() {
        let (_, index) = city();
        let coverage = Coverage::new(&index);
        let point = [-4067.087063042185, 1440.1374726324439];
        let seed = coverage.at(point).unwrap();
        let ring = cold_player_ring(&coverage, point, seed, &index, 380., 49).unwrap();
        assert_eq!(ring.len(), 16);
        let plan = |limit| {
            let mut d = Donors::default();
            d.plan(&coverage, &index, &ring, point, limit, 380.);
            std::iter::from_fn(|| d.next()).collect::<Vec<_>>()
        };
        let ids = plan(49);
        assert_eq!(ids.len(), 20);
        assert_eq!(plan(19), ids[..3]);
        assert!(plan(16).is_empty());
        assert!(ids.iter().all(|t| !ring.iter().any(|r| r.tile == *t)));
        assert_eq!(
            ids.iter().collect::<std::collections::BTreeSet<_>>().len(),
            20
        );
        for id in [
            TileId(52, 55),
            TileId(51, 55),
            TileId(54, 55),
            TileId(55, 58),
            TileId(50, 56),
            TileId(50, 57),
            TileId(51, 60),
            TileId(54, 60),
        ] {
            assert!(ids.contains(&id));
        }
    }
    #[test]
    fn extended_support_uses_only_spare_world_slots_after_the_first_border() {
        let (_, index) = city();
        let coverage = Coverage::new(&index);
        let point = [-4067.087063042185, 1440.1374726324439];
        let seed = coverage.at(point).unwrap();
        let plan = |point, seed, radius, limit| {
            let ring = cold_player_ring(&coverage, point, seed, &index, radius, limit).unwrap();
            let mut donors = Donors::default();
            donors.plan(&coverage, &index, &ring, point, limit, radius);
            let mut ids = Vec::new();
            while let Some(tile) = donors.next() {
                assert!(coverage.contains_tile(tile));
                assert!(!ids.contains(&tile) && !ring.iter().any(|r| r.tile == tile));
                ids.push(tile);
            }
            assert!(ids.len() + ring.len() <= limit);
            ids
        };
        let point = [-4066.2217986356804, 1435.133178680797];
        let small = plan(point, seed, 400., 49);
        let large = plan(point, seed, 400., CPU_WORLDS);
        assert!(large.starts_with(&small));
        for id in [
            TileId(56, 57),
            TileId(56, 59),
            TileId(56, 60),
            TileId(54, 61),
            TileId(51, 61),
            TileId(49, 57),
        ] {
            assert!(large.contains(&id), "{id:?}");
        }
        assert!(!large.contains(&TileId(56, 61)));
        assert!(!plan(point, seed, 380., CPU_WORLDS).contains(&TileId(56, 60)));
        for delta in [[-400., 300.], [350., -280.], [125., 125.]] {
            let p = [point[0] + delta[0], point[1] + delta[1]];
            let seed = coverage.at(p).unwrap();
            for radius in [200., 400., 500.] {
                let base = plan(p, seed, radius, 49);
                assert!(plan(p, seed, radius, CPU_WORLDS).starts_with(&base));
            }
        }
    }

    #[test]
    fn captured_neighbor_keeps_real_collision_without_publishing_a_private_ticket() {
        let Some(root) = std::env::var_os("SOP_SURVEY_DATA") else { return };
        let files = Files(PathBuf::from(root));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let id = TileId(61, 64);
        let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
        let bins = Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
        let work = Profile::NativeFullCityCache49;
        let tile = ready(TileBytes::fetch(&files, &index, id)).unwrap()
            .with_ground_work(work)
            .build_r1(index.clone(), Some(sources), Some(bins), || false).unwrap();
        let bytes = tile.cpu_budget_bytes;
        let capture = Arc::downgrade(tile.physics.as_ref().unwrap().as_ref().unwrap());
        let mut cache = Cache::<PreparedTile>::new(Budget::default()).unwrap();
        let job = cache.claim_preparation(id, 0).unwrap();
        assert!(cache.finish_preparation(&job));
        let worker = cache.reserve_temporary_cpu(bytes + size_of::<Finished>()).unwrap();
        let mut donors = Donors::default();
        donors.staged[0] = Some(Box::new(Finished { job, result: Ok(tile), worker, map: None, work }));
        donors.active = true;
        assert!(donors.captured(id));
        assert!(!donors.captured(TileId(id.0 + 1, id.1)));
        let loan = cache.reserve_temporary_cpu(bytes).unwrap();
        let staged = donors.take(id, work, &index, &loan).unwrap();
        assert!(!donors.captured(id));
        assert!(Arc::ptr_eq(staged.physics.as_ref().unwrap().as_ref().unwrap(), &capture.upgrade().unwrap()));
        assert!(cache.resident(id).is_none());
        assert_eq!(cache.counts().cpu_bytes, bytes);
        // A joined worker charges this output once. There is deliberately
        // no room to reserve a second copy of this exact World and source.
        cache.reconcile([Demand { tile: id, priority: 0, required: false,
            gpu_requested: true, cpu_required: false }]).unwrap();
        let ticket = cache.requests()[0];
        let pressure = cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();
        let done = crate::native_physics_io::TileFinished::joined_build(
            ticket, Ok(staged), loan, None,
        );
        assert_eq!(done.publish(&mut cache), (ticket, true));
        let current = cache.resident(id).unwrap().payload.as_ref().unwrap();
        assert!(Arc::ptr_eq(current.physics.as_ref().unwrap().as_ref().unwrap(), &capture.upgrade().unwrap()));
        assert_eq!(cache.cpu_headroom(), 0);
        drop(pressure);
        assert_eq!(cache.counts().cpu_bytes, bytes);
        cache.reconcile([]).unwrap();
        if cache.resident(id).is_some() {
            assert!(cache.retire_optional_for_replacement(ticket));
        }
        assert!(capture.upgrade().is_none());
        assert_eq!(cache.counts().cpu_bytes, 0);
    }

    #[test]
    fn joined_visual_tile_keeps_its_paid_output_when_the_cache_is_full() {
        let (files, index) = city();
        let id = TileId(52, 55);
        let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
        let tile = ready(TileBytes::fetch(&files, &index, id)).unwrap()
            .build_with_sources(index, Some(sources)).unwrap();
        assert!(tile.physics.as_ref().is_ok_and(Option::is_none));
        let digest = tile.source_digest;
        let bytes = tile.cpu_budget_bytes;
        let mut cache = Cache::<PreparedTile>::new(Budget::default()).unwrap();
        cache.reconcile([Demand { tile: id, priority: 0, required: true,
            cpu_required: false, gpu_requested: true }]).unwrap();
        let ticket = cache.requests()[0];
        let worker = cache.reserve_temporary_cpu(bytes + 1024).unwrap();
        let pressure = cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();
        let done = crate::native_physics_io::TileFinished::joined_build(ticket, Ok(tile), worker, None);
        assert_eq!(cache.cpu_headroom(), 1024);
        assert_eq!(done.publish(&mut cache), (ticket, true));
        let held = cache.resident(id).unwrap();
        assert_eq!(held.payload.as_ref().unwrap().source_digest, digest);
        assert!(held.cpu_rejection.is_none());
        assert_eq!(cache.cpu_headroom(), 1024);
        drop(pressure);
        assert_eq!(cache.counts().cpu_bytes, bytes);
    }

    #[test]
    fn actual_private_tile_is_one_shot_with_matching_map_profile_and_cache_loan() {
        let (files, index) = city();
        let id = TileId(52, 55);
        let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
        let build = || {
            ready(TileBytes::fetch(&files, &index, id))
                .unwrap()
                .build_with_sources(index.clone(), Some(sources.clone()))
                .unwrap()
        };
        let mut cache = Cache::<PreparedTile>::new(Budget::default()).unwrap();
        let other = Cache::<PreparedTile>::new(Budget::default()).unwrap();
        let mut donors = Donors {
            active: true,
            ..Default::default()
        };
        let start = Instant::now();
        for i in 0..12 {
            donors.active = true;
            donors.handoff = None;
            let tile = build();
            let digest = tile.source_digest;
            let bytes = tile.cpu_budget_bytes;
            let job = cache.claim_preparation(id, 0).unwrap();
            assert!(cache.finish_preparation(&job));
            let worker = cache
                .reserve_temporary_cpu(bytes + size_of::<Finished>())
                .unwrap();
            donors.staged[0] = Some(Box::new(Finished {
                job,
                result: Ok(tile),
                worker,
                map: None,
                work: Profile::Shared,
            }));
            assert_eq!(cache.counts().collision_ready, 0);
            donors.wanted[0] = Some(TileId(53, 55));
            // Exercise the same staged loan through initial resume, the
            // auto write, publication and (separately) a manual reload.
            for (loading, startup) in [(false, true), (true, true), (false, false)] {
                if super::super::replacing_live_scene(loading, startup) {
                    donors.clear();
                }
                assert!(donors.staged[0].is_some());
            }
            if i == 7 {
                if super::super::replacing_live_scene(true, false) {
                    donors.clear();
                }
                assert!(!donors.active);
                assert_eq!(cache.counts().cpu_bytes, 0);
                continue;
            }
            donors.handoff(start, true, i >= 8, |_| panic!("early expiry"));
            assert!(!donors.more());
            assert!(cache.counts().cpu_bytes >= bytes);
            donors.handoff(start + std::time::Duration::from_secs(7), true, i >= 8, |_| panic!("early expiry"));
            if i >= 8 {
                donors.handoff(start + std::time::Duration::from_secs(28), true, true, drop);
                assert!(donors.active);
                assert_eq!(cache.counts().collision_ready, 0);
                if i != 8 {
                    donors.handoff(
                        start + std::time::Duration::from_secs(if i == 9 { 45 } else { 29 }),
                        i != 10,
                        i != 11,
                        drop,
                    );
                    assert!(!donors.active);
                    assert_eq!(cache.counts().cpu_bytes, 0);
                    continue;
                }
            } else if i >= 5 {
                // Both pressure and expiry refund the real tile loan. A
                // repeated handoff at seven seconds must not extend it.
                let mut retired = None;
                donors.handoff(
                    start + std::time::Duration::from_secs(if i == 5 { 7 } else { 8 }),
                    i == 6,
                    false,
                    |batch| retired = Some(batch),
                );
                assert_eq!(retired.is_some(), i == 6);
                if let Some(batch) = retired {
                    assert!(!donors.active && donors.staged.iter().all(Option::is_none));
                    assert_eq!(batch.iter().flatten().count(), 1);
                    assert!(cache.counts().cpu_bytes >= bytes);
                    drop(batch);
                }
                assert!(!donors.active);
                assert_eq!(cache.counts().cpu_bytes, 0);
                assert_eq!(cache.counts().collision_ready, 0);
                continue;
            }
            let owner = if i == 0 { &other } else { &cache };
            let loan = owner
                .reserve_temporary_cpu(if i == 1 { bytes - 1 } else { bytes })
                .unwrap();
            let map = if i == 2 { city().1 } else { index.clone() };
            let work = if i == 3 {
                Profile::NativeFullCityCache49
            } else {
                Profile::Shared
            };
            let result = donors.take(id, work, &map, &loan);
            assert_eq!(
                result.as_ref().map(|p| p.source_digest),
                matches!(i, 4 | 8).then_some(digest)
            );
            assert!(donors.take(id, work, &map, &loan).is_none());
            drop(result);
            drop(loan);
            assert_eq!(cache.counts().cpu_bytes, 0);
        }
    }
}
