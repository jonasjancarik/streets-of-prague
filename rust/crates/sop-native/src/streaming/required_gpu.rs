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
impl Default for Tiles {
    fn default() -> Self {
        Self {
            rows: [TileId(0, 0); 49],
            len: 0,
        }
    }
}
impl Tiles {
    fn add(&mut self, id: TileId) -> Result<()> {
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
pub(super) struct State {
    pub tiles: Tiles,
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
    }
    pub fn protected(&self, ticket: Ticket) -> bool {
        self.tiles.contains(ticket.tile)
    }
    pub fn bytes(&self) -> usize {
        self.claim.as_ref().map_or(0, TemporaryGpu::bytes)
    }
}
pub(super) const CPU_BYTES: usize = size_of::<State>()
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
impl Streaming {
    fn collect_render_union(
        &self,
        renderer: &Renderer,
        demand: Option<&[Demand]>,
    ) -> Result<Tiles> {
        let mut out = Tiles::default();
        if let Some(demand) = demand {
            for row in demand.iter().filter(|d| d.required) {
                out.add(row.tile)?;
            }
        }
        for r in self.cache.residents() {
            if demand.is_none() && r.required()
                || renderer.source_view_page_drawn(self.upgrades.fallback_ticket(&self.cache,r.ticket).unwrap_or(r.ticket))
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
                .filter(|e| sop_world::landmarks::coupled_neighbor(e).is_some())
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
        renderer: &Renderer,
        demand: &mut Vec<Demand>,
    ) -> Result<(Tiles, overlay_ground::Plan, Option<TemporaryCpu>)> {
        let tiles = self.collect_render_union(renderer, Some(demand))?;
        let ground=overlay_ground::Plan::prepare(&self.cache,&self.tram_rails,&self.tram_bed,demand,tiles.slice())?;
        let mut complete = tiles;
        for &id in ground.cpu.slice(){complete.add(id)?;}
        for row in demand.iter().filter(|d| d.required || d.cpu_required) {
            complete.add(row.tile)?;
        }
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
        let keep = 49 - missing;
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
                demand.push(Demand {
                    tile,
                    priority: 1900,
                    required: false,
                    cpu_required: ground.cpu.contains(tile),
                    gpu_requested: tiles.contains(tile),
                });
            }
        }
        Ok((tiles, ground, credit))
    }
    pub(super) fn initial_source_upload_required(&self,physics:Option<&crate::native_physics_main::State>,ticket:Ticket)->bool{
        self.cache.resident(ticket.tile).is_some_and(|r|r.ticket==ticket&&source_priority::initial_capture_prerequisite(
            physics.is_some_and(|p|p.capture_required(ticket.tile)),r.gpu_requested(),
            r.payload.as_ref().is_some_and(|p|matches!(&p.physics,Ok(None)))))
    }
    pub(super) fn sync_required_gpu(&mut self, renderer: &mut Renderer,physics:Option<&crate::native_physics_main::State>) -> Result<()> {
        let scene_cpu_pending=physics.is_some_and(|p|p.needs_cpu_preparation(&self.cache));
        self.required_gpu.scene_cpu_pending=scene_cpu_pending;
        let tiles = match self.collect_render_union(renderer, None) {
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
        for &id in tiles.slice() {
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
            if let Some(old)=self.upgrades.fallback_ticket(&self.cache,r.ticket){
                // The old Page has its own real payload/device/loans. This is
                // CURRENT coarse coverage, never the new fine image or credit
                // for a future upload. That upload uses spare paid quota below.
                if renderer.tile_page_bytes(old).is_some(){
                    total=total.checked_add(self.upgrades.fallback_bytes(&self.cache,r.ticket).unwrap()).context("retained fallback union overflow")?;
                    continue;
                }
            }
            let bytes = if matches!(r.readiness,Readiness::Coarse|Readiness::Fine){view_distance::page_retained_gpu_bytes(tile,renderer,&self.cache)}else{view_distance::page_gpu_bytes(tile, renderer)?};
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
        if (funded && !self.actor_gpu_waiting()) || self.required_gpu.retiring.load(Ordering::Acquire) != 0 {
            return Ok(());
        }
        // Only genuinely optional pages can yield. In particular required=false
        // sun/fence casters, probe directions and accepted main images are kept.
        // Keep the paid initial-image prerequisite until captured IR exists;
        // thereafter CPU source/cook work no longer needs that GPU reservation.
        let victim = self
            .cache
            .residents()
            .filter(|r| r.gpu_bytes != 0 && !tiles.contains(r.ticket.tile)&&!self.initial_source_upload_required(physics,r.ticket))
            .max_by_key(|r| (r.priority(), r.ticket))
            .map(|r| r.ticket);
        let Some(ticket) = victim else {
            return Ok(());
        };
        let Some(cpu) = self.cache.reserve_temporary_cpu(RETIRE_CPU) else {
            self.required_gpu.wait = Some("required render retirement callback CPU credit");
            return Ok(());
        };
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
        self.required_gpu.wait = Some("optional GPU retirement acknowledgement");
        Ok(())
    }
    pub(crate) fn parking_semantic_keep(&self,renderer:&Renderer,circles:&[([f64;2],f64)]) -> Result<[Option<TileId>;49]> {
        let protected=self.collect_render_union(renderer,None)?;
        let mut keep=[None;49];let mut len=0;
        for resident in self.cache.residents().filter(|r|r.payload.is_some()) {
            let id=resident.ticket.tile;
            let mut wanted=protected.contains(id);
            for &(point,radius) in circles { wanted|=self.coverage.source_keeps_tile(id,point,radius)?; }
            if wanted { anyhow::ensure!(len<keep.len(),"Source parking semantic keep exceeds existing49 World owners");keep[len]=Some(id);len+=1; }
        }
        Ok(keep)
    }
    pub(super) fn required_gpu_status(&self) -> serde_json::Value {
        let s = &self.required_gpu;
        serde_json::json!({"known_union_bytes":s.known_total,"outstanding_bytes":s.outstanding,"reserved_unused_bytes":s.bytes(),"unknown_packets":s.unknown,"ready":s.complete,"current_packets_ready":s.base_complete,"scene_cpu_pending":s.scene_cpu_pending,"scene_candidate":s.candidate,"wait":s.wait,"retiring_queue_bytes":s.retiring.load(Ordering::Acquire),"protected":s.tiles.slice(),"metadata_bytes":CPU_BYTES})
    }
}
