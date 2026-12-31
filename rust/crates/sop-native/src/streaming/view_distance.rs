//! Camera-primary Source load/draw intent through the SAME Cache/jobs/publisher.
use super::*;
use sop_world::streaming::{Demand, StreetView, ViewTiles};
mod recovery;
pub(super) const PREFETCH_PRIORITY: u64 = 12_000;

// A continuous camera can admit simulation while the outer scenery loads.
// Keep the full first picture across mode changes, cuts and distance changes.
// Compare directions across the +/-pi seam using the existing view margin.
fn follows_view(a: Option<StreetView>, b: Option<StreetView>, travel: Option<[f64; 2]>) -> bool {
    a.zip(b).is_some_and(|(a, b)| {
        let (dx, dy) = (b.eye[0] - a.eye[0], b.eye[1] - a.eye[1]);
        let distance = dx.hypot(dy);
        a.origin == b.origin && a.tile == b.tile && a.distance == b.distance
            && a.spread == b.spread && (a.heading - b.heading).cos() >= 0.35_f64.cos()
            && (distance <= 8. || distance <= b.tile * 0.5
                && travel.is_some_and(|[x, y]| (dx - x).hypot(dy - y) <= 2.))
    })
}

// Coverage returns the distance to the enclosing circle, conservatively
// including every tile within half a tile of the eye. Actor coverage,
// collision pins and all current/candidate render requests are independent.
fn needs_view_image(live: bool, view: StreetView, distance: f64) -> bool {
    !live || !(distance > view.tile * 0.5)
}

// CPU ground support can precede the first street upload. Check the exact
// home generation, including an authenticated prior image during replacement.
fn preview_home_drawn<T>(
    cache: &Cache<T>,
    home: Option<TileId>,
    image: impl FnOnce(Ticket) -> Option<Ticket>,
    drawn: impl FnOnce(Ticket) -> bool,
) -> bool {
    home.and_then(|tile| cache.resident(tile))
        .filter(|r| r.payload.is_some())
        .and_then(|r| image(r.ticket))
        .is_some_and(drawn)
}
#[derive(Default)]
pub(crate) struct State {
    pub current: Option<StreetView>,
    pub candidate: Option<StreetView>,
    scratch: ViewTiles,
    turn: Option<ParkingTurn>,
    joined: Option<Instant>,
    pub error: Option<&'static str>,
    pub deferred: usize,
    pub refusal_logged: bool,
    recovery: recovery::Recovery,
    // Independent of street hysteresis. Overhead pages also have a visible
    // image to restore. The fixed headers are included in CPU_BYTES.
    first_picture: Option<recovery::Recovery>,
}
pub(crate) const CPU_BYTES: usize = std::mem::size_of::<State>()
    + 2 * std::mem::size_of::<ViewTiles>()
    + 49 * std::mem::size_of::<Option<TileId>>()
    + super::probe_interest::TILES * std::mem::size_of::<Option<TileId>>();

// Auto can expand the parking circle on the redraw immediately before
// R2 asks for its first resident home. Leave that constructor a turn before
// starting long builds for newly appended candidate pages. The rows stay
// queued, paid and subject to the normal complete draw/readiness checks.
struct ParkingTurn {
    since: Instant,
    pages: [TileId; sop_world::streaming::MAX_VIEW_SCAN],
    len: usize,
}

impl ParkingTurn {
    fn new(now: Instant) -> Self {
        Self { since: now, pages: [TileId(0,0); sop_world::streaming::MAX_VIEW_SCAN], len: 0 }
    }
    fn record(&mut self, added: &[Demand]) {
        self.len = added.len().min(self.pages.len());
        for (page, row) in self.pages.iter_mut().zip(added) {
            *page = row.tile;
        }
    }
    fn yields(&self, tile: TileId, now: Instant) -> bool {
        // A paused host or missing dependency must never need a fixed
        // tick to release the queue. Only a joined home renews this turn.
        now.saturating_duration_since(self.since) < Duration::from_secs_f64(2. / 60.)
            && self.pages[..self.len].contains(&tile)
    }
}
impl State {
    pub(crate) fn offer_parking_turn(&mut self, now: Instant) {
        if let (Some(current), Some(candidate)) = (self.current, self.candidate)
            && candidate.distance > current.distance
        {
            self.turn = Some(ParkingTurn::new(now));
        }
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn offer_live_parking(&mut self, now:Instant) {
        self.joined=Some(now);
    }
    pub(super) fn yield_optional(&self, now: Instant) -> bool {
        self.joined.is_some_and(|at|now.saturating_duration_since(at)<Duration::from_secs_f64(2./60.))
    }
    pub(crate) fn parking_home_joined(&mut self, now: Instant) {
        if self.joined.is_some() {self.joined=Some(now);}
        if let Some(turn) = &mut self.turn { turn.since = now; }
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn parking_ready(&mut self) { self.turn = None; self.joined=None; }
    pub(super) fn yield_candidate(&self, tile: TileId, now: Instant) -> bool {
        self.turn.as_ref().is_some_and(|turn| turn.yields(tile, now))
    }
}
impl State {
    pub(super) fn add_candidate(&mut self, coverage: &Coverage, demand: &mut Vec<Demand>, limit: usize) {
        let previous = demand.len();
        if let Some(view) = self.candidate
            && State::add(
                coverage,
                view,
                &mut self.scratch,
                demand,
                limit,
            )
            .is_err()
        {
            self.error =
                Some("complete candidate view/actor union exceeds existing Cache admission");
        }
        if let Some(turn) = &mut self.turn {
            turn.record(&demand[previous..]);
        }
    }
    // A turn leaves old pages renderable inside the load circle. Only
    // off-cone history can yield, never an in-progress preview or recovery.
    pub(super) fn may_release_history(&self, id: TileId) -> bool {
        self.candidate.is_none() && self.first_picture.is_none() && self.error.is_none()
            && self.current.is_some_and(|view| !view.in_cone(id))
    }
    pub(super) fn recovering(&self, ticket: Ticket) -> bool {
        self.recovery.contains(ticket)
    }
    pub(super) fn published(&mut self, ticket: Ticket) -> bool {
        self.recovery.published(ticket)
    }
    pub(super) fn add(
        coverage: &Coverage,
        view: StreetView,
        out: &mut ViewTiles,
        demand: &mut Vec<Demand>,
        limit: usize,
    ) -> Result<()> {
        coverage.street_view_tiles(view, out)?;
        // Preflight the COMPLETE actual required/CPU-support/cone union before
        // modifying any existing demand. Refusal never discards actor/support.
        super::overlay_ground::Tiles::check_view(
            demand,out.iter().map(|(_,id)|(id,view.in_cone(id))),limit,
        )?;
        // Cache.reconcile already owns/sorts/deduplicates its wanted Vec. Quote
        // only actual possible added rows, no separate World/Scene/worker bank.
        // The caller prepaid exact worst-case Vec growth before this helper.

        for (distance, tile) in out.iter() {
            let required = view.in_cone(tile);
            if let Some(row) = demand.iter_mut().find(|r| r.tile == tile) {
                row.gpu_requested = true;
                row.required |= required;
                row.priority = row
                    .priority
                    .min(if required { 2100 } else { PREFETCH_PRIORITY } + distance as u64);
            } else {
                anyhow::ensure!(
                    demand.len() < demand.capacity(),
                    "prepaid Source view demand row capacity"
                );
                demand.push(Demand {
                    tile,
                    required,
                    cpu_required: false,
                    gpu_requested: true,
                    priority: if required { 2100 } else { PREFETCH_PRIORITY } + distance as u64,
                });
            }
        }
        Ok(())
    }
}
impl Streaming {
    pub(crate) fn preview_home_ready(&self, at: [f64; 2], renderer: &Renderer) -> bool {
        preview_home_drawn(&self.cache, self.coverage.at(at), |ticket| {
            self.coarse_image_ready(ticket).then(|| {
                self.upgrades.fallback_ticket(&self.cache, ticket).unwrap_or(ticket)
            })
        }, |ticket| renderer.source_view_page_drawn(ticket))
    }

    pub(crate) fn retain_street_history(&mut self, renderer: &Renderer) {
        let picture = self.view_distance.first_picture.get_or_insert_default();
        picture.retain(|t| self.cache.resident(t.tile).is_some_and(|r| r.ticket == t));
        let recovery = &mut self.view_distance.recovery;
        recovery.retain(|t| self.cache.resident(t.tile).is_some_and(|r| r.ticket == t));
        for r in self.cache.residents() {
            let shown = self.upgrades.fallback_ticket(&self.cache, r.ticket).unwrap_or(r.ticket);
            if renderer.source_view_page_drawn(shown) {
                picture.record(r.ticket);
            }
            if renderer.source_primary_history(shown) {
                recovery.record(r.ticket);
            }
        }
        recovery.follow(self.view_distance.current);
    }
    /// Called only at the end of full extraction. Keep pumping normal upload,
    /// physics, camera and Scene publication while the new device catches up.
    pub(crate) fn recovered_picture_ready(&mut self) -> bool {
        let Some(picture) = &self.view_distance.first_picture else { return true };
        let ready = picture.ready(&self.cache, &self.view_distance.recovery, |t| self.coarse_image_ready(t));
        if ready { self.view_distance.first_picture = None; }
        ready
    }

    pub(crate) fn source_parking_views(&self)->[Option<StreetView>;2] {
        [self.view_distance.current,self.view_distance.candidate]
    }
    pub(crate) fn set_view_distance(
        &mut self,
        current: Option<StreetView>,
        candidate: Option<StreetView>,
        travel: Option<[f64; 2]>,
    ) {
        if self.view_distance.current != current || self.view_distance.candidate != candidate {
            let previous_current = self.view_distance.current;
            let previous_candidate = self.view_distance.candidate;
            if current.is_some() && !follows_view(previous_current, current, travel) {
                self.ready = false;
            }
            self.view_distance.current = current;
            self.view_distance.recovery.follow(current);
            self.view_distance.candidate = candidate;
            self.view_distance.error = None;
            self.view_distance.refusal_logged = false;
            // Preserve the existing100ms planning cadence while the camera
            // moves. A new accepted/requested distance or view mode replans now.
            let distance = |v: Option<StreetView>| v.map(|v| v.distance);
            if distance(previous_current) != distance(current)
                || distance(previous_candidate) != distance(candidate)
            {
                self.view_distance.turn = None;
                self.last_demand = None;
            }
        }
    }
    pub(crate) fn add_view_distance_demands(
        &mut self,
        demand: &mut Vec<Demand>,
    ) -> Result<Option<sop_world::streaming::TemporaryCpu>> {
        let count = usize::from(self.view_distance.current.is_some())
            + usize::from(self.view_distance.candidate.is_some());
        let probe = self.probe_tiles().ok().flatten();
        self.view_distance.error = None;
        self.view_distance.deferred = 0;
        if let Some(turn) = &mut self.view_distance.turn { turn.len = 0; }
        if count == 0 && probe.is_none() {
            return Ok(None);
        }
        let mut added =
            [None; sop_world::streaming::MAX_VIEW_SCAN * 2 + super::probe_interest::TILES];
        let mut additional = 0;
        for view in [self.view_distance.current, self.view_distance.candidate]
            .into_iter()
            .flatten()
        {
            self.coverage
                .street_view_tiles(view, &mut self.view_distance.scratch)?;
            for (_, id) in self.view_distance.scratch.iter() {
                if demand.iter().any(|d| d.tile == id) || added[..additional].contains(&Some(id)) {
                    continue;
                }
                anyhow::ensure!(
                    additional < added.len(),
                    "complete Source view new row bound"
                );
                added[additional] = Some(id);
                additional += 1;
            }
        }
        if let Some(probe) = probe {
            for id in probe.iter() {
                if demand.iter().any(|d| d.tile == id) || added[..additional].contains(&Some(id)) {
                    continue;
                }
                anyhow::ensure!(additional < added.len(), "complete view/probe row bound");
                added[additional] = Some(id);
                additional += 1;
            }
        }
        let needed = demand
            .len()
            .checked_add(additional)
            .context("Source view demand row overflow")?;
        let memory = if needed > demand.capacity() {
            let bytes = needed
                .checked_mul(std::mem::size_of::<Demand>())
                .and_then(|b| b.checked_add(std::mem::size_of::<Vec<Demand>>()))
                .context("Source view demand byte overflow")?;
            let Some(credit) = self.cache.reserve_temporary_cpu(bytes) else {
                self.view_distance.error = Some("same_cache_view_demand_cpu_credit");
                return Ok(None);
            };
            let mut grown = Vec::new();
            if grown.try_reserve_exact(needed).is_err() {
                drop(grown);
                self.view_distance.error = Some("Source view row allocation refused");
                return Ok(None);
            }
            if grown.capacity() > needed {
                drop(grown);
                self.view_distance.error =
                    Some("Source view grown row allocation exceeds paid quote");
                return Ok(None);
            }
            grown.append(demand);
            *demand = grown;
            Some(credit)
        } else {
            None
        };
        if let Some(probe) = probe
            && probe.add(demand,self.cache.tile_limit()).is_err()
        {
            self.view_distance.error =
                Some("complete probe/view/support union exceeds existing Cache admission");
            return Ok(memory);
        }
        if let Some(view) = self.view_distance.current
            && State::add(
                &self.coverage,
                view,
                &mut self.view_distance.scratch,
                demand,
                self.cache.tile_limit(),
            )
            .is_err()
        {
            self.view_distance.error =
                Some("complete current view/actor union exceeds existing Cache admission");
            return Ok(memory);
        }
        self.view_distance.add_candidate(&self.coverage, demand, self.cache.tile_limit());
        // Exactly Cache::reconcile's duplicate merge and ranking, in the paid
        // Vec before its BTreeMap allocation. Complete mandatory/cone demand
        // is checked again by the final independent render/receiver plan.
        demand.sort_unstable_by_key(|d| d.tile);
        demand.dedup_by(|a, b| {
            if a.tile != b.tile {
                return false;
            }
            b.required |= a.required;
            b.cpu_required |= a.cpu_required;
            b.gpu_requested |= a.gpu_requested;
            b.priority = b.priority.min(a.priority);
            true
        });
        demand.sort_unstable_by_key(|d| (!(d.required || d.cpu_required), d.priority, d.tile));
        // Keep every mandatory row through final preflight. Only a paid
        // CPU-only excess may extend the union. Never widen optional intent.
        let keep = demand.partition_point(|d| d.required || d.cpu_required).max(49);
        self.view_distance.deferred = demand.len().saturating_sub(keep);
        demand.truncate(keep);
        Ok(memory)
    }
    pub(crate) fn view_distance_ready(&self, renderer: &Renderer) -> Result<bool> {
        if self.view_distance.error.is_some() {
            return Ok(false);
        }
        let view = self.view_distance.candidate.or(self.view_distance.current);
        let Some(view) = view else {
            return Ok(true);
        };
        let mut tiles = ViewTiles::default();
        self.coverage.street_view_tiles(view, &mut tiles)?;
        anyhow::ensure!(
            tiles.iter().any(|(_, id)| view.in_cone(id)),
            "actual view has no declared Source tile"
        );
        Ok(tiles
            .iter()
            .filter(|(_, id)| view.in_cone(*id))
            .all(|(_, id)| {
                self.cache.resident(id).is_some_and(|r| {
                    matches!(r.readiness, Readiness::Coarse | Readiness::Fine)
                        && r.payload.is_some()
                        && renderer.source_tile_drawn(r.ticket)
                })
            }))
    }
    pub(crate) fn view_distance_draw_ready(&self, renderer: &Renderer) -> Result<bool> {
        let Some(view) = self.view_distance.current else {
            return Ok(true);
        };
        let mut tiles = ViewTiles::default();
        self.coverage.street_view_tiles(view, &mut tiles)?;
        Ok(tiles.iter().any(|(_, id)| view.in_cone(id))
            && tiles
                .iter()
                .filter(|(_, id)| view.in_cone(*id))
                .all(|(_, id)| {
                    self.cache
                        .resident(id)
                        .is_some_and(|r| renderer.source_view_page_drawn(self.upgrades.fallback_ticket(&self.cache,r.ticket).unwrap_or(r.ticket)))
                }))
    }
    pub(crate) fn current_view_ready(&self) -> bool {
        let Some(view) = self.view_distance.current else {
            return true;
        };
        // Full readiness still owns loading, recovery and preview. In live
        // motion a distant mesh is not a dependency of any physics step.
        let live = self.ready && self.view_distance.first_picture.is_none()
            && self.view_distance.candidate.is_none() && self.view_distance.error.is_none();
        let mut tiles = ViewTiles::default();
        self.coverage.street_view_tiles(view, &mut tiles).is_ok()
            && tiles.iter().any(|(_, id)| view.in_cone(id))
            && tiles
                .iter()
                .filter(|(_, id)| view.in_cone(*id))
                .all(|(distance, id)| {
                    !needs_view_image(live, view, distance)
                        || self.cache.resident(id).is_some_and(|r| self.coarse_image_ready(r.ticket))
                })
    }
    pub(crate) fn view_distance_status(&self) -> serde_json::Value {
        let view = self.view_distance.candidate.or(self.view_distance.current);
        let mut tiles = ViewTiles::default();
        let valid = view.is_some_and(|v| self.coverage.street_view_tiles(v, &mut tiles).is_ok());
        let required = if valid {
            tiles
                .iter()
                .filter(|(_, id)| view.unwrap().in_cone(*id))
                .count()
        } else {
            0
        };
        serde_json::json!({"current":self.view_distance.current,"candidate":self.view_distance.candidate,"declared_circle":tiles.len(),"declared_cone":required,"optional_intents_deferred":self.view_distance.deferred,"error":self.view_distance.error,"owner_slots":49,"camera_primary_adaptation":true,"worker_budget_unchanged":true,"policy_gpu_delta":0,"metadata_bytes":CPU_BYTES})
    }
    pub(crate) fn view_distance_quote(&self, renderer: &Renderer) -> Option<usize> {
        self.cache
            .residents()
            .filter(|r| r.required() && r.gpu_requested())
            .try_fold(0usize, |sum, r| {
                let tile = r.payload.as_ref()?;
                sum.checked_add(r.gpu_bytes.max(if matches!(r.readiness,Readiness::Coarse|Readiness::Fine){page_retained_gpu_bytes(tile,renderer,&self.cache)}else{page_gpu_bytes(tile, renderer).ok()?}))
            })
    }
    pub(crate) fn view_distance_failure(&self, renderer: &Renderer) -> Option<&str> {
        if self.required_gpu.known_total.is_some_and(|bytes|bytes>self.cache.gpu_capacity()){return Some("complete independent render/current packet union exceeds existing GPU capacity");}
        // Capacity excludes static carves but includes all current/pending loans.
        // Only this absolute lower-bound impossibility refuses here; transient
        // external/Queue pressure remains explicitly pending, with actual quotes.
        if self
            .view_distance_quote(renderer)
            .is_some_and(|bytes| bytes > self.cache.gpu_capacity())
        {
            return Some(
                "complete required render/current packet cohort exceeds existing GPU capacity",
            );
        }

        self.view_distance.error.or_else(|| {
            let view = self
                .view_distance
                .candidate
                .or(self.view_distance.current)?;
            self.cache
                .residents()
                .find(|r| view.drawn(r.ticket.tile, false) && r.readiness == Readiness::Failed)
                .map(|_| "actual required view page failed")
        })
    }
}

// The SAME complete packet byte quote used immediately before reserve_upload.
pub(super) fn page_gpu_bytes(
    tile: &sop_world::tile_job::PreparedTile,
    renderer: &Renderer,
) -> Result<usize> {
    anyhow::ensure!(tile.deferred_land.is_none(), "land mesh still pending");
    Ok(page_gpu_bytes_with_landmarks(tile,renderer,tile.world.landmarks.bounded_upload_gpu_bytes()?))
}
pub(super) fn page_gpu_bytes_with_landmarks(tile:&sop_world::tile_job::PreparedTile,renderer:&Renderer,landmarks:usize)->usize{
    tile.chunks.iter().map(|c| c.bytes()).sum::<usize>()
        + tile.facade_chunks.iter().map(|c| c.bytes()).sum::<usize>()
        + tile
            .land_use
            .as_ref()
            .ok()
            .and_then(Option::as_ref)
            .map_or(0, |p| p.gpu_bytes())
        + tile
            .mapped_fences
            .as_ref()
            .ok()
            .and_then(|p| p.as_deref())
            .filter(|_| renderer.mapped_fences_ready())
            .map_or(0, |p| p.gpu_bytes())
        + tile
            .static_tram
            .as_ref()
            .ok()
            .and_then(|p| p.as_deref())
            .filter(|_| renderer.static_tram_ready())
            .map_or(0, |p| p.gpu_bytes())
        + landmarks
        + tile
            .chimney_smoke
            .as_ref()
            .filter(|_| renderer.chimney_smoke_ready())
            .map_or(0, |p| p.gpu_bytes())
}

/// Same page after the landmark uploader's real RGB/mip acknowledgements.
/// Every non-landmark family keeps its existing conservative invoice.
pub(super) fn page_retained_gpu_bytes(tile:&sop_world::tile_job::PreparedTile,renderer:&Renderer,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->usize{
    page_gpu_bytes_with_landmarks(tile, renderer, 0) + retained_landmarks(tile, renderer, cache)
}

pub(super) fn retained_landmarks(
    tile: &sop_world::tile_job::PreparedTile,
    renderer: &Renderer,
    cache: &sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
) -> usize {
    let retained = tile.world.landmarks.retained_gpu_bytes();
    if retained == 0 { return 0; }
    retained.checked_sub(renderer.external_landmark_gpu_bytes(cache, &tile.world))
        .expect("exact external landmark owner invoice")
}
/// An unchanged admitted bank already has ONE real current/external receipt.
/// All new ground/clutter/other packets retain their full candidate invoice.
pub(super) fn replacement_gpu_bytes(old:sop_world::streaming::Ticket,tile:&sop_world::tile_job::PreparedTile,renderer:&Renderer,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<usize>{
    let shared=renderer.reusable_landmark_gpu_bytes(cache,old,&tile.world)?;
    if shared==0{return page_gpu_bytes(tile,renderer);}
    anyhow::ensure!(shared==tile.world.landmarks.retained_gpu_bytes(),"complete shared landmark bank invoice");
    Ok(page_gpu_bytes_with_landmarks(tile,renderer,0))
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn only_a_continuous_live_camera_can_defer_an_outer_image() {
        let v = StreetView::new([1., 2.], [-1., 0.], 60., 16./9., 400, 250., [0., 0.]).unwrap();
        let other = |n| follows_view(Some(v), Some(n), None);
        assert!(other(StreetView { heading: -v.heading, eye: [3., 2.], ..v }));
        assert!(!follows_view(None, Some(v), None));
        let next = StreetView { eye: [12., 3.], ..v };
        assert!(follows_view(Some(v), Some(next), Some([11., 1.])));
        assert!(!follows_view(Some(v), Some(next), Some([-11., 1.])));
        assert!(!follows_view(Some(v), Some(StreetView { heading: 0., ..next }), Some([11., 1.])));
        assert!(!other(StreetView { eye: [12., 3.], ..v }));
        assert!(!other(StreetView { distance: 500, ..v }));
        assert!(!other(StreetView { heading: 0., ..v }));
        assert!(needs_view_image(false, v, 399.));
        assert!(needs_view_image(true, v, 125.));
        assert!(!needs_view_image(true, v, 399.));
    }

    #[test]
    fn a_turn_can_reclaim_only_offscreen_history_outside_preview_and_recovery() {
        let v = StreetView::new([125., 125.], [1., 0.], 60., 16./9., 400, 250., [0., 0.]).unwrap();
        let old = TileId(-2, 0);
        assert!(v.drawn(old, true) && !v.drawn(old, false));
        let mut state = State::default();
        assert!(!state.may_release_history(old));
        state.current = Some(v);
        assert!(state.may_release_history(old));
        assert!(!state.may_release_history(TileId(2, 0)));
        assert!(!state.may_release_history(TileId(0, 0)));
        state.candidate = Some(StreetView { distance: 700, ..v });
        assert!(!state.may_release_history(old));
        state.candidate = None;
        state.first_picture = Some(Default::default());
        assert!(!state.may_release_history(old));
        state.first_picture = None;
        state.error = Some("refused preview");
        assert!(!state.may_release_history(old));
    }

    #[test]
    fn preview_needs_the_home_image_on_this_device() {
        let tile = TileId(52, 63);
        let mut cache = Cache::new(Budget::default()).unwrap();
        let demand = Demand { tile, priority: 0, required: true, cpu_required: true, gpu_requested: true };
        cache.reconcile([demand]).unwrap();
        let first = cache.requests()[0];
        let home = Some(tile);
        assert!(!preview_home_drawn(&cache, home, Some, |_| true));
        assert!(cache.finish(first, Ok(((), 1))));
        assert!(!preview_home_drawn(&cache, home, |_| None, |_| true));
        assert!(cache.coarse_ready(first, 1));
        assert!(!preview_home_drawn(&cache, home, Some, |_| false));
        assert!(preview_home_drawn(&cache, home, Some, |t| t == first));
        cache.reconcile([]).unwrap();
        cache.reconcile([demand]).unwrap();
        let next = cache.requests()[0];
        assert_ne!(first, next);
        assert!(cache.finish(next, Ok(((), 1))));
        assert!(!preview_home_drawn(&cache, home, Some, |t| t == first));
        assert!(preview_home_drawn(&cache, home, |_| Some(first), |t| t == first));
    }
}
