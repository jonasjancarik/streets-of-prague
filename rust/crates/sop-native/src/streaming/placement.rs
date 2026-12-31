//! A remote relocation may inspect CPU-only ground without publishing a tile.
//! Only crowd relocation and floor tracking see these copies. Each owns a cache loan.
use super::*;
use sop_world::{
    streaming::{Preparation, TemporaryCpu},
    tile_job::{SupportWorld, physics_budget::WorkerBudget},
};
use std::sync::atomic::{AtomicBool, Ordering};
type Streets = Result<sop_world::navigation::Input, String>;
type Built = (SupportWorld, Streets);
type Bounds = [[f64; 2]; 2];

pub(crate) struct Finished {
    job: Preparation,
    bounds: Bounds,
    result: Result<Built>,
    permit: Arc<TemporaryCpu>,
    map: Arc<crate::native_physics_main::MapScope>,
}
struct Page {
    ticket: Ticket,
    streets: Streets,
    since: Instant,
    support: SupportWorld,
    _credit: TemporaryCpu,
}
pub(super) struct Slot {
    id: TileId,
    page: Option<Box<Page>>,
}
const BASE_SLOTS: usize = 8;
const MAX_SLOTS: usize = 24;
#[derive(Default)]
pub(super) struct Trial {
    pub(super) target: Option<Bounds>,
    failed: bool,
    // At most eight candidates per request. A rejected build must not
    // intercept that request again before the ordinary worker can run.
    public_only: [Option<TileId>; 8],
    pub(super) candidates: [Option<TileId>; 8],
    slots: [Option<Slot>; MAX_SLOTS],
}
impl Trial {
    pub(super) fn nav(&self, ticket: Ticket) -> Option<(Ticket, &Streets, &World)> {
        let p = self.slot(ticket.tile)?.page.as_ref()?;
        Some((p.ticket, &p.streets, &p.support.world))
    }
    pub(super) fn slot(&self, id: TileId) -> Option<&Slot> {
        self.slots.iter().flatten().find(|s| s.id == id)
    }
    fn reject_build(&mut self, id: TileId) -> bool {
        let Some(slot) = self.slots.iter_mut().find(|s| {
            s.as_ref().is_some_and(|s| s.id == id && s.page.is_none())
        }) else { return false };
        let Some(entry) = self.public_only.iter_mut().find(|e| e.is_none()) else {
            return false;
        };
        *entry = Some(id);
        *slot = None;
        true
    }
    fn eligible(&self, id: TileId) -> bool {
        !self.failed && !self.public_only.contains(&Some(id))
    }
    pub(super) fn ready(&self, id: TileId) -> bool {
        self.slot(id).is_some_and(|s| s.page.is_some())
    }
    pub(super) fn queue(&mut self, id: TileId) -> bool {
        if self.slot(id).is_some() {
            return true;
        }
        let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) else {
            return false;
        };
        *slot = Some(Slot { id, page: None });
        true
    }
}
impl Streaming {
    // Snapshot only optional pose hints. A live cache ticket (including a
    // pending promotion), the player, contacts, selected placement and every
    // other actor keep their own ordinary demand. Never lend a private page
    // to the renderer or the physics scene.
    pub(crate) fn covered_pose_hints(
        &self, driving: bool, car: [f64; 2], velocity: [f64; 2],
    ) -> impl Fn([f64; 2]) -> bool + use<> {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let tile = self.index.tile;
        let mut pages = [None; MAX_SLOTS];
        if driving && self.private_search_active() && !self.memory.cpu_pressure()
            && self.view_distance.candidate.is_none() && self.view_distance.error.is_none()
            && let Some(view) = self.view_distance.current
            && *ENABLED.get_or_init(|| std::env::var("SOP_PRIVATE_POSES").as_deref() == Ok("1"))
        {
            for (dst, slot) in pages.iter_mut().zip(&self.placement.slots) {
                let Some(slot) = slot else { continue };
                if slot.page.is_none() || self.cache.resident(slot.id).is_some() { continue; }
                let lower = [f64::from(slot.id.0)*tile-self.index.origin[0],
                    f64::from(slot.id.1)*tile-self.index.origin[1]];
                if outside_drive_view(lower, tile, car, velocity, view.eye, f64::from(view.distance)) {
                    *dst = Some(lower);
                }
            }
        }
        let active = pages.iter().any(Option::is_some);
        move |point| active && pages.iter().flatten().any(|lo| interior_pose(*lo, tile, point))
    }

    pub(crate) fn private_search_active(&self) -> bool {
        !self.placement.failed
            && self
                .placement
                .slots
                .iter()
                .flatten()
                .any(|s| s.page.is_some())
    }
    pub(crate) fn set_private_target(&mut self, bounds: Option<Bounds>) {
        if bounds != self.placement.target {
            self.placement.target = bounds;
            self.placement.candidates = Default::default();
            self.placement.failed = false;
            self.placement.public_only = Default::default();
            for slot in &mut self.placement.slots {
                if slot.as_ref().is_some_and(|s| s.page.is_none()) {
                    *slot = None;
                }
            }
            self.last_demand = None;
        }
    }
    fn fallback_placement(&mut self) {
        self.placement.failed = true;
        self.prune_private(true);
        self.last_demand = None;
    }
    pub(super) fn prune_private(&mut self, clear: bool) {
        if self.placement.slots.iter().all(Option::is_none) {
            return;
        }
        // Match ordinary paid support reuse. The restore grace period can
        // borrow extra slots. Afterwards keep paid pages only in the spare
        // part of the 49-tile working set with room for a full worker.
        let residents = self.cache.residents().count();
        let mut room = self.cache.tile_limit().saturating_sub(residents);
        let spare = 49usize.saturating_sub(residents);
        let worker_fits = self.cache.cpu_headroom()
            >= sop_world::tile_job::physics_budget::WORKER_BYTES
            && !self.cache.residents().any(|r| r.cpu_rejection.is_some());
        let mut kept = 0;
        for slot in &mut self.placement.slots {
            let Some(s) = slot else { continue };
            if clear
                || room == 0
                || self.memory.cpu_pressure()
                // Actor interest can create an empty public queue row for a
                // single frame. Keep the paid floor until its replacement has
                // actually joined, and transfer graph ownership without a gap.
                || self.cache.resident(s.id).is_some_and(|r| s.page.is_none() ||
                    (r.payload.is_some() && self.navigation.owns_world(r.ticket)))
                || s.page
                    .as_ref()
                    .is_some_and(|p| p.since.elapsed() > Duration::from_secs(12) && (kept>=spare || !worker_fits))
            {
                if let Some(page) = s.page.take() {
                    tracing::debug!(target:"sop_native::scatter",ticket=?page.ticket,clear,room,
                        public=?self.cache.resident(s.id).map(|r|r.readiness), "private retirement");
                    self.navigation.retire(page.ticket);
                }
                *slot = None;
                self.last_demand = None;
            } else {
                room -= 1;
                kept += 1;
            }
        }
    }
    // The active worker and all retained pages are already on the ledger.
    // Extra pages may use spare room only while another full worker fits
    // under both the live target and hard cap. No extra job is started.
    fn private_slot_available(&self) -> bool {
        let used = self.placement.slots.iter().flatten().count();
        static ADAPTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        allow_slot(used, || {
            let full = sop_world::tile_job::physics_budget::WORKER_BYTES;
            *ADAPTIVE.get_or_init(|| std::env::var("SOP_ADAPTIVE_PEOPLE").as_deref() == Ok("1"))
                && self.cache.cpu_headroom() >= full
                && self.memory.companion_fits(self.cache.counts(), full)
        })
    }

    pub(super) fn can_dispatch_private(&self, ticket: Ticket, bytes: usize) -> bool {
        self.placement.eligible(ticket.tile)
            && self.placement.candidates.contains(&Some(ticket.tile))
            && self.private_slot_available()
            && self.placement.slot(ticket.tile).is_none()
            && self.cache.residents().count() + self.placement.slots.iter().flatten().count()
                <= self.cache.tile_limit()
            && !self.memory.cpu_pressure()
            && self.parking_wire_priority().is_none()
            && self.map_scope.is_some()
            && self.sources.is_some()
            && self.bin_catalogue.is_some()
            && bytes >= WorkerBudget::SourceSupport.bytes()
    }
    pub(super) fn dispatch_placement(
        &mut self,
        physics: &crate::native_physics_main::State,
        runtime: &tokio::runtime::Runtime,
        proxy: &EventLoopProxy<Event>,
        bounds: Bounds,
        job: Preparation,
        mut loan: TemporaryCpu,
        prior: Option<tokio::task::JoinHandle<()>>,
    ) -> tokio::task::JoinHandle<()> {
        let ticket = job.ticket();
        let id = ticket.tile;
        let map = self.map_scope.clone().expect("checked placement map");
        let sources = self.sources.clone().expect("checked placement sources");
        let catalogue = self
            .bin_catalogue
            .clone()
            .expect("checked placement catalogue");
        loan.shrink_to(WorkerBudget::SourceSupport.bytes())
            .expect("funded placement");
        assert!(self.placement.queue(id));
        let cancel = Arc::new(AtomicBool::new(false));
        let index = self.index.clone();
        let source = self.source.clone();
        let proxy = proxy.clone();
        let work = physics.source_ground_work_profile();
        let trees = self.standing_request;
        let roof = self.roof_clutter;
        let permit = Arc::new(loan);
        self.physics_jobs.insert(ticket, (cancel.clone(), super::worker_pool::Building::new(&self.cache, &permit)));
        tracing::debug!(target:"sop_native::scatter",?ticket,?bounds,"private dispatch");
        runtime.spawn(async move {
            let begin = Instant::now();
            let result: Result<Built> = async {
                let input = crate::native_physics_io::Capped(&source);
                let mut bytes = TileBytes::fetch(&input, &index, id)
                    .await?
                    .with_ground_work(work)
                    .with_roof_clutter(roof)
                    .with_standing_request(trees)
                    .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested);
                bytes
                    .fetch_shell(
                        &input,
                        &index,
                        sop_world::building_shell::Request::Requested,
                    )
                    .await;
                bytes
                    .fetch_traffic_signs(&input, &index, &sources, Default::default(), &|| {
                        cancel.load(Ordering::Acquire)
                    })
                    .await?;
                let pins = (permit.clone(), map.clone());
                let (out, _pins) = tokio::task::spawn_blocking(move || {
                    let out = bytes.build_placement_with_navigation(
                        index,
                        sources,
                        Some(catalogue),
                        || cancel.load(Ordering::Acquire),
                    );
                    (out, pins)
                })
                .await?;
                out
            }
            .await;
            source.trace.span(
                format!("placement_build_{}_{}", id.0, id.1),
                begin,
                result.as_ref().ok().and_then(|s| s.0.retained_bytes().ok()),
            );
            let done = Box::new(Finished {
                job,
                bounds,
                result,
                permit,
                map,
            });
            let _ = proxy.send_event(Event::PrivatePlacement(
                worker_pool::in_ticket_order(done, prior).await,
            ));
        })
    }
    pub(crate) fn finish_placement(
        &mut self,
        done: Finished,
        physics: &crate::native_physics_main::State,
    ) {
        let Finished {
            job,
            bounds,
            result,
            permit,
            map,
        } = done;
        let ticket = job.ticket();
        if !map.uses_cache(&self.cache) || !self.cache.finish_preparation(&job) {
            return;
        }
        let cancelled = self
            .physics_jobs
            .remove(&ticket)
            .is_none_or(|(c, _)| c.load(Ordering::Acquire));
        let id = ticket.tile;
        // Only a failed, unpublished build is local to this tile. The
        // existing whole-trial fallback still covers stale ownership,
        // pressure, fence refresh and publication failures.
        let current = !cancelled
            && self.placement.target == Some(bounds)
            && self.placement.eligible(id)
            && self.constructor_source_bounds() == Some(bounds)
            && !self.memory.cpu_pressure()
            && self.cache.resident(id).is_none()
            && !physics.capture_required(id);
        if current && let Err(error) = &result && self.placement.reject_build(id)
        {
            tracing::debug!(target:"sop_native::scatter",?ticket,%error,"private build routed to public");
            self.last_demand = None;
            drop(permit);
            self.restore_r1_worker();
            return;
        }
        let publish = || -> Result<()> {
            anyhow::ensure!(current, "private demand changed");
            let (support, streets) = result?;
            let nav_bytes = streets
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .retained_bytes();
            #[cfg(feature = "rapier-physics")]
            physics.refresh_private_fences(id, &support)?;
            let mut credit = Arc::try_unwrap(permit)
                .map_err(|_| anyhow::anyhow!("private worker still running"))?;
            let bytes = support
                .retained_bytes()?
                .checked_add(nav_bytes)
                .and_then(|n| n.checked_add(std::mem::size_of::<Page>() + 64))
                .context("private placement size")?;
            credit.shrink_to(bytes)?;
            let slot = self
                .placement
                .slots
                .iter_mut()
                .flatten()
                .find(|s| s.id == id && s.page.is_none())
                .context("old private job")?;
            self.navigation.queue(ticket);
            slot.page = Some(Box::new(Page {
                ticket,
                streets,
                since: Instant::now(),
                support,
                _credit: credit,
            }));
            tracing::debug!(target:"sop_native::scatter",?ticket,bytes,"private placement ready");
            Ok(())
        };
        if let Err(error) = publish() {
            tracing::debug!(target:"sop_native::scatter",?ticket,%error,"private fallback");
            if self.placement.target == Some(bounds) {
                self.fallback_placement();
            }
        }
        self.restore_r1_worker();
    }
    #[cfg(feature = "rapier-physics")]
    pub(super) fn refresh_private_pages(
        &mut self,
        physics: Option<&crate::native_physics_main::State>,
    ) {
        if !self.private_search_active() {
            return;
        }
        let Some(physics) = physics else {
            self.fallback_placement();
            return;
        };
        // A newly required Rapier page cannot borrow crowd-only geometry.
        // Release just that ownership and its loan. The ordinary demand
        // already includes the capture. Unrelated pages still need fresh
        // fence history before the next crowd step.
        let retired = retire_captures(
            &mut self.placement.slots,
            |s| s.page.is_some() && physics.capture_required(s.id),
            |s| {
                let page = s.page.expect("published placement page");
                tracing::debug!(target:"sop_native::scatter",ticket=?page.ticket,
                    "private capture retirement");
                self.navigation.retire(page.ticket);
            },
        );
        if retired != 0 {
            self.last_demand = None;
        }
        if self.placement.slots.iter().flatten().any(|slot| {
            slot.page.as_ref().is_some_and(|page| {
                physics.refresh_private_fences(slot.id, &page.support).is_err()
            })
        }) {
            self.fallback_placement();
        }
    }
    pub(super) fn placement_candidate(
        &self,
        id: TileId,
        bounds: Bounds,
        player: [f64; 2],
        destination: Option<([f64; 2], f64)>,
        physics: Option<&crate::native_physics_main::State>,
        drive: Option<[f64; 2]>,
    ) -> bool {
        let remote = |point| {
            self.coverage
                .at(point)
                .is_some_and(|t| t.0.abs_diff(id.0).max(t.1.abs_diff(id.1)) > 3)
        };
        #[cfg(feature = "rapier-physics")]
        if let Some(page) = self.placement.slot(id).and_then(|s| s.page.as_ref())
            && !physics.is_some_and(|p| p.refresh_private_fences(id, &page.support).is_ok())
        {
            return false;
        }
        self.placement.target == Some(bounds)
            && self.placement.eligible(id)
            && self.scatter_pending
            && self.signs_requested
            && self.mapped_fences_request == sop_world::mapped_fences::Request::Requested
            && self.source.inner.dynamic_country().is_none()
            && self
                .cache
                .resident(id)
                .is_none_or(|r| r.readiness == Readiness::Queued && r.cpu_rejection.is_none())
            && self.sources.as_ref().is_some_and(|s| {
                s.landmark_entries(id)
                    .is_ok_and(|mut it| it.next().is_none())
            })
            && !self.memory.cpu_pressure()
            && self.parking_wire_priority().is_none()
            && physics.is_some_and(|p| p.requested() && !p.capture_required(id))
            && (remote(player) || drive.is_some_and(|velocity| {
                static SWEPT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
                if !*SWEPT.get_or_init(|| std::env::var("SOP_SWEPT_PEOPLE").as_deref() == Ok("1"))
                    || self.view_distance.candidate.is_some() || self.view_distance.error.is_some()
                    || !self.coverage.at(player).is_some_and(|home|
                        matches!(home.0.abs_diff(id.0).max(home.1.abs_diff(id.1)), 2 | 3))
                { return false; }
                let Some(view) = self.view_distance.current else { return false };
                let tile = self.index.tile;
                let lower = [f64::from(id.0)*tile-self.index.origin[0],
                    f64::from(id.1)*tile-self.index.origin[1]];
                let outside = outside_drive_view(lower, tile, player, velocity, view.eye,
                    f64::from(view.distance));
                if outside {
                    tracing::debug!(target:"sop_native::scatter", ?id, ?player, ?velocity,
                        eye=?view.eye, distance=view.distance, "swept support candidate");
                }
                outside
            }))
            && destination.is_none_or(|(p, _)| remote(p))
    }
}

pub(crate) struct Search<'a>(pub &'a Streaming);
impl Search<'_> {
    fn private(&self, id: TileId) -> Option<&World> {
        let stream = self.0;
        if stream
            .cache
            .resident(id)
            .is_some_and(|r| r.payload.is_some())
        {
            return None;
        }
        Some(&self.0.placement.slot(id)?.page.as_ref()?.support.world)
    }
    fn page_at(&self, x: f64, y: f64) -> Option<&Page> {
        let id = self.0.coverage.at([x, y])?;
        if self
            .0
            .cache
            .resident(id)
            .is_some_and(|r| r.payload.is_some())
        {
            return None;
        }
        self.0.placement.slot(id)?.page.as_deref()
    }
    pub fn ready_for(&self, bounds: Bounds) -> bool {
        let s = self.0;
        // A later relocation may hit a page from a previous cursor without
        // ever producing a new pending request. Yielding here splits a scatter
        // pass and interleaves its random stream with unrelated simulation.
        s.coverage.source_support(bounds).is_ok_and(|mut ids| {
            let mut used = false;
            ids.all(|id| {
                if self.private(id).is_some() {
                    used = true;
                    true
                } else {
                    s.cache.resident(id).is_some_and(|r| r.payload.is_some())
                        && s.landmark_tile_ready(id)
                }
            }) && used
        })
    }
}
// The crowd may track logical floors here. Never use this view to admit bodies,
// standing collision, the player or visual tiles.
impl Ground for Search<'_> {
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        World::walking_track(x, y, level, |u, v| {
            self.page_at(u, v).map(|p| p.support.world.as_ref()).or_else(|| self.0.world(u, v))
        })
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        self.page_at(x, y)
            .map_or_else(|| self.0.height(x, y), |p| p.support.world.ground(x, y))
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.0.solid(x, y)
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        self.page_at(x, y).is_some() || self.0.ready(x, y)
    }
    fn ready_region(&self, bounds: Bounds) -> bool {
        self.0.ready_region(bounds)
    }
    fn revision(&self, x: f64, y: f64) -> u64 {
        self.page_at(x, y)
            .map_or_else(|| self.0.revision(x, y), |p| p.ticket.generation)
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        let Some(p) = self.page_at(x, y) else {
            return self.0.base_cell(x, y);
        };
        let w = &p.support.world;
        w.placement_raw(x, y, self.0.street_furniture(p.ticket.tile, w, x, y))
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        self.page_at(x, y).map_or_else(
            || self.0.has_levels(x, y),
            |p| p.support.world.has_levels(x, y),
        )
    }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        if let Some(p) = self.page_at(x, y) {
            p.support.world.each_level(x, y, visit)
        } else {
            self.0.each_level(x, y, visit)
        }
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.page_at(x, y).map_or_else(
            || self.0.raw_level_height(x, y, level),
            |p| p.support.world.raw_level_height(x, y, level),
        )
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        if level == sop_core::support::ROOFTOP {
            let Some(home) = self.0.coverage.at([x, y]) else {
                return f64::NEG_INFINITY;
            };
            if !self.ready(x, y) {
                return f64::NEG_INFINITY;
            }
            let mut top = f64::NEG_INFINITY;
            for i in home.0.saturating_sub(1)..=home.0.saturating_add(1) {
                for j in home.1.saturating_sub(1)..=home.1.saturating_add(1) {
                    let id = TileId(i, j);
                    if let Some(w) = self.private(id).or_else(|| {
                        self.0
                            .cache
                            .resident(id)?
                            .payload
                            .as_ref()
                            .map(|t| t.world.as_ref())
                    }) {
                        top = top.max(w.rooftop_owned(x, y));
                    }
                }
            }
            return top;
        }
        self.page_at(x, y).map_or_else(
            || self.0.level_height(x, y, level),
            |p| p.support.world.level_height(x, y, level),
        )
    }
    fn placement_cell(&self, x: f64, y: f64) -> Option<u8> {
        let Some(id) = self.0.coverage.at([x, y]) else {
            return self.0.placement_cell(x, y);
        };
        let Some(w) = self.private(id) else {
            return self.0.placement_cell(x, y);
        };
        Some(w.crowd_grid_at(x, y, self.0.street_furniture(id, w, x, y)))
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        if let Some(w) = self.0.coverage.at([x, y]).and_then(|id| self.private(id)) {
            return w.road_at(x, y);
        }
        self.0.road_at(x, y)
    }
    fn crowd_fence(
        &self,
        x: f64,
        y: f64,
        r: f64,
        up: f64,
        include: &dyn Fn(i32, i32) -> bool,
    ) -> Result<bool, sop_core::network::NetworkError> {
        if self.0.crowd_fence(x, y, r, up, include)? {
            return Ok(true);
        }
        for slot in self.0.placement.slots.iter().flatten() {
            if let Some(page) = &slot.page
                && !self.0.cache.resident(slot.id).is_some_and(|r| r.payload.is_some())
                && page.support.world.crowd_fence(x, y, r, up, include)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

// A conservative box encloses the eye, car and existing three-second
// prediction. Test distance to the nearest point of the entire tile.
// A turn will still regenerate ordinary demand and promote the paid page.
fn outside_drive_view(
    lower: [f64; 2], tile: f64, car: [f64; 2], velocity: [f64; 2],
    eye: [f64; 2], distance: f64,
) -> bool {
    if !tile.is_finite() || tile <= 0. || !distance.is_finite() || distance <= 0. {
        return false;
    }
    let mut gap = [0.; 2];
    for i in 0..2 {
        let end = car[i] + 3. * velocity[i];
        let upper = lower[i] + tile;
        if ![lower[i], upper, car[i], end, eye[i]].into_iter().all(f64::is_finite) {
            return false;
        }
        let min = car[i].min(end).min(eye[i]);
        let max = car[i].max(end).max(eye[i]);
        gap[i] = (min - upper).max(lower[i] - max).max(0.);
    }
    // Keep an extra 40 metres for the next demand refresh and camera motion.
    gap[0].hypot(gap[1]) > distance.max(400.) + 40.
}

#[test]
fn driving_search_protects_the_whole_tile_view_and_prediction() {
    let allow = |lo, v, eye, range| outside_drive_view(lo, 250., [0., 0.], v, eye, range);
    assert!(allow([500., 0.], [0., 20.], [0.; 2], 400.));
    assert!(!allow([500., 0.], [20., 0.], [0.; 2], 400.));
    assert!(!allow([-750., 0.], [-21., 0.], [0.; 2], 400.));
    assert!(!allow([500., 0.], [0.; 2], [60., 0.], 400.));
    assert!(!allow([500., 0.], [0.; 2], [0.; 2], 600.));
    assert!(!allow([500., 0.], [f64::NAN, 0.], [0.; 2], 400.));
    // Wilsonova 63_64. The car crossed into the next tile, but its
    // projected path still clears this entire second-ring page.
    let wilsonova = |eye, velocity| outside_drive_view(
        [-1563.84, 2930.67], 250., [-2058.76, 2892.62], velocity, eye, 400.);
    assert!(wilsonova([-2061., 2887.], [8.09, 14.94]));
    assert!(!wilsonova([-2061., 2887.], [20., 14.94]));
    assert!(!wilsonova([-2000., 2950.], [8.09, 14.94]));
    assert!(outside_drive_view([-1563.84, 2930.67], 250., [-2109.96, 2798.78],
        [8.11, 14.85], [-2113., 2793.], 400.));
}

fn interior_pose(lo: [f64; 2], tile: f64, point: [f64; 2]) -> bool {
    (0..2).all(|i| point[i] - CITY_SUPPORT_HALF > lo[i]
        && point[i] + CITY_SUPPORT_HALF < lo[i] + tile)
}

#[test]
fn pose_hint_keeps_edges_and_invalid_coordinates_public() {
    let fits = |p| interior_pose([-250., 0.], 250., p);
    assert!(fits([-125., 125.]));
    assert!(!fits([-242., 125.]));
    assert!(!fits([-125., 242.]));
    assert!(!fits([-125., 7.]));
    assert!(!fits([f64::NAN, 125.]));
}

fn allow_slot(used: usize, spare: impl FnOnce() -> bool) -> bool {
    used < BASE_SLOTS || (used < MAX_SLOTS && spare())
}

#[test]
fn extra_support_slots_require_spare_credit_and_keep_a_hard_limit() {
    assert!(allow_slot(7, || panic!()));
    assert!(!allow_slot(8, || false));
    assert!(allow_slot(8, || true));
    assert!(!allow_slot(23, || false));
    assert!(allow_slot(23, || true));
    assert!(!allow_slot(24, || panic!()));
    assert!(!allow_slot(usize::MAX, || panic!()));
}

#[cfg(feature = "rapier-physics")]
fn retire_captures<T>(
    slots: &mut [Option<T>],
    required: impl Fn(&T) -> bool,
    mut retire: impl FnMut(T),
) -> usize {
    let mut count = 0;
    for slot in slots {
        if let Some(owner) = slot.take_if(|s| required(s)) {
            retire(owner);
            count += 1;
        }
    }
    count
}

#[cfg(all(test, feature = "rapier-physics"))]
#[test]
fn wilsonova_capture_retires_only_the_intersecting_owner() {
    // fence81on step 2270. 58_63 is required but has no private page.
    let pages = [
        TileId(59, 58), TileId(61, 66), TileId(57, 62), TileId(64, 64),
        TileId(59, 57), TileId(58, 62), TileId(59, 66), TileId(57, 65),
        TileId(58, 60), TileId(57, 61), TileId(61, 60), TileId(57, 60),
        TileId(57, 66), TileId(60, 57), TileId(58, 58), TileId(62, 66),
        TileId(57, 63),
    ];
    let mut slots = [None; MAX_SLOTS];
    for (dst, tile) in slots.iter_mut().zip(pages) {
        *dst = Some(tile);
    }
    let required = |id: &TileId| matches!(*id, TileId(58, 62) | TileId(58, 63));
    let mut retired = Vec::new();
    assert_eq!(retire_captures(&mut slots, required, |id| retired.push(id)), 1);
    assert_eq!(retired, [TileId(58, 62)]);
    for (slot, tile) in slots.iter().zip(pages) {
        assert_eq!(*slot, (!required(&tile)).then_some(tile));
    }
    assert_eq!(retire_captures(&mut slots, required, |_| panic!()), 0);
    assert_eq!(retire_captures(&mut slots, |_| true, |id| retired.push(id)), 16);
    assert!(slots.iter().all(Option::is_none));
}

#[test]
fn rejected_tree_room_build_leaves_other_jobs_and_forces_public_retry() {
    let bad = TileId(66, 64);
    let sibling = TileId(65, 64);
    let mut trial = Trial::default();
    assert!(trial.queue(bad) && trial.queue(sibling));
    assert!(!trial.reject_build(TileId(64, 65)));
    assert!(trial.reject_build(bad));
    assert!(trial.slot(bad).is_none() && !trial.eligible(bad));
    assert!(trial.slot(sibling).is_some() && trial.eligible(sibling));
    assert!(!trial.reject_build(bad));
    for n in 0..7 {
        let id = TileId(n, 65);
        assert!(trial.queue(id) && trial.reject_build(id));
    }
    assert!(!trial.reject_build(sibling));
    assert!(trial.slot(sibling).is_some());
}
