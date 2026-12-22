use super::super::*;
mod physics;
mod render_fallback;
type WorkerFloors = arrayvec::ArrayVec<(Ticket, usize), CPU_WORLDS>;
pub(crate) const UPGRADE_CPU_BYTES:usize=render_fallback::CPU_BYTES
    +std::mem::size_of::<Option<physics::UnchangedCook>>()
    // The optional pole witness can outlive the donor's last strong owner.
    +std::mem::size_of::<Option<crate::native_stream_wires::UpgradeGround>>()
    +std::mem::size_of::<World>() + 2 * std::mem::size_of::<usize>()
    +std::mem::size_of::<WorkerFloors>()
    +std::mem::size_of::<[Option<PublishedOpening>;8]>()+std::mem::size_of::<usize>();
use physics::Cooked;
use crate::native_physics_main::State as Physics;
use anyhow::{Context, ensure};
use sop_world::{
    chunks::Chunk,
    streaming::{Replacement, TemporaryCpu, TemporaryGpu},
};
use std::sync::{
    Weak,
    atomic::{AtomicBool, Ordering},
};
mod passage_neighbors;

fn unfinished_opening(tile:&PreparedTile)->bool {
    tile.world.source_ground && !tile.world.passages.pending_ground_neighbors().is_empty()
}
use passage_neighbors::{GroundNeighbor,ground_neighbors,ground_neighbors_ready};

#[derive(Clone)]
struct Key {
    spacing:Option<sop_world::ground_quality::Spacing>,
    roof_clutter:bool,
    physical:Option<Weak<sop_world::physics_source::Prepared>>,
    capture:bool,
    scene:bool,
    passage_admitted:bool,
    world_only:bool,
    neighbors:Vec<GroundNeighbor>,
    epoch: u64,
    replacement: Replacement,
    digest: [u8; 32],
    land_admitted:bool,
    fences_admitted:bool,
    tram_admitted:bool,
    shell_admitted:bool,
    world: Weak<World>,
    chunks: Weak<Vec<Chunk>>,
    index: Weak<MapIndex>,
}
impl Key {
    fn current(&self, epoch: u64, cache: &Cache<PreparedTile>) -> bool {
        self.epoch == epoch
            && cache.replacement_current(&self.replacement)
            && cache
                .resident(self.replacement.old().tile)
                // Never promote an unpublished, ground-only preparation
                // into a render job when the camera moves during the cook.
                .filter(|r|!self.world_only || passage_neighbors::unshown(r))
                .and_then(|r| r.payload.as_ref())
                .is_some_and(|p| {
                    p.source_digest == self.digest
                        && self.world.as_ptr() == Arc::as_ptr(&p.world)
                        && self.chunks.as_ptr() == Arc::as_ptr(&p.chunks)
                        && self.index.as_ptr() == Arc::as_ptr(&p.world.index)
                })&&self.neighbors.iter().all(|n|n.current(cache))
    }
    fn same(&self, other: &Self) -> bool {
        self.epoch == other.epoch
            && self.replacement.next() == other.replacement.next()
            && self.world.ptr_eq(&other.world)
            && self.chunks.ptr_eq(&other.chunks)
    }
}
/// Only real current Cache demand can claim coarse CPU priority. Failed/known
/// payloads are separate states; no hypothetical job or actor is manufactured.
fn required_cpu_packet<T>(cache:&Cache<T>,protected:impl Fn(Ticket)->bool)->bool{
    cache.residents().any(|r|r.payload.is_none()&&matches!(r.readiness,Readiness::Queued|Readiness::Loading)
        &&(r.required()||r.cpu_required()||protected(r.ticket)))
}
struct Candidate {
    checked: Option<physics::UnchangedCook>,
    water: Option<crate::native_water_jobs::Replacement>,
    tile: PreparedTile,
    cooked: Option<Cooked>,
    shape_credit:Option<TemporaryCpu>,
    _permit: TemporaryCpu,
    gpu_bytes: usize,
    _map_scope:Option<Arc<crate::native_physics_main::MapScope>>,
}
/// Move only a joined candidate's exclusive, still-paid spare. The caller has
/// authenticated complete staged installation and its construction floor.
/// No live Scene, escaped worker, old resident or future refund contributes.
fn joined_credit<T>(cache:&Cache<T>,permit:&mut TemporaryCpu,bytes:usize,spare:&mut usize)->Result<Option<TemporaryCpu>>{
    ensure!(cache.owns_temporary_cpu(permit),"R1 joined credit has foreign Cache owner");
    if let Some(credit)=cache.reserve_temporary_cpu(bytes){return Ok(Some(credit));}
    if bytes>*spare{return Ok(None);}
    let mut credit=cache.reserve_temporary_cpu(0).context("R1 zero-byte same-Cache transfer token")?;
    permit.move_bytes_to(&mut credit,bytes)?;
    *spare-=bytes;
    Ok(Some(credit))
}
struct Pending {
    wire_source: Option<crate::native_stream_wires::UpgradeGround>,
    key: Key,
    cancel: Arc<AtomicBool>,
    candidate: Option<Candidate>,
    gpu_owner: Option<sop_render::RendererOwner>,
    uploaded: usize,
    gpu_bytes: usize,
    charged: bool,
    scene_expected:bool,
    budget:sop_world::tile_job::physics_budget::WorkerBudget,
    retirement_cpu:Option<TemporaryCpu>,
}
impl Pending {
    fn metered_plain_ground(&self) -> bool {
        !self.key.capture && !self.key.scene && !self.scene_expected
            && self.key.neighbors.is_empty()
            && matches!(self.budget, sop_world::tile_job::physics_budget::WorkerBudget::SourceGroundWithin { .. })
    }
    // A joined replacement for a required visible home needs its old image
    // and the new packet at once. Quote both through the same union that
    // funds uploads and retires only off-keep optional images after ACK.
    fn needs_render_claim(&self, cache: &Cache<PreparedTile>, protected: bool,
        spacing: Option<sop_world::ground_quality::Spacing>, roof_clutter: bool) -> bool {
        if self.key.scene || self.scene_expected { return true; }
        let old = self.key.replacement.old();
        protected && cache.resident(old.tile).is_some_and(|r| {
            r.ticket == old && r.payload.as_ref().is_some_and(|p| {
                p.world.render_spacing != spacing || p.world.render_roof_clutter != roof_clutter
                    || self.candidate.as_ref().is_some_and(|candidate| {
                        (self.key.passage_admitted && !self.key.neighbors.is_empty()
                            && !p.world.passages.pending_ground_neighbors().is_empty())
                            || (r.required() && (self.metered_plain_ground()
                                || (self.budget == sop_world::tile_job::physics_budget::WorkerBudget::SourceGround
                                    && !candidate.tile.world.landmarks.replacements.is_empty())))
                    })
            })
        })
    }
    /// Cancellation is sealed even if demand returns before the worker's ack.
    /// Both update and completion must use this SAME live ownership predicate.
    fn current(&self,epoch:u64,cache:&Cache<PreparedTile>,spacing:Option<sop_world::ground_quality::Spacing>,roof_clutter:bool,required:bool)->bool{
        !self.cancel.load(Ordering::Acquire)&&self.key.spacing==spacing&&self.key.roof_clutter==roof_clutter&&required&&self.key.current(epoch,cache)
    }
}
/// Exact additional candidate in the same current/accepted render union.
#[derive(Clone,Copy,serde::Serialize)]
pub(crate) struct RequiredRender {
    pub ticket:Ticket,
    pub next:Ticket,
    pub bytes:Option<usize>,
    pub charged:bool,
    pub render:bool,
}
const RETIRE_CPU:usize=RENDER_RETIRE_CPU_BYTES;
// A CPU-only opening can leave the render union in the same update as
// publication. Keep only committed ticket identities, never World owners.
#[derive(Clone,Copy,serde::Serialize)]
struct PublishedOpening { old:Ticket, next:Ticket }
#[derive(Default)]
pub(crate) struct State {
    published_openings:[Option<PublishedOpening>;8],
    opening_cursor:usize,
    epoch: u64,
    fallbacks:render_fallback::Fallbacks,
    pending: Option<Pending>,
    failed: Vec<(u64, Ticket, Option<sop_world::ground_quality::Spacing>,bool)>,
    error: Option<String>,
    prepared: u64,
    published: u64,
    cancelled: u64,
    budget_refusals: u64,
    ground_demand_refusals:u64,
    budget_before: usize,
    budget_after: usize,
    retired: Vec<Ticket>,
    wait: Option<&'static str>,
    required_credit_wait: Option<Ticket>,
    worker_floors: WorkerFloors,
}
// Capture retains collision IR for later use. Only scene tickets cook it
// here. As at publication, recheck the live footprint after demand changes.
#[cfg(feature="rapier-physics")]
fn companion_span(scene: bool, capture: bool, expected: bool, required: bool) -> Option<&'static str> {
    if scene || expected || required {
        None
    } else if capture {
        Some("r1_cook_beside_retained_ir")
    } else {
        Some("r1_cook_beside_visual")
    }
}

impl State {
    pub(crate) fn scripted_first_error(&self)->Option<&str>{self.error.as_deref()}
    pub(crate) fn hold_source_retirement(&mut self){self.wait=Some("Source parked semantic retirement acknowledgement");}
    pub(crate) fn required_render(&self,cache:&Cache<PreparedTile>,renderer:&Renderer,spacing:Option<sop_world::ground_quality::Spacing>,roof_clutter:bool,protected:impl Fn(TileId)->bool)->Option<RequiredRender>{
        let p=self.pending.as_ref()?;
        if !p.needs_render_claim(cache,protected(p.key.replacement.old().tile),spacing,roof_clutter)
            || !p.current(self.epoch,cache,spacing,roof_clutter,true){return None;}
        let r=cache.resident(p.key.replacement.old().tile)?;
        let render=match r.readiness{
            Readiness::Coarse|Readiness::Fine=>true,
            Readiness::Collision if !r.gpu_requested()&&r.gpu_bytes==0=>false,
            _=>return Some(RequiredRender{ticket:r.ticket,next:p.key.replacement.next(),bytes:None,charged:false,render:true}),
        };
        Some(RequiredRender{ticket:r.ticket,next:p.key.replacement.next(),
            bytes:p.candidate.as_ref().and_then(|c|if render{if p.charged{Some(p.gpu_bytes)}else{super::super::view_distance::replacement_gpu_bytes(r.ticket,&c.tile,renderer,cache).ok()}}else{Some(0)}),charged:p.charged,render})
    }
    pub(crate) fn render_pin(&self)->Option<Ticket>{
        self.pending.as_ref().filter(|p|p.charged).map(|p|p.key.replacement.old())
    }
    fn requires_cpu_room(&self,cache:&Cache<PreparedTile>)->bool {
        self.required_credit_wait.is_some_and(|ticket|
            cache.resident(ticket.tile).is_some_and(|r|
                r.ticket==ticket&&r.required()&&r.payload.is_some()))
    }
    // The full worker still has its ordinary hard limit. Only a measured
    // shortfall on an unaliased, metered Scene can request more headroom.
    // If a later phase needs more space again, allow just the full recipe.
    fn retry_worker(&mut self, old: Ticket, paid: usize, required: usize) -> bool {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let full = WorkerBudget::Generated.bytes();
        if required <= paid || required > full {
            return false;
        }
        let floor = if let Some((_, floor)) = self.worker_floors.iter_mut().find(|r| r.0 == old) {
            if paid < *floor {
                return false;
            }
            *floor = full;
            full
        } else {
            if self.worker_floors.try_push((old, required)).is_err() {
                return false;
            }
            required
        };
        tracing::info!(target:"sop_native::r1", ?old, paid, floor, "metered Scene requires a larger worker");
        self.wait = Some("measured_worker_retry");
        true
    }

    fn fail(&mut self, epoch: u64, old: Ticket, spacing:Option<sop_world::ground_quality::Spacing>,roof_clutter:bool,mut error: String) -> Result<()> {
        // One refusal per current CPU owner. A visual failure must keep
        // the authoritative page alive even outside the old 3x3 core.
        const LIMIT:usize=sop_world::streaming::NATIVE_CPU_WORLDS;
        self.failed.retain(|(_,ticket,_,_)|ticket.tile!=old.tile);
        ensure!(self.failed.len()<LIMIT, "R1 failed upgrade record limit");
        if self.failed.capacity()<LIMIT {
            self.failed.try_reserve_exact(LIMIT-self.failed.len())?;
        }
        if error.len() > 2048 {
            let mut end = 2045;
            while !error.is_char_boundary(end) {
                end -= 1;
            }
            error.truncate(end);
            error.push_str("...");
        }
        tracing::warn!(target:"sop_native::r1",epoch,?old,?spacing,roof_clutter,%error,"Source replacement refused, retaining prior owner");
        self.failed.push((epoch, old,spacing,roof_clutter));
        self.error = Some(error);
        self.wait = Some("failed_source_or_preflight");
        Ok(())
    }
    pub(crate) fn spacing_error(&self,cache:&Cache<PreparedTile>,target:Option<sop_world::ground_quality::Spacing>,roof_clutter:bool)->Option<&str>{
        self.failed.iter().any(|(epoch,ticket,spacing,clutter)|*epoch==self.epoch&&*spacing==target&&*clutter==roof_clutter&&cache.resident(ticket.tile).is_some_and(|r|r.ticket==*ticket)).then_some(self.error.as_deref().unwrap_or("actual Source candidate refused; prior descriptor retained"))
    }
    /// A retained fully prepared candidate still owns replacement/Cache credit,
    /// but its blocking CPU task has joined before candidate becomes Some.
    fn joined_optional_candidate(&self)->bool{
        self.pending.as_ref().is_some_and(|p|
            p.candidate.is_some()&&source_priority::optional_source(p.key.scene,p.key.capture)&&!p.scene_expected&&!p.charged&&p.uploaded==0)
    }
    fn joined_optional_gpu_wait(&self)->bool{
        self.wait==Some("primary_gpu_admission")&&self.joined_optional_candidate()
    }
    fn preempt_for_parking(&self,need:Option<(usize,bool)>,headroom:usize)->bool{
        let Some((bytes,blocked_lane))=need else{return false;};
        (blocked_lane||headroom<bytes)&&self.joined_optional_gpu_wait()
    }
    pub(crate) fn yield_for_parking_recipe(&mut self, bytes: usize, headroom: usize) {
        if bytes <= sop_world::tile_job::physics_budget::WORKER_BYTES
            && self.preempt_for_parking(Some((bytes, false)), headroom)
        {
            self.cancel_worker();
        }
    }
    // Physical or constructor demand can arrive after optional work starts.
    // Ask its private decoder to stop at the next cancellation boundary.
    // The running worker still owns the job slot and its entire loan until
    // complete_r1_upgrade receives it and discards the stale result.
    pub(crate) fn interrupt_optional_decode(&self, source_cpu: bool) {
        if source_cpu && let Some(p) = &self.pending
            && p.candidate.is_none() && source_priority::optional_source(p.key.scene,p.key.capture)
            && !p.scene_expected && !p.charged && p.gpu_owner.is_none() && p.uploaded == 0
        {
            p.cancel.store(true, Ordering::Release);
        }
    }
    fn preempt_for_required_cpu(&self,needed:bool)->bool{
        needed&&self.joined_optional_candidate()
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn companion_cook_span(&self, physics:&Physics, cache:&Cache<PreparedTile>) -> Option<&'static str> {
        let p = self.pending.as_ref()?;
        // A worker building the replacement has yet to change any Scene
        // expectation. Allow a different street to finish a held vehicle
        // step while the old geometry still serves all its current actors.
        if p.key.scene && p.candidate.is_none() && !p.scene_expected
            && !p.cancel.load(Ordering::Acquire) && cache.replacement_current(&p.key.replacement)
            && physics.independent_support_cook(cache, p.key.replacement.old())
        {
            return Some("r1_cook_beside_live_replacement");
        }
        companion_span(p.key.scene, p.key.capture, p.scene_expected,
            physics.capture_required(p.key.replacement.old().tile))
    }
    // A joined replacement stays in Cache::in_flight until its redraw
    // transaction commits. Only that exact ticket can be driven by redraw.
    pub(crate) fn awaiting_publication(&self, cache: &Cache<PreparedTile>) -> bool {
        self.pending.as_ref().is_some_and(|p| p.candidate.is_some()
            && cache.replacement_current(&p.key.replacement))
    }
    // Only the private decode phase has no shared publication or scene work.
    pub(crate) fn optional_decode(&self, cache: &Cache<PreparedTile>) -> Option<Ticket> {
        let p = self.pending.as_ref()?;
        (p.candidate.is_none() && source_priority::optional_source(p.key.scene, p.key.capture)
            && !p.scene_expected && !p.charged && p.gpu_owner.is_none() && p.uploaded == 0
            && !p.cancel.load(Ordering::Acquire) && cache.replacement_current(&p.key.replacement))
            .then(|| p.key.replacement.old())
    }
    // The old ticket stays resident while this private decode owns one
    // slot. The other may prepare an unrelated, already resident street.
    #[cfg(feature="rapier-physics")]
    pub(crate) fn lookahead_peer(&self) -> Option<&Replacement> {
        let p = self.pending.as_ref()?;
        (!p.key.scene && !p.scene_expected && p.candidate.is_none()
            && !p.cancel.load(Ordering::Acquire)).then_some(&p.key.replacement)
    }
    /// Keep counting a paid replacement through its private upload.
    /// After join use the actual remaining loan only for a bounded tile
    /// with no Scene handoff. A cooked shape can keep its own credit.
    #[cfg(feature="rapier-physics")]
    pub(crate) fn replacement_worker_bytes(&self, cache: &Cache<PreparedTile>) -> usize {
        let Some(p) = self.pending.as_ref().filter(|p| !p.cancel.load(Ordering::Acquire)
            && cache.replacement_current(&p.key.replacement)) else { return 0; };
        let Some(c) = p.candidate.as_ref() else { return p.budget.bytes(); };
        if !p.key.scene && !p.scene_expected && c.cooked.is_none()
            && c.shape_credit.is_none() && cache.owns_temporary_cpu(&c._permit)
            && c.tile.cpu_budget_bytes <= sop_world::tile_job::physics_budget::RETAINED_BYTES
        {
            return c._permit.bytes().min(p.budget.bytes());
        }
        0
    }
    pub(crate) fn worker_running(&self) -> bool {
        self.pending.as_ref().is_some_and(|p|p.candidate.is_none())
    }
    pub fn active(&self) -> bool {
        self.pending.is_some()
    }
    pub fn cancel_worker(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.cancel_worker();
    }
}
struct Work {
    #[cfg(feature = "rapier-physics")]
    check_recipe: bool,
    water: Option<TemporaryCpu>,
    ground_work:sop_world::ground_work::Profile,
    neighbors:Vec<sop_world::native_wires::Coverage>,
    budget:sop_world::tile_job::physics_budget::WorkerBudget,
    key: Key,
    cancel: Arc<AtomicBool>,
    permit: TemporaryCpu,
    map_scope:Option<Arc<crate::native_physics_main::MapScope>>,
}
type PreparedUpgrade = (
    PreparedTile, Option<Cooked>, Option<crate::native_water_jobs::Replacement>, Option<physics::UnchangedCook>,
);
pub(crate) struct Finished {
    key: Key,
    result: Result<PreparedUpgrade>,
    permit: Option<TemporaryCpu>,
    map_scope:Option<Arc<crate::native_physics_main::MapScope>>,
}
impl Work {
    fn failed(self, error: String) -> Finished {
        Finished {
            key: self.key,
            result: Err(anyhow::Error::msg(error)),
            permit: Some(self.permit),
            map_scope:self.map_scope,
        }
    }
    fn prepare(
        self,
        bytes: TileBytes,
        index: Arc<MapIndex>,
        sources: Option<Arc<sop_world::tile_sources::TileSources>>,
        catalogue: Option<Arc<sop_world::native_bins::Catalogue>>,
    ) -> Finished {
        let result = (|| -> Result<_> {
            ensure!(!self.cancel.load(Ordering::Acquire), "R1 upgrade cancelled");
            ensure!(self.permit.bytes()>=self.budget.bytes(),"R1 upgrade worker budget not reserved");
            ensure!(
                self.key.index.as_ptr() == Arc::as_ptr(&index),
                "R1 upgrade map owner changed"
            );
            let (standing,standing_admitted,land,fences,tram)={let old=self.key.world.upgrade().context("R1 standing source World retired")?;(old.standing_request,old.standing.is_some(),old.land_use_request,old.mapped_fences_request,old.static_tram_request)};
            let bytes=bytes.with_ground_work(self.ground_work).with_worker_budget(self.budget).with_roof_clutter(self.key.roof_clutter).with_standing_request(standing).with_land_use_request(land).with_mapped_fences_request(fences).with_static_tram_request(tram);
            let bytes=if let Some(spacing)=self.key.spacing{bytes.with_ground_spacing(spacing)?}else{bytes};
            let tile=if self.key.capture {
                bytes.build_r1_with_coverage(index,sources,catalogue,&self.neighbors,||self.cancel.load(Ordering::Acquire))?
            }else{bytes.with_source_ground().build_with_sources_and_coverage_and_bins(index,sources,&self.neighbors,catalogue,||self.cancel.load(Ordering::Acquire))?};
            if !self.key.capture && !self.neighbors.is_empty()
                && matches!(self.budget, sop_world::tile_job::physics_budget::WorkerBudget::GeneratedWithin { .. })
            {
                ensure!(tile.world.landmarks.errors.is_empty(),
                    "refined passage landmark preparation refused: {:?}", tile.world.landmarks.errors);
            }
            {let old=self.key.world.upgrade().context("landmark old Source World retired")?;
                for admitted in &old.landmarks.replacements{ensure!(tile.world.landmarks.replacements.iter().any(|new|new.digest==admitted.digest&&Arc::ptr_eq(&new.model,&admitted.model)),"Source landmark candidate lost admitted model/ownership; retaining old World");}
            }
            if self.key.world.upgrade().is_some_and(|w|w.render_roof_clutter!=self.key.roof_clutter){ensure!(tile.shell.as_ref().is_ok_and(|s|s.as_ref().is_some_and(|s|s.stats.unprepared_roof_parents==0)),"Source roof quality has another unprepared exact-parent owner; retaining previous page");}
            ensure!(tile.world.render_roof_clutter==self.key.roof_clutter,"roof visual descriptor lost before publication");
            ensure!(tile.world.render_spacing==self.key.spacing,"ground render descriptor lost before publication");
            // Only a live, uninstalled recipe is worth comparing. Do this
            // while both owners are paid and the worker has their geometry.
            #[cfg(feature = "rapier-physics")]
            let checked = if self.check_recipe
                && let Some(old) = self.key.physical.as_ref().and_then(Weak::upgrade)
                && let Ok(Some(new)) = &tile.physics
            {
                let proof = crate::native_physics::CachedCook::check_replacement(&old, new);
                tracing::debug!(target:"sop_native::residency", ticket=?self.key.replacement.old(),
                    same=proof.is_some(), "collision replacement checked");
                proof
            } else { None };
            #[cfg(not(feature = "rapier-physics"))]
            let checked: Option<physics::UnchangedCook> = None;
            if checked.is_none() && self.key.world.upgrade().is_some_and(|w|w.render_spacing!=self.key.spacing||w.render_roof_clutter!=self.key.roof_clutter) && let Some(old)=self.key.physical.as_ref().and_then(Weak::upgrade){
                let new=tile.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("existing physical source lost")?;
                if let Some((reason, kind)) = old.geometry_difference(new) {
                    anyhow::bail!("render-only request changed exact authoritative Source geometry: {reason} {kind:?}");
                }
            }
            ensure!(tile.cpu_budget_bytes<=self.permit.bytes(),"Source candidate exceeds its actual worker reservation");
            {let old=self.key.world.upgrade().context("sign old Source World retired")?;ensure!(old.traffic_signs.get().is_none()||tile.world.traffic_signs.get().is_some(),"Source sign candidate lost admitted family; retaining old World");}
            ensure!(tile.world.source_ground,"requested actual Source ground candidate refused; retaining old World");
            ensure!(!self.key.capture||matches!(&tile.physics,Ok(Some(_))),"captured Source candidate lost actual IR; retaining old World");
            ensure!(!self.key.passage_admitted||tile.world.passages.prepared.is_some(),"actual neighboring passage candidate refused; retaining coherent old World");
            ensure!(!(self.key.shell_admitted||!self.key.roof_clutter)||tile.shell.as_ref().is_ok_and(|p|p.as_ref().is_some_and(|p|p.owns(&tile.world.index))),"R1 Source shell candidate refused; retaining old family");
            ensure!(!self.key.tram_admitted||tile.static_tram.as_ref().is_ok_and(|p|p.is_some()),"R1 static tram candidate refused; retaining old family");
            ensure!(tile.world.static_tram_request==tram,"R1 static tram request lost");
            ensure!(!self.key.fences_admitted||tile.mapped_fences.as_ref().is_ok_and(|p|p.is_some()),"R1 mapped fence candidate refused; retaining old family");
            if self.key.land_admitted {
                tile.land_use.as_ref().map_err(|e|anyhow::anyhow!("R1 land candidate refused; retaining old family: {e}"))?
                    .as_ref().context("R1 land candidate missing; retaining old family")?;
            }
            ensure!(tile.world.land_use_request==land,"R1 land-use request lost");
            ensure!(tile.world.mapped_fences_request==fences,"R1 mapped fences request lost");
            ensure!(tile.world.standing_request==standing,"R1 standing request lost");
            ensure!(!standing_admitted||tile.world.standing.is_some(),"R1 standing candidate refused; retaining old family");
            ensure!(
                tile.source_digest == self.key.digest,
                "R1 upgrade actual source inputs changed"
            );
            ensure!(!self.key.scene||self.map_scope.is_some(),"actual required Scene map owner missing");
            let cooked=physics::cook(&tile,self.key.scene,&self.cancel,self.permit.bytes(),sop_world::streaming::checked_bytes(self.neighbors.iter().map(sop_world::native_wires::Coverage::temporary_bytes))?)?;
            let water = self.water.map(|permit| {
                crate::native_water_jobs::Replacement::prepare(&tile, permit, &self.cancel)
            }).transpose()?;
            Ok((tile, cooked, water, checked))
        })();
        Finished {
            key: self.key,
            result,
            permit: Some(self.permit),
            map_scope:self.map_scope,
        }
    }
}
fn required_within_sources(
    cache:&Cache<PreparedTile>,required:impl IntoIterator<Item=TileId>,selected:Option<TileId>,
    spacing:Option<sop_world::ground_quality::Spacing>,roof_clutter:bool,landmarks:bool,
)->Result<bool>{
    for id in required {
        // The selected OLD descriptor is precisely what this transaction will
        // replace. Its new recipe is authenticated by the private worker, not
        // by requiring the already-ready outcome before starting that worker.
        if selected==Some(id){continue;}
        let Some(tile)=cache.resident(id).and_then(|r|r.payload.as_ref())else{return Ok(false);};
        if tile.world.render_spacing!=spacing||tile.world.render_roof_clutter!=roof_clutter{return Ok(false);}
        if passage_neighbors::uses_ground_neighbors(tile,landmarks)?{return Ok(false);}
        if tile.physics.is_err(){return Ok(false);}
    }
    Ok(true)
}
impl Streaming {
    /// Only complete ordinary generated captures with no coupled donor work
    /// can use the existing actual-phase recipe, including validated render
    /// spacing whose physical/render phases quote the actual complete loan.
    /// This borrowed census neither
    /// allocates donor copies nor changes the current Source demand/order.
    fn required_within_eligible(&self,physics:&Physics,renderer:&Renderer,selected:Option<TileId>)->Result<bool>{
        if self.facades.is_some()||self.source.inner.dynamic_country().is_some(){return Ok(false);}
        let landmarks=renderer.native_landmarks_ready()&&self.landmark_assets.is_some();
        // Sealed sources still pass recipe/coupled checks. Physics separately
        // quotes every actual uninstalled cook and the next worker loan.
        required_within_sources(&self.cache,physics.demands().iter().map(|d|d.tile),selected,self.ground_spacing,self.roof_clutter,landmarks)
    }
    fn required_coarse_cpu(&self)->bool{required_cpu_packet(&self.cache,|t|self.required_gpu.protected(t))}

    fn cancel_upgrade_scene(&mut self,physics:&mut Physics,pending:&mut Pending)->Result<()>{
        if pending.scene_expected{
            physics::cancel(physics,pending.key.epoch,pending.key.replacement.next(),true)?;
            if pending.key.epoch==physics::epoch(physics,self.source_epoch)&&self.cache.resident(pending.key.replacement.old().tile).is_some_and(|r|r.ticket==pending.key.replacement.old()){
                physics::expect(physics,pending.key.epoch,pending.key.replacement.old(),true)?;
            }
            pending.scene_expected=false;
        }Ok(())
    }
    pub(crate) fn required_source_cpu_wait(&self) -> bool {
        self.upgrades.requires_cpu_room(&self.cache)
    }
    fn make_r1_replacement_room(
        &mut self,physics:&mut Physics,renderer:&mut Renderer,eye:[f64;2],keep:Ticket,bytes:usize,
    )->Result<bool>{
        // Distant presentation detail uses spare residency. Evicting other
        // wanted Worlds to prepare it makes them reload and request the same
        // upgrades again, repeatedly revoking navigation during ordinary play.
        // Actual actor, collision and passage-ground readiness still wins.
        let mandatory=physics.capture_required(keep.tile)
            ||self.cache.resident(keep.tile).is_some_and(|r|r.required())
            ||self.cache.residents().filter_map(|r|r.payload.as_ref())
                .any(|p|p.world.passages.required_ground_neighbors().contains(&keep.tile));
        if !mandatory{return Ok(false);}
        let camera=self.coverage.at(eye);
        let room=self.cache.replacement_room_candidates(bytes,|tile|{
            tile==keep.tile||physics.capture_required(tile)
                ||self.cache.resident(tile).is_some_and(|r|self.required_gpu.protected(r.ticket)
                    || self.upgrades.render_pin()==Some(r.ticket)
                    || renderer.source_view_page_drawn(self.upgrades.fallback_ticket(&self.cache,r.ticket).unwrap_or(r.ticket)))
                ||self.cache.residents().filter_map(|r|r.payload.as_ref()).any(|p|p.world.passages.required_ground_neighbors().contains(&tile))
                ||camera.is_some_and(|c|c.0.abs_diff(tile.0)<=1&&c.1.abs_diff(tile.1)<=1)
                ||self.cache.resident(tile).is_some_and(|r|matches!(r.priority(),1750|super::super::PHOTO_TARGET_PRIORITY))
        });
        let Some(room)=room else{return Ok(false);};
        if self.upgrades.retired.capacity()<64{self.upgrades.retired.try_reserve_exact(64-self.upgrades.retired.len())?;}
        for ticket in room {
            let stamp=crate::native_foot_shade::OwnerStamp::new(ticket,self.cache.resident(ticket.tile).unwrap().payload.as_ref().unwrap());
            // Actual Scene/parked/sleeping support and camera/mission/Photo
            // owners stay pinned. Distant optional logical actors retain IDs
            // and their last valid pose, holding if support is unavailable;
            // their real street metadata has an independent receipt.
            physics.retire(ticket)?;
            self.before_foot_shade_source_replace(&stamp,Some(renderer))?;
            self.wires.retire(ticket);self.navigation.retire(ticket);
            self.uploads.remove(&ticket);self.forget_page_images(ticket,renderer);
            if let Some((gpu,cpu))=self.cache.retire_optional_fenced(ticket,crate::streaming::RENDER_RETIRE_CPU_BYTES)? {
                crate::streaming::retire_after_submission(renderer,gpu,cpu);
            }
            self.geometry_changed();
            if self.upgrades.retired.len()==64{self.upgrades.retired.remove(0);}
            self.upgrades.retired.push(ticket);
        }
        self.upgrades.budget_after=self.cache.counts().cpu_bytes;
        Ok(true)
    }
    fn release_upgrade_gpu(&mut self, p: &mut Pending, renderer: &mut Renderer) -> Result<()> {
        if !p.charged {
            return Ok(());
        }
        let current = p.gpu_owner.as_ref().is_some_and(|o| o.current(renderer));
        if current {
            ensure!(self.cache.replacement_current(&p.key.replacement),"R1 charged candidate lost exact replacement ticket");
            ensure!(p.retirement_cpu.is_some(),"R1 charged candidate lost retirement CPU credit");
            let gpu=self.cache.retire_fine_gpu_bytes(p.key.replacement.old(),p.gpu_bytes)?;
            // Reservation precedes the first allocation. A fallible first
            // buffer can leave no page yet, while its same-owner charge is real.
            if renderer.tile_page_bytes(p.key.replacement.next()).is_some(){
                renderer.retire_tile(p.key.replacement.next());
            }
            let cpu=p.retirement_cpu.take().unwrap();
            retire_after_submission(renderer,gpu,cpu);
        } else if let Some(entry) = self.cache.resident(p.key.replacement.old().tile)
            && entry.ticket == p.key.replacement.old()
        {
            ensure!(
                entry.gpu_bytes == 0 || entry.readiness == Readiness::Collision,
                "R1 candidate GPU reset lacks actual cache acknowledgement"
            );
        }
        drop(p.retirement_cpu.take());
        p.charged = false;
        p.uploaded = 0;
        p.gpu_bytes = 0;
        p.gpu_owner = None;
        Ok(())
    }
    pub(crate) fn update_r1_upgrade(
        &mut self,
        physics: &mut Physics,
        renderer: &mut Renderer,
        bytes_left: &mut usize,
        eye: [f64;2],
        continuation:Option<(u64,u64)>,
    ) -> Result<()> {
        if continuation.is_none(){self.retire_render_fallbacks(renderer)?;}
        if self.upgrades.epoch != physics::epoch(physics,self.source_epoch) {
            self.upgrades.rebind_fallback_epoch(&self.cache,physics::epoch(physics,self.source_epoch));
            self.upgrades.epoch = physics::epoch(physics,self.source_epoch);
            self.upgrades.published_openings.fill(None);
            self.upgrades.opening_cursor=0;
            self.upgrades.required_credit_wait=None;
            self.upgrades.failed.clear();
            self.upgrades.worker_floors.clear();
            self.upgrades.error = None;
        }
        // A joined cosmetic replacement may not retain the sole Source lane
        // while actual physics source/cook work needs it. The same guard as
        // parking excludes live workers, real Scene/capture and every upload.
        // Cancel only its private candidate; the existing stale path drops its
        // heavy buffers before refunding the permit and keeps the accepted page.
        // Demand can change while a worker is running. Yield only a joined,
        // uncharged quality candidate that has not touched the live Scene.
        let quality_wait = self.upgrades.pending.as_ref().is_some_and(|p| {
            let old = p.key.replacement.old();
            // A protected page can retain IR after leaving the live Scene.
            // It still needs the complete base union for a spacing change.
            (p.key.scene || self.required_gpu.protected(old))
                && !p.scene_expected && !p.charged && p.uploaded == 0
                && p.gpu_owner.is_none() && p.candidate.is_some()
                && self.cache.resident(old.tile).filter(|r|r.ticket == old)
                    .and_then(|r|r.payload.as_ref()).is_some_and(|prior|
                        source_priority::quality_waits_for_union(&self.cache,
                            prior.world.render_spacing != p.key.spacing || prior.world.render_roof_clutter != p.key.roof_clutter,
                            |t|self.required_gpu.protected(t)))
        });
        // A non-Scene refresh can carry cached IR but still block a new
        // render page. It cannot publish against an unknown union, and
        // dispatch cannot admit the missing page while it owns the slot.
        let source_cpu=physics.needs_cpu_preparation(&self.cache)
            ||self.required_coarse_cpu()||self.constructor_source_pending();
        let stale_capture=self.upgrades.pending.as_ref().is_some_and(|p|{
            !p.scene_expected && !p.charged && p.uploaded==0 && p.gpu_owner.is_none()
                && p.candidate.is_some() && source_priority::defer_capture_refresh(
                    source_cpu, p.key.scene, p.key.capture,
                    p.needs_render_claim(&self.cache, self.required_gpu.protected(p.key.replacement.old()),
                        self.ground_spacing, self.roof_clutter))
        });
        if stale_capture || quality_wait || self.upgrades.preempt_for_required_cpu(source_cpu||self.actor_gpu_waiting())
            ||self.upgrades.preempt_for_parking(self.parking_wire_cpu_need()?,self.cache.cpu_headroom()){
            self.upgrades.cancel_worker();
        }
        let Some(mut pending) = self.upgrades.pending.take() else {
            return Ok(());
        };
        let mut refreshed_water = None;
        let outcome = (|| -> Result<bool> {
            // The constructor consumes the previous opaque transfer before a
            // second publication can replace it. Keep this candidate/permit.
            if self.constructor_replacement.is_some() {
                self.upgrades.wait = Some("constructor_support_transfer");
                return Ok(true);
            }
            let current = pending.current(physics::epoch(physics,self.source_epoch),&self.cache,self.ground_spacing,self.roof_clutter,
                pending.key.scene==physics.capture_required(pending.key.replacement.old().tile)
                    && !(pending.key.world_only && self.required_gpu.protected(pending.key.replacement.old()))
                    && (self.constructor_required || pending.key.scene || self.cache.resident(pending.key.replacement.old().tile).is_some_and(|r|r.required()||r.payload.as_ref().is_some_and(|p|p.world.render_spacing!=self.ground_spacing||!crate::streaming::ground_spacing::roof_matches(p.world.render_roof_clutter, self.roof_clutter)||unfinished_opening(p)))));
            let continuation_ineligible=if let Some(scope)=continuation{
                !pending.key.scene||!physics.capture_required(pending.key.replacement.old().tile)
                    ||!physics.continuation_source_current(scope,pending.key.replacement.old().tile)?
            }else{false};
            if !current||continuation_ineligible {
                if pending.candidate.is_some() || !pending.cancel.load(Ordering::Acquire) {
                    tracing::debug!(target:"sop_native::residency", ticket=?pending.key.replacement.old(),
                        stale_capture, quality_wait, source_cpu, joined=pending.candidate.is_some(),
                        continuation_ineligible, "tile replacement retired");
                }
                pending.cancel.store(true, Ordering::Release);
                // Still-running workers retain their real shared slot/permit
                // until completion. Only a PRIVATE, unpublished candidate is
                // cancelled, including an upload begun before the held tail.
                // The old Page/Scene owner stays accepted; GPU loans retire on ACK.
                if pending.candidate.is_none() {
                    return Ok(true);
                }
                self.release_upgrade_gpu(&mut pending, renderer)?;
                self.cache.cancel_replacement(&pending.key.replacement);
                self.cancel_upgrade_scene(physics,&mut pending)?;
                self.upgrades.cancelled += 1;
                return Ok(false);
            }
            if pending.candidate.is_none() {
                return Ok(true);
            }
            if pending
                .gpu_owner
                .as_ref()
                .is_some_and(|o| !o.current(renderer))
                || (pending.uploaded > 0
                    && renderer
                        .tile_page_bytes(pending.key.replacement.next())
                        .is_none())
            {
                self.release_upgrade_gpu(&mut pending, renderer)?;
            }
            // Visible pages retain the old image until their replacement is
            // ready. Distant collision-only worlds need no GPU transaction.
            let old = pending.key.replacement.old();
            let next = pending.key.replacement.next();
            let render=match self.cache.resident(old.tile){
                Some(r) if matches!(r.readiness,Readiness::Coarse|Readiness::Fine)=>true,
                Some(r) if r.readiness==Readiness::Collision&&!r.gpu_requested()&&r.gpu_bytes==0=>false,
                _=>return Ok(true),
            };
            let budget = self.r1_worker_budget();
            // Within keeps the complete atomic image path. If independent
            // current render packets still need CPU work, retain the original
            // early collision/fallback contract instead of holding their lane.
            let atomic_ready=!render||self.required_gpu.base_complete&&(pending.charged
                ||self.required_gpu.candidate.filter(|q|q.ticket==old&&q.next==next&&q.render&&!q.charged)
                    .and_then(|q|q.bytes).is_some_and(|quote|self.required_gpu.claim.as_ref().is_some_and(|c|c.bytes()>=quote)));
            let within_eligible=atomic_ready&&pending.key.capture&&pending.key.scene&&self.required_within_eligible(physics,renderer,Some(old.tile))?;
            let candidate = pending.candidate.as_mut().unwrap();
            if let Some(source) = &pending.wire_source {
                source.check(&self.cache, &mut candidate.tile);
            }
            let (needed,mut spare) = {
                let mut token = self.cache.prepare_reserved_replacement(
                    &pending.key.replacement,
                    candidate.tile.cpu_budget_bytes,
                    0,
                    &mut candidate._permit,
                )?;
                let (_, backing) = token.staging();
                let needed=physics::shape_supplement(physics,next,candidate.cooked.as_ref(),&backing,continuation)?;
                let spare=if within_eligible{physics::staging_spare(candidate.cooked.as_ref(),&backing)?}else{0};
                (needed,spare)
            };
            {
                let paid=candidate.shape_credit.as_ref().map_or(0,|p|p.bytes());
                if paid>needed{candidate.shape_credit.as_mut().unwrap().shrink_to(needed)?;}
                if paid<needed{
                    // Only take() of the real unshared idle owner can release credit.
                    // A lent worker/ACK remains fully charged and is untouched.
                    if self.cache.cpu_headroom()<needed-paid{drop(self.worker_pool.take());}
                    let extra=joined_credit(&self.cache,&mut candidate._permit,needed-paid,&mut spare)?;
                    let Some(mut extra)=extra else{self.upgrades.wait=Some("required Source retained shape credit");return Ok(true);};
                    if let Some(current)=candidate.shape_credit.as_mut(){let bytes=extra.bytes();extra.move_bytes_to(current,bytes)?;}
                    else{candidate.shape_credit=Some(extra);}
                }
                // This real Queue owner is also paid BEFORE quoting the next
                // worker remainder. A later fresh reservation at zero headroom
                // would deadlock after the same candidate funded its shapes.
                if render&&!pending.charged&&pending.retirement_cpu.is_none(){
                    pending.retirement_cpu=joined_credit(&self.cache,&mut candidate._permit,RETIRE_CPU,&mut spare)?;
                    if pending.retirement_cpu.is_none(){self.upgrades.wait=Some("replacement GPU retirement CPU credit");return Ok(true);}
                }
            }
            let mut next_room = {
                let mut token=self.cache.prepare_reserved_replacement(&pending.key.replacement,candidate.tile.cpu_budget_bytes,0,&mut candidate._permit)?;
                let (cache,backing)=token.staging();
                physics::preparation_after_upgrade(
                    physics,
                    cache,
                    next,
                    candidate.cooked.as_ref(),
                    budget,
                    &backing,
                    continuation,
                    candidate.shape_credit.as_ref(),
                )?
            };
            let mut handoff=None;
            let mut room_ready=self.worker_pool.replacement_room(
                &self.cache,&pending.key.replacement,candidate.tile.cpu_budget_bytes,&candidate._permit,
                next_room,
            );
            if !room_ready&&within_eligible {
                // Cache publication removes the FULL candidate retained bytes
                // from this permit, then destroys OLD before returning it.
                // Fund a short generated loan from real headroom while OLD,
                // the worker and all staged cooks are still fully charged.
                let before=candidate._permit.bytes();
                if matches!(pending.budget,sop_world::tile_job::physics_budget::WorkerBudget::GeneratedWithin{..}) {
                    worker_pool::fund_generated_handoff(&self.cache,&mut candidate._permit,candidate.tile.cpu_budget_bytes,budget)?;
                }
                if let Some(remainder)=candidate._permit.bytes().checked_sub(candidate.tile.cpu_budget_bytes)
                    &&let Some(actual)=worker_pool::required_worker_budget(budget,remainder){
                    let needed={
                        let mut token=self.cache.prepare_reserved_replacement(&pending.key.replacement,candidate.tile.cpu_budget_bytes,0,&mut candidate._permit)?;
                        let (cache,backing)=token.staging();
                        physics::preparation_after_upgrade(physics,cache,next,candidate.cooked.as_ref(),actual,&backing,continuation,candidate.shape_credit.as_ref())?
                    };
                    if needed<=actual.bytes()&&self.cache.replacement_leaves_temporary_room(&pending.key.replacement,candidate.tile.cpu_budget_bytes,&candidate._permit,needed){
                        next_room=needed;handoff=Some(actual);room_ready=true;
                    }
                }
                if !room_ready && candidate._permit.bytes()>before {
                    candidate._permit.shrink_to(before)?;
                }
            }
            if !room_ready {
                let growth=candidate.tile.cpu_budget_bytes.saturating_sub(self.cache.resident(old.tile).unwrap().cpu_bytes);
                if continuation.is_some()||!self.make_r1_replacement_room(physics,renderer,eye,old,growth)?
                    ||!self.cache.replacement_leaves_temporary_room(&pending.key.replacement,candidate.tile.cpu_budget_bytes,&candidate._permit,next_room){
                    self.upgrades.wait=Some("replacement_retained_cook_headroom");
                    return Ok(true);
                }
            }
            // The early CPU-only publication owns a separate render fallback;
            // keep its existing full-worker contract rather than losing this
            // exact same-permit handoff through that independent path.
            if handoff.is_none()&&render && self.publish_collision_before_image(physics,renderer,&mut pending,continuation,next_room)?{return Ok(false);}
            let mandatory = pending.needs_render_claim(&self.cache, self.required_gpu.protected(old),
                self.ground_spacing, self.roof_clutter);
            let candidate = pending.candidate.as_mut().unwrap();
            let normal = candidate.tile.chunks.len();
            let typed = candidate.tile.facade_chunks.len();
            if render {
            // CPU/collision replacement remains independent. A new visual
            // candidate cannot spend unknown/outstanding mandatory page credit.
            let prior_ready=if mandatory{self.required_gpu.base_complete}else{self.required_gpu.complete};
            if !pending.charged && !prior_ready {
                self.upgrades.wait=Some("required_render_union");
                return Ok(true);
            }
            if !pending.charged {
                candidate.gpu_bytes=super::super::view_distance::replacement_gpu_bytes(old,&candidate.tile,renderer,&self.cache)?;
                if pending.retirement_cpu.is_none(){
                    pending.retirement_cpu=self.cache.reserve_temporary_cpu(RETIRE_CPU);
                    if pending.retirement_cpu.is_none(){self.upgrades.wait=Some("replacement GPU retirement CPU credit");return Ok(true);}
                }
                if mandatory&&!self.required_gpu.candidate.is_some_and(|c|
                    c.ticket==old&&c.next==next&&c.bytes==Some(candidate.gpu_bytes)&&!c.charged){
                    self.upgrades.wait=Some("required Scene candidate quote");return Ok(true);
                }
                let charged=if mandatory{
                    self.required_gpu.claim.as_mut().is_some_and(|claim|
                        self.cache.add_fine_gpu_from_claim(old,candidate.gpu_bytes,claim))
                }else{self.cache.add_fine_gpu_bytes(old,candidate.gpu_bytes)};
                if !charged {
                    self.upgrades.wait=Some("primary_gpu_admission");
                    return Ok(true);
                }
                pending.gpu_owner = Some(renderer.owner_stamp());
                pending.gpu_bytes = candidate.gpu_bytes;
                pending.charged = true;
                renderer.reuse_tile_landmarks(&mut self.cache,old,next,&candidate.tile.world)?;
            }
            let land=candidate.tile.land_use.as_ref().ok().and_then(Option::as_ref);
            renderer.expect_tile_land_use(next,land)?;
            if candidate.tile.world.tiles[0].metadata.has_water_overlay(){renderer.expect_water_ground_owner(next,&candidate.tile.chunks)?;}
            let fences=candidate.tile.mapped_fences.as_ref().ok().and_then(|p|p.as_deref()).filter(|_|renderer.mapped_fences_ready());
            renderer.expect_tile_mapped_fences(next,fences)?;
            let tram=candidate.tile.static_tram.as_ref().ok().and_then(|p|p.as_deref()).filter(|_|renderer.static_tram_ready());renderer.expect_tile_static_tram(next,tram)?;
            renderer.expect_tile_landmarks(next,&candidate.tile.world)?;
            let smoke=candidate.tile.chimney_smoke.as_ref().filter(|_|renderer.chimney_smoke_ready());renderer.expect_tile_chimney_smoke(next,smoke)?;
            let relief=candidate.tile.ground_relief.as_ref().ok().and_then(Option::as_ref).filter(|_|renderer.ground_relief_ready());renderer.expect_tile_ground_relief(next,relief)?;
            let land_end=normal+typed+land.map_or(0,|p|p.parts.len());
            let fence_end=land_end+fences.map_or(0,|p|p.upload_parts());
            let tram_end=fence_end+tram.map_or(0,|p|p.upload_parts());
            let relief_end=tram_end+usize::from(relief.is_some());
            let smoke_end=relief_end+smoke.map_or(0,|p|p.upload_parts());
            while pending.uploaded < smoke_end+candidate.tile.world.landmarks.replacements.len() {
                let at = pending.uploaded;
                if at>=smoke_end {
                    // Reuse populates the entire private page in one paid
                    // handoff. It is not a partially uploaded first model.
                    // Validate the new ticket, every ordinal, its World and
                    // the still-owned external loan before advancing the bank.
                    if at==smoke_end {
                        let world=&candidate.tile.world;
                        let external=renderer.external_landmark_gpu_bytes(&self.cache,world);
                        if external!=0 {
                            ensure!(external==world.landmarks.retained_gpu_bytes()
                                &&renderer.acknowledged_landmark_gpu_bytes(next,world)?==external,
                                "shared landmark bank owner or retained invoice changed");
                            pending.uploaded+=world.landmarks.replacements.len();
                            continue;
                        }
                    }
                    if !renderer.upload_landmark_model_bounded(next,&candidate.tile.world,at-smoke_end,bytes_left)?{self.upgrades.wait=Some("primary_landmark_upload");return Ok(true);}
                    pending.uploaded+=1;continue;
                }
                if at>=relief_end {
                    let source=smoke.unwrap();let bytes=std::mem::size_of_val(source.part(at-relief_end)?);
                    if bytes>*bytes_left{return Ok(true);}renderer.upload_chimney_smoke_part(next,source,at-relief_end)?;*bytes_left-=bytes;pending.uploaded+=1;continue;
                }
                if at>=tram_end {
                    let source=relief.unwrap();let bytes=source.upload_bytes();
                    if bytes>*bytes_left{return Ok(true);}renderer.upload_ground_relief(next,source)?;*bytes_left-=bytes;pending.uploaded+=1;continue;
                }
                if at<normal+typed {
                    let n=renderer.upload_primary_batch(next,&candidate.tile.chunks,&candidate.tile.facade_chunks,at,bytes_left)?;
                    if n==0 {return Ok(true);}
                    pending.uploaded+=n;
                    continue;
                }
                if at >= fence_end {
                    let n = renderer.upload_static_tram_batch(next, tram.unwrap(), &candidate.tile.world, at - fence_end, bytes_left)?;
                    if n == 0 { return Ok(true); }
                    pending.uploaded += n;
                    continue;
                }
                if at < land_end {
                    let n = renderer.upload_land_use_batch(next, land.unwrap(), at - normal - typed, bytes_left)?;
                    if n == 0 { return Ok(true); }
                    pending.uploaded += n;
                    continue;
                }
                let bytes = fences.unwrap().upload_part(at - land_end)?.bytes();
                ensure!(
                    bytes <= 4 * 1024 * 1024,
                    "R1 primary upload exceeds frame bound"
                );
                if bytes > *bytes_left {
                    return Ok(true);
                }
                renderer.upload_mapped_fence_part(next, fences.unwrap(), at - land_end)?;
                pending.uploaded += 1;
                *bytes_left = bytes_left.saturating_sub(bytes);
            }
            renderer.check_tile_replacement(old, next, normal, typed)?;
            let retained=super::super::view_distance::page_retained_gpu_bytes(&candidate.tile,renderer,&self.cache);
            ensure!(renderer.acknowledged_landmark_gpu_bytes(next,&candidate.tile.world)?==candidate.tile.world.landmarks.retained_gpu_bytes(),"replacement landmark retained invoice changed");
            let acknowledged=pending.gpu_bytes.checked_sub(retained).context("replacement retained invoice exceeds actual upload charge")?;
            if acknowledged>0{
                ensure!(self.cache.release_fine_gpu_bytes(old,acknowledged),"landmark acknowledged staging lost charged replacement ticket");
                pending.gpu_bytes=retained;candidate.gpu_bytes=retained;
            }
            } else {
                ensure!(!pending.charged&&pending.uploaded==0&&pending.gpu_owner.is_none(),"collision-only replacement still owns a render candidate");
                candidate.gpu_bytes=0;
            }
            self.cache.check_reserved_replacement(
                &pending.key.replacement,
                candidate.tile.cpu_budget_bytes,
                candidate.gpu_bytes,
                &candidate._permit,
            )?;
            if pending.key.scene{
                physics::expect(physics,pending.key.epoch,next,true)?;pending.scene_expected=true;
            }
            {
                let mut token = self.cache.prepare_reserved_replacement(
                    &pending.key.replacement,
                    candidate.tile.cpu_budget_bytes,
                    candidate.gpu_bytes,
                    &mut candidate._permit,
                )?;
                let (_, backing) = token.staging();
                physics::check(
                    physics,
                    pending.key.epoch,
                    next,
                    candidate.cooked.as_ref(),
                    &backing,
                    continuation,
                    candidate.shape_credit.as_ref(),
                )?;
            }
            // Exact OLD owner, before releasing/replacing its base accounting.
            let stamp = crate::native_foot_shade::OwnerStamp::new(
                old,
                self.cache
                    .resident(old.tile)
                    .unwrap()
                    .payload
                    .as_ref()
                    .unwrap(),
            );
            self.before_foot_shade_source_replace(&stamp, Some(renderer))?;
            self.wires.retire(old);
            // Navigation transfers only after the replacement is visible.
            self.uploads.remove(&old);
            let mut candidate = pending.candidate.take().unwrap();
            // Transfer runtime state at this synchronous publication boundary,
            // not the worker snapshot. A fall may have advanced while cooking.
            let prior=pending.key.world.upgrade().context("standing runtime source retired")?;
            anyhow::ensure!(Arc::ptr_eq(&prior.index,&candidate.tile.world.index),"standing runtime map owner");
            let needed=prior.passages.pending_ground_neighbors();
            let opening=!needed.is_empty();
            if opening {
                let actual=&candidate.tile.world.passages;
                ensure!(candidate.tile.world.source_ground && actual.prepared.is_some()
                    && actual.declared==prior.passages.declared && actual.error.is_none()
                    && actual.pending_ground_neighbors().is_empty()
                    && needed.iter().all(|id|actual.required_ground_neighbors().contains(id)
                        && pending.key.neighbors.iter().any(|n|n.covers(*id))),
                    "pending Source opening lost compatible ground donors before publication");
            }
            match (&prior.standing,&candidate.tile.world.standing){
                (Some(old),Some(new))=>new.inherit_runtime(old)?,
                (Some(_),None)=>anyhow::bail!("standing runtime owner omitted"),
                _=>{},
            }
            match (&prior.shelters,&candidate.tile.world.shelters){(Some(old),Some(new))=>new.transfer_runtime(old)?,(Some(_),None)=>anyhow::bail!("shelter runtime owner omitted"),_=>{}}
            if let Some(actual)=handoff {
                ensure!(candidate._permit.bytes().checked_sub(candidate.tile.cpu_budget_bytes)==Some(actual.bytes())&&self.cache.owns_temporary_cpu(&candidate._permit),"R1 same-cache post-publication worker handoff changed");
            }
            // A CPU-only upgrade used to destroy the clean placement input.
            // Reuse is optional and cannot take credit reserved for the Scene.
            let keep_header = if !render && !pending.key.scene && !pending.key.capture
                && returned_donors::people() && !self.memory.pressure() && self.donor_room()
            {
                self.returned.replacement_header(&self.cache, old).filter(|header| {
                    let bytes = self.cache.resident(old.tile).unwrap().cpu_bytes.saturating_add(*header);
                    self.memory.companion_fits(self.cache.counts(), bytes)
                })
            } else { None };
            let page = if render{Some(renderer.prepare_tile_replacement(old, next, normal, typed)?)}else{None};
            let mut cache = self.cache.prepare_reserved_replacement(
                &pending.key.replacement,
                candidate.tile.cpu_budget_bytes,
                candidate.gpu_bytes,
                &mut candidate._permit,
            )?;
            let (view, backing) = cache.staging();
            #[cfg(feature = "rapier-physics")]
            let staged = if candidate.checked.is_none() {
                candidate.cooked.as_ref().and_then(|cooked| {
                    physics.stage_changed_recipe(view, old, &candidate.tile, cooked)
                })
            } else { None };
            #[cfg(not(feature = "rapier-physics"))]
            let _ = view;
            let scene = physics::install(
                physics,
                pending.key.epoch,
                next,
                candidate.cooked.take(),
                backing,
                continuation,
                candidate.shape_credit.take(),
            )?;
            // All three tokens are exclusive and infallible. No event/tick/
            // present can observe their internal order at this frame boundary.
            if let Some(page)=page{page.publish();}
            if let Some(scene)=scene{scene.publish();}
            if render{
                let retired=cache.publish_retiring_gpu(candidate.tile);
                let cpu=pending.retirement_cpu.take().expect("charged replacement retirement CPU prepaid");
                retire_after_submission(renderer,retired,cpu);
            } else if let Some(header) = keep_header {
                let saved = cache.publish_saving_cpu(candidate.tile, header,
                    2 * sop_world::tile_job::physics_budget::WORKER_BYTES);
                if let Some((payload, credit)) = saved {
                    tracing::debug!(target:"sop_native::scatter", ?old, ?next, "placement upgrade handoff");
                    self.returned.replaced(&self.cache, old, payload, credit);
                }
            } else { cache.publish(candidate.tile); }
            #[cfg(feature = "rapier-physics")]
            physics.refresh_recipe(&self.cache, old, next, candidate.checked, staged);
            for ticket in &mut self.constructor_tickets {
                if *ticket == Some(old) { *ticket = Some(next); }
            }
            // Live semantic parking homes need the same actual transfer even
            // after cold Crowd construction has released its ticket pins.
            self.constructor_replacement = Some(pending.key.replacement.clone());
            if handoff.is_some() {
                self.worker_pool.give_back(candidate._permit);
            }else{drop(candidate._permit);}
            if render {
                refreshed_water = candidate.water.take().map(|bank| (next, bank));
            }
            self.navigation.replace_world(old, next, &self.cache);
            self.geometry_changed();
            self.upgrades.published += 1;
            if opening {
                let state=&mut self.upgrades;
                state.published_openings[state.opening_cursor]=Some(PublishedOpening{old,next});
                state.opening_cursor=(state.opening_cursor+1)%state.published_openings.len();
            }
            self.upgrades.error = None;
            self.upgrades.wait = None;
            Ok(false)
        })();
        match outcome {
            Ok(true) => {
                self.upgrades.pending = Some(pending);
                Ok(())
            }
            Ok(false) => {
                // Publication has committed. A device loss during overlay
                // upload belongs to the new page, never rollback the old one.
                if let Some((next, water)) = refreshed_water {
                    self.water.publish_replacement(&mut self.cache, renderer, next, water, bytes_left)?;
                }
                Ok(())
            }
            Err(error) => {
                // Real loss is not a semantic source refusal. Keep the CPU
                // candidate/permit and old visible owner; the host retires this
                // renderer, then actual cache.reset_render acknowledges its GPU
                // charges before the new owner restarts this upload at zero.
                let _=renderer.poll_device_loss();
                if renderer.device_loss().is_lost(){
                    self.upgrades.pending=Some(pending);
                    return Err(error);
                }
                // A semantic preflight/upload refusal keeps the old visible
                // World and a typed hold. Do not retry unchanged bad inputs.
                if let Err(cleanup) = self.release_upgrade_gpu(&mut pending, renderer) {
                    self.upgrades.pending = Some(pending);
                    return Err(cleanup);
                }
                self.cache.cancel_replacement(&pending.key.replacement);
                self.cancel_upgrade_scene(physics,&mut pending)?;
                self.upgrades.fail(
                    pending.key.epoch,
                    pending.key.replacement.old(),pending.key.spacing,pending.key.roof_clutter,
                    format!("{error:#}"),
                )?;
                Ok(())
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn plan_r1_upgrade(
        &mut self,
        physics: &mut Physics,
        external: usize,
        eye: [f64; 2],
        renderer: &mut Renderer,
        runtime: &tokio::runtime::Runtime,
        proxy: &EventLoopProxy<Event>,
        continuation:Option<(u64,u64)>,
    ) -> Result<()> {
        if self.upgrades.pending.is_some() || physics::epoch(physics,self.source_epoch) == 0 {
            return Ok(());
        }
        if self.r1_worker_lent(){self.upgrades.wait=Some("direct_source_cook");return Ok(());}
        if self.cache.counts().pending_jobs.saturating_add(external) >= 2 {
            self.upgrades.wait = Some("shared_job_slots");
            return Ok(());
        }
        // A direct capture owns the same single cook lane until its actual
        // completion is published, including cancellation.
        if !self.physics_jobs.is_empty(){return Ok(());}
        self.upgrades.worker_floors.retain(|(old, _)|
            self.cache.resident(old.tile).is_some_and(|r| r.ticket == *old));
        self.upgrades
            .failed
            .retain(|(epoch, ticket, spacing,clutter)| *epoch == physics::epoch(physics,self.source_epoch)
                && *spacing==self.ground_spacing && *clutter==self.roof_clutter
                && self.cache.resident(ticket.tile).is_some_and(|r| r.ticket==*ticket));
        let required_coarse=self.required_coarse_cpu();
        let scene_cpu=physics.needs_cpu_preparation(&self.cache);
        let source_cpu=scene_cpu||self.constructor_source_pending()||required_coarse;
        let source_cpu_priority=source_cpu||self.actor_gpu_waiting();
        // The current scatter probe can already have its payload while its
        // constructor still owns the tick. A new optional replacement here
        // competes with the very next probe, then loses publication at join.
        // Payload presence alone is insufficient. A replaced Fantova donor
        // can require its home to rebuild before this probe is consumable.
        let between_probes = self.scatter_pending && self.constructor_source_bounds()
            .is_some_and(|bounds| self.source_crowd_region_ready(bounds));
        let mut selected = None;
        // Keep the historical ordering until matched drives show a journey gain.
        static PRIORITIZE_MISSING: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let prioritize_missing = *PRIORITIZE_MISSING.get_or_init(||
            std::env::var_os("SOP_COLLISION_FIRST").as_deref() == Some(std::ffi::OsStr::new("1")));
        static WAIT_FOR_SCENE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let gap = scene_cpu && continuation.is_none()
            && *WAIT_FOR_SCENE.get_or_init(||
                std::env::var("SOP_WAIT_FOR_SCENE").as_deref() == Ok("1"))
            && physics.missing_required_source(&self.cache);
        // Several planning passes may precede the next parking poll.
        // Keep yielding until that decision, grant or owner change.
        static PARKING_RETRY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let home = self.parking_wire_priority();
        let parking = source_priority::parking_retry_current(&mut self.parking_retry, home)
            && continuation.is_none()
            && home.is_some_and(|ticket| self.parking_wire_receipt(ticket).is_some())
            && *PARKING_RETRY.get_or_init(||
                std::env::var("SOP_PARKING_RETRY").as_deref() == Ok("1"));
        let mut selected_rank = None;
        let mut world_only = false;
        let mut cold_landmark = false;
        let mut landmark_only = false;
        let distance=|tile:TileId| {
            let x=(f64::from(tile.0)+0.5)*self.index.tile-self.index.origin[0]-eye[0];
            let y=(f64::from(tile.1)+0.5)*self.index.tile-self.index.origin[1]-eye[1];
            x*x+y*y
        };
        for required_phase in [true,false] {
        for r in self.cache.residents() {
            let Some(p)=r.payload.as_ref()else{continue;};
            let scene=physics.capture_required(r.ticket.tile);
            let capture=scene||matches!(&p.physics,Ok(Some(_)));
            // Match joined-candidate preemption: do not reclaim the sole lane
            // for work that the next update must cancel for the same CPU need.
            if !source_priority::prepare_source(source_cpu_priority,scene,capture){continue;}
            if let Some(scope)=continuation&&(!scene||!physics.continuation_source_current(scope,r.ticket.tile)?){continue;}
            if self.upgrades.fallback_ticket(&self.cache,r.ticket).is_some(){continue;}
            // Finish actual new required/actor/render packets before borrowing
            // the sole Source lane for another old-page visual replacement.
            if required_coarse&&!scene{continue;}
            // Do not replace optional detail while the exact actor picture loan
            // is waiting. Scene/required support still runs; charged work stays pinned.
            if self.actor_gpu_waiting()&&!scene{continue;}
            // Do not immediately requeue optional detail before the same
            // mandatory donor/wire/parked-constructor phase obtains its credit.
            if self.parking_wire_priority().is_some()&&!scene{continue;}
            // Completed constructor queries are only optional warmth. Preparing
            // their distant detail must not spend the next chosen query's worker
            // credit or evict its neighbors during a held scene replacement.
            // Actual body support and required chosen/donor pages still qualify.
            let quality_needed=p.world.render_spacing!=self.ground_spacing||!crate::streaming::ground_spacing::roof_matches(p.world.render_roof_clutter, self.roof_clutter);
            // A capture uses a physics worker, never a plain SourceGround
            // claim. Only a quality change or a pending passage with donors
            // can make its non-Scene replacement mandatory on a protected page.
            let mandatory = self.required_gpu.protected(r.ticket) && (quality_needed
                || !p.world.passages.pending_ground_neighbors().is_empty());
            if source_priority::defer_capture_refresh(source_cpu,scene,capture,mandatory){continue;}
            if required_coarse && source_priority::quality_waits_for_union(&self.cache,
                (scene || self.required_gpu.protected(r.ticket)) && quality_needed, |t| self.required_gpu.protected(t)) {continue;}
            // An unfinished opening retains its CPU ticket after the camera or
            // constructor moves on. Its donors are still requested by retain_openings.
            // Let the same paid job finish even when no image is requested.
            let pending=unfinished_opening(p);
            if !self.constructor_required && !scene && !r.required() && !quality_needed && !pending{continue;}
            if (scene||quality_needed&&self.required_gpu.protected(r.ticket))!=required_phase{continue;}
            let needs_ir=scene&&matches!(&p.physics,Ok(None));
            let ground_only=self.passage_world_only(r.ticket.tile,Some(physics));
            // Never install a partial coupled model. For an unshown
            // ground donor finish its passage now, then admit landmarks
            // with their complete draw/Scene neighborhood on promotion.
            let landmark_needed=!ground_only && self.needs_landmark_upgrade(renderer, r.ticket.tile, p);
            let ground_needed=self.cache.residents().filter_map(|r|r.payload.as_ref()).any(|home|home.world.passages.required_ground_neighbors().contains(&r.ticket.tile))
                ||renderer.native_landmarks_ready()&&self.landmark_ground_required(r.ticket.tile);
            let needed = scene || quality_needed || pending || mandatory || ground_needed && !p.world.source_ground;
            if between_probes && !needed {
                continue;
            }
            let usable=matches!(r.readiness,Readiness::Coarse|Readiness::Fine)
                ||r.readiness==Readiness::Collision&&!r.gpu_requested()&&r.gpu_bytes==0;
            if !usable||!(quality_needed||needs_ir||pending||landmark_needed||ground_needed&&!p.world.source_ground)||self.upgrades.failed.contains(&(physics::epoch(physics,self.source_epoch),r.ticket,self.ground_spacing,self.roof_clutter)){continue;}
            // Keep pending passages, ground donors and landmark changes eligible.
            // Never interrupt a running worker or relax a publication gate.
            if source_priority::defer_installed_quality(
                (gap || parking) && scene, quality_needed,
                pending || landmark_needed || (ground_needed && !p.world.source_ground),
                || physics.bench_source_current(r.ticket, p),
            ) {
                tracing::debug!(target: "sop_native::scatter", ticket=?r.ticket,
                    gap, parking, "deferred installed quality");
                continue;
            }
            let landmark_coupled=!ground_only&&renderer.native_landmarks_ready()&&self.landmark_assets.is_some();
            // Even a single-tile landmark must retain the old page's
            // passage support. A donor-only page can still supply its
            // current ground while its own opening waits for a new demand.
            if !ground_neighbors_ready(&self.cache, p, landmark_coupled,ground_only)? {
                self.upgrades.wait = Some("actual_source_neighbor_ground");
                continue;
            }
            // Inside the secondary phase, finish ready passage dependencies
            // before a nearer optional model can occupy their worker credit.
            // Mandatory Scene and protected quality requests retain precedence.
            let passage = !required_phase && pending;
            let rank = (prioritize_missing && needs_ir, passage, distance(r.ticket.tile));
            if selected_rank.is_none_or(|old| source_priority::prefer_upgrade(rank, old)) {
                selected_rank = Some(rank);
                world_only = ground_only;
                cold_landmark = landmark_needed && !p.world.landmarks.attempted;
                landmark_only = source_priority::landmark_only(cold_landmark, scene, capture,
                    quality_needed, pending, ground_needed && !p.world.source_ground);
                selected=Some((r.ticket,p.source_digest,Arc::downgrade(&p.world),Arc::downgrade(&p.chunks),capture,scene));
            }
        }
        if selected.is_some(){break;}
        }
        let Some((old, digest, world, chunks,capture,scene)) = selected else {
            // A completed source cohort has no outstanding admission wait.
            // Preserve a real failed publication's diagnostic separately.
            self.upgrades.required_credit_wait=None;
            if self.upgrades.error.is_none(){self.upgrades.wait=None;}
            return Ok(());
        };
        let selected_tile=self.cache.resident(old.tile).and_then(|r|r.payload.as_ref()).context("selected actual Source owner absent")?;
        let physical=selected_tile.physics.as_ref().ok().and_then(Option::as_ref).map(Arc::downgrade);
        let Some((pins, neighbors)) = ground_neighbors(
            &self.cache, selected_tile,
            !world_only && renderer.native_landmarks_ready() && self.landmark_assets.is_some(),world_only,
        )? else {
            self.upgrades.wait = Some("actual_source_neighbor_ground");
            return Ok(());
        };
        use sop_world::tile_job::physics_budget::WorkerBudget;
        // Use the ordinary Source worker contract for an upgrade too. An
        // absent Collector frees only its own reservation, never a render page.
        let ordinary = worker_pool::source_budget(
            true, capture, self.ground_spacing.is_some(), self.facades.is_some(),
            self.source.inner.dynamic_country().is_some(),
        );
        let mut budget = if pins.is_empty() {
            ordinary
        } else if ordinary == WorkerBudget::SourceGround {
            WorkerBudget::for_ground_donors(&pins)?
        } else {
            WorkerBudget::Maximum
        };
        let base_budget=budget;
        let within_eligible=capture&&scene&&pins.is_empty()&&self.required_within_eligible(physics,renderer,Some(old.tile))?;
        let mut permit=self.take_r1_worker();
        // Every replacement pays its later ACK record before reserving a new
        // worker. Otherwise a bounded fresh worker can consume that last byte.
        let mut retirement_cpu=self.cache.reserve_temporary_cpu(RETIRE_CPU);
        let floor = if within_eligible && base_budget == WorkerBudget::Generated {
            self.upgrades.worker_floors.iter().find(|r| r.0 == old).map_or(0, |r| r.1)
        } else { 0 };
        if floor > 0 {
            // Pay at least the measured phase. A short idle permit is
            // exclusively ours here, so it can be returned before reserving
            // the new one. Do not spend retirement or resident credit.
            if permit.as_ref().is_some_and(|p| p.bytes() < floor) {
                drop(permit.take());
            }
            let bytes = permit.as_ref().map_or_else(
                || self.cache.cpu_headroom().clamp(floor, base_budget.bytes()),
                |p| p.bytes().min(base_budget.bytes()),
            );
            if bytes < base_budget.bytes() {
                budget = WorkerBudget::generated_within(bytes)?;
            }
        } else if within_eligible {
            if let Some(actual)=permit.as_ref().and_then(|p|worker_pool::required_worker_budget(budget,p.bytes())){budget=actual;}
            else if permit.is_none()
                &&let Some((fresh,actual))=worker_pool::reserve_available_worker(&self.cache,budget,&mut permit){
                // A relocated cold Scene may have no previous worker to hand
                // back. Reserve only actual free Cache headroom through the
                // existing bounded recipe; no Scene/worker loan is refunded.
                // Publication still quotes every remaining cook and next loan.
                permit=Some(fresh);budget=actual;
            }
        }
        if retirement_cpu.is_none()
            &&let Some(worker)=permit.as_mut()
            &&let Some(bytes)=worker.bytes().checked_sub(RETIRE_CPU)
            &&bytes>=floor&&(within_eligible||bytes>=base_budget.bytes())
            &&let Some(actual)=worker_pool::required_worker_budget(base_budget,bytes){
            // This record escapes until the real Queue ACK. Transfer its
            // invoice from the same exclusive paid worker. Refined/cached/
            // coupled recipes must still retain their entire original floor.
            let mut record=self.cache.reserve_temporary_cpu(0).context("current replacement retirement ledger")?;
            worker.move_bytes_to(&mut record,RETIRE_CPU)?;
            retirement_cpu=Some(record);budget=actual;
        }
        if retirement_cpu.is_none()&&continuation.is_none()
            &&self.make_r1_replacement_room(physics,renderer,eye,old,RETIRE_CPU)?{
            retirement_cpu=self.cache.reserve_temporary_cpu(RETIRE_CPU);
        }
        if retirement_cpu.is_none(){
            if let Some(worker)=permit.take(){self.worker_pool.give_back(worker);}
            self.upgrades.wait=Some("required replacement retirement CPU credit");
            return Ok(());
        }
        // take() succeeds only for the actual un-lent credit. Release a
        // different recipe before reserving this one; never relabel/add loans.
        if permit.as_ref().is_some_and(|p|p.bytes()!=budget.bytes()){drop(permit.take());}
        let mut permit=permit.or_else(||self.cache.reserve_temporary_cpu(budget.bytes()));
        // A required plain opening can block the parking constructor that
        // holds the other CPU pins. After paying retirement, use the same
        // metered ground contract with only the free, reservable bytes.
        // Coupled aliases and predecoded donor models keep their full loans.
        // A cold GLB can need the entire atlas child envelope in addition to
        // its live terrain and metadata. Keep the original full worker until
        // there is a reusable model. An undersized decode loses the landmark.
        if permit.is_none() && !capture && !cold_landmark
            && let Some((worker, actual)) =
                worker_pool::reserve_plain_ground(&self.cache, old, budget, pins.len())
        {
            budget = actual;
            permit = Some(worker);
        }
        // Unlike a stand-alone cold landmark, an actual passage predecodes
        // encoded models before terrain and bills the surviving models to
        // the worker. Keep the entire donor set, including reciprocal pins.
        if permit.is_none() && !capture && !scene
            && self.ground_spacing.is_some() && ordinary == WorkerBudget::Generated
            && self.source.inner.dynamic_country().is_none()
            && self.cache.resident(old.tile).is_some_and(|r| r.ticket == old
                && (r.required() || self.required_gpu.protected(old))
                && r.payload.as_ref().is_some_and(|p| {
                    let needed = p.world.passages.required_ground_neighbors();
                    !p.world.passages.pending_ground_neighbors().is_empty()
                        && needed.iter().all(|id| pins.iter().any(|pin| pin.provenance().ticket.tile == *id))
                }))
            && let Some(actual) = WorkerBudget::generated_passage(&pins, self.cache.cpu_headroom())?
            && let Some(worker) = self.cache.reserve_temporary_cpu(actual.bytes())
        {
            budget = actual;
            permit = Some(worker);
        }
        if permit.is_none() && !capture && pins.len()==1
            && matches!(budget, WorkerBudget::SourceGroundWithin{..})
            && !self.landmark_ground_required(pins[0].provenance().ticket.tile)
            && self.cache.resident(old.tile).is_some_and(|r| r.ticket==old && r.required())
            && let Ok(actual)=WorkerBudget::source_ground_within(self.cache.cpu_headroom())
            && let Some(worker)=self.cache.reserve_temporary_cpu(actual.bytes())
        {
            budget=actual;
            permit=Some(worker);
        }
        if permit.is_none() {
            self.upgrades.budget_refusals = self.upgrades.budget_refusals.saturating_add(1);
            self.upgrades.budget_before = self.cache.counts().cpu_bytes;
            if continuation.is_some()||!self.make_r1_replacement_room(physics,renderer,eye,old,budget.bytes())? {
                // The next ordinary reconcile may retire optional camera
                // detail, retaining every real required support/source owner.
                // A visual-only request cannot hold the parking constructor
                // whose completion releases its pins. Keep the accepted page
                // and retry the same unattempted model on normal admission.
                self.upgrades.required_credit_wait=self.cache.resident(old.tile)
                    .filter(|_| !landmark_only)
                    .filter(|r|r.ticket==old&&r.required()).map(|r|r.ticket);
                if self.upgrades.wait!=Some("required_gameplay_or_camera_cpu_pins"){
                    tracing::warn!(target:"sop_native::r1",?old,capture,scene,donors=pins.len(),within_eligible,?budget,headroom=self.cache.cpu_headroom(),"required Source worker admission held");
                }
                self.upgrades.wait = Some("required_gameplay_or_camera_cpu_pins");
                return Ok(());
            }
            permit=self.cache.reserve_temporary_cpu(budget.bytes());
        }
        let Some(permit) = permit else {
            self.upgrades.wait = Some("other_retained_worker_cpu");
            return Ok(());
        };
        self.upgrades.required_credit_wait=None;
        let Some(replacement) = self.cache.begin_replacement(old, external) else {
            self.worker_pool.give_back(permit);
            return Ok(());
        };
        tracing::debug!(target:"sop_native::residency", ticket=?old, physical=physical.is_some(), capture, scene,
            world_only, ?budget, "tile replacement");
        let key = Key {
            spacing:self.ground_spacing,roof_clutter:self.roof_clutter,
            physical,
            capture,scene,
            world_only,
            passage_admitted:self.cache.resident(old.tile).and_then(|r|r.payload.as_ref()).is_some_and(|p|p.world.passages.prepared.is_some()||!p.world.passages.required_ground_neighbors().is_empty()),
            neighbors,
            epoch: physics::epoch(physics,self.source_epoch),
            replacement,
            digest,
            shell_admitted:self.cache.resident(old.tile).and_then(|r|r.payload.as_ref()).is_some_and(|p|p.shell.as_ref().is_ok_and(|p|p.is_some())),
            tram_admitted:self.cache.resident(old.tile).and_then(|r|r.payload.as_ref()).is_some_and(|p|p.static_tram.as_ref().is_ok_and(|p|p.is_some())),
            fences_admitted:self.cache.resident(old.tile).and_then(|r|r.payload.as_ref()).is_some_and(|p|p.mapped_fences.as_ref().is_ok_and(|p|p.is_some())),
            land_admitted:self.cache.resident(old.tile).and_then(|r|r.payload.as_ref()).is_some_and(|p|p.land_use.as_ref().is_ok_and(|p|p.is_some())),
            world,
            chunks,
            index: Arc::downgrade(&self.index),
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let work = Work {
            #[cfg(feature = "rapier-physics")]
            check_recipe: key.physical.is_some() && physics.has_recipe(old),
            water: self.water.reserve_replacement(&self.cache, old),
            ground_work:physics.source_ground_work_profile(),
            neighbors:pins,
            budget,
            key: key.clone(),
            cancel: cancel.clone(),
            permit,
            map_scope:self.map_scope.clone(),
        };
        // The replacement already prepares poles. Supply the one missing
        // neighbor in that pass instead of starting a second 256 MiB worker
        // after installing the new street. No extra ground requests.
        #[cfg(feature = "rapier-physics")]
        let (wire_ground, wire_source) = if capture && scene && work.neighbors.is_empty()
            && budget == WorkerBudget::Generated && self.source.inner.dynamic_country().is_none()
            && !self.memory.pressure()
        {
            use sop_world::tile_job::physics_budget::WORKER_BYTES;
            let free = self.cache.cpu_headroom();
            let used = self.cache.cpu_limit().saturating_sub(free);
            let room = WORKER_BYTES.saturating_sub(budget.bytes())
                .min(free.saturating_sub(WORKER_BYTES))
                .min(self.memory.collision_cpu_target().saturating_sub(used));
            // Reserve the weak descriptor only. The worker must still
            // pay for the entire pin inside the final wire phase.
            self.wires.upgrade_ground(&self.cache, old, room).unzip()
        } else { (None, None) };
        #[cfg(not(feature = "rapier-physics"))]
        let (wire_ground, wire_source) = (None, None);
        if wire_source.is_some() {
            tracing::debug!(target:"sop_native::residency", ticket=?old, "wire ground upgrade");
        }
        self.upgrades.pending = Some(Pending {
            wire_source,
            key,
            cancel,
            candidate: None,
            gpu_owner: None,
            uploaded: 0,
            gpu_bytes: 0,
            charged: false,
            scene_expected:false,
            retirement_cpu,
            budget,
        });
        self.upgrades.wait = None;
        let source = self.source.clone();
        let index = self.index.clone();
        let sources = self.sources.clone();
        let catalogue = self.bin_catalogue.clone();
        let facades = self.facades.clone();let shell_request=self.shell_request;let ground_relief_request=self.ground_relief_request;
        let landmark_assets=self.landmark_assets.clone().filter(|_|!world_only&&renderer.native_landmarks_ready());
        let proxy = proxy.clone();
        let scratch = source.inner.country_scratch(&self.cache, old.tile);
        runtime.spawn(async move {
            let load = async {
                let country=if source.inner.dynamic_country().is_some(){Some(source.inner.scoped_country(index.clone(),old.tile,work.cancel.clone(),crate::assets::dynamic_country::Credit::Worker(&work.permit))?.with_scratch(scratch.as_ref())?)}else{None};
                let attempts=crate::streaming::download_retry::Attempts::default();
                let mut bytes=if let Some(scope)=&country{TileBytes::fetch(&attempts.input(&crate::native_physics_io::CountryCapped{scope,trace:&source.trace}),&index,old.tile).await?}else{TileBytes::fetch(&attempts.input(&crate::native_physics_io::Capped(&source)),&index,old.tile).await?};
                if let Some(scope)=&country{bytes.fetch_shell(&attempts.input(&crate::native_physics_io::CountryCapped{scope,trace:&source.trace}),&index,shell_request).await;}else{bytes.fetch_shell_reusing(&attempts.input(&crate::native_physics_io::Capped(&source)),&index,shell_request,work.map_scope.as_ref().and_then(|s|s.shell_reuse())).await;}
                if let Some(context)=&sources&&context.traffic_sign_source().is_some(){let check=||work.cancel.load(Ordering::Acquire);if let Some(scope)=&country{bytes.fetch_traffic_signs(&attempts.input(&crate::native_physics_io::CountryCapped{scope,trace:&source.trace}),&index,context,Default::default(),&check).await?;}else{bytes.fetch_traffic_signs(&attempts.input(&crate::native_physics_io::Capped(&source)),&index,context,Default::default(),&check).await?;}}
                // The replacement page keeps the Source relief/sky view of the page it replaces.
                bytes=bytes.with_ground_relief_request(ground_relief_request);
                if let Some(scope)=&country{bytes.fetch_ground_relief(&attempts.input(&crate::native_physics_io::CountryCapped{scope,trace:&source.trace}),&index).await;}else{bytes.fetch_ground_relief(&attempts.input(&crate::native_physics_io::Capped(&source)),&index).await;}
                if let (Some(assets),Some(context))=(&landmark_assets,&sources){
                    // Retain only the authenticated immutable models through
                    // IO, never the whole birth World/geometry page. The same
                    // worker credit covers these escaping Arcs on cancellation.
                    let previous={let old_world=work.key.world.upgrade().context("landmark source World retired during input")?;
                        let overlap=sop_world::streaming::checked_bytes([bytes.landmark_input_bytes()?,old_world.landmarks.retained_bytes(),16*1024*1024,index.retained_bytes()?,context.retained_bytes(),64*1024])?;
                        ensure!(overlap<=work.permit.bytes(),"landmark IO/model pins exceed actual Source-worker credit");
                        old_world.landmarks.replacements.clone()};
                    bytes.fetch_landmarks_with_neighbors(&attempts.input(&super::super::landmarks::Capped(assets)),&attempts.input(&super::super::landmarks::DataCapped::new(&source,context).with_country(country.as_ref())),&index,context,&previous,&work.neighbors).await?;
                }
                if let Some(cache) = facades {
                    if let Some(scope)=&country{bytes.fetch_facades(&attempts.input(&*cache),&attempts.input(&crate::native_physics_io::CountryCapped{scope,trace:&source.trace})).await;}else{bytes.fetch_facades(&attempts.input(&*cache),&attempts.input(&*source)).await;}
                }
                drop(country);
                Ok::<_, anyhow::Error>(bytes)
            }
            .await;
            drop(scratch);
            let done = match load {
                Ok(bytes) => {
                    let key = work.key.clone();
                    let map_scope=work.map_scope.clone();
                    match tokio::task::spawn_blocking(move || {
                        work.prepare(bytes.with_wire_ground(wire_ground), index, sources, catalogue)
                    })
                    .await
                    {
                        Ok(done) => done,
                        Err(e) => Finished {
                            key,
                            result: Err(anyhow::anyhow!("R1 upgrade worker: {e}")),
                            permit: None,
                            map_scope,
                        },
                    }
                }
                Err(e) => work.failed(format!("R1 upgrade input: {e:#}")),
            };
            let _ = proxy.send_event(Event::PhysicsUpgrade(Box::new(done)));
        });
        Ok(())
    }
    pub(crate) fn complete_r1_upgrade(
        &mut self,
        physics: &mut Physics,
        done: Finished,
    ) -> Result<()> {
        let matching = self
            .upgrades
            .pending
            .as_ref()
            .is_some_and(|p| p.key.same(&done.key));
        if !matching {
            return Ok(());
        }
        let current = self.upgrades.pending.as_ref().unwrap().current(physics::epoch(physics,self.source_epoch),&self.cache,self.ground_spacing,self.roof_clutter,
            done.key.scene==physics.capture_required(done.key.replacement.old().tile)
                && !(done.key.world_only && self.required_gpu.protected(done.key.replacement.old())));
        if !current {
            self.cache.cancel_replacement(&done.key.replacement);
            self.upgrades.pending = None;
            self.upgrades.cancelled += 1;
            // No required Scene expectation is withdrawn during cold preparation.
            // Drop rejected data/cook output BEFORE returning its shared credit.
            drop(done.result);drop(done.permit);drop(done.map_scope);
            self.upgrades.wait=Some("cancelled_source_retry");
            return Ok(());
        }
        match done.result {
            Ok((tile, cooked, water, checked)) => {
                let mut permit = done
                    .permit
                    .context("R1 successful upgrade lost its reservation")?;
                let pending = self.upgrades.pending.as_ref().unwrap();
                // Finished owns only the result and credits. The joined
                // worker dropped its donor pins and decoder scratch. Current
                // donor Worlds remain independently resident and stamped.
                let joined_passage = !pending.key.capture && !pending.key.scene
                    && !pending.scene_expected && !pending.key.neighbors.is_empty()
                    && pending.key.passage_admitted
                    && matches!(pending.budget,
                        sop_world::tile_job::physics_budget::WorkerBudget::GeneratedWithin { .. }
                        | sop_world::tile_job::physics_budget::WorkerBudget::SourceGroundWithin { .. });
                if cooked.is_none() && (pending.metered_plain_ground() || joined_passage) {
                    worker_pool::finish_plain_ground(&self.cache, &mut permit, tile.cpu_budget_bytes)?;
                }
                let gpu_bytes = tile.chunks.iter().map(|c| c.bytes()).sum::<usize>()
                    + tile.facade_chunks.iter().map(|c| c.bytes()).sum::<usize>()+tile.land_use.as_ref().ok().and_then(Option::as_ref).map_or(0,|p|p.gpu_bytes());
                self.upgrades.pending.as_mut().unwrap().candidate = Some(Candidate {
                    checked,
                    water,
                    tile,
                    cooked,
                    shape_credit:None,
                    _permit: permit,
                    gpu_bytes,
                    _map_scope:done.map_scope,
                });
                self.upgrades.prepared += 1;
            }
            Err(error) => {
                self.cache.cancel_replacement(&done.key.replacement);
                let old = done.key.replacement.old();
                if let Some(mut pending) = self.upgrades.pending.take() {
                    self.cancel_upgrade_scene(physics, &mut pending)?;
                    if done.key.scene && done.key.capture && done.key.neighbors.is_empty()
                        && let sop_world::tile_job::physics_budget::WorkerBudget::GeneratedWithin { bytes } = pending.budget
                        && let Some(short) = error.downcast_ref::<sop_world::tile_job::WorkerShortfall>()
                        && self.upgrades.retry_worker(old, bytes, short.required)
                    {
                        return Ok(());
                    }
                }
                self.upgrades.fail(done.key.epoch, old, done.key.spacing,
                    done.key.roof_clutter, format!("{error:#}"))?;
            }
        }
        Ok(())
    }
    fn needs_landmark_upgrade(&self, renderer: &Renderer, id: TileId, p: &PreparedTile) -> bool {
        renderer.native_landmarks_ready() && self.landmark_assets.is_some()
            && (!p.world.landmarks.attempted || !self.landmark_neighbors_current(p))
            && self.sources.as_ref().is_some_and(|sources| sources.landmark_entries(id)
                .is_ok_and(|mut entries| entries.any(|e| (e.home == Some(id)||e.placed)&&e.applies(&p.world.tiles[0].metadata))))
    }
    pub(crate) fn r1_upgrade_status(&self) -> serde_json::Value {
        serde_json::json!({"preparing":self.upgrades.pending.is_some(),"prepared":self.upgrades.prepared,
            "epoch":self.upgrades.epoch,"published_openings":self.upgrades.published_openings,
            "refused_owners":self.upgrades.failed,
            "render_fallbacks":self.upgrades.fallback_status(),"published":self.upgrades.published,"cancelled":self.upgrades.cancelled,"error":self.upgrades.error,"wait":self.upgrades.wait,"required_credit_wait":self.upgrades.required_credit_wait,
            "ground_demand_refusals":self.upgrades.ground_demand_refusals,"budget_refusals":self.upgrades.budget_refusals,"budget_before":self.upgrades.budget_before,"budget_after":self.upgrades.budget_after,
            "optional_retired":self.upgrades.retired.iter().map(|t|serde_json::json!({"ticket":t,"restored":self.cache.resident(t.tile).is_some_and(|r|matches!(r.readiness,Readiness::Coarse|Readiness::Fine))})).collect::<Vec<_>>(),
            "pending":self.upgrades.pending.as_ref().map(|p|serde_json::json!({"epoch":p.key.epoch,"scene":p.key.scene,"capture":p.key.capture,
                "old":p.key.replacement.old(),"next":p.key.replacement.next(),"world_only":p.key.world_only,"cancel_requested":p.cancel.load(Ordering::Acquire),"owner_current":p.key.current(self.upgrades.epoch,&self.cache),"render_spacing":p.key.spacing,"roof_clutter":p.key.roof_clutter,"cpu_ready":p.candidate.is_some(),"passage_candidate":p.key.passage_admitted,"neighbor_ground":p.key.neighbors.iter().map(|n|n.status(&self.cache)).collect::<Vec<_>>(),
                "cpu_bytes":p.candidate.as_ref().map_or(0,|c|c.tile.cpu_budget_bytes),"uploaded":p.uploaded,
                "gpu_bytes":if p.charged {p.gpu_bytes}else{0},"quoted_gpu_bytes":p.candidate.as_ref().and_then(|c|(c.gpu_bytes>0).then_some(c.gpu_bytes)),"worker_reservation_bytes":p.candidate.as_ref().map_or(p.budget.bytes(),|c|c._permit.bytes()),"worker_profile":format!("{:?}",p.budget)}))})
    }
}

#[cfg(test)]
mod tests;
