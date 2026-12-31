//! Mandatory render-union admission through the existing same-Cache GPU ledger.
//! The claim owns UNUSED quota, never an image; retired images keep separate
//! Queue-owned loans until their actual submission acknowledges or device drops.
use super::*;
use sop_world::streaming::{Demand, TemporaryCpu, TemporaryGpu, ViewTiles};
use std::{
    mem::size_of,
    sync::atomic::{AtomicUsize, Ordering},
};
#[derive(Clone, Copy)]
pub(super) struct Tiles {
    pub rows: [TileId; 49],
    pub len: usize,
}

// Full-city routes may keep up to 81 CPU worlds for terrain receivers,
// constructors and actors. Only 49 of them can be images. The parking
// registry still has 49 homes. Preserve the existing set when it fits.
// On overflow, re-evaluate the entire set without hidden CPU-only rows.
// This cannot depend on the order in which the map workers finished.
fn parking_homes<T>(
    cache: &Cache<T>,
    protected: impl Fn(TileId) -> bool,
    nearby: impl Fn(TileId) -> Result<bool>,
) -> Result<[Option<TileId>; 49]> {
    'select: for include_spares in [true, false] {
        let mut keep = [None; 49];
        let mut len = 0;
        for r in cache.residents().filter(|r| r.payload.is_some()) {
            let id = r.ticket.tile;
            let pinned = protected(id);
            if !include_spares && !pinned && !r.gpu_requested() && r.gpu_bytes == 0 {
                continue;
            }
            if pinned || nearby(id)? {
                if len == keep.len() {
                    continue 'select;
                }
                keep[len] = Some(id);
                len += 1;
            }
        }
        return Ok(keep);
    }
    anyhow::bail!("Source parking needs more than 49 protected or pictured World owners")
}

// Do not introduce a CPU-only fetch just because a speculative image
// was deferred. A real CPU owner or existing build keeps its ticket.
fn defer_unpaid_images<T>(
    cache: &Cache<T>, demand: &mut Vec<Demand>, protected: impl Fn(TileId) -> bool,
) -> usize {
    let mut deferred = 0;
    demand.retain_mut(|row| {
        if row.required || !row.gpu_requested || protected(row.tile) {
            return true;
        }
        let resident = cache.resident(row.tile);
        if resident.is_some_and(|r| r.gpu_bytes != 0) {
            return true;
        }
        deferred += 1;
        row.gpu_requested = false;
        row.cpu_required || resident.is_some_and(|r| r.payload.is_some() || r.readiness == Readiness::Loading)
    });
    deferred
}

// Undrawn images yield first, then offscreen history. A second owner
// (even a CPU-only physics capture needing its first upload) always wins.
fn optional_image_victim<T>(
    cache: &Cache<T>, protected: &Tiles, allow_shown: bool,
    pinned: impl Fn(Ticket) -> bool, shown: impl Fn(Ticket) -> bool,
) -> Option<Ticket> {
    cache.residents()
        .filter(|r| r.gpu_bytes != 0 && !r.required() && !protected.contains(r.ticket.tile)
            && !pinned(r.ticket))
        .filter_map(|r| {
            let drawn = shown(r.ticket);
            (!drawn || allow_shown).then_some((!drawn, r.priority(), r.ticket))
        })
        .max()
        .map(|(_, _, ticket)| ticket)
}

// The ranked ring can fill all 49 slots before a late caster, a new
// landmark owner or a turn is known. A full ring needs the same treatment
// as memory pressure. Defer only speculative pictures. Never drop a CPU
// claim or any independent owner, including a previously shown page.
fn defer_preload(
    demand: &mut Vec<Demand>,
    pressure: bool,
    overflow: usize,
    protected: impl Fn(TileId) -> bool,
) -> usize {
    if !pressure && overflow == 0 {
        return 0;
    }
    let mut deferred = 0;
    demand.retain_mut(|row| {
        if row.required || !row.gpu_requested || row.priority < super::view_distance::PREFETCH_PRIORITY
            || protected(row.tile)
        {
            return true;
        }
        deferred += 1;
        row.gpu_requested = false;
        row.cpu_required
    });
    deferred
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_kinskych_ring_yields_preloads_before_they_become_parking_owners() -> Result<()> {
        let root = std::env::var_os("SOP_PRAGUE_DATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index = sop_world::MapIndex::decode(&std::fs::read(root.join("index.json"))?)?;
        let coverage = sop_world::streaming::Coverage::new(&index);
        let camera = sop_world::streaming::StreetView {
            eye: [-4354.650498889082, 2198.3997701367184],
            heading: std::f64::consts::FRAC_PI_2, spread: 40_f64.to_radians(),
            distance: 1000, tile: 250., origin: [17313.84, 13069.33],
        };
        let mut rows = Vec::with_capacity(super::super::CPU_WORLDS);
        let mut all = ViewTiles::default();
        super::super::view_distance::State::add(&coverage, camera, &mut all, &mut rows, super::super::CPU_WORLDS)?;
        assert_eq!(all.len(), 67);
        rows.sort_unstable_by_key(|r| (!r.required, r.priority, r.tile));
        let cone = rows.partition_point(|r| r.required);
        assert_eq!(cone, 23);
        let excess = rows.len() - 49;
        rows.truncate(49);
        assert_eq!(defer_preload(&mut rows, false, 0, |_| false), 0);
        let shown = rows[cone].tile;
        rows[cone+1].cpu_required = true;
        let donor = rows[cone+1].tile;
        rows[cone+2].priority = 1900; // independent shadow request
        let mut pressure = rows.clone();
        let defer = |rows: &mut Vec<Demand>, low, overflow| {
            defer_preload(rows, low, overflow, |tile| tile == shown)
        };
        assert_eq!(defer(&mut rows, false, excess), 49 - cone - 2);
        assert_eq!(defer(&mut pressure, true, 0), 49 - cone - 2);
        for pending in [&rows, &pressure] {
            assert_eq!(pending.len(), cone + 3);
            assert!(pending.iter().take(cone).all(|r| r.required && r.gpu_requested));
            assert!(pending[cone].gpu_requested && pending[cone].tile == shown);
            assert!(pending[cone+1].cpu_required && pending[cone+1].tile == donor);
            assert!(!pending[cone+1].gpu_requested);
            assert!(pending[cone+2].gpu_requested);
        }
        Ok(())
    }

    #[test]
    fn geometry_charge_tracks_the_exact_ticket_and_active_materials() {
        let t = Ticket { tile: TileId(56, 64), generation: 46 };
        let mut state = State::new();
        let slot = &mut state.costs[0];
        let active = [true; 3];
        let next = Ticket { generation: 47, ..t };
        assert_eq!(PageCost::get(slot, t, active, || 31), 31);
        assert_eq!(PageCost::get(slot, t, active, || unreachable!()), 31);
        assert_eq!(PageCost::get(slot, t, [true, false, true], || 17), 17);
        assert_eq!(PageCost::get(slot, next, [true, false, true], || 19), 19);
        assert_eq!(PageCost::get(slot, Ticket { tile: TileId(57, 64), ..next }, active, || 21), 21);
        state.reset();
        assert!(state.costs.iter().all(Option::is_none));
    }

    #[test]
    fn published_base_does_not_throttle_the_paid_required_landmark_replacement() {
        let old = Ticket { tile: TileId(56, 64), generation: 46 };
        let next = Ticket { generation: 134, ..old };
        let mut state = State::new();
        state.base_complete = true;
        let paid = r1_upgrade::RequiredRender {
            ticket: old, next, bytes: Some(108_968_704), charged: true, render: true,
        };
        state.candidate = Some(paid);
        assert!(!state.uploading_replacement(Some(old)));
        state.tiles.add(old.tile).unwrap();
        assert!(state.uploading_replacement(Some(old)));
        assert!(!state.uploading_replacement(None));
        assert!(!state.uploading_replacement(Some(next)));
        for unpaid in [
            r1_upgrade::RequiredRender { charged: false, ..paid },
            r1_upgrade::RequiredRender { render: false, ..paid },
            r1_upgrade::RequiredRender { bytes: None, ..paid },
        ] {
            state.candidate = Some(unpaid);
            assert!(!state.uploading_replacement(Some(old)));
        }
        state.candidate = None;
        assert!(!state.uploading_replacement(Some(old)));
    }
    #[test]
    fn wire_height_donor_join_cannot_invent_a_required_image(){
        let tile=TileId(52,58);
        let donor=Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false};
        for (required,gpu_requested) in [(false,false),(false,true),(true,true)] {
            let mut old=Demand{tile,priority:12000,required,cpu_required:false,gpu_requested};
            merge_demand_role(&mut old,donor);
            assert!(old.cpu_required);assert_eq!(old.required,required);assert_eq!(old.gpu_requested,gpu_requested);assert_eq!(old.priority,0);
        }
        let mut home=donor;merge_demand_role(&mut home,Demand{required:true,..donor});
        assert!(home.required&&home.cpu_required,"actual parking home retains its initial-image prerequisite");
    }
    #[test]
    fn actual_overhead_keep_releases_image_intent_without_cutting_independent_owners()->Result<()> {
        let root = std::env::var_os("SOP_PRAGUE_DATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index=sop_world::MapIndex::decode(&std::fs::read(root.join("index.json"))?)?;
        let coverage=sop_world::streaming::Coverage::new(&index);
        let eye=[-4113.663271060548,1523.2575983293332];
        let load=sop_app::overhead_zoom::State::default().offscreen_radius(55.,1.5)?+220.;
        let overhead=Some((eye,load));
        let mut images=Tiles::default();for i in 50..=54{for j in 56..=63{images.add(TileId(i,j))?;}}
        let donors=[TileId(49,57),TileId(51,55),TileId(51,64),TileId(52,55),TileId(54,55),TileId(54,64),TileId(55,58),TileId(55,60),TileId(55,62)];
        let mut old=images;for id in donors{old.add(id)?;}assert_eq!(old.len,49);
        assert!(old.add(TileId(50,64)).is_err(),"captured forty-image/nine-donor union blocks the real chosen query");
        let mut kept=Tiles::default();for &id in images.slice(){
            assert!(keep_overhead_page(&coverage,None,id)?,"stopped/transition/street retains the old contract");
            if keep_overhead_page(&coverage,overhead,id)?{kept.add(id)?;}
        }
        assert!(kept.len<images.len);assert!(!kept.contains(TileId(50,63)));
        let mut visible=sop_world::streaming::NearbyTiles::new(49)?;
        coverage.around(eye,load,&mut visible)?;
        assert!(visible.entries().iter().all(|(_,id)|keep_overhead_page(&coverage,overhead,*id).unwrap()));
        // These are independent owner contributions, AFTER the main image
        // filter. A real far caster/probe/body cannot disappear with the image.
        let mut complete=kept;for id in donors{complete.add(id)?;}
        for id in [TileId(50,64),TileId(51,64),TileId(50,63)]{complete.add(id)?;}
        assert!(complete.contains(TileId(50,63))&&complete.contains(TileId(50,64)));
        let mut all_mandatory=old;assert!(all_mandatory.add(TileId(50,64)).is_err(),"a genuine full CPU/Scene union still refuses at49");
        eprintln!("actual overhead image keep: old={} Source_keep={} complete_with_donors_query_independent={}",images.len,kept.len,complete.len);
        Ok(())
    }
    #[test]
    fn parking_overflow_keeps_the_complete_view_and_leaves_ground_donors_live() -> Result<()> {
        use sop_world::streaming::{Budget, Cache, Demand};
        // The 1000 m Kinských view requested 57 worlds, including six
        // overlay-only receivers and several deferred images.
        let mut cache = Cache::<()>::new(Budget {
            tiles: super::super::CPU_WORLDS, jobs: 2, cpu_bytes: 256 * 1024, gpu_bytes: 4096,
        })?;
        cache.reconcile((0..57).map(|i| Demand {
            tile: TileId(i, 61), priority: 0, required: i >= 35, cpu_required: i < 10,
            gpu_requested: i >= 10,
        }))?;
        loop {
            let tickets = cache.requests();
            if tickets.is_empty() { break; }
            for t in tickets { assert!(cache.finish(t, Ok(((), 128)))); }
        }
        let counts = cache.counts();
        assert_eq!(counts.collision_ready, 57);
        let all = parking_homes(&cache, |_| false, |id| Ok(id.0 < 49))?;
        assert_eq!(all.iter().flatten().count(), 49);
        assert!(all.contains(&Some(TileId(0, 61))));
        let kept = parking_homes(&cache, |id| id.0 < 2, |_| Ok(true))?;
        for i in 0..57 {
            assert_eq!(kept.contains(&Some(TileId(i, 61))), i < 2 || i >= 10);
        }
        assert!(parking_homes(&cache, |id| id.0 < 3, |_| Ok(true)).is_err());
        assert_eq!(cache.counts().collision_ready, 57);
        // Keep the previous image during a demand change, until the
        // renderer retires it. A replacement must not take its last slot.
        let old = cache.resident(TileId(10, 61)).unwrap().ticket;
        assert!(cache.coarse_ready(old, 64));
        cache.reconcile((0..57).rev().map(|i| Demand {
            tile: TileId(i, 61), priority: 0, required: i >= 35, cpu_required: i <= 10,
            gpu_requested: i > 10,
        }))?;
        assert_eq!(parking_homes(&cache, |id| id.0 < 2, |_| Ok(true))?, kept);
        drop(cache.retire_render(old)?);
        let after = parking_homes(&cache, |id| id.0 < 3, |_| Ok(true))?;
        assert!(after.contains(&Some(TileId(2, 61))));
        assert!(!after.contains(&Some(old.tile)));
        assert_eq!(cache.counts().cpu_bytes, counts.cpu_bytes);
        Ok(())
    }

    #[test]
    fn gpu_pressure_keeps_cpu_tickets_and_paid_images_and_defers_only_new_art() -> Result<()> {
        let mut cache = Cache::<()>::new(Budget {
            tiles: 10, jobs: 2, cpu_bytes: 4096, gpu_bytes: 4096,
        })?;
        let mut rows: Vec<_> = (0..7).map(|id| Demand {
            tile: TileId(id, 0), priority: id as u64, required: id == 5,
            cpu_required: id == 4, gpu_requested: true,
        }).collect();
        cache.reconcile(rows[..3].iter().copied())?;
        let first = cache.requests();
        assert_eq!(first.len(), 2);
        for &ticket in &first { assert!(cache.finish(ticket, Ok(((), 256)))); }
        assert!(cache.coarse_ready(first[0], 1024));
        let building = cache.requests()[0];
        let before = cache.counts();
        assert_eq!(defer_unpaid_images(&cache, &mut rows, |id| id == TileId(6, 0)), 4);
        assert_eq!(rows.iter().map(|r| (r.tile.0, r.gpu_requested)).collect::<Vec<_>>(),
            [(0, true), (1, false), (2, false), (4, false), (5, true), (6, true)]);
        assert!(cache.reconcile(rows)?.is_empty());
        assert_eq!(cache.counts().cpu_bytes, before.cpu_bytes);
        assert_eq!(cache.counts().gpu_bytes, before.gpu_bytes);
        assert!(cache.finish(building, Ok(((), 256))));
        assert_eq!(cache.resident(building.tile).unwrap().ticket, building);
        Ok(())
    }

    #[test]
    fn history_yields_after_spare_images_but_never_before_a_live_owner() -> Result<()> {
        let mut cache = Cache::<()>::new(Budget {
            tiles: 5, jobs: 2, cpu_bytes: 4096, gpu_bytes: 5 * 100,
        })?;
        cache.reconcile((0..5).map(|id| Demand {
            tile: TileId(id, 0), priority: id as u64, required: id == 4,
            cpu_required: true, gpu_requested: true,
        }))?;
        for _ in 0..3 {
            for t in cache.requests() {
                assert!(cache.finish(t, Ok(((), 128))));
                assert!(cache.coarse_ready(t, 100));
            }
        }
        let mut protected = Tiles::default();
        protected.add(TileId(3, 0))?; // An independent caster behind the camera.
        let pick = |cache: &Cache<()>, allow| optional_image_victim(cache, &protected, allow,
            |t| t.tile.0 == 2, |t| t.tile.0 != 0);
        let spare = pick(&cache, true).unwrap();
        assert_eq!(spare.tile.0, 0);
        assert!(cache.defer_optional_render(spare));
        drop(cache.retire_render(spare)?);
        assert!(pick(&cache, false).is_none());
        let history = pick(&cache, true).unwrap();
        assert_eq!(history.tile.0, 1);
        assert!(cache.defer_optional_render(history));
        let fence = cache.retire_render(history)?;
        assert!(pick(&cache, true).is_none());
        assert_eq!(cache.counts().cpu_bytes, 5 * 128);
        assert!(cache.reserve_temporary_gpu(101).is_none());
        drop(fence);
        assert!(cache.reserve_temporary_gpu(200).is_some());
        Ok(())
    }

    #[test]
    fn off_keep_render_retirement_keeps_cpu_and_charges_the_actual_gpu_handoff()->Result<()> {
        use sop_world::streaming::{Budget,Cache,Demand};
        let tile=TileId(50,63);let mut cache=Cache::<()>::new(Budget{tiles:49,jobs:2,cpu_bytes:128*1024,gpu_bytes:4096})?;
        cache.reconcile([Demand{tile,priority:10000,required:false,cpu_required:true,gpu_requested:true}])?;
        let ticket=cache.requests()[0];assert!(cache.finish(ticket,Ok(((),128))));assert!(cache.coarse_ready(ticket,64));
        let cpu=cache.counts().cpu_bytes;let gpu=cache.counts().gpu_bytes+cache.counts().external_gpu_bytes;
        assert!(cache.retire_render(ticket).is_err(),"current render demand needs an authenticated role transition first");
        assert!(cache.defer_optional_render(ticket));let queued=cache.retire_render(ticket)?;
        assert_eq!(queued.bytes(),64);assert_eq!(cache.resident(tile).unwrap().ticket,ticket);
        assert!(cache.resident(tile).unwrap().payload.is_some());assert_eq!(cache.counts().cpu_bytes,cpu);
        assert_eq!(cache.counts().gpu_bytes+cache.counts().external_gpu_bytes,gpu,"actual in-flight image credit stays charged");
        drop(queued);assert_eq!(cache.counts().gpu_bytes+cache.counts().external_gpu_bytes,gpu-64);
        assert_eq!(cache.counts().cpu_bytes,cpu);
        Ok(())
    }
}
impl Default for Tiles {
    fn default() -> Self {
        Self {
            rows: [TileId(0, 0); 49],
            len: 0,
        }
    }
}
impl Tiles {
    pub(super) fn add(&mut self, id: TileId) -> Result<()> {
        if self.rows[..self.len].contains(&id) {
            return Ok(());
        }
        anyhow::ensure!(
            self.len < 49,
            "complete independent render union exceeds 49 owners"
        );
        self.rows[self.len] = id;
        self.len += 1;
        Ok(())
    }
    fn contains(&self, id: TileId) -> bool {
        self.rows[..self.len].contains(&id)
    }
    pub fn slice(&self) -> &[TileId] {
        &self.rows[..self.len]
    }
}
// A resident ticket's completed geometry is immutable. Replacements
// always get a new ticket. Material readiness may change independently.
// Keep the external landmark receipt and fine-bank checks live.
#[derive(Clone, Copy)]
struct PageCost {
    ticket: Ticket,
    families: [bool; 3],
    bytes: usize,
}

impl PageCost {
    fn get(
        slot: &mut Option<Self>,
        ticket: Ticket,
        families: [bool; 3],
        measure: impl FnOnce() -> usize,
    ) -> usize {
        if let Some(old) = slot && old.ticket == ticket && old.families == families {
            return old.bytes;
        }
        let bytes = measure();
        *slot = Some(Self { ticket, families, bytes });
        bytes
    }
}

pub(super) struct State {
    pub tiles: Tiles,
    costs: [Option<PageCost>; 49],
    pub claim: Option<TemporaryGpu>,
    pub known_total: Option<usize>,
    pub outstanding: usize,
    pub unknown: usize,
    pub wait: Option<&'static str>,
    pub complete: bool,
    pub base_complete:bool,
    pub scene_cpu_pending:bool,
    pub candidate:Option<r1_upgrade::RequiredRender>,
    retiring: Arc<AtomicUsize>,
}
impl State {
    pub fn new() -> Self {
        Self {
            tiles: Default::default(),
            costs: [None; 49],
            claim: None,
            known_total: None,
            outstanding: 0,
            unknown: 0,
            wait: None,
            complete: false,
            base_complete:false,
            scene_cpu_pending:false,
            candidate:None,
            retiring: Arc::new(AtomicUsize::new(0)),
        }
    }
    pub fn reset(&mut self) {
        self.claim = None;
        self.known_total = None;
        self.outstanding = 0;
        self.unknown = 0;
        self.wait = None;
        self.complete = false;
        self.base_complete=false;
        self.scene_cpu_pending=false;
        self.candidate=None;
        self.tiles = Default::default();
        self.costs.fill(None);
    }
    // The old published page can be ready while a mandatory replacement
    // still owns a charged upload. Ignore optional upgrades and stale pins.
    fn uploading_replacement(&self, pin: Option<Ticket>) -> bool {
        self.candidate.is_some_and(|c| {
            c.charged && c.render && pin == Some(c.ticket) && self.protected(c.ticket)
                && c.bytes.is_some_and(|bytes| bytes != 0)
        })
    }
    pub fn protected(&self, ticket: Ticket) -> bool {
        self.tiles.contains(ticket.tile)
    }
    pub fn bytes(&self) -> usize {
        self.claim.as_ref().map_or(0, TemporaryGpu::bytes)
    }
}
pub(super) const CPU_BYTES: usize = size_of::<State>()
    + size_of::<Option<crate::native_graphics_settings::ShadowWait>>()
    + size_of::<AtomicUsize>()
    + 2 * size_of::<usize>()
    + 3 * size_of::<Tiles>()
    + size_of::<ViewTiles>()
    + size_of::<Option<TemporaryCpu>>()
    + size_of::<Option<r1_upgrade::RequiredRender>>();
struct Retired {
    gpu: Option<TemporaryGpu>,
    _cpu: TemporaryCpu,
    pending: Arc<AtomicUsize>,
    bytes: usize,
}
impl Drop for Retired {
    fn drop(&mut self) {
        drop(self.gpu.take());
        let old = self.pending.fetch_sub(self.bytes, Ordering::AcqRel);
        debug_assert!(old >= self.bytes);
    }
}
const RETIRE_CPU: usize = size_of::<Retired>() + 6 * size_of::<Box<dyn FnOnce() + Send>>();
fn keep_overhead_page(coverage:&sop_world::streaming::Coverage,overhead:Option<([f64;2],f64)>,id:TileId)->Result<bool>{
    match overhead {Some((eye,load))=>coverage.source_keeps_tile(id,eye,load),None=>Ok(true)}
}
impl Streaming {
    pub(crate) fn fresh_catalogue_ready(&self, playable: impl FnOnce() -> bool) -> bool {
        if !matches!(self.gpu_profile, gpu_profile::Profile::FullCity(_)) {
            return true;
        }
        let union = &self.required_gpu;
        source_priority::start_catalogue(
            &self.cache,
            union.complete && union.wait.is_none() && !union.tiles.slice().is_empty() && playable(),
            |ticket| union.protected(ticket),
            |p| !p.world.passages.pending_ground_neighbors().is_empty()
                || p.world.render_spacing != self.ground_spacing
                || !crate::streaming::ground_spacing::roof_matches(p.world.render_roof_clutter, self.roof_clutter),
        )
    }

    fn collect_render_union(
        &self,
        renderer: &Renderer,
        demand: Option<&[Demand]>,
        overhead: Option<([f64;2],f64)>,
        gpu_pressure: bool,
    ) -> Result<Tiles> {
        // Use the same set for demand and uploads throughout a pressure
        // episode. A newly funded claim must not immediately pin old
        // streets again and re-request their associated landmark pages.
        let reclaim_history = gpu_pressure && overhead.is_none();
        let mut out = Tiles::default();
        if let Some(demand) = demand {
            for row in demand.iter().filter(|d| d.required) {
                out.add(row.tile)?;
            }
        }
        for r in self.cache.residents() {
            // Turning around leaves previously drawn pages enabled in the
            // whole load circle. Under GPU pressure that history alone
            // must not pin the whole circle. All independent owners below
            // still protect casters, reflections and shared landmarks.
            let fallback = self.upgrades.fallback_ticket(&self.cache, r.ticket);
            let shown = fallback.unwrap_or(r.ticket);
            let history_only = reclaim_history && fallback.is_none()
                && renderer.source_primary_history(shown)
                && self.view_distance.may_release_history(r.ticket.tile);
            if demand.is_none() && r.required()
                || (r.gpu_bytes!=0 && self.retains_platform(r.ticket.tile))
                || self.view_distance.recovering(r.ticket)
                || !history_only && renderer.source_view_page_drawn(shown)
                    && keep_overhead_page(&self.coverage,overhead,r.ticket.tile)?
                || self.upgrades.render_pin() == Some(r.ticket)
            {
                out.add(r.ticket.tile)?;
            }
        }
        // A Scene replacement may be independent of the forward/gameplay flag.
        // Its old render page remains protected through the candidate transaction.
        if let Some(candidate)=self.upgrades.required_render(&self.cache,renderer,self.ground_spacing,self.roof_clutter,|id|self.required_gpu.tiles.contains(id))
            &&candidate.render{out.add(candidate.ticket.tile)?;}
        let mut view_tiles = ViewTiles::default();
        for view in [self.view_distance.current, self.view_distance.candidate]
            .into_iter()
            .flatten()
        {
            self.coverage.street_view_tiles(view, &mut view_tiles)?;
            for (_, id) in view_tiles.iter().filter(|(_, id)| view.in_cone(*id)) {
                out.add(id)?;
            }
        }
        // Actual working/prospective cubes can change before demand reconcile.
        if let Some(probe) = self.probe_tiles()? {
            for id in probe.iter() {
                out.add(id)?;
            }
        }
        let mut overflow = false;
        self.visit_sun_render_interest(|id| {
            overflow |= out.add(id).is_err();
        });
        anyhow::ensure!(
            !overflow,
            "complete independent caster render union exceeds49 owners"
        );
        // Same immutable coupled-family manifest, with a nonrecursive base
        // snapshot. An off-cone home can own geometry visible in a protected tile.
        let base = out;
        if let Some(sources) = &self.sources {
            for entry in sources
                .all_landmark_entries()?
                .filter(|e| e.shared())
            {
                if entry.tiles.iter().any(|id| base.contains(*id)) {
                    for &id in &entry.tiles {
                        out.add(id)?;
                    }
                }
            }
        }
        Ok(out)
    }
    pub(super) fn plan_render_union(
        &mut self,
        renderer: &mut Renderer,
        physics: Option<&crate::native_physics_main::State>,
        demand: &mut Vec<Demand>,
        overhead: Option<([f64;2],f64)>,
    ) -> Result<(Tiles, overlay_ground::Plan, Option<TemporaryCpu>)> {
        let tiles = self.collect_render_union(renderer, Some(demand), overhead, self.memory.gpu_pressure())?;
        // The view-distance pass runs after support residency and can restore
        // optional off-cone requests. Remove only speculative interest, after
        // identifying independent casters, reflections and replacement owners.
        let protected = |tile| tiles.contains(tile)
            || physics.is_some_and(|p| p.capture_required(tile))
            || self.cache.resident(tile).is_some_and(|r|
                self.required_gpu.protected(r.ticket)
                || self.initial_source_upload_required(physics,r.ticket)
                || renderer.source_view_page_drawn(self.upgrades.fallback_ticket(&self.cache,r.ticket).unwrap_or(r.ticket)));
        let overflow = self.view_distance.deferred;
        let skipped = if self.memory.gpu_pressure() || self.actor_gpu_waiting() {
            // A GPU shortage must not cancel paid CPU work. Preserve paid
            // images until sync_required_gpu chooses a real eviction victim.
            let pinned = self.upgrades.render_pin().map(|t| t.tile);
            defer_unpaid_images(&self.cache, demand, |tile| pinned == Some(tile) || protected(tile))
        } else { 0 };
        self.view_distance.deferred += skipped + defer_preload(
            demand, self.memory.cpu_pressure(), overflow,
            |tile| protected(tile) || (overflow == 0 && self.cache.resident(tile).is_some_and(|r| r.gpu_bytes != 0)),
        );
        let mut retiring = None;
        let ground = match overlay_ground::Plan::prepare(
            &self.cache, &self.tram_rails, &self.tram_bed, demand, tiles.slice(),
        ) {
            Ok(plan) => plan,
            // The camera ring may request an image for a CPU-only receiver.
            // Keep every draw owner, physics prerequisite and paid image.
            Err(error) if overlay_ground::capacity_error(&error) => {
                let deferred = overlay_ground::defer_unallocated(
                    &self.cache, demand, tiles.slice(),
                    |id| physics.is_some_and(|p| p.capture_required(id))
                        || self.cache.resident(id).is_some_and(|r| self.required_gpu.protected(r.ticket)),
                );
                self.view_distance.deferred += deferred;
                let retry = if deferred == 0 { Err(error) } else {
                    overlay_ground::Plan::prepare(
                        &self.cache, &self.tram_rails, &self.tram_bed, demand, tiles.slice(),
                    )
                };
                match retry {
                    Ok(plan) => plan,
                    Err(error) if overlay_ground::capacity_error(&error) && !self.retiring_images() => {
                        // Only an optional image outside BOTH the accepted and
                        // prospective views may yield. Keep the CPU/IR owner.
                        let Some((ticket, plan)) = overlay_ground::Plan::after_retirement(
                            &self.cache, &self.tram_rails, &self.tram_bed, demand, tiles.slice(),
                            |t| self.required_gpu.protected(t)
                                || self.initial_source_upload_required(physics,t)
                                || physics.is_some_and(|p|p.capture_required(t.tile))
                                || renderer.source_view_page_drawn(self.upgrades.fallback_ticket(&self.cache,t).unwrap_or(t)),
                        )? else { return Err(error) };
                        let Some(cpu) = self.cache.reserve_temporary_cpu(RETIRE_CPU) else { return Err(error) };
                        retiring = Some((ticket,cpu));
                        for d in demand.iter_mut().filter(|d|d.tile == ticket.tile) {
                            d.gpu_requested = false;
                        }
                        plan
                    }
                    Err(error) => return Err(error),
                }
            }
            Err(error) => return Err(error),
        };
        let protected=ground.protected_count(demand,tiles.slice())?;
        ground.apply_existing(demand);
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
        let missing = ground.additions
            .slice()
            .iter()
            .filter(|id| !demand.iter().any(|d| d.tile == **id))
            .count();
        // The complete protected union was proved above. Only lower-priority
        // optional intent can yield a residency slot, in the existing ordering.
        demand.sort_unstable_by_key(|d| {
            (
                !(d.required || d.cpu_required || tiles.contains(d.tile)),
                d.priority,
                d.tile,
            )
        });
        // Borrow exactly the mandatory excess. Never grow the optional ring.
        let keep = protected.max(49) - missing;
        self.view_distance.deferred += demand.len().saturating_sub(keep);
        demand.truncate(keep);
        let needed = demand.len() + missing;
        // Any actual extra Vec is paid alongside the caller's old demand Vec.
        // Return its loan until reconcile consumes/drops the new allocation.
        let credit = if needed > demand.capacity() {
            let bytes = needed
                .checked_mul(size_of::<Demand>())
                .and_then(|b| b.checked_add(size_of::<Vec<Demand>>()))
                .context("independent render demand byte overflow")?;
            let credit = self
                .cache
                .reserve_temporary_cpu(bytes)
                .context("same-cache independent render demand CPU credit")?;
            let mut grown = Vec::new();
            anyhow::ensure!(
                grown.try_reserve_exact(needed).is_ok() && grown.capacity() <= needed,
                "independent render demand allocation refused"
            );
            grown.append(demand);
            *demand = grown;
            Some(credit)
        } else {
            None
        };
        for &tile in ground.additions.slice() {
            if let Some(row) = demand.iter_mut().find(|d| d.tile == tile) {
                row.gpu_requested |= tiles.contains(tile);
                row.cpu_required |= ground.cpu.contains(tile);
            } else {
                tracing::trace!(target:"sop_native::interest",?tile,"overlay");demand.push(Demand {
                    tile,
                    priority: 1900,
                    required: false,
                    cpu_required: ground.cpu.contains(tile),
                    gpu_requested: tiles.contains(tile),
                });
            }
        }
        if let Some((ticket,cpu)) = retiring {
            self.retire_optional_image(renderer, ticket, cpu)?;
            self.view_distance.deferred += 1;
        }
        Ok((tiles, ground, credit))
    }
    pub(super) fn initial_source_upload_required(&self,physics:Option<&crate::native_physics_main::State>,ticket:Ticket)->bool{
        self.cache.resident(ticket.tile).is_some_and(|r|r.ticket==ticket&&source_priority::initial_capture_prerequisite(
            physics.is_some_and(|p|p.capture_required(ticket.tile)),r.gpu_requested(),
            r.payload.as_ref().is_some_and(|p|matches!(&p.physics,Ok(None)))))
    }
    pub(super) fn sync_required_gpu(&mut self, renderer: &mut Renderer,physics:Option<&crate::native_physics_main::State>,continuation:Option<(u64,u64)>,overhead:Option<([f64;2],f64)>) -> Result<()> {
        let scene_cpu_pending=physics.is_some_and(|p|p.needs_cpu_preparation(&self.cache));
        self.required_gpu.scene_cpu_pending=scene_cpu_pending;
        let tiles = match self.collect_render_union(renderer, None, overhead, self.memory.gpu_pressure()) {
            Ok(v) => v,
            Err(_) => {
                self.required_gpu.wait = Some("complete independent render owner limit");
                self.required_gpu.known_total = None;
                self.required_gpu.unknown = 1;
                self.required_gpu.outstanding = 0;
                self.required_gpu.complete = false;
                self.required_gpu.base_complete=false;
                self.required_gpu.candidate=None;
                if let Some(claim) = &mut self.required_gpu.claim {
                    self.cache.resize_unused_gpu_claim(claim, 0);
                }
                return Ok(());
            }
        };
        let (mut total, mut needed, mut unknown, mut complete) = (0usize, 0usize, 0usize, true);
        let families = [
            renderer.mapped_fences_ready(),
            renderer.static_tram_ready(),
            renderer.chimney_smoke_ready(),
        ];
        for (index, &id) in tiles.slice().iter().enumerate() {
            let Some(r) = self.cache.resident(id) else {
                unknown += 1;
                complete = false;
                continue;
            };
            let Some(tile) = r.payload.as_ref() else {
                unknown += 1;
                complete = false;
                continue;
            };
            if tile.deferred_land.is_some() {
                unknown += 1;
                complete = false;
                continue;
            }
            if let Some(old)=self.upgrades.fallback_ticket(&self.cache,r.ticket){
                // The old Page has its own real payload/device/loans. This is
                // CURRENT coarse coverage, never the new fine image or credit
                // for a future upload. That upload uses spare paid quota below.
                if renderer.tile_page_bytes(old).is_some(){
                    total=total.checked_add(self.upgrades.fallback_bytes(&self.cache,r.ticket).unwrap()).context("retained fallback union overflow")?;
                    continue;
                }
            }
            let bytes = if matches!(r.readiness, Readiness::Coarse | Readiness::Fine) {
                PageCost::get(&mut self.required_gpu.costs[index], r.ticket, families, || {
                    view_distance::page_gpu_bytes_with_landmarks(tile, renderer, 0)
                }) + view_distance::retained_landmarks(tile, renderer, &self.cache)
            } else {
                view_distance::page_gpu_bytes(tile, renderer)?
            };
            total = total
                .checked_add(bytes.max(r.gpu_bytes))
                .context("complete render union byte overflow")?;
            needed = needed
                .checked_add(bytes.saturating_sub(r.gpu_bytes))
                .context("outstanding render union byte overflow")?;
            complete &= matches!(r.readiness, Readiness::Coarse | Readiness::Fine);
        }
        let base_complete=complete&&unknown==0;
        let candidate=self.upgrades.required_render(&self.cache,renderer,self.ground_spacing,self.roof_clutter,|id|tiles.contains(id));
        if let Some(candidate)=candidate{
            if let Some(bytes)=candidate.bytes{
                if !candidate.charged{
                    total=total.checked_add(bytes).context("required Scene old+candidate union overflow")?;
                    needed=needed.checked_add(bytes).context("required Scene outstanding candidate overflow")?;
                }
            }else{unknown+=1;}
        }
        self.required_gpu.candidate=candidate;
        self.required_gpu.base_complete=base_complete;
        self.required_gpu.tiles = tiles;
        self.required_gpu.known_total = (unknown == 0).then_some(total);
        self.required_gpu.unknown = unknown;
        self.required_gpu.outstanding = needed;
        self.required_gpu.complete = base_complete && candidate.is_none()&&!scene_cpu_pending;
        let funded = if let Some(claim) = &mut self.required_gpu.claim {
            self.cache.resize_unused_gpu_claim(claim, needed)
        } else {
            self.required_gpu.claim = self.cache.reserve_temporary_gpu(needed);
            self.required_gpu.claim.is_some()
        };
        self.required_gpu.wait = if unknown != 0 {
            Some("required render CPU packet unknown")
        } else if !funded {
            Some("same-cache complete required render GPU claim")
        } else if self.actor_gpu_waiting() {
            Some("required actor overlap admission")
        } else if scene_cpu_pending{
            Some("required Scene source/cook preparation")
        } else if candidate.is_some(){
            Some("required page replacement upload/publication")
        } else if !self.required_gpu.complete {
            Some("required render packet upload")
        } else {
            None
        };
        // The same whole-page retirement also funds genuine mandatory actor
        // overlap. A funded page claim must not strand that independent owner.
        #[cfg(feature="rapier-physics")]
        let source_cpu_room=if let (Some((scope,p)),Some(SupportRegion::SourceCrowd(bounds)),Some(_))=(continuation.zip(physics),self.rider_support,overhead){
            p.population_world_support_consumed(scope)?&&!self.source_crowd_region_ready(bounds)
        }else{false};
        #[cfg(not(feature="rapier-physics"))]
        let source_cpu_room={let _=continuation;false};
        // A post-ACK chosen Source query may need a residency slot, even when
        // GPU quota is already funded. Retire only a real off-keep optional
        // image; all CPU/Scene/constructor owners remain independently paid.
        let close_room = self.required_gpu.complete && funded
            && source_priority::close_needs_room(&self.cache, self.close.gpu_wait, total,
                |id| tiles.contains(id));
        let required = !funded || self.actor_gpu_waiting() || source_cpu_room || close_room;
        // One optional image per acknowledged fence. The queue retains its
        // full byte charge until then. Never turn background trimming into
        // a reason for the player to wait for an otherwise complete scene.
        if self.retiring_images() || (!required && !self.memory.needs_image_room(|| self.charged_gpu_bytes())) {
            return Ok(());
        }
        // Only genuinely optional pages can yield. In particular required=false
        // sun/fence casters, probe directions and accepted main images are kept.
        // Keep the paid initial-image prerequisite until captured IR exists;
        // thereafter CPU source/cook work no longer needs that GPU reservation.
        let over_target = self.memory.above_gpu_target(|| self.charged_gpu_bytes());
        let victim = optional_image_victim(&self.cache, &tiles, required || over_target,
            |t| self.initial_source_upload_required(physics, t) || self.upgrades.render_pin() == Some(t),
            |t| renderer.source_view_page_drawn(self.upgrades.fallback_ticket(&self.cache, t).unwrap_or(t)),
        );
        let Some(ticket) = victim else {
            return Ok(());
        };
        let Some(cpu) = self.cache.reserve_temporary_cpu(RETIRE_CPU) else {
            if required { self.required_gpu.wait = Some("required render retirement callback CPU credit"); }
            return Ok(());
        };
        self.retire_optional_image(renderer, ticket, cpu)?;
        if required { self.required_gpu.wait = Some("optional GPU retirement acknowledgement"); }
        Ok(())
    }

    pub(crate) fn retiring_images(&self) -> bool {
        self.required_gpu.retiring.load(Ordering::Acquire) != 0
    }

    pub(crate) fn make_shadow_room(&mut self, renderer: &mut Renderer,
        physics: &crate::native_physics_main::State, quote: usize) -> Result<bool> {
        if !self.required_gpu.complete || self.actor_gpu_waiting() || self.retiring_images()
            || self.close.gpu_wait.is_some() { return Ok(false); }
        let current = self.collect_render_union(renderer, None, None, false)?;
        let Some(ticket) = source_priority::shadow_victim(&self.cache, quote, |t| {
            current.contains(t.tile) || self.required_gpu.protected(t)
                || self.initial_source_upload_required(Some(physics), t)
        }) else { return Ok(false) };
        let Some(cpu) = self.cache.reserve_temporary_cpu(RETIRE_CPU) else { return Ok(false) };
        self.retire_optional_image(renderer, ticket, cpu)?;
        Ok(true)
    }

    fn retire_optional_image(&mut self, renderer: &mut Renderer, ticket: Ticket,
        cpu: TemporaryCpu) -> Result<()> {
        anyhow::ensure!(
            self.cache.defer_optional_render(ticket),
            "optional GPU retirement lost classification/ticket"
        );
        let gpu = self.cache.retire_render(ticket)?;
        let bytes = gpu.bytes();
        self.uploads.remove(&ticket);
        self.wires.retire_render(ticket);
        self.shades.retire_render(ticket, renderer);
        self.water.retire_render(ticket, renderer);
        self.tram_rails.retire_render(ticket, renderer);
        self.tram_bed.retire_render(ticket, renderer);
        renderer.retire_tile(ticket);
        self.required_gpu
            .retiring
            .fetch_add(bytes, Ordering::AcqRel);
        let retired = Retired {
            gpu: Some(gpu),
            _cpu: cpu,
            pending: self.required_gpu.retiring.clone(),
            bytes,
        };
        // Include pending upload writes even when no draw follows this retirement.
        renderer.queue.submit([]);
        renderer.queue.on_submitted_work_done(move || drop(retired));
        Ok(())
    }
    pub(crate) fn parking_semantic_keep(&self,renderer:&Renderer,circles:&[([f64;2],f64)]) -> Result<[Option<TileId>;49]> {
        let protected=self.collect_render_union(renderer, None, None, false)?;
        parking_homes(
            &self.cache,
            |id| protected.contains(id) || self.retains_platform(id),
            |id| {
                for &(point, radius) in circles {
                    if self.coverage.source_keeps_tile(id, point, radius)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            },
        )
    }
    pub(crate) fn required_upload_pending(&self) -> bool {
        self.required_gpu.uploading_replacement(self.upgrades.render_pin())
    }
    pub(super) fn required_gpu_status(&self) -> serde_json::Value {
        let s = &self.required_gpu;
        serde_json::json!({"known_union_bytes":s.known_total,"outstanding_bytes":s.outstanding,"reserved_unused_bytes":s.bytes(),"unknown_packets":s.unknown,"ready":s.complete,"current_packets_ready":s.base_complete,"scene_cpu_pending":s.scene_cpu_pending,"scene_candidate":s.candidate,"wait":s.wait,"retiring_queue_bytes":s.retiring.load(Ordering::Acquire),"protected":s.tiles.slice(),"metadata_bytes":CPU_BYTES})
    }
}
