//! Opt-in Source streaming owner. An exported cold job owns its loan and fetch
//! cancellation; no WebGame borrow survives its IO or CPU preparation.
pub(crate) mod geography;
mod recovery;
pub(crate) mod support;
#[path="source/actor.rs"] mod actor;
pub(crate) use actor::Upload as ActorUpload;
use anyhow::{Context, Result, ensure};
use sop_core::play::{Game, Ground};
use sop_world::{
    AssetSource, MapIndex,
    streaming::{Budget, Cache, Coverage, Demand, Readiness, TemporaryCpu, TemporaryGpu, Ticket, TileId},
    tile_job::{PreparedTile, TileBytes, physics_budget::WorkerBudget},
    tile_sources::TileSources,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
use wasm_bindgen::{JsCast, prelude::*};
/// Maximum material cold child envelope, never the default reservation.
/// The exact authenticated sequential material phase is quoted below.
pub(crate) const COLD: usize = 384 * 1024 * 1024;
fn material_decode_bytes()->Result<usize>{
    let bytes=sop_render::source_material_assets::Prepared::cold_bound()
        .checked_add(sop_render::source_material_assets::META_CPU_BYTES)
        .context("Source sequential material cold quote overflow")?;
    ensure!(bytes<=COLD,"Source sequential material quote exceeds existing384MiB child limit");
    Ok(bytes)
}

/// The Source tile worker recipe. This browser never fetches the offline facade
/// cache, so it holds World's existing qualified no-facade recipe (capture
/// 336MiB + Source pavement scratch 32MiB), exactly as native's
/// `WorkerBudget::for_facade_cache(false)`. World's checked profile refuses any
/// facade buffer under it, and every phase is checked against this same loan.
pub(crate) const RECIPE: WorkerBudget = WorkerBudget::for_facade_cache(false);
/// Initial/ordinary full build ceiling. A required page may instead carry a
/// checked GeneratedWithin recipe owning its exact smaller available loan.
pub(crate) const JOB: usize = RECIPE.bytes();
/// Same ordinary donor geometry, with no nonexistent IR Collector charge.
pub(crate) const GROUND_RECIPE: WorkerBudget = WorkerBudget::SourceGround;
pub(crate) const GROUND_JOB: usize = GROUND_RECIPE.bytes();
pub(crate) const TRAFFIC_GROUND_RECIPE: WorkerBudget = WorkerBudget::SourceSupport;
pub(crate) const TRAFFIC_GROUND_JOB: usize = TRAFFIC_GROUND_RECIPE.bytes();
const _: () = assert!(JOB == 368 * 1024 * 1024 && JOB < COLD);
pub(crate) const FRAME: usize = 4 * 1024 * 1024;
/// Ground relief/sky-view atlas slots: the 9 resident pages and one spare.
pub(crate) const RELIEF_CAPACITY: u32 = 10;
const CPU: usize = 768 * 1024 * 1024 + sop_render::source_material_assets::STOCK_CPU_DELTA;
const GPU: usize = 512 * 1024 * 1024 + sop_render::source_material_assets::STOCK_GPU_DELTA + (sop_render::native_display::FRONT_BYTES+sop_render::native_display::LAYER_BYTES+sop_render::shop_signs::GPU_BYTES) as usize;
const METADATA: usize = 256 * 1024;
struct Cancel {
    flag: Arc<AtomicBool>,
    controller: JsValue,
}
impl Cancel {
    fn stop(&self) {
        self.flag.store(true, Ordering::Release);
        if let Ok(abort) = js_sys::Reflect::get(&self.controller, &JsValue::from_str("abort"))
            && let Some(abort) = abort.dyn_ref::<js_sys::Function>()
        {
            let _ = abort.call0(&self.controller);
        }
    }
}
struct Data {
    base: crate::browser::FetchAssets,
    signal: Option<JsValue>,
}
impl Data {
    fn limit(path: &str) -> usize {
        if matches!(path, "index.json" | "landmarks.json") {
            4 * 1024 * 1024
        } else {
            sop_world::tile_job::physics_budget::source_input_limit(path)
        }
    }
}
impl AssetSource for Data {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        self.base
            .read_limited(path, self.signal.as_ref(), Self::limit(path), false)
            .await?
            .context("required Source tile absent")
    }
    async fn read_optional(&self, path: &str) -> Result<Option<Vec<u8>>> {
        self.base
            .read_limited(path, self.signal.as_ref(), Self::limit(path), true)
            .await
    }
}
mod job;
pub(crate) mod footfall;
pub(crate) mod arrival;
pub(crate) mod roofs;
pub(crate) mod grounds;
pub(crate) mod render_demand;
pub(crate) mod weather_grounds;
mod police_air;
mod police_people;
mod metro;
mod buses;
mod tram_catalogue;
pub use job::{SourceJob,SourceResult};
use job::{Work,Finished,Key};
fn check_shell(tile:&PreparedTile,index:&Arc<MapIndex>)->Result<()>{
    let receipt=tile.shell.as_ref().map_err(|e|anyhow::anyhow!("Source material Shell: {e}"))?.as_ref().context("requested Source Shell producer absent")?;ensure!(receipt.owns(index),"Source material Shell owner");Ok(())
}
/// Every mandatory Source producer this profile requested, before a packet is
/// admitted (and so before its page can be shown): the Shell and ground
/// relief/sky view with materials, the actual physics IR with physics. A
/// failure is the tile's explicit failure receipt, never a page without it.
fn check_required(tile:&PreparedTile,index:&Arc<MapIndex>,materials:bool,physics:bool)->Result<()>{
    if materials{
        check_shell(tile,index)?;
        let relief=tile.ground_relief.as_ref().map_err(|e|anyhow::anyhow!("Source ground relief/sky view: {e}"))?.as_ref().context("requested Source ground relief absent")?;
        let m=&tile.world.tiles.first().context("Source relief World tile")?.metadata;
        ensure!(relief.tile==TileId(m.i,m.j),"Source ground relief belongs to another tile");
    }
    if physics{
        tile.physics.as_ref().map_err(|e|anyhow::anyhow!("Source physics IR: {e}"))?.as_ref().context("requested Source physics IR absent")?;
    }
    Ok(())
}
/// The page's relief: mandatory whenever this profile requested materials,
/// whose preparation creates the atlas before any page. Ok(None) = no materials.
fn page_relief(materials:bool,p:&PreparedTile,renderer:&sop_render::Renderer)->Result<Option<Arc<sop_world::ground_relief::Prepared>>>{
    if !materials{return Ok(None);}
    ensure!(renderer.ground_relief_ready(),"Source page before its ground relief atlas");
    let relief=p.ground_relief.as_ref().map_err(|e|anyhow::anyhow!("Source page ground relief: {e}"))?.as_ref().context("Source page ground relief absent")?;
    Ok(Some(relief.clone()))
}
/// Decoded material pixels exist only while a renderer is being prepared from
/// them (initial preparation, device recovery). Field order: the pixels drop
/// before the loan that paid for them.
struct MaterialHold {pub pixels:Arc<sop_render::source_material_assets::Prepared>,_permit:TemporaryCpu}
/// Most Queue copies one page upload leaves unacknowledged (raised to the
/// page's single largest write, exact from its payload). Each batch is
/// submitted with a completion marker; the next write waits for the marker
/// once the window is full, so a page needs its resident bytes + this window
/// rather than twice its bytes.
pub(crate) const QUEUE_WINDOW: usize = 1024 * 1024;
const _: () = assert!(QUEUE_WINDOW <= FRAME);
struct Upload {
    ticket: Ticket,
    required: bool,
    normal: usize,
    facades: usize,
    /// Byte cursor in the current normal/facade chunk; same immutable streams.
    offset:usize,
    /// The page's resident GPU bytes (its chunk buffers).
    resident: usize,
    /// Unacknowledged Queue copies this page may hold (>= every single write).
    window: usize,
    /// Copies written since the newest acknowledged marker.
    unacked: usize,
    /// Newest submission marker covering every write so far.
    done: Option<Arc<AtomicBool>>,
}
impl Upload {
    fn settle(&mut self) {
        if self.done.as_ref().is_some_and(|d| d.load(Ordering::Acquire)) {
            self.unacked = 0;
            self.done = None;
        }
    }
    /// Submit the writes so far with a completion marker (the newest marker
    /// acknowledges every earlier submission).
    fn mark(&mut self, renderer: &sop_render::Renderer) {
        let done = Arc::new(AtomicBool::new(false));
        let signal = done.clone();
        renderer.queue.submit([]);
        renderer.queue.on_submitted_work_done(move || signal.store(true, Ordering::Release));
        self.done = Some(done);
    }
    fn status(&self) -> serde_json::Value {
        serde_json::json!({"ticket":self.ticket,"required":self.required,"normal":self.normal,"facades":self.facades,"offset":self.offset,"resident":self.resident,"window":self.window,"unacked":self.unacked})
    }
}
/// A page's complete resident bytes and largest real prefix/texture write.
/// Geometry streams are sliced without changing their order or allocation.
fn page_upload(p: &PreparedTile, relief: Option<&sop_world::ground_relief::Prepared>) -> Result<(usize, usize)> {
    let mut resident = 0usize;
    let mut largest = relief.map_or(0, |r| r.upload_bytes());
    for b in p.chunks.iter().map(|c| c.bytes()).chain(p.facade_chunks.iter().map(|c| c.bytes())) {
        ensure!(b <= FRAME, "Source chunk exceeds frame debit");
        resident = resident.checked_add(b).context("Source page GPU invoice overflow")?;
        largest = largest.max(b.min(QUEUE_WINDOW));
    }
    ensure!(largest <= FRAME, "Source relief exceeds frame debit");
    Ok((resident, largest))
}
/// The page's Queue window: QUEUE_WINDOW (or its largest write) when room
/// allows, otherwise whatever room is left above its resident bytes, never
/// below its largest write. None: not even that fits.
fn page_window(resident: usize, largest: usize, available: usize) -> Option<usize> {
    let room = available.checked_sub(resident)?;
    let window = QUEUE_WINDOW.max(largest).min(room);
    (window >= largest).then_some(window)
}
/// Queue copies of committed pages: a same-cache GPU loan moved from the
/// page's reservation at commit (no gap) and held until the device
/// acknowledges the work that consumed them (`Queue::submit` flushes the
/// pending writes, then `on_submitted_work_done`); never released at commit,
/// never kept after it. Later commits fold in without a gap: the newest
/// acknowledgment covers all earlier submissions. Device loss drops it with
/// the device.
struct QueueHold {
    loan: TemporaryGpu,
    done: Arc<AtomicBool>,
}
/// Fixed Source material GPU for the renderer's ACTUAL shadow request: the
/// static `gpu_bound` assumes `AtmosphereBytes::SOURCE` maps; the atmosphere
/// part is replaced by the requested sun/lamp map sizes, exactly as
/// `ReadyAtmosphere::bytes()` counts them once prepared.
fn material_bound(shadow: sop_render::shadow_quality::Resources) -> Result<usize> {
    shadow.material_gpu_bytes()
}
/// Resize a held same-cache GPU loan with no release/reserve gap: growth is
/// paid by a fresh candidate first (refusal leaves the loan unchanged),
/// shrinking returns only the difference.
fn resize_gpu(cache: &Cache<PreparedTile>, loan: &mut TemporaryGpu, bytes: usize, what: &str) -> Result<()> {
    let extra = bytes.saturating_sub(loan.bytes());
    let mut candidate = cache.reserve_temporary_gpu(extra).with_context(|| {
        let c = cache.counts();
        format!("{what} GPU admission (+{extra} B; pages {} + loans {} of {})", c.gpu_bytes, c.external_gpu_bytes, cache.gpu_capacity())
    })?;
    loan.prepare_transfer(&mut candidate, bytes)?.publish();
    Ok(())
}
fn reserve_gpu(cache: &Cache<PreparedTile>, bytes: usize, what: &str) -> Result<TemporaryGpu> {
    let loan = cache.reserve_temporary_gpu(bytes).with_context(|| {
        let c = cache.counts();
        format!("{what} GPU admission ({bytes} B; pages {} + loans {} of {})", c.gpu_bytes, c.external_gpu_bytes, cache.gpu_capacity())
    })?;
    ensure!(cache.owns_temporary_gpu(&loan), "{what} GPU loan owner");
    Ok(loan)
}
/// A showable page whose GPU reservation did not fit: explicit, re-asked
/// every frame, cleared when it is admitted (never a silent wait).
#[derive(Clone, Copy, serde::Serialize)]
struct GpuWait {
    ticket: Ticket,
    /// A required page waiting sheds optional pages (and their GPU) at the
    /// next plan, exactly like a refused required job (`cold_wait`).
    required: bool,
    needed: usize,
    available: usize,
    resident:usize,
    largest:usize,
    window:usize,
}
pub(crate) struct State {
    pub cache: Cache<PreparedTile>,
    pub index: Arc<MapIndex>,
    pub initial_point:[f64;2],
    pub(crate) order:Option<Arc<support::Order>>,
    pub coverage: Arc<Coverage>,
    pub(crate) sources: Arc<TileSources>,
    scene: Arc<()>,
    base: String,
    /// Authored landmark root; map-survey assets keep the separate data root.
    landmark_assets: String,
    active: Option<(Key, Cancel)>,
    /// The same-cache loan the active job holds (moved into the job; named
    /// here for the CPU ledger only).
    active_loan: usize,
    upload: Option<Upload>,
    queue_hold: Option<QueueHold>,
    gpu_wait: Option<GpuWait>,
    _retained: Arc<TemporaryCpu>,
    pub physics:Option<crate::rapier::State>,
    cold_wait:bool,
    /// Actual resident actor family resources (recipe bytes).
    actor_gpu: usize,
    /// Actual Police resources are created only after whole resident admission,
    /// with their individual immutable uploads owned through real Queue ACK.
    police_gpu:usize,
    pub(crate) police_air_capacity:usize,
    pub(crate) police_people_capacity:[usize;2],
    police_air_cpu:Option<TemporaryCpu>,
    actor_queue: usize,
    actor_frame: Option<Arc<actor::Flight>>,
    actor_frame_cpu: Arc<AtomicUsize>,
    /// Part of `actor_gpu` no browser Queue copy ever reaches (the bus
    /// caption arrays: created empty, no browser writer). Its x2 half is not
    /// owed; `upload` refuses to continue if a caption slot is ever filled.
    actor_queue_free: usize,
    /// Same-cache GPU loans (World TemporaryGpu), each reserved before the
    /// resources it pays for exist. Cold construction starts with x2; after
    /// acknowledgement only resident resources + one actual mutable publication
    /// remain. Deferred immutable uploads have their own completion owners.
    actor_loan: Option<TemporaryGpu>,
    pub holds: u64,
    restore_target: Option<[f64; 2]>,
    restore_parked: Option<[f64; 2]>,
    materials_requested:bool,
    /// Decoded pixels: only between decode and the renderer's acknowledged
    /// preparation (`release_material_pixels`); re-decoded for recovery.
    material:Option<MaterialHold>,
    /// The canonical asset base those pixels are decoded from (recovery).
    material_assets:Option<String>,
    material_decodes:u32,
    /// Optional work yielded to required work (diagnostics).
    job_preemptions:u64,
    upload_preemptions:u64,
    preempting:Option<Ticket>,
    /// A completed packet that cannot yet return borrowed shape credit keeps
    /// its actual payload AND permit. No partial publication or retry/reroll.
    credit_pending:Option<SourceResult>,
    /// Material fixed resources for the actual shadow request, HDR target and
    /// relief atlas (+ the atlas upload overlap while preparing).
    material_gpu:Option<TemporaryGpu>,
    material_shadow:Option<sop_render::shadow_quality::Resources>,
    /// The new HDR target while old and new coexist during a resize.
    /// The Source material profile's relief/sky-view atlas (renderer-owned).
    relief_gpu:usize,
    /// Renderer-retained presentation families (the minimap): exact resident
    /// bytes plus their own bounded Queue staging, charged once (not x2).
    presentation_gpu:Option<TemporaryGpu>,
    pub weather:Box<crate::weather::State>,
    pub(crate) roofs:roofs::State,
    pub(crate) grounds:Option<grounds::State>,
    pub(crate) weather_grounds:Option<weather_grounds::State>,
    volume_interest:Option<[[f64;2];2]>,
    pub(crate) traffic:Option<Box<crate::traffic::City>>,
    pub(crate) density:Option<footfall::Prepared>,
    density_error:Option<String>,
    pub(crate) recovery:crate::recovery::Recovery,
    pub(crate) recovery_prefix:Option<crate::recovery::Prefix>,
    recovery_arrival:Option<crate::native_onfoot_arrival::Arrival>,
    pub(crate) recovery_rows:[String;4],
    pub(crate) metro:Option<Box<crate::metro::State>>,
    metro_error:Option<String>,
    pub(crate) buses:buses::BusJobs,
    tram_catalogue:tram_catalogue::Catalogue,
    pub(crate) arrival_request:Option<arrival::Request>,
    pub(crate) arrival:Option<Box<arrival::Candidate>>,
    pub(crate) arrival_error:Option<String>,
    pub(crate) arrival_credit:Option<TemporaryCpu>,
    weather_requested:bool,

}
impl Drop for State {
    fn drop(&mut self) {
        if let Some((_, c)) = &self.active { c.stop(); }
        // Scene owns real World Arcs; withdraw those before Cache charges drop.
        self.physics.take();
    }
}
impl State {
    pub fn asset_base(&self)->&str{&self.base}
    pub(crate) fn metro_pending(&self)->bool{self.traffic.is_some()&&self.metro.is_none()&&self.metro_error.is_none()}
    pub fn enable_weather_volume(&mut self)->Result<()>{ensure!(self.weather_grounds.is_none(),"weather projection owner already installed");self.weather_grounds=Some(weather_grounds::State::new(&self.cache,&self.index,self.order.as_ref())?);Ok(())}
    pub fn weather_volume_interest(&mut self,bounds:Option<[[f64;2];2]>){self.volume_interest=bounds;}
    pub(crate) fn density_error(&self)->Option<&String>{self.density_error.as_ref()}
    pub async fn load(
        base: String,
        assets: &crate::browser::FetchAssets,
        materials:bool,
        foreground:sop_app::mvp::ForegroundRequest,
        physics_requested:bool,
        start:Option<&str>,
    ) -> Result<(Self, sop_app::mvp::Mvp)> {
        ensure!(base.len()<=2048&&assets.0.len()<=2048,"Source data/asset URL exceeds bounded host metadata");
        ensure!(start.is_none_or(|s|s.len()<=80),"Source start coordinate length");
        use sop_world::streaming::capped_bytes;
        let search = web_sys::window().context("Source window")?.location().search()
            .map_err(|e| anyhow::anyhow!("Source budget query: {e:?}"))?;
        let limits = web_sys::UrlSearchParams::new_with_str(&search)
            .map_err(|e| anyhow::anyhow!("Source budget query: {e:?}"))?;
        let mut cache = Cache::new(Budget {
            tiles: 9,
            jobs: 1,
            cpu_bytes: capped_bytes(CPU, limits.get("cityCpuMiB").as_deref()),
            gpu_bytes: capped_bytes(GPU, limits.get("cityGpuMiB").as_deref()),
        })?;
        let cold = cache
            .reserve_temporary_cpu(JOB)
            .with_context(|| format!("City loading needs {} MiB of worker memory. The configured CPU budget is {} MiB.", JOB >> 20, cache.cpu_limit() >> 20))?;
        let data = Data {
            base: crate::browser::FetchAssets(base.clone()),
            signal: None,
        };
        let index = Arc::new(MapIndex::decode(&data.read("index.json").await?)?);
        let initial_point=geography::start(&index,start)?;
        let coverage = Arc::new(Coverage::new(&index));
        let order=support::Order::prepare(&cache,&index)?;
        let id = coverage
            .at(initial_point)
            .context("actual initial Source home")?;
        let sources = Arc::new(TileSources::fetch(&data).await?);
        let mut physics=if physics_requested{Some(crate::rapier::State::new(&cache,index.clone(),1)?)}else{None};
        cache.reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: id,
            priority: 0,
            required: true,
        }])?;
        let ticket = cache.requests()[0];
        let mut tile_bytes=TileBytes::fetch(&data,&index,id).await?.with_source_ground().with_worker_budget(RECIPE);
        if materials{tile_bytes.fetch_shell(&data,&index,sop_world::building_shell::Request::Requested).await;}
        // The same Source ground relief/sky view as native, after the shell.
        if materials{tile_bytes=tile_bytes.with_ground_relief_request(sop_world::ground_relief::Request::Requested);tile_bytes.fetch_ground_relief(&data,&index).await;}
        let relief_gpu=if materials{usize::try_from(sop_render::ground_relief::gpu_bytes(RELIEF_CAPACITY,index.tile)?)?}else{0};
        let tile=tile_bytes.build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,physics_requested,||false)?;
        check_required(&tile,&index,materials,physics_requested)?;
        let (mvp, tile) = sop_app::mvp::finish_prepared_home_with_foreground(assets, tile,foreground).await?;
        let (foreground_cpu, portable_gpu) =
            sop_render::Renderer::portable_foreground_residency(&mvp.avatar, &mvp.car)?;
        let actor_gpu=portable_gpu+crate::detailed::gpu_bytes(&mvp)?
            +if materials{0}else{sop_render::source_material_assets::TUNNEL_GPU_BYTES as usize};
        // Actual actor buffers/textures plus their initial Queue copies, prepaid
        // separately from pages inside this same World-tile GPU admission.
        ensure!(actor_gpu * 2 < GPU, "Source actor GPU allowance");
        let actor_loan = reserve_gpu(&cache, actor_gpu * 2, "Source actor resources + Queue")?;
        let retained = index.retained_bytes()?
            + coverage.retained_bytes_bound()
            + sources.retained_bytes()
            + mvp.avatar.retained_bytes()
            + mvp.car.retained_bytes()
            + mvp.avatar.evaluator().retained_bytes()
            + mvp.car.evaluator().retained_bytes()
            + mvp
                .traffic_bodies
                .as_ref()
                .map_or(0, |t| t.retained_bytes())
            + mvp
                .tunnel_finishes
                .as_ref()
                .map_or(0, |a| a.iter().map(Vec::capacity).sum())
            + foreground_cpu
            + crate::detailed::cpu_bytes(&mvp)
            // The renderer's relief/sky-view directory, slot records and
            // uniform image (the atlas itself is in the material GPU charge).
            + if materials { sop_render::ground_relief::CPU_ALLOWANCE_BYTES+sop_render::source_post::GLOW_CPU_RETAINED_BYTES+crate::post::CPU_BYTES } else { 0 }
            + crate::host::frame::CPU_BYTES
            + std::mem::size_of::<tram_catalogue::Catalogue>()
            + METADATA
            + std::mem::size_of::<Option<Arc<support::Order>>>()
            + std::mem::size_of::<[f64;2]>() // accepted start retained by this Source owner
            + std::mem::size_of::<Option<SourceResult>>()
            + std::mem::size_of::<SourceJob>()
            + std::mem::size_of::<usize>() // actual page-prefix cursor
            // One retained authored-root String and its one active worker copy.
            + std::mem::size_of::<String>()+2*2048
            + std::mem::size_of::<sop_render::render_resolution::Resolution>()
            +std::mem::size_of::<sop_render::shadow_quality::Quality>() /* accepted recovery request */
            + sop_render::texture_resolution::POLICY_CPU_BYTES + crate::textures::PAGE_CPU_BYTES
            + std::mem::size_of::<Option<crate::settings::Settings<crate::host::WebStorage>>>()
            + std::mem::size_of::<Option<Box<crate::controls_help::State>>>()
            + std::mem::size_of::<usize>()+std::mem::size_of::<Option<Arc<actor::Flight>>>()
            + std::mem::size_of::<Arc<AtomicUsize>>()+2*std::mem::size_of::<usize>()+std::mem::size_of::<AtomicUsize>()
            // Host's retained renderer is boxed, keeping every WebGame/result
            // temporary small during nested avatar KTX2 decoding. Recovery drops
            // the old box before constructing the replacement under this loan.
            + std::mem::size_of::<crate::gpu::BrowserGpu>()
            + std::mem::size_of::<crate::weather::State>()
            + std::mem::size_of::<roofs::State>()
            +std::mem::size_of::<crate::recovery::Recovery>()+std::mem::size_of::<Option<crate::recovery::Prefix>>()+std::mem::size_of::<Option<crate::native_onfoot_arrival::Arrival>>()
            +std::mem::size_of::<[String;4]>()+4*128
            // Audio-independent horn input/cadence in the actual host.
            + std::mem::size_of::<sop_app::road_horn::State>()
            + if materials{sop_render::precipitation::LAMP_CPU_BYTES+16*1024}else{0};
        let shared = cache
            .reserve_temporary_cpu(retained)
            .context("Source shared/model retained credit")?;
        let bytes = tile
            .cpu_budget_bytes
            .checked_add(sop_render::Renderer::streamed_page_cpu_bytes(&tile)?)
            .context("Source retained page accounting")?;
        ensure!(bytes<=cold.bytes(),"Source initial packet exceeds cold credit");
        if let Some(state)=physics.as_mut(){
            let cooked=crate::rapier::cook(&tile,||false)?;
            state.scene.checked_mut()?.expect(state.epoch,ticket).map_err(|e|anyhow::anyhow!("Source initial Scene ticket: {e:?}"))?;
            let token=state.scene.checked_mut()?.prepare_install(state.epoch,ticket,cooked).map_err(|e|anyhow::anyhow!("Source initial Scene admission: {e:?}"))?;
            cache.finish_prepared_then(ticket,Ok((tile,bytes)),cold,|admitted|{if admitted{token.publish();}else{drop(token);}});
        }else{cache.finish_prepared(ticket,Ok((tile,bytes)),cold);}
        ensure!(
            cache
                .resident(id)
                .is_some_and(|r| r.readiness == Readiness::Collision),
            "Source initial CPU admission"
        );
        Ok((
            Self {
                cache,
                index,
                initial_point,
                order,
                coverage,
                sources,
                scene: Arc::new(()),
                base,
                landmark_assets:assets.0.clone(),
                active: None,
                active_loan: 0,
                upload: None,
                queue_hold: None,
                gpu_wait: None,
                _retained: Arc::new(shared),
                physics,cold_wait:false,
                actor_gpu,
                police_gpu:0,
                police_air_capacity:1,
                police_people_capacity:[crate::police::INITIAL_POSE_ROOM;2],
                police_air_cpu:None,
                actor_queue: 0,
                actor_frame: None,
                actor_frame_cpu: Arc::new(AtomicUsize::new(0)),
                actor_queue_free: 0,
                actor_loan: Some(actor_loan),
                holds: 0,
                restore_target: None,
                restore_parked: None,
                materials_requested:materials,material:None,material_assets:None,material_decodes:0,job_preemptions:0,upload_preemptions:0,preempting:None,credit_pending:None,material_gpu:None,material_shadow:None,relief_gpu,
                presentation_gpu:None,weather:Box::default(),roofs:Default::default(),grounds:None,weather_grounds:None,volume_interest:None,traffic:None,density:None,density_error:None,recovery:Default::default(),recovery_prefix:None,recovery_arrival:None,recovery_rows:std::array::from_fn(|_|String::with_capacity(128)),metro:None,metro_error:None,buses:Default::default(),tram_catalogue:Default::default(),arrival_request:None,arrival:None,arrival_error:None,arrival_credit:None,weather_requested:false,
            },
            mvp,
        ))
    }
    /// Decode the canonical material pixels for the renderer about to be
    /// prepared. They are released again by `release_material_pixels` once
    /// that preparation is acknowledged; device recovery decodes them anew
    /// (`reload_materials`), so no copy is retained beside the GPU textures.
    pub async fn load_materials(&mut self,assets:&crate::browser::FetchAssets,tunnels:&[Vec<u8>;2])->Result<()> {
        ensure!(self.materials_requested&&self.material.is_none(),"Source materials request/owner");
        ensure!(assets.0.len()<=2048,"Source asset URL exceeds bounded host metadata");
        let bytes=material_decode_bytes()?;
        let cold=self.cache.reserve_temporary_cpu(bytes).with_context(||self.refusal("Source material decode cold credit",bytes))?;
        self.material_assets=Some(assets.0.clone());
        self.decode_materials(assets,tunnels,crate::rapier::WorkerCredit::new(cold,None)).await
    }
    /// Device recovery: the host has drained the job (its loan is returned)
    /// and the lost renderer's pages are gone. Decode the same canonical
    /// pixels again under the same cold envelope. If optional (view) pages
    /// stand in the way they are retired first — they are re-requested by the
    /// next plan; required pages are never dropped. Only an authenticated
    /// stopped Scene may lend unused shape room, repaid before pixels escape.
    pub async fn reload_materials(&mut self,tunnels:&[Vec<u8>;2])->Result<()> {
        // A previous recovery attempt that failed after decoding still owns
        // its pixels and their loan: prepare from those.
        if self.material.is_some(){return Ok(());}
        ensure!(self.materials_requested&&self.active.is_none(),"Source material recovery owner/job (drain the job before recovery)");
        let assets=crate::browser::FetchAssets(self.material_assets.clone().context("Source material asset base absent")?);
        let bytes=material_decode_bytes()?;
        let cold=if let Some(c)=self.cache.reserve_temporary_cpu(bytes){crate::rapier::WorkerCredit::new(c,None)}else{
            self.shed_optional()?;
            if let Some(c)=self.cache.reserve_temporary_cpu(bytes){crate::rapier::WorkerCredit::new(c,None)}else{
                // Recovery has dropped its old renderer and drained SourceJob.
                // Reuse ONLY the same authenticated stopped-Scene shape loan;
                // all current geometry/actors and every other record stay paid.
                ensure!(self.traffic.as_ref().is_none_or(|c|c.scene_credit_boundary()),"Source material recovery awaits completed city phase");
                let base=self.cache.cpu_headroom().min(bytes);
                let mut permit=self.cache.reserve_temporary_cpu(base).with_context(||self.refusal("Source material recovery base credit",base))?;
                let physics=self.physics.as_mut().context("Source material recovery lacks stopped Scene credit")?;
                let shapes=physics.scene.status().shape_reservation_bytes;
                let unused=sop_physics::R2_SHAPE_BYTES.checked_sub(shapes).context("Source material recovery actual shape category")?;
                ensure!(bytes-base<=unused,"Source material recovery insufficient legal unused Scene shape credit: need {} B, unused {unused} B, retained shapes {shapes} B, Cache head {base} B, cold {bytes} B",bytes-base);
                ensure!(physics.lend_worker_credit(&mut permit,bytes-base)?,"Source material recovery awaits authenticated stopped Scene boundary");
                physics.worker_credit(permit)
            }
        };
        self.decode_materials(&assets,tunnels,cold).await
    }
    fn refusal(&self,what:&str,bytes:usize)->String{
        let c=self.cache.counts();
        let resident:usize=self.cache.residents().map(|r|r.cpu_bytes).sum();
        format!("{what}: {bytes} B refused (cache used {} of {}, residents {resident} B)",c.cpu_bytes,self.cache.cpu_limit())
    }
    async fn decode_materials(&mut self,assets:&crate::browser::FetchAssets,tunnels:&[Vec<u8>;2],mut cold:crate::rapier::WorkerCredit)->Result<()> {
        ensure!(self.cache.owns_temporary_cpu(&cold)&&cold.bytes()==material_decode_bytes()?,"Source exact same-cache material phase credit before IO/decode");
        sop_render::source_material_assets::Prepared::validate_tunnels(tunnels)?;
        // CPU decode ceiling for the authenticated 1024 x 5120 shop atlas.
        // native_display::validate_limits separately checks the actual device.
        let pixels=Arc::new(sop_render::source_material_assets::Prepared::fetch(assets,5120).await?);
        self.material_decodes=self.material_decodes.saturating_add(1);
        // fetch has returned only the completed pixels; all encoded inputs,
        // decoder scratch and earlier scan futures have dropped. Those pixels
        // are already owned by this SAME cold credit, so transfer it rather
        // than charging a second copy while the384MiB loan is still held.
        let retained=pixels.retained_bytes().checked_add(sop_render::source_material_assets::META_CPU_BYTES).context("Source material retained CPU invoice overflow")?;
        ensure!(self.cache.owns_temporary_cpu(&cold)&&retained<=cold.bytes(),"Source completed material CPU invoice {retained} exceeds its same-cache cold owner {}",cold.bytes());
        // Pixels cannot escape while any Scene category is borrowed. Failure
        // drops pixels before WorkerCredit restores its original Scene owner.
        ensure!(cold.restore(retained)?,"Source material retained pixels exceed unborrowed recovery credit");
        let mut cold=cold.into_inner();
        cold.shrink_to(retained)?;
        self.material=Some(MaterialHold{pixels,_permit:cold});Ok(())
    }
    pub fn materials(&self)->Option<Arc<sop_render::source_material_assets::Prepared>>{self.material.as_ref().map(|m|m.pixels.clone())}
    /// The renderer's material preparation has returned after
    /// `wait_source_preparation()` (every pixel write is in its own Queue
    /// staging and consumed) and the atmosphere matches its paid request:
    /// free the decoded pixels, then return their loan. Nothing else reads
    /// them until the next renderer, which decodes again.
    pub fn release_material_pixels(&mut self)->Result<()>{
        let hold=self.material.take().context("Source material pixels absent")?;
        let MaterialHold{pixels,_permit}=hold;
        match Arc::try_unwrap(pixels){
            Ok(pixels)=>{drop(pixels);drop(_permit);Ok(())}
            Err(pixels)=>{self.material=Some(MaterialHold{pixels,_permit});anyhow::bail!("Source material pixels still shared; loan kept")}
        }
    }
    /// Retire every optional (view) resident: required pages and the Scene's
    /// support stay. Used when a required owner is refused room.
    fn shed_optional(&mut self)->Result<Vec<Ticket>>{
        if self.physics.as_ref().is_some_and(|p|!p.credit_ready()){return Ok(Vec::new());}
        // Recovery only: the lost renderer's upload/Queue copies went with it.
        ensure!(self.upload.is_none()&&self.queue_hold.is_none(),"Source optional retirement during an upload");
        let mut demand:Vec<Demand>=self.cache.residents().filter(|r|r.required()||r.cpu_required()).map(|r|Demand{ cpu_required:r.cpu_required(),gpu_requested:r.gpu_requested(),tile:r.ticket.tile,priority:r.priority(),required:r.required()}).collect();
        if let Some(physics)=self.physics.as_mut(){
            demand.extend(physics.demands());
            let retiring=self.cache.residents().filter(|r|!physics.demands().any(|d|d.tile==r.ticket.tile)).map(|r|r.ticket).collect::<Vec<_>>();
            for ticket in retiring {physics.retire(ticket)?;}
        }
        let retired=self.cache.reconcile(demand)?;
        for t in &retired{
            if let Some((ticket,c))=&self.active&&*ticket==Key::Page(*t){c.stop();}
        }
        Ok(retired)
    }
    /// Roof coverage runs behind gameplay, but an unpublished optional page
    /// must not permanently consume the tiny tail needed by its genuine worker.
    /// Never evict accepted visible pages, an upload, or actual support/roof data.
    fn roof_worker_credit(&mut self) -> Result<Option<TemporaryCpu>> {
        let mut permit = self.cache.reserve_temporary_cpu(GROUND_JOB).or_else(||self.weather_grounds.as_mut().and_then(|w|w.release_for(&self.cache,GROUND_JOB)));
        while permit.is_none() {
            let victim = roofs::unpublished_victim(&self.cache, |tile| {
                self.roofs.wanted(tile)
                    || self.grounds.as_ref().is_some_and(|g| g.wanted(tile))
                    || self.physics.as_ref().is_some_and(|p| p.demands().any(|d| d.tile == tile))
                    || self.upload.as_ref().is_some_and(|u| u.ticket.tile == tile)
            });
            let Some(victim) = victim else { break; };
            // All remaining priorities, required flags and generations survive.
            let demand = self.cache.residents().filter(|r| r.ticket != victim)
                .map(|r| Demand { cpu_required:r.cpu_required(),gpu_requested:r.gpu_requested(),tile:r.ticket.tile,priority:r.priority(),required:r.required() })
                .collect::<Vec<_>>();
            if let Some(physics) = self.physics.as_mut() { physics.retire(victim)?; }
            let retired = self.cache.reconcile(demand)?;
            ensure!(retired.as_slice() == [victim], "roof worker exact unpublished retirement");
            if self.gpu_wait.is_some_and(|w| w.ticket == victim) { self.gpu_wait = None; }
            self.roofs.reclaimed_pages = self.roofs.reclaimed_pages.saturating_add(1);
            // Reconcile drops the real packet before this same-Cache loan. A
            // later ordinary plan may requeue it; no page/roof readiness is forged.
            permit = self.cache.reserve_temporary_cpu(GROUND_JOB);
        }
        Ok(permit)
    }
    pub fn precipitation_preparation_credit(&self)->Result<TemporaryCpu>{self.cache.reserve_temporary_cpu(sop_render::precipitation::PREPARATION_CPU_BYTES).context("Source rain snow preparation CPU credit")}
    pub fn actor_preparation_credit(&self)->Result<TemporaryCpu>{
        self.cache.reserve_temporary_cpu(sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES)
            .context("Source detailed GPU preparation CPU credit")
    }
    /// Renderer recovery retains the accepted input descriptor independently of Quality.
    pub fn shadow_resources(&self,quality:sop_render::shadow_quality::Quality)->sop_render::shadow_quality::Resources{
        sop_render::shadow_quality::Resources{quality,inputs:self.material_shadow.map_or(sop_render::shadow_quality::Inputs::Absent,|r|r.inputs)}
    }
    pub fn begin_material_gpu(&mut self,target_bytes:usize,shadow:sop_render::shadow_quality::Resources)->Result<TemporaryCpu>{
        self.begin_material_gpu_deferred(target_bytes,0,shadow)
    }
    /// Material preparation for the renderer's actual shadow request. The
    /// previous device's material loan was returned at `reset_render`. The
    /// deferred road bodies are not allocated before `admit_actor_gpu`.
    /// prepare_world acknowledged the initial copies; deferred uploads are
    /// paid separately when their actual constructors run.
    pub fn begin_material_gpu_deferred(&mut self,target_bytes:usize,deferred:usize,shadow:sop_render::shadow_quality::Resources)->Result<TemporaryCpu>{
        let current=self.actor_gpu.checked_sub(deferred).context("deferred road GPU exceeds actual actor recipe")?;
        let charge=material_bound(shadow)?.checked_add(usize::try_from(sop_render::source_material_assets::Prepared::upload_overlap_bound())?).and_then(|n|n.checked_add(target_bytes)).and_then(|n|n.checked_add(self.relief_gpu)).context("Source material GPU charge overflow")?;
        self.material_gpu=None;
        // prepare_world has acknowledged every initial actor write. Deferred
        // families do not exist yet; their real uploads get individual loans.
        let owed=current;
        let actor=self.actor_loan.as_mut().context("Source actor GPU loan absent")?;
        resize_gpu(&self.cache,actor,owed,"Source current actor")?;
        self.material_gpu=Some(reserve_gpu(&self.cache,charge,"Source whole current material/target cold")?);
        self.material_shadow=Some(shadow);
        self.cache.reserve_temporary_cpu(sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES).context("Source GPU preparation CPU credit")
    }
    /// Prepay a renderer-retained presentation family before the renderer
    /// creating it exists: its exact resident GPU bytes plus the most its
    /// recurring Queue staging can hold (the minimap: GPU_BYTES + QUEUE_BYTES;
    /// its R8 masks are render targets, never Queue copies). One same-cache
    /// loan, not part of the actor x2 recipe.
    pub fn charge_presentation_gpu(&mut self,resident:usize,queue:usize,what:&str)->Result<()>{
        let add=resident.checked_add(queue).with_context(||format!("{what} presentation GPU invoice overflow"))?;
        match self.presentation_gpu.as_mut(){
            Some(loan)=>{let total=loan.bytes().checked_add(add).context("presentation GPU overflow")?;resize_gpu(&self.cache,loan,total,what)?;}
            None=>self.presentation_gpu=Some(reserve_gpu(&self.cache,add,what)?),
        }
        Ok(())
    }
    /// Existing accepted AO kit owes only208B recurring Queue; noise creation
    /// temporarily needs4096B. Same cache, returned only after real acknowledgement.
    pub fn ambient_noise_credit(&self)->Result<TemporaryGpu>{reserve_gpu(&self.cache,usize::try_from(sop_render::source_post::AMBIENT_COLD_QUEUE_BYTES-sop_render::source_post::AMBIENT_QUEUE_BYTES)?,"Source AO noise cold Queue")}
    pub fn ambient_preparation_credit(&self)->Result<(TemporaryCpu,TemporaryGpu)>{
        let cpu=self.cache.reserve_temporary_cpu(sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES).context("Source AO shader/target CPU credit")?;
        let bytes=usize::try_from(sop_render::source_post::GLOW_GPU_BYTES+sop_render::source_post::AMBIENT_GPU_BYTES+sop_render::source_post::AMBIENT_COLD_QUEUE_BYTES)?;
        Ok((cpu,reserve_gpu(&self.cache,bytes,"Source AO current/candidate/noise Queue")?))
    }
    /// TargetCredit separately owns the complete target. This transfer funds
    /// only the actual new AO post kit; the static material owner is unchanged.
    pub fn prepare_ambient_publication<'a>(&'a mut self,post:&'a mut TemporaryGpu)->Result<sop_world::streaming::GpuTransfer<'a>>{
        let presentation=self.presentation_gpu.as_mut().context("Source AO presentation reservation")?;
        let extra=usize::try_from(sop_render::source_post::AMBIENT_GPU_BYTES+sop_render::source_post::AMBIENT_QUEUE_BYTES)?;
        let total=presentation.bytes().checked_add(extra).context("Source AO retained invoice")?;
        presentation.prepare_transfer(post,total)
    }
    /// A saved road/bus family's actual GPU, added to the actor recipe (x2)
    /// before the renderer creating it exists. `queue_free` of those bytes are
    /// resident only (never a browser Queue copy): their x2 half is not owed.
    pub fn add_actor_gpu(&mut self,bytes:usize,queue_free:usize,what:&str)->Result<()>{
        ensure!(queue_free<=bytes,"{what} queue-free GPU exceeds its family");
        let total=self.actor_gpu.checked_add(bytes).with_context(||format!("{what} actor GPU invoice overflow"))?;
        let free=self.actor_queue_free+queue_free;
        ensure!(total*2<GPU,"{what} actor cold GPU admission");
        let loan=self.actor_loan.as_mut().context("Source actor GPU loan absent")?;
        resize_gpu(&self.cache,loan,total*2-free,what)?;
        (self.actor_gpu,self.actor_queue_free)=(total,free);Ok(())
    }
    /// Called after this renderer's initial prepare_world acknowledgement and
    /// before material/deferred construction. This is a future recipe, not a
    /// credit exemption: admit_actor_gpu must fund it before any Police ctor.
    pub fn plan_police_gpu(&mut self,assets:&crate::police::Assets,renderer:&sop_render::Renderer)->Result<usize>{
        ensure!(assets.owns(&self.index),"Police deferred recipe same actual map");
        let bytes=assets.gpu_bytes(renderer,self.police_air_capacity,self.police_people_capacity)?;
        if self.police_gpu==0{
            let total=self.actor_gpu.checked_add(bytes).context("Police resident actor recipe overflow")?;
            ensure!(total<GPU,"Police complete resident actor recipe exceeds existing Cache");
            self.actor_gpu=total;self.police_gpu=bytes;
        }else{ensure!(self.police_gpu==bytes,"Police recovery actual resident recipe changed");}
        Ok(bytes)
    }
    /// The queue-free exemption holds only while no browser writer has filled
    /// a bus caption slot (the renderer counts every filled slot).
    fn check_queue_free(&self,renderer:&sop_render::Renderer)->Result<()>{
        if self.actor_queue_free>0&&let Some(s)=renderer.buses_status(){
            ensure!(s.resident_caption_sets==0||self.buses.caption_gpu.as_ref().is_some_and(|c|c.bytes()==buses::CAPTION_QUEUE),"bus caption written without its paid single-flight copy ({} slots)",s.resident_caption_sets);
        }
        Ok(())
    }
    /// Unacknowledged page Queue copies (0 once the device has consumed them).
    fn queue_held(&self)->usize{self.queue_hold.as_ref().map_or(0,|h|h.loan.bytes())}
    /// Release committed pages' Queue copies the device has acknowledged.
    fn settle_queue(&mut self){
        if self.queue_hold.as_ref().is_some_and(|h|h.done.load(Ordering::Acquire)){self.queue_hold=None;}
    }
    /// Everything but the pages' own resident bytes, all same-cache loans:
    /// actor resources + Queue allowance, presentation families, the current
    /// material charge (incl. relief atlas), a resize's new target and
    /// unacknowledged page Queue copies.
    fn standing_gpu(&self)->usize{self.cache.counts().external_gpu_bytes}
    /// Fund every resident before creating deferred road/people families.
    pub fn admit_actor_gpu(&mut self)->Result<()>{
        let owed=self.actor_gpu;
        let loan=self.actor_loan.as_mut().context("Source actor GPU loan absent")?;
        resize_gpu(&self.cache,loan,owed,"Source complete actor/current-material/page")
    }
    /// Called only after every preparation Queue has actually completed. The
    /// resident owner remains paid; only immutable upload overlap is retired.
    pub fn actors_ready(&mut self,renderer:&sop_render::Renderer)->Result<()>{
        self.check_queue_free(renderer)?;
        let queue=usize::try_from(renderer.actor_queue_bytes())?;
        ensure!(queue<=self.actor_gpu-self.actor_queue_free,"actor mutable bank exceeds its resident recipe");
        let owed=self.actor_gpu.checked_add(queue).context("actor recurring Queue invoice overflow")?;
        resize_gpu(&self.cache,self.actor_loan.as_mut().context("Source actor loan")?,owed,"Source resident actors and one publication")?;
        self.actor_queue=queue;
        Ok(())
    }
    /// Recovery calls this only after dropping the old renderer/device. It
    /// funds cold creation again before any replacement resource is allocated.
    pub fn begin_actor_recovery(&mut self)->Result<()>{
        if let Some(metro)=self.metro.as_mut(){metro.renderer_dropped();}
        if let Some(bank)=self.buses.bank.as_mut(){bank.picture=None;}
        let cold=self.actor_gpu.checked_sub(self.police_gpu).and_then(|n|n.checked_mul(2)).and_then(|n|n.checked_sub(self.actor_queue_free)).context("actor recovery invoice")?;
        resize_gpu(&self.cache,self.actor_loan.as_mut().context("Source actor loan")?,cold,"Source actor recovery cold overlap")?;
        self.actor_queue=0;
        Ok(())
    }
    pub fn actor_frame_ready(&self)->bool{
        // A capturing job can own ALL currently free CPU credit plus genuine
        // unused Scene shape room. Hold before the frame receipt allocates,
        // not only later when advance() tries to mutate the locked Scene.
        // The independent owned Source job continues to finish/repay it.
        self.physics.as_ref().is_none_or(|p|p.credit_ready())
            &&!self.active.as_ref().is_some_and(|(key,_)|matches!(key,Key::PoliceAir(_)|Key::PolicePeople(_)|Key::Metro(_)|Key::Bus(_)))
            &&self.actor_frame.as_ref().is_none_or(|f|f.done.load(Ordering::Acquire))
    }
    pub fn begin_actor_frame(&mut self)->Result<()>{
        ensure!(self.actor_frame_ready(),"actual Source credit/actor Queue publication is pending");
        self.actor_frame=Some(actor::Flight::new(&self.cache,&self.actor_frame_cpu)?);Ok(())
    }
    pub fn submit_actor_frame(&self,queue:&wgpu::Queue){if let Some(f)=&self.actor_frame{actor::Flight::submit(f,queue);}}
    /// This frame's flight was begun after the previous one's real completion
    /// callback and is not yet acknowledged: the one-submission Queue window
    /// that recurring small presentation writes (Satnav ribbon progress,
    /// indicator uniform) are funded against.
    pub fn actor_frame_open(&self)->bool{self.actor_frame.as_ref().is_some_and(|f|!f.done.load(Ordering::Acquire))}
    /// Includes an old-device callback while its last real owner still lives.
    pub fn actor_frame_cpu_bytes(&self)->usize{self.actor_frame_cpu.load(Ordering::Acquire)}
    /// Static material preparation finished. TargetCredit separately retains
    /// target resources and their current/candidate/acknowledgement ownership.
    /// Called only after candidate ACK and before exclusive renderer publication.
    /// Both old material and candidate loans remain paid through that boundary.
    pub fn shadow_publication<'a>(&'a mut self,candidate:&'a mut TemporaryGpu,previous:sop_render::shadow_quality::Resources,wanted:sop_render::shadow_quality::Resources)->Result<sop_world::streaming::GpuTransfer<'a>>{
        ensure!(self.material_shadow==Some(previous),"Source shadow material descriptor changed during preparation");
        let old=material_bound(previous)?.checked_add(self.relief_gpu).context("Source old shadow material invoice")?;
        let next=material_bound(wanted)?.checked_add(self.relief_gpu).context("Source next shadow material invoice")?;
        let loan=self.material_gpu.as_mut().context("Source current material owner absent")?;
        ensure!(loan.bytes()==old,"Source current shadow/material loan has an unrecognized owner/phase");
        loan.prepare_transfer(candidate,next)
    }
    pub fn shadow_published(&mut self,q:sop_render::shadow_quality::Resources){self.material_shadow=Some(q);}
    pub fn material_ready(&mut self,target_bytes:usize)->Result<()>{
        let shadow=self.material_shadow.context("Source material shadow request absent")?;
        let retained=material_bound(shadow)?.checked_add(target_bytes).and_then(|n|n.checked_add(self.relief_gpu)).context("Source material GPU charge overflow")?;
        let loan=self.material_gpu.as_mut().context("Source material GPU loan absent")?;
        resize_gpu(&self.cache,loan,retained,"Source retained material")?;
        Ok(())
    }
    /// The prepared atmosphere is exactly what the material loan assumed for
    /// the requested shadow maps (sizes read from the actual renderer).
    pub fn check_atmosphere(&self,renderer:&sop_render::Renderer)->Result<()>{
        let shadow=self.material_shadow.context("Source material shadow request absent")?;
        let [sun,lamp]=renderer.shadow_map_sizes().context("Source atmosphere not prepared")?;
        ensure!(renderer.shadow_resources()==shadow&&(sun,lamp)==(shadow.sun_size(),shadow.lamp_size()),"Source atmosphere descriptor/maps differ from paid resources");
        ensure!(renderer.shadow_close_texture_bytes()==Some(shadow.close_texture_bytes()),"Source posed lamp texture differs from the paid request");
        Ok(())
    }
    pub async fn enable_traffic(&mut self,mvp:&sop_app::mvp::Mvp,game:&Game,assets:&crate::traffic::assets::Assets)->Result<()>{
        ensure!(self.traffic.is_none()&&self.grounds.is_none(),"traffic city already prepared");
        let physics=self.physics.as_mut().context("traffic requires the actual Physical Scene")?;
        let epoch=physics.epoch;
        let mut city=crate::traffic::City::new(&self.cache,&self.index,&self.coverage,epoch,assets.start_population())?;
        city.at=if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]};
        city.view=Some(Box::new(assets.view(mvp,&self.cache)?));
        let source=crate::browser::FetchAssets(self.base.clone());
        let signal_bound=sop_world::signals::Source::preparation_bound(&assets.signals)?;
        let signal_bytes=signal_bound.checked_add(std::mem::size_of::<sop_world::signals::Source>()+2*std::mem::size_of::<usize>()).context("actual signal decode/wrapper cold quote")?;
        let signal_cold=self.cache.reserve_temporary_cpu(signal_bytes).context("actual selected-map signal decode cold prepayment")?;
        let signals=Arc::new(sop_world::signals::Source::decode(self.index.clone(),&assets.signals,&city.graph)?);
        ensure!(signals.preparation_bytes()<=signal_bound,"actual signal decode within prepaid bound");
        city.runtime.traffic.install_signals(signals,&self.index)?;drop(signal_cold);
        city.pictures=Some(crate::traffic::picture::Pictures::prepare(&self.cache,&self.index,&source).await?);
        physics.owner=Some(Box::new(crate::van::Owner::traffic_startup(&self.cache,mvp,epoch,&city.graph,&city.ids)?));
        let grounds=grounds::State::new(&self.cache,&self.index,epoch,self.order.as_ref())?;
        self.traffic=Some(city);self.grounds=Some(grounds);Ok(())
    }
    #[allow(clippy::too_many_arguments,reason="Actual retained city, camera policy and one session constructor cursor")]
    pub fn traffic_boot(&mut self,mvp:&sop_app::mvp::Mvp,game:&mut Game,assets:&crate::traffic::assets::Assets,roads:&crate::van::Assets,renderer:&sop_render::Renderer,camera:sop_core::Camera,radius:f64,clock:f64,wardrobe:sop_core::crowd::Wardrobe,random:&mut sop_core::random::SessionRandom)->Result<bool>{
        if self.physics.as_ref().is_some_and(|p|!p.credit_ready()){return Ok(false);}
        let ground=SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&self.cache,index:&self.index,coverage:&self.coverage},roofs:&self.roofs,sources:&self.sources,grounds:self.grounds.as_ref()};
        let city=self.traffic.as_mut().context("actual city owner")?;
        let Some(field)=self.density.as_ref()else{city.wait=Some("actual_source_footfall");return Ok(false);};
        let physics=self.physics.as_mut().context("actual initial stock Scene")?;
        let owner=physics.owner.as_mut().context("actual initial stock body owner")?;
        if !city.boot(game,owner,Some(&physics.scene),&ground,mvp,assets,roads,camera,radius,clock,wardrobe,random,field.map(&self.index)?,renderer)?{return Ok(false);}
        if city.roads.missing_police_domain()?.is_some(){city.wait=Some("actual_source_police_navigation_cohort");return Ok(false);}
        city.wanted.admit(&self.cache,&self.index,&city.roads,&city.runtime.traffic,&owner.motion,&assets.police,renderer,field,&physics.scene,city.epoch,city.police_air_seed)?;
        city.wait=None;Ok(true)
    }
    #[allow(clippy::too_many_arguments,reason="Actual same-Scene accepted step and sealed Source continuation")]
    pub fn traffic_step(&mut self,mvp:&sop_app::mvp::Mvp,game:&mut Game,assets:&crate::traffic::assets::Assets,roads:&crate::van::Assets,controls:sop_core::driving::Controls,road:sop_core::vehicle::RoadConditions,scope:crate::traffic::Scope,random:&mut sop_core::random::SessionRandom,progress:&mut sop_app::progress::Progress,renderer:&sop_render::Renderer,audio:&mut crate::audio::Audio)->Result<bool>{
        if self.physics.as_ref().is_some_and(|p|!p.credit_ready()){return Ok(false);}
        let ground=SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&self.cache,index:&self.index,coverage:&self.coverage},roofs:&self.roofs,sources:&self.sources,grounds:self.grounds.as_ref()};
        let field=self.density.as_ref().context("actual Source Footfall before city step")?.map(&self.index)?;
        self.traffic.as_mut().context("actual city owner")?.tick(self.physics.as_mut().context("actual city Scene")?,mvp,assets,roads,game,&ground,controls,road,scope,random,progress,renderer,field,audio,&mut self.recovery)
    }
    pub fn weather_interest(&mut self,active:bool){self.weather_requested=self.materials_requested&&active;}
    pub fn weather_reset(&mut self)->Result<()>{self.cancel();self.roofs.reset()?;self.weather.reset();Ok(())}
    pub fn ground(&self) -> sop_world::cache_ground::CacheGround<'_> {
        sop_world::cache_ground::CacheGround {
            cache: &self.cache,
            index: &self.index,
            coverage: &self.coverage,
        }
    }
    pub fn plan(
        &mut self,
        game: &Game,
        eye: Option<[f64; 2]>,
        overhead:Option<render_demand::View>,
        renderer: &mut sop_render::Renderer,
    ) -> Result<()> {
        // Keep the accepted topology/support set intact while the missing
        // required page owns unused shape allowance. Camera pictures may read
        // it, but no retirement/reconciliation can mutate the held Scene.
        if self.physics.as_ref().is_some_and(|p|!p.credit_ready()){return Ok(());}
        let overhead=overhead.and_then(|v|self.physics.as_ref().and_then(|p|v.for_frame(p.epoch,renderer.source_secondary_page_interest())));
        let p=eye.unwrap_or(if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]});
        self.roofs.plan(&self.index,&self.coverage,p,self.weather_requested)?;
        if let Some(weather)=self.weather_grounds.as_mut(){weather.plan(&self.cache,&self.index,&self.coverage,self.physics.as_ref().map(|p|p.epoch),if self.arrival.is_none(){self.volume_interest}else{None})?;}
        if let Some((Key::WeatherGround(key),cancel))=&self.active&&self.weather_grounds.as_ref().is_none_or(|w|!w.current(*key)){cancel.stop();}
        if let Some(city)=self.traffic.as_mut(){
            if !city.held{city.at=if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]};}
            if let Some(owner)=self.physics.as_ref().and_then(|p|p.owner.as_ref()){
                let metro=self.metro.as_ref().map(|m|m.regions()).transpose()?;
                self.grounds.as_mut().context("actual traffic ground owner")?.plan(&self.cache,&self.index,&self.coverage,city.regions(&owner.motion).chain(metro.into_iter().flatten()))?;
            }
        }
        if self.traffic.is_none(){
            // Genuine foreground hospital support uses the same donor builder;
            // old parked bodies and the actual walker stay in the full union.
            if self.grounds.is_none()&&self.recovery.pending.is_some(){
                let epoch=self.physics.as_ref().map_or(1,|p|p.epoch);
                self.grounds=Some(grounds::State::new(&self.cache,&self.index,epoch,self.order.as_ref())?);
            }
            if let Some(grounds)=self.grounds.as_mut(){
                let mut regions=[None;4];let mut n=0;
                let mut add=|p:[f64;2],r:f64|->Result<()>{ensure!(n<regions.len(),"actual foreground support owner count");regions[n]=Some([[p[0]-r,p[1]-r],[p[0]+r,p[1]+r]]);n+=1;Ok(())};
                if !game.driving{add([game.walker.x,game.walker.y],8.)?;}
                if let Some(owner)=self.physics.as_ref().and_then(|p|p.owner.as_ref()){
                    let mut error=None;owner.positions(game,&mut|p,_|{if error.is_none(){error=add(p,8.).err();}})?;if let Some(error)=error{return Err(error);}
                }else{add([game.car.x,game.car.y],8.)?;}
                if let Some(hospital)=self.recovery.pending{add(hospital.local,158.)?;}
                grounds.plan(&self.cache,&self.index,&self.coverage,regions.into_iter().flatten().map(Ok))?;
            }
        }
        if let Some(a)=self.arrival.as_mut(){
            let owner=a.owner.as_ref().or_else(||a.physics.as_ref().and_then(|p|p.owner.as_ref())).context("candidate actual body owner")?;
            a.grounds.plan(&self.cache,&self.index,&self.coverage,a.city.regions(&owner.motion))?;
        }
        if let Some((Key::Roof(key),cancel))=&self.active&& !self.roofs.current(*key){cancel.stop();}
        let mut demand = Vec::with_capacity(32);
        for (i,(x, y, vx, vy)) in [
            (game.walker.x, game.walker.y, 0., 0.),
            (game.car.x, game.car.y, game.car.vx, game.car.vy),
        ].into_iter().enumerate() {
            if i==0&&game.driving&&self.physics.as_ref().is_some_and(|p|p.owner.is_some()){continue;}
            if i==1&&self.physics.as_ref().and_then(|p|p.owner.as_ref()).is_some_and(|o|!o.player.current_present()){continue;}
            // Genuine current and swept support neighbourhood, including the
            // parked car after exiting. No source body or fake clear tile.
            for p in [[x, y], [x + vx, y + vy]] {
                for dx in [-8., 0., 8.] {
                    for dy in [-8., 0., 8.] {
                        if let Some(tile) = self.coverage.at([p[0] + dx, p[1] + dy]) {
                            let foreground=i==0||game.driving;
                            demand.push(Demand { cpu_required: overhead.is_some(), gpu_requested: overhead.is_none()||foreground,
                                tile,
                                priority: 0,
                                required: overhead.is_none()||foreground,
                            });
                        }
                    }
                }
            }
        }
        for p in [self.restore_target, self.restore_parked]
            .into_iter()
            .flatten()
        {
            for dx in [-8., 0., 8.] {
                for dy in [-8., 0., 8.] {
                    if let Some(tile) = self.coverage.at([p[0] + dx, p[1] + dy]) {
                        demand.push(Demand { cpu_required: false, gpu_requested: true,
                            tile,
                            priority: 0,
                            required: true,
                        });
                    }
                }
            }
        }
        let p = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        // View interest is optional and cannot displace genuine support.
        for mut d in self.coverage.demand(p, eye.unwrap_or(p), p, 1)? {
            d.required = false;
            d.priority += 100;
            demand.push(d);
        }
        if let Some(physics)=self.physics.as_mut(){
            physics.plan(&self.coverage,game)?;
            if let Some(city)=self.traffic.as_ref(){physics.plan_police_sources(&self.coverage,city.police_scene_regions())?;}
            demand.extend(physics.demands().map(|d|overhead.map_or(d,|v|v.physical(d))));
            // Physics retains only actual body/swept/support Source, independent of
            // optional camera pages that Cache may truncate. Withdraw Scene
            // World Arcs before reconcile can release their resident charge.
            let retiring=self.cache.residents().filter(|r|!physics.demands().any(|d|d.tile==r.ticket.tile)).map(|r|r.ticket).collect::<Vec<_>>();
            for ticket in retiring {physics.retire(ticket)?;}
        }
        if let Some(view)=overhead{view.require_visible(&self.cache,&self.index,&mut demand)?;}
        // A required job refused CPU (`cold_wait`) or a required page refused
        // GPU: optional view pages yield their room until it is admitted.
        if self.cold_wait||self.gpu_wait.is_some_and(|w|w.required){demand.retain(|d|d.required||d.cpu_required);}
        let retired = self.cache.reconcile(demand)?;
        // Priority follows the current authenticated demand; the same reserved
        // buffers/copy window remain paid until their existing real ACK.
        if let Some(u)=self.upload.as_mut()&&let Some(r)=self.cache.resident(u.ticket.tile).filter(|r|r.ticket==u.ticket){u.required=r.required();}
        if let Some(w)=self.gpu_wait.as_mut()&&let Some(r)=self.cache.resident(w.ticket.tile).filter(|r|r.ticket==w.ticket){w.required=r.required();}
        for t in retired {
            renderer.retire_tile(t);
            if self.upload.as_ref().is_some_and(|u| u.ticket == t) {
                // Its reservation left with the entry; copies still in flight
                // are re-held at once until the device acknowledges them.
                let u = self.upload.take().context("Source retired upload")?;
                self.hold_copies(u.unacked, renderer)?;
            }
            if self.gpu_wait.is_some_and(|w| w.ticket == t) {
                self.gpu_wait = None;
            }
            if let Some((ticket, c)) = &self.active
                && *ticket == Key::Page(t)
            {
                c.stop();
            }
        }
        // Reconcile may retain the CPU/Scene owner while withdrawing ONLY its
        // optional render role. A partial upload must not later publish Coarse
        // against that CPU-only demand. This is the current renderer: recovery
        // clears upload/page reservations before publishing another renderer.
        loop{
            let ticket=self.cache.residents().find(|r|!r.gpu_requested()&&r.gpu_bytes!=0).map(|r|r.ticket);
            let Some(ticket)=ticket else{break;};
            if let Some(u)=self.upload.as_ref().filter(|u|u.ticket==ticket){
                let page=self.cache.resident(ticket.tile).context("Source retained upload ticket")?;
                ensure!(page.ticket==ticket&&page.readiness==Readiness::Collision
                    &&u.unacked<=u.window&&u.resident.checked_add(u.window)==Some(page.gpu_bytes),
                    "Source withdrawn upload exact reservation/window");
            }
            renderer.retire_tile(ticket);
            let credit=self.cache.retire_render(ticket)?;
            if self.upload.as_ref().is_some_and(|u|u.ticket==ticket){self.upload=None;}
            if self.gpu_wait.is_some_and(|w|w.ticket==ticket){self.gpu_wait=None;}
            // Transfer the WHOLE existing reservation, including all pending
            // copies, without refund. Same already-paid QueueHold/header owner;
            // only the real callback releases these bytes for another page.
            self.hold_queue_credit(credit,renderer)?;
        }
        Ok(())
    }
    /// `hold_optional`: leave optional (view prefetch) tiles queued for this
    /// call so a waiting optional owner (the minimap's deferred rebuild) gets
    /// the next frame; required tiles are never held.
    fn job_epoch(&self,key:Key)->Option<u64>{
        match key{
            Key::Bus(k) if self.arrival.as_ref().is_some_and(|a|a.epoch()==k.epoch)=>Some(k.epoch),
            Key::TrafficGround(k)|Key::TrafficMetadata(k) if self.arrival.as_ref().is_some_and(|a|a.epoch()==k.epoch)=>Some(k.epoch),
            _=>self.physics.as_ref().map(|p|p.epoch),
        }
    }
    pub fn ground_reclaim_pending(&self)->bool{
        self.active.is_none()&&self.credit_pending.is_none()&&self.cache.cpu_headroom()<TRAFFIC_GROUND_JOB
            &&self.grounds.as_ref().is_some_and(|g|g.wait==Some("same_cache_traffic_ground_cold_credit")||self.cold_wait&&self.cache.residents().any(|r|r.readiness==Readiness::Queued&&(r.required()||r.cpu_required())))
    }
    pub fn job(&mut self, hold_optional: bool, renderer:Option<&sop_render::Renderer>) -> Result<Option<SourceJob>> {
        if let Some(result)=self.credit_pending.take(){
            // Borrowing Page/SupportWorld completion has no renderer mutation;
            // all Scene credit returns before either publication path.
            self.finish(result,None)?;
            if self.credit_pending.is_some(){self.cold_wait=true;return Ok(None);}
        }
        if let Some((ticket,c))=&self.active {
            // The single slot holds an optional (view) build while a required
            // tile is queued: cancel it once; its result is acknowledged and
            // requeued by `finish`, and the required tile is admitted first.
            let optional=match ticket{Key::Page(t)=>self.cache.resident(t.tile).is_some_and(|r|r.ticket==*t&&!r.required()&&!r.cpu_required()),Key::PoliceAir(_)|Key::PolicePeople(_)|Key::Bus(_)=>false,Key::Metro(k)=>matches!(k.purpose,crate::metro::Purpose::Assets|crate::metro::Purpose::Network|crate::metro::Purpose::Print),Key::TramCatalogue(_)|Key::Roof(_)|Key::WeatherGround(_)=>true,Key::TrafficGround(_)|Key::TrafficMetadata(_)|Key::Footfall(_)=>true};
            let required_queued=self.cache.residents().any(|r|(r.required()||r.cpu_required())&&r.readiness==Readiness::Queued);
            if optional&&required_queued&&!c.flag.load(Ordering::Acquire)&&!matches!(ticket,Key::Page(t) if self.preempting==Some(*t)){
                c.stop();
                self.preempting=match ticket{Key::Page(t)=>Some(*t),Key::PoliceAir(_)|Key::PolicePeople(_)|Key::Metro(_)|Key::Bus(_)|Key::TramCatalogue(_)|Key::Roof(_)|Key::WeatherGround(_)|Key::TrafficGround(_)|Key::TrafficMetadata(_)|Key::Footfall(_)=>None};
                self.job_preemptions+=1;
            }
            return Ok(None);
        }
        self.preempting=None;
        if self.cache.residents().any(|r|(r.required()||r.cpu_required())&&r.readiness==Readiness::Queued)&&self.cache.cpu_headroom()<JOB&&let Some(weather)=self.weather_grounds.as_mut(){drop(weather.release_for(&self.cache,JOB));}
        let window=web_sys::window().context("Source browser window")?;
        let constructor=js_sys::Reflect::get(&window,&JsValue::from_str("AbortController")).map_err(|e|anyhow::anyhow!("Source AbortController: {e:?}"))?;
        let controller=js_sys::Reflect::construct(&constructor.unchecked_into::<js_sys::Function>(),&js_sys::Array::new()).map_err(|e|anyhow::anyhow!("Source AbortController: {e:?}"))?;
        let signal=js_sys::Reflect::get(&controller,&JsValue::from_str("signal")).map_err(|e|anyhow::anyhow!("Source abort signal: {e:?}"))?;
        let mut selected=None;
        self.cold_wait=false;
        if let Some(physics)=self.physics.as_ref(){
            // A camera page may already contain the genuine IR. Cook it in the
            // SAME exclusive job slot before requesting unrelated optional IO.
            if let Some(r)=self.cache.residents().find(|r|r.payload.as_ref().is_some_and(|p|physics.needs(r.ticket,p))){
                let tile=r.payload.as_ref().context("Source cook page")?;
                let source=tile.physics.as_ref().map_err(|e|anyhow::anyhow!("Source physics IR: {e}"))?.as_ref().context("requested Source IR absent")?;
                let bytes=crate::rapier::cold_bytes(source,tile.cpu_budget_bytes)?;
                if let Some(permit)=self.cache.reserve_temporary_cpu(bytes).or_else(||self.weather_grounds.as_mut().and_then(|w|w.release_for(&self.cache,bytes))){
                    selected=Some((Key::Page(r.ticket),permit,Work::Cook{source:source.clone(),world_bytes:tile.cpu_budget_bytes}));
                }else{self.cold_wait=true;return Ok(None);}
            }
        }
        if selected.is_none(){
            let mut permit=None;
            let mut refused_required=false;
            let mut admitted_recipe=RECIPE;
            // The loan is the exact recipe the worker builds with (Work::Build
            // carries it); the job re-checks the pairing before any phase.
            let traffic_requested=self.traffic.is_some();
            let credit_boundary=self.traffic.as_ref().is_none_or(|c|c.scene_credit_boundary());
            let city=self.traffic.as_ref();let index=&self.index;
            let physics=&mut self.physics;let mut credit_error=None;
            let grounds=&mut self.grounds;let sources=&self.sources;let coverage=&self.coverage;
            let tickets=self.cache.requests_admitted(0,|cache,ticket|{
                if credit_error.is_some(){return false;}
                let required=cache.resident(ticket.tile).is_some_and(|r|r.required()||r.cpu_required());
                if (hold_optional||self.weather_requested||traffic_requested)&&!required{return false;}
                permit=if required { cache.reserve_temporary_cpu(JOB) } else { cache.reserve_background_cpu(JOB, FRAME) };
                if permit.is_none()&&required&&let Some(physics)=physics.as_mut(){
                    let birth=if !credit_boundary{match city.map(|c|c.sealed_birth_worker_scope(cache,index,physics,ticket)).transpose(){
                        Ok(scope)=>scope.flatten(),Err(error)=>{credit_error=Some(error);return false;}
                    }}else{None};
                    if credit_boundary||birth.is_some(){
                        // A valid sealed birth may fund less than the maximum
                        // job while still covering an existing exact recipe.
                        // The same scope authorizes the transfer, never the quote.
                        // A completed resident Source provider may supersede
                        // a separate Ground donor. Reuse the same all-or-nothing
                        // ownership commit before asking for the finite floor.
                        let old_quote=match physics.shape_worker_recipe(cache.cpu_headroom()){Ok(q)=>q,Err(e)=>{credit_error=Some(e);return false;}};
                        if old_quote.is_none(){
                            let Some(unused)=sop_physics::R2_SHAPE_BYTES.checked_sub(physics.scene.status().shape_reservation_bytes)else{credit_error=Some(anyhow::anyhow!("Source actual shape invoice"));return false;};
                            let base=sop_world::tile_job::physics_budget::GENERATED_MIN_BYTES.saturating_sub(unused);
                            if let Some(grounds)=grounds.as_mut(){drop(grounds.release_resident_duplicates_for_page(cache,index,sources,coverage,ticket,physics.epoch,base));}
                        }
                        let quote=match physics.shape_worker_recipe(cache.cpu_headroom()){
                            Ok(quote)=>quote,Err(error)=>{credit_error=Some(error);return false;}
                        };
                        if let Some((recipe,deficit))=quote
                            &&let Some(mut candidate)=cache.reserve_temporary_cpu(recipe.bytes()-deficit){
                            let borrowed=if let Some(scope)=birth.as_ref(){physics.lend_birth_worker_credit(&mut candidate,deficit,ticket,scope)}else{physics.lend_worker_credit(&mut candidate,deficit)};
                            match borrowed{
                                Ok(true)=>{admitted_recipe=recipe;permit=Some(candidate);},Ok(false)=>{},Err(error)=>credit_error=Some(error),
                            }
                        }
                    }
                }
                if permit.is_none()&&required{
                    // A held contact tail cannot lend its Scene reservation.
                    // Keep the existing frame callback header fundable while
                    // this exact smaller loan owns every page-worker phase.
                    if let Some(bytes)=cache.cpu_headroom().checked_sub(actor::Flight::CPU_BYTES)
                        && let Ok(recipe)=WorkerBudget::generated_within(bytes.min(JOB))
                        && let Some(credit)=cache.reserve_temporary_cpu(recipe.bytes()){
                        admitted_recipe=recipe;permit=Some(credit);
                    }
                }
                refused_required|=permit.is_none()&&required;
                permit.is_some()
            });
            if let Some(error)=credit_error{return Err(error);}
            if let Some(ticket)=tickets.first().copied(){
                let install=self.physics.as_ref().is_some_and(|p|p.demands().any(|d|d.tile==ticket.tile));
                selected=Some((Key::Page(ticket),permit.context("Source admitted loan")?,Work::Build{physics:self.physics.is_some(),install,recipe:admitted_recipe}));
            }else if refused_required{self.cold_wait=true;return Ok(None);}
        }
        if selected.is_none()&&self.traffic.is_some()&&self.density.is_none()&&self.density_error.is_none(){
            let epoch=self.physics.as_ref().context("Source Footfall actual scene")?.epoch;
            if let Some(permit)=self.cache.reserve_temporary_cpu(footfall::COLD_BYTES).or_else(||self.weather_grounds.as_mut().and_then(|w|w.release_for(&self.cache,footfall::COLD_BYTES))){selected=Some((Key::Footfall(footfall::Key{epoch}),permit,Work::Footfall));}
            else{self.cold_wait=true;return Ok(None);}
        }
        if selected.is_none()&&let Some(city)=self.arrival.as_mut().map(|a|&mut a.city).or(self.traffic.as_mut())&&let Some(key)=city.next_metadata(&self.coverage)?{
                if let Some(permit)=self.cache.reserve_temporary_cpu(crate::traffic::roads::COLD_BYTES).or_else(||self.weather_grounds.as_mut().and_then(|w|w.release_for(&self.cache,crate::traffic::roads::COLD_BYTES))){selected=Some((Key::TrafficMetadata(key),permit,Work::TrafficMetadata));}
                else{city.wait=Some("same_cache_traffic_metadata_credit");return Ok(None);}
        }
        let current_ground_owner=self.arrival.is_none();
        let ground_credit_ready=self.actor_frame_ready();
        if selected.is_none()&&let Some(grounds)=self.arrival.as_mut().map(|a|&mut a.grounds).or(self.grounds.as_mut())&&let Some(key)=grounds.next(&self.index,&self.sources,&self.cache)?{
                let mut permit=self.cache.reserve_temporary_cpu(TRAFFIC_GROUND_JOB).or_else(||self.weather_grounds.as_mut().and_then(|w|w.release_for(&self.cache,TRAFFIC_GROUND_JOB))).or_else(||grounds.release_resident_duplicates(&self.cache,&self.index,&self.sources,&self.coverage,key,TRAFFIC_GROUND_JOB));
                if permit.is_none()&&current_ground_owner&&ground_credit_ready&&grounds.worker_current(&self.cache,&self.index,key)
                    &&let Some(physics)=self.physics.as_mut()
                    &&key.epoch==physics.epoch{
                    // Same pre-solve boundary used by Page jobs. A held Police
                    // sight query may need immutable Ground with no unfinished
                    // Scene contacts; it is not a solved Population cursor.
                    let stopped=self.traffic.as_ref().is_some_and(|city|city.epoch==physics.epoch&&city.scene_credit_boundary());
                    let population=if stopped{None}else{self.traffic.as_ref().map(|city|city.population_ground_scope(&self.index,physics,key)).transpose()?.flatten()};
                    if stopped||population.is_some(){
                        let base=self.cache.cpu_headroom().min(TRAFFIC_GROUND_JOB);
                        let gap=TRAFFIC_GROUND_JOB-base;
                        if let Some(mut loan)=self.cache.reserve_temporary_cpu(base){
                            let admitted=if stopped{physics.lend_worker_credit(&mut loan,gap)?}else{physics.lend_population_ground_credit(&mut loan,gap,key,population.as_ref().expect("authenticated Population"))?};
                            if admitted{permit=Some(loan);}
                        }
                    }
                }
                if let Some(permit)=permit{selected=Some((Key::TrafficGround(key),permit,Work::TrafficGround));}
                // This is the chosen actor/cursor's required support, not view
                // prefetch. Use the same safe plan/renderer retirement as a
                // refused required page or cook; otherwise optional camera
                // pages can permanently consume this worker's small shortfall.
                else{grounds.wait=Some("same_cache_traffic_ground_cold_credit");self.cold_wait=true;return Ok(None);}
        }
        if selected.is_none()&&let Some(renderer)=renderer&&let Some((key,permit,work))=self.police_people_job(renderer)?{
            selected=Some((Key::PolicePeople(key),permit,Work::PolicePeople(Box::new(work))));
        }
        if selected.is_none()&&self.cold_wait{return Ok(None);}
        if selected.is_none()&&let Some(renderer)=renderer&&let Some((key,permit,work))=self.police_air_job(renderer)?{
            selected=Some((Key::PoliceAir(key),permit,Work::PoliceAir(Box::new(work))));
        }
        if selected.is_none()&&let Some(renderer)=renderer&&let Some((key,permit,work))=self.bus_job(renderer)?{
            selected=Some((Key::Bus(key),permit,Work::Bus(Box::new(work))));
        }
        if selected.is_none()&&let Some(renderer)=renderer&&let Some((key,permit,work))=self.metro_job(renderer)?{
            selected=Some((Key::Metro(key),permit,Work::Metro(Box::new(work))));
        }
        if selected.is_none()&&let Some((key,permit,work))=self.tram_catalogue_job()?{
            selected=Some((Key::TramCatalogue(key),permit,Work::TramCatalogue(Box::new(work))));
        }
        if selected.is_none()&&self.weather_requested&&!hold_optional
            &&let Some(key)=self.roofs.next(&self.index,&self.sources,&self.cache)?{
                if let Some(permit)=self.roof_worker_credit()?{selected=Some((Key::Roof(key),permit,Work::Roof));}
                else{self.roofs.wait=Some("same_cache_roof_cold_credit");return Ok(None);}
        }
        if selected.is_none()&&!hold_optional{
            let mut permit=None;let tickets=self.cache.requests_admitted(0,|cache,_|{permit=cache.reserve_background_cpu(JOB, FRAME);permit.is_some()});
            if let Some(ticket)=tickets.first().copied(){let install=self.physics.as_ref().is_some_and(|p|p.demands().any(|d|d.tile==ticket.tile));selected=Some((Key::Page(ticket),permit.context("optional Source loan")?,Work::Build{physics:self.physics.is_some(),install,recipe:RECIPE}));}
        }
        if selected.is_none()&&!hold_optional&&self.arrival.is_none()
            &&let Some(weather)=self.weather_grounds.as_mut()
            &&let Some(key)=weather.next(&self.index,&self.sources,&self.cache,self.grounds.as_ref())?{
                if let Some(permit)=self.cache.reserve_background_cpu(GROUND_JOB, FRAME){selected=Some((Key::WeatherGround(key),permit,Work::WeatherGround));}
                else{weather.wait=Some("same_cache_weather_ground_cold_credit");return Ok(None);}
        }
        let Some((ticket,permit,work))=selected else{return Ok(None);};
        let flag=Arc::new(AtomicBool::new(false));
        self.active=Some((ticket,Cancel{flag:flag.clone(),controller}));
        self.active_loan=permit.bytes();
        Ok(Some(SourceJob{ticket,index:self.index.clone(),sources:self.sources.clone(),scene:Arc::downgrade(&self.scene),flag,
            data:Data{base:crate::browser::FetchAssets(self.base.clone()),signal:Some(signal)},
            landmark_assets:crate::browser::FetchAssets(self.landmark_assets.clone()),
            materials:self.materials_requested,epoch:self.job_epoch(ticket),work,scope:self._retained.clone(),permit:match self.physics.as_ref(){Some(physics)=>physics.worker_credit(permit),None=>crate::rapier::WorkerCredit::new(permit,None)}}))
    }
    pub fn finish(&mut self,mut r:SourceResult,renderer:Option<&mut sop_render::Renderer>)->Result<()> {
        ensure!(r.scene.ptr_eq(&Arc::downgrade(&self.scene)),"foreign Source scene result");
        ensure!(self.active.as_ref().is_some_and(|(t,_)|*t==r.ticket),"foreign Source worker ticket");
        if r.permit.borrowed()!=0 {
            ensure!((matches!(r.ticket,Key::Page(_))&&r.build)||(matches!(r.ticket,Key::TrafficGround(_))&&!r.build),"borrowed Scene credit has one capturing Page or immutable SupportWorld owner");
            let cancelled=self.active.as_ref().is_some_and(|(_,c)|c.flag.load(Ordering::Acquire))||r.epoch!=self.job_epoch(r.ticket)
                ||match r.ticket{
                    Key::Page(t)=>self.cache.resident(t.tile).is_none_or(|p|p.ticket!=t),
                    Key::TrafficGround(k)=>self.grounds.as_ref().is_none_or(|g|!g.worker_current(&self.cache,&self.index,k)),
                    _=>true,
                };
            let live=if cancelled{
                // Drop all geometry/shape payloads BEFORE any credit returns.
                r.result=Err(anyhow::anyhow!("Source borrowed worker cancelled"));
                METADATA
            }else{match r.result.as_ref(){Ok(page)=>page.worker_live_bytes()?,Err(_)=>METADATA}};
            if !r.permit.restore(live)?{
                self.credit_pending=Some(r);self.cold_wait=true;return Ok(());
            }
        }
        // Declare the guards first: reverse local-drop order also protects all
        // early `?` paths below, not only the ordinary successful publication.
        let epoch=r.epoch;let permit=r.permit.into_inner();let scope=r.scope;let ticket=r.ticket;let build=r.build;let result=r.result;
        let cancelled=self.active.as_ref().is_some_and(|(_,c)|c.flag.load(Ordering::Acquire))
            ||epoch!=self.job_epoch(ticket);
        self.active=None;
        self.active_loan=0;
        if let Key::PolicePeople(key)=ticket{
            if cancelled||self.physics.as_ref().is_none_or(|p|p.epoch!=key.epoch){drop(result);drop(permit);drop(scope);return Ok(());}
            match result{
                Ok(Finished::PolicePeople(ready))=>self.finish_police_people(key,ready,renderer.context("actual Police role renderer at publication")?)?,
                Ok(other)=>{drop(other);anyhow::bail!("Police role job returned another purpose");}
                Err(error)=>return Err(error),
            }
            drop(permit);drop(scope);return Ok(());
        }
        if let Key::PoliceAir(key)=ticket{
            if cancelled||self.physics.as_ref().is_none_or(|p|p.epoch!=key.epoch){drop(result);drop(permit);drop(scope);return Ok(());}
            match result{
                Ok(Finished::PoliceAir(ready))=>self.finish_police_air(key,ready,renderer.context("actual aircraft renderer at publication")?)?,
                Ok(other)=>{drop(other);anyhow::bail!("Police aircraft job returned another purpose");}
                Err(error)=>return Err(error),
            }
            drop(permit);drop(scope);return Ok(());
        }
        if let Key::Bus(key)=ticket{
            let result=result.and_then(|purpose|match purpose{Finished::Bus(value)=>Ok(value),_=>anyhow::bail!("bus worker returned another purpose")});
            self.finish_bus(key,result,permit,cancelled,renderer)?;drop(scope);return Ok(());
        }
        if let Key::TramCatalogue(key)=ticket{
            let result=result.and_then(|purpose|match purpose{Finished::TramCatalogue(value)=>Ok(value),_=>anyhow::bail!("tram catalogue worker returned another purpose")});
            self.finish_tram_catalogue(key,result,cancelled)?;drop(permit);drop(scope);return Ok(());
        }
        if let Key::Metro(key)=ticket{
            let result=result.and_then(|purpose|match purpose{Finished::Metro(value)=>Ok(value),_=>anyhow::bail!("Metro worker returned another purpose")});
            self.finish_metro(key,result,permit,cancelled,renderer)?;drop(scope);return Ok(());
        }
        if let Key::Footfall(key)=ticket{
            if cancelled||self.physics.as_ref().is_none_or(|p|p.epoch!=key.epoch)||self.traffic.is_none(){drop(result);drop(permit);drop(scope);return Ok(());}
            ensure!(self.density.is_none(),"Source Footfall single publication");
            match result{
                Ok(Finished::Footfall(field))=>self.density=Some(field.publish(key,&self.index,permit,&self.cache)?),
                Ok(other)=>{drop(other);drop(permit);anyhow::bail!("Source Footfall worker returned another purpose");}
                Err(error)=>{drop(permit);self.density_error=Some(format!("{error:#}"));}
            }
            drop(scope);return Ok(());
        }
        if let Key::TrafficMetadata(key)=ticket{
            let city=if let Some(a)=self.arrival.as_mut().filter(|a|a.epoch()==key.epoch){Some(&mut a.city)}else{self.traffic.as_mut()}.context("traffic metadata owner absent")?;
            if cancelled||!city.metadata_current(key){drop(result);drop(permit);drop(scope);return Ok(());}
            match result{
                Ok(Finished::TrafficMetadata(metadata))=>city.receive_metadata(&self.index,key,metadata,permit)?,
                Ok(other)=>{drop(other);drop(permit);anyhow::bail!("traffic metadata worker returned another purpose");}
                Err(error)=>{drop(permit);city.error=Some(format!("{error:#}"));}
            }
            drop(scope);return Ok(());
        }
        if let Key::TrafficGround(key)=ticket{
            let grounds=if let Some(a)=self.arrival.as_mut().filter(|a|a.epoch()==key.epoch){Some(&mut a.grounds)}else{self.grounds.as_mut()}.context("traffic donor owner absent")?;
            if cancelled||!grounds.current(key){drop(result);drop(permit);drop(scope);return Ok(());}
            match result{
                Ok(Finished::TrafficGround{world,input})=>grounds.publish(key,&self.index,&self.sources,world,input,permit,&self.cache)?,
                Ok(other)=>{drop(other);drop(permit);anyhow::bail!("traffic ground worker returned another purpose");}
                Err(error)=>{drop(permit);grounds.error=Some(format!("{error:#}"));}
            }
            drop(scope);return Ok(());
        }
        if let Key::WeatherGround(key)=ticket{
            let weather=self.weather_grounds.as_mut().context("weather projection owner absent")?;
            if cancelled||!weather.current(key){drop(result);drop(permit);drop(scope);return Ok(());}
            match result{
                Ok(Finished::WeatherGround{projection,input})=>weather.publish(key,&self.index,&self.sources,projection,input,permit,&self.cache)?,
                Ok(other)=>{drop(other);drop(permit);anyhow::bail!("weather ground worker returned another purpose");}
                Err(error)=>{weather.fail(&error)?;drop(error);drop(permit);}
            }
            drop(scope);return Ok(());
        }
        if let Key::Roof(key)=ticket{
            if cancelled||!self.roofs.current(key){drop(result);drop(permit);drop(scope);return Ok(());}
            match result{
                Ok(Finished::Roof{roof,input})=>self.roofs.publish(key,&self.index,&self.sources,roof,input,permit,&self.cache)?,
                Ok(other)=>{drop(other);drop(permit);anyhow::bail!("roof worker returned page payload");}
                Err(error)=>{drop(permit);self.roofs.error=Some(format!("{error:#}"));}
            }
            drop(scope);return Ok(());
        }
        let Key::Page(ticket)=ticket else{unreachable!()};
        // The result and any prepared token always die before its actual cold
        // loan. A cancelled/current build is acknowledged then requeued once.
        let current=self.cache.resident(ticket.tile).is_some_and(|r|r.ticket==ticket);
        if cancelled||!current {
            drop(result);
            if build {self.cache.finish_prepared(ticket,Err(anyhow::anyhow!("Source job cancelled")),permit);if current{self.cache.retry(ticket.tile);}}
            else {drop(permit);}
            drop(scope);return Ok(());
        }
        match result {
            Ok(Finished::PolicePeople(ready))=>{drop(ready);drop(permit);anyhow::bail!("page worker returned Police role poses");}
            Ok(Finished::PoliceAir(ready))=>{drop(ready);drop(permit);anyhow::bail!("page worker returned Police aircraft poses");}
            Ok(Finished::Footfall(field))=>{drop(field);drop(permit);anyhow::bail!("page worker returned map Footfall");}
            Ok(Finished::Bus(value))=>{drop(value);drop(permit);anyhow::bail!("page worker returned scheduled bus purpose");}
            Ok(Finished::Metro(value))=>{drop(value);drop(permit);anyhow::bail!("page worker returned Metro purpose");}
            Ok(Finished::TramCatalogue(value))=>{drop(value);drop(permit);anyhow::bail!("page worker returned tram catalogue purpose");}
            Ok(Finished::TrafficMetadata(metadata))=>{drop(metadata);drop(permit);anyhow::bail!("page worker returned traffic metadata");}
            Ok(Finished::TrafficGround{world,..})=>{drop(world);drop(permit);anyhow::bail!("page worker returned traffic ground");}
            Ok(Finished::WeatherGround{projection,..})=>{drop(projection);drop(permit);anyhow::bail!("page worker returned weather projection");}
            Ok(Finished::Roof{roof,..})=>{drop(roof);drop(permit);anyhow::bail!("page worker returned roof projection");}
            Ok(Finished::Build{tile,bytes,cooked:Some(cooked)})=>{
                let physics=self.physics.as_mut().context("Source Scene owner absent")?;
                physics.scene.checked_mut()?.expect(physics.epoch,ticket).map_err(|e|anyhow::anyhow!("Source Scene ticket: {e:?}"))?;
                let token=physics.scene.checked_mut()?.prepare_install(physics.epoch,ticket,cooked).map_err(|e|anyhow::anyhow!("Source Scene admission: {e:?}"))?;
                let mut installed=false;
                self.cache.finish_prepared_then(ticket,Ok((tile,bytes)),permit,|admitted|{if admitted{token.publish();installed=true;}else{drop(token);}});
                if !installed {physics.scene.checked_mut()?.cancel_expected(physics.epoch,ticket).map_err(|e|anyhow::anyhow!("Source Scene cancelled admission: {e:?}"))?;}
            },
            Ok(Finished::Build{tile,bytes,cooked:None})=>{self.cache.finish_prepared(ticket,Ok((tile,bytes)),permit);},
            Ok(Finished::Cook{source,cooked})=>{
                let actual=self.cache.resident(ticket.tile).and_then(|r|r.payload.as_ref()).and_then(|p|p.physics.as_ref().ok()).and_then(Option::as_ref).context("Source cook current IR")?;
                ensure!(Arc::ptr_eq(actual,&source),"Source cook current World/IR owner changed");
                let physics=self.physics.as_mut().context("Source Scene owner absent")?;
                physics.scene.checked_mut()?.expect(physics.epoch,ticket).map_err(|e|anyhow::anyhow!("Source Scene cook ticket: {e:?}"))?;
                physics.scene.checked_mut()?.prepare_install(physics.epoch,ticket,cooked).map_err(|e|anyhow::anyhow!("Source Scene cook admission: {e:?}"))?.publish();
                drop(source);drop(permit);
            },
            Err(e)=>{if build{self.cache.finish_prepared(ticket,Err(e),permit);}else{drop(permit);return Err(e);}}
        }
        drop(scope);Ok(())
    }
    pub fn cancel(&mut self) {
        if let Some((_, c)) = &self.active {
            c.stop();
        }
    }
    /// A Collision page may be shown once its mandatory Source parts exist: its
    /// packet passed check_required at admission, and a physics-demanded
    /// page's actual cooked payload is installed in the Scene (its cook job
    /// runs first). Materials precede every page (host order); a page before
    /// its relief atlas is page_relief's explicit error, never a silent wait.
    fn showable(&self, ticket: Ticket, p: &PreparedTile) -> bool {
        self.physics.as_ref().is_none_or(|s| !s.needs(ticket, p))
    }
    /// Showable Collision pages; `required_only` for the blocking recovery /
    /// initial publication (optional view pages continue in the frame loop).
    fn showable_pending(&self, required_only: bool) -> usize {
        self.cache
            .residents()
            .filter(|r| r.readiness == Readiness::Collision && r.gpu_requested() && (!required_only || r.required()) && r.payload.as_ref().is_some_and(|p| self.showable(r.ticket, p)))
            .count()
    }
    /// The next page to publish: required before optional, then priority
    /// (the same order the Cache admits jobs in).
    fn next_showable(&self) -> Option<Ticket> {
        self.cache
            .residents()
            .filter(|r| r.readiness == Readiness::Collision && r.gpu_requested() && r.payload.as_ref().is_some_and(|p| self.showable(r.ticket, p)))
            .min_by_key(|r| (!r.required(), r.priority(), r.ticket.tile))
            .map(|r| r.ticket)
    }
    /// Re-hold Queue copies whose page reservation has just left (commit,
    /// retirement, preemption) in the same call, until a fresh marker covering
    /// every submission so far is acknowledged. Later holds fold in, no gap.
    fn hold_copies(&mut self, bytes: usize, renderer: &sop_render::Renderer) -> Result<()> {
        if bytes == 0 {
            return Ok(());
        }
        let copies = reserve_gpu(&self.cache, bytes, "Source page Queue copies")?;
        self.hold_queue_credit(copies,renderer)
    }
    fn hold_queue_credit(&mut self,mut copies:TemporaryGpu,renderer:&sop_render::Renderer)->Result<()> {
        ensure!(self.cache.owns_temporary_gpu(&copies),"Source same-cache retired Queue credit");
        let done = Arc::new(AtomicBool::new(false));
        let signal = done.clone();
        renderer.queue.submit([]);
        renderer
            .queue
            .on_submitted_work_done(move || signal.store(true, Ordering::Release));
        let loan = match self.queue_hold.take() {
            Some(mut prior) => {
                let total = prior.loan.bytes() + copies.bytes();
                prior.loan.prepare_transfer(&mut copies, total)?.publish();
                prior.loan
            }
            None => copies,
        };
        self.queue_hold = Some(QueueHold { loan, done });
        Ok(())
    }
    /// An optional page's upload yields to a required page: its partial
    /// buffers and relief slot are dropped, its reservation returned and its
    /// in-flight copies re-held; the page stays Collision and is re-uploaded
    /// from its first chunk later.
    fn preempt_upload(&mut self, renderer: &mut sop_render::Renderer) -> Result<()> {
        let u = self.upload.take().context("Source preempted upload")?;
        renderer.retire_tile(u.ticket);
        ensure!(self.cache.reserve_upload(u.ticket, 0), "Source preempted page reservation");
        self.upload_preemptions += 1;
        self.hold_copies(u.unacked, renderer)
    }
    pub fn upload(&mut self, renderer: &mut sop_render::Renderer) -> Result<()> {
        self.check_queue_free(renderer)?;
        self.settle_queue();
        if let Some(u) = self.upload.as_ref()
            && !u.required
            && self.next_showable().is_some_and(|t| self.cache.resident(t.tile).is_some_and(|r| r.required()))
        {
            self.preempt_upload(renderer)?;
        }
        if self.upload.is_none() {
            let Some(ticket) = self.next_showable() else {
                self.gpu_wait = None;
                return Ok(());
            };
            let r = self.cache.resident(ticket.tile).context("Source collision resident")?;
            let required = r.required();
            let p = r.payload.as_ref().context("Source collision payload")?;
            // The page's relief/sky view goes up with it, before commit: its
            // atlas slot is prepaid in the material charge, its Queue copy is
            // one write inside the page's window.
            let relief = page_relief(self.materials_requested, p, renderer)?;
            let (resident, largest) = page_upload(p, relief.as_deref())?;
            let (normal,facades)=(p.chunks.len(),p.facade_chunks.len());
            let used = self.cache.counts().gpu_bytes;
            // Page headroom after every same-cache loan (World gpu_limit).
            let available = self.cache.gpu_limit().saturating_sub(used);
            let window = page_window(resident, largest, available).unwrap_or(largest);
            let queue = resident
                .checked_add(window)
                .context("Source page Queue invoice overflow")?;
            if queue > available || !self.cache.reserve_upload(ticket, queue) {
                // Re-asked next frame; an acknowledged Queue copy or a retired
                // page frees room. A required page also sheds optional pages
                // at the next plan. Named in status while it waits.
                self.gpu_wait = Some(GpuWait { ticket, required, needed: queue, available,resident,largest,window });
                return Ok(());
            }
            self.gpu_wait = None;
            renderer.expect_tile_ground_relief(ticket, relief.as_ref())?;
            renderer.reserve_page_streams(ticket,normal,facades)?;
            self.upload = Some(Upload {
                ticket,
                required,
                normal: 0,
                facades: 0,
                offset:0,
                resident,
                window,
                unacked: 0,
                done: None,
            });
        }
        let u = self.upload.as_mut().context("Source upload owner")?;
        u.settle();
        if u.unacked > 0 {
            // GL fires completion callbacks only when the device is polled.
            renderer.poll_device_loss()?;
            u.settle();
        }
        let p = self
            .cache
            .resident(u.ticket.tile)
            .filter(|r| r.ticket == u.ticket)
            .and_then(|r| r.payload.as_ref())
            .context("Source current upload owner")?;
        let relief = page_relief(self.materials_requested, p, renderer)?;
        let mut debit = 0;
        let mut wrote = false;
        // One write fits this call iff it fits the frame debit and the page's
        // unacknowledged window (every single write <= window <= FRAME).
        let complete = 'batch: {
            while let Some(c)=p.chunks.get(u.normal){
                let room=(FRAME-debit).min(u.window-u.unacked);
                if room<4{break 'batch false;}
                let n=renderer.upload_chunk_prefix(u.ticket,u.normal,c,u.offset,room)?;
                (debit,u.unacked,wrote)=(debit+n,u.unacked+n,wrote||n>0);u.offset+=n;
                if u.offset==c.bytes(){u.offset=0;u.normal+=1;}else{break 'batch false;}
            }
            while let Some(c)=p.facade_chunks.get(u.facades){
                let room=(FRAME-debit).min(u.window-u.unacked);
                if room<4{break 'batch false;}
                let n=renderer.upload_facade_chunk_prefix(u.ticket,u.facades,c,u.offset,room)?;
                (debit,u.unacked,wrote)=(debit+n,u.unacked+n,wrote||n>0);u.offset+=n;
                if u.offset==c.bytes(){u.offset=0;u.facades+=1;}else{break 'batch false;}
            }
            if let Some(relief) = relief.filter(|_| !renderer.ground_relief_uploaded(u.ticket)) {
                let b = relief.upload_bytes();
                ensure!(b <= u.window, "Source relief exceeds its page window");
                if debit + b > FRAME || u.unacked + b > u.window {
                    break 'batch false;
                }
                renderer.upload_ground_relief(u.ticket, &relief)?;
                (u.unacked, wrote) = (u.unacked + b, true);
            }
            true
        };
        if !complete {
            if wrote {
                u.mark(renderer);
            }
            return Ok(());
        }
        // All bytes are enqueued, but publication still waits for the REAL
        // final callback; no partially written/unacknowledged page is playable.
        if u.unacked>0{if wrote{u.mark(renderer);}return Ok(());}
        renderer.commit_tile_with_facades(u.ticket, u.normal, u.facades)?;
        let (ticket, resident, unacked) = (u.ticket, u.resident, u.unacked);
        ensure!(
            unacked <= u.window,
            "Source page copies exceed their window"
        );
        ensure!(
            self.cache.coarse_ready(ticket, resident),
            "Source atomic page publication"
        );
        self.upload = None;
        // The page keeps only its resident bytes; the copies still in flight
        // (<= its window) are re-held in the same call until acknowledged.
        self.hold_copies(unacked, renderer)
    }
    pub fn restore_request(&mut self, raw: &str, owned:bool) -> Result<()> {
        let data = match sop_app::persistence::check(raw, &self.index.area) {
            sop_app::persistence::Check::Ok(data) => data,
            _ => anyhow::bail!("invalid/foreign Source save; original retained"),
        };
        let plan = sop_app::persistence::live::prepare_restore(&data, &self.index)?;
        ensure!(
            self.coverage.at(plan.target).is_some(),
            "saved position outside indexed Source map"
        );
        self.restore_parked = if plan.car.is_none() || owned {
            let car = Game::default().car;
            Some([car.x, car.y])
        } else {
            None
        };
        self.restore_target = Some(plan.target);
        Ok(())
    }
    pub fn restore_ready(&self) -> bool {
        self.physics.as_ref().is_none_or(|p|p.credit_ready())&&self.restore_target.is_some()
            && [self.restore_target, self.restore_parked]
                .into_iter()
                .flatten()
                .all(|p| {
                    self.ground()
                        .ready_region([[p[0] - 8., p[1] - 8.], [p[0] + 8., p[1] + 8.]])
                })
    }
    pub fn restore_cancel(&mut self) {
        if self.arrival.is_some()||self.arrival_request.is_some(){self.cancel();}
        self.arrival=None;self.arrival_request=None;self.arrival_error=None;
        self.restore_target = None;
        self.restore_parked = None;
    }
    pub fn reset_render(&mut self) {
        self.cancel(); // old-device owned pose candidates may only be dropped, never installed
        self.upload = None;
        // The lost device's staging and material resources went with it (the
        // actor and presentation loans pay for their recreation).
        self.queue_hold = None;
        // A late old-device callback owns its own credit and cannot signal a
        // new device's receipt after recovery.
        self.actor_frame=None;
        self.material_gpu = None;
        self.gpu_wait = None;
        self.cache.reset_render();
    }
    pub async fn restore_pages(&mut self, renderer: &mut sop_render::Renderer) -> Result<()> {
        // collision_ready includes Coarse/Fine payloads too. Only the exact
        // Collision stage whose mandatory parts exist is publication work; a
        // physics-demanded page still awaiting its cook is shown after it.
        // Required pages only: optional view pages continue in the frame loop
        // and never hold initial publication or recovery.
        while self.showable_pending(true) > 0 {
            let before = self.showable_pending(true);
            self.upload(renderer)?;
            if self.upload.is_none() && self.showable_pending(true) >= before {
                // Only unacknowledged Queue copies may stand in the way here:
                // the existing all-writes acknowledgment proves they are
                // consumed (device loss and its deadline stay errors).
                if self.queue_hold.is_none(){
                    // This is also the initial cold path, before WebGame exists.
                    // Preserve the actual refusal rather than losing all owned
                    // page/part/loan facts behind a generic recovery message.
                    anyhow::bail!("Source required page GPU admission: {}",self.required_gpu_refusal(renderer)?);
                }
                renderer.wait_source_preparation().await?;
                self.queue_hold = None;
                continue;
            }
            yield_browser().await?;
        }
        Ok(())
    }
    fn required_gpu_refusal(&self,renderer:&sop_render::Renderer)->Result<serde_json::Value>{
        let wait=self.gpu_wait.context("actual Source page admission refusal absent")?;
        let resident=self.cache.resident(wait.ticket.tile).filter(|r|r.ticket==wait.ticket).context("same refused Source page ticket")?;
        let page=resident.payload.as_ref().context("same refused Source page payload")?;
        let mut normal=std::collections::BTreeMap::<String,usize>::new();
        let mut facades=std::collections::BTreeMap::<String,usize>::new();
        for chunk in page.chunks.iter(){*normal.entry(format!("{:?}",chunk.material)).or_default()+=chunk.bytes();}
        for chunk in page.facade_chunks.iter(){*facades.entry(format!("{:?}",chunk.family)).or_default()+=chunk.bytes();}
        let counts=self.cache.counts();
        Ok(serde_json::json!({"page":wait,"normal_parts":page.chunks.len(),"facade_parts":page.facade_chunks.len(),"normal_material_bytes":normal,"facade_family_bytes":facades,
            "normal_vertices":page.chunks.iter().map(|c|c.vertices.len()).sum::<usize>(),"normal_indices":page.chunks.iter().map(|c|c.indices.len()).sum::<usize>(),
            "cache_gpu_limit":self.cache.gpu_capacity(),"pages_gpu":counts.gpu_bytes,"external_gpu":counts.external_gpu_bytes,
            "actor_resident_recipe":self.actor_gpu,"actor_loan":self.actor_loan.as_ref().map_or(0,TemporaryGpu::bytes),"actor_queue_paid":self.actor_queue,"actor_queue_actual":renderer.actor_queue_bytes(),"actor_queue_free":self.actor_queue_free,
            "material_loan":self.material_gpu.as_ref().map_or(0,TemporaryGpu::bytes),"presentation_loan":self.presentation_gpu.as_ref().map_or(0,TemporaryGpu::bytes),"page_queue_held":self.queue_held(),"relief_gpu":self.relief_gpu,"police_pose_room":self.police_people_capacity}))
    }
    pub fn status(&self) -> serde_json::Value {
        // Bound each macro expansion independently; the snapshot schema and
        // values stay identical. The CPU ledger below is unchanged.
        let resident_tickets=self.cache.residents().map(|r|serde_json::json!({"ticket":r.ticket,"readiness":r.readiness,"required":r.required(),"cpu_bytes":r.cpu_bytes,"gpu_bytes":r.gpu_bytes,"error":r.error})).collect::<Vec<_>>();
        let mut status=serde_json::json!({"profile":"source_ground_streaming","area":self.index.area,"initial_point":self.initial_point,"precipitation_roofs":self.roofs.status(),"physics":self.physics.as_ref().map(|p|p.status()),"physics_cold_wait":self.cold_wait,"worker_credit_completion_held":self.credit_pending.is_some(),"counts":self.cache.counts(),"cold_bytes":JOB,"active_worker_bytes":self.active_loan,"ground_cold_bytes":TRAFFIC_GROUND_JOB,"weather_ground_cold_bytes":GROUND_JOB,"worker_recipe":format!("{RECIPE:?}"),"material_cold_bytes":material_decode_bytes().ok(),"material_cold_limit_bytes":COLD,"gpu_capacity":self.cache.gpu_capacity(),"cpu_limit":self.cache.cpu_limit(),"cpu_headroom":self.cache.cpu_headroom(),"shared_cpu_bytes":self._retained.bytes(),"actor_gpu_bytes":self.actor_gpu,"police_pose_capacity":self.police_people_capacity,"actor_queue_bytes":self.actor_queue,"actor_queue_pending":!self.actor_frame_ready(),"actor_gpu_loan":self.actor_loan.as_ref().map_or(0,TemporaryGpu::bytes),"actor_queue_free_gpu":self.actor_queue_free,"materials_requested":self.materials_requested,"material_gpu_charge":self.material_gpu.as_ref().map_or(0,TemporaryGpu::bytes),"shadow_request":self.material_shadow.map(|r|r.quality),"shadow_resources":self.material_shadow,"material_cpu_bytes":self.material.as_ref().map_or(0,|m|m._permit.bytes()),"material_pixels":if !self.materials_requested{"absent"}else if self.material.is_some(){"decoded"}else{"released_after_gpu_ack"}});
        let tail=serde_json::json!({"material_decodes":self.material_decodes,"page_upload_pending":self.upload.is_some(),"page_upload":self.upload.as_ref().map(Upload::status),"page_queue_window":QUEUE_WINDOW,"job_preemptions":self.job_preemptions,"upload_preemptions":self.upload_preemptions,"source_job_pending":self.active.is_some(),"holds":self.holds,
            "presentation_gpu_bytes":self.presentation_gpu.as_ref().map_or(0,TemporaryGpu::bytes),"page_queue_held_bytes":self.queue_held(),"standing_gpu_bytes":self.standing_gpu(),"gpu_limit":self.cache.gpu_capacity(),"gpu_page_limit":self.cache.gpu_limit(),"gpu_wait":self.gpu_wait,
            "resident_tickets":resident_tickets,"remaining_native_parity":true});
        if let serde_json::Value::Object(tail)=tail{
            status.as_object_mut().expect("Source status object").extend(tail);
        }
        status["weather_ground"]=self.weather_grounds.as_ref().map(weather_grounds::State::status).into();
        status["traffic_ground"]=serde_json::json!(self.grounds.as_ref().map(grounds::State::status));
        status["recovery"]=crate::recovery::status(&self.recovery);
        status["traffic"]=serde_json::json!(self.traffic.as_ref().map(|t|t.status()));
        if let Some(city)=self.traffic.as_ref(){
            if city.wanted.police().is_some(){
                status["traffic"]["police"]["frozen"]=self.recovery.state.frozen.into();
                status["traffic"]["police"]["wasted"]=self.recovery.wasted.into();
                status["traffic"]["police"]["wasted_in"]=self.recovery.state.wasted_t.into();
            }
            status["traffic"]["starter_body"]=city.stock.id().and_then(|id|self.physics.as_ref()?.owner.as_ref()?.motion.vehicle(id)).map(|v|serde_json::json!({"id":v.id(),"x":v.car.x,"y":v.car.y,"h":v.car.h,"source_startup":v.is_source_startup_bike(),"kind":"bike"})).into();
        }
        status["tram_catalogue_preparation"]=self.tram_catalogue_status();
        status["scheduled_buses"]=serde_json::json!({"owner":self.traffic.as_ref().and_then(|c|c.buses.as_ref().map(|b|b.status(&c.runtime.traffic))),"pending":self.buses.pending,"error":self.buses.error,"caption_queue":self.buses.caption_gpu.as_ref().map_or(0,TemporaryGpu::bytes),"bank_cpu":self.buses.bank.as_ref().map_or(0,|b|b.cpu.bytes()),"bank_gpu":self.buses.bank.as_ref().and_then(|b|b.picture.as_ref()).map_or(0,|p|p.gpu.bytes())});
        status["metro"]=serde_json::json!({"owner":self.metro.as_ref().map(|m|m.status()),"error":self.metro_error});
        status["footfall"]=serde_json::json!({"ready":self.density.is_some(),"owner":self.density.as_ref().map(footfall::Prepared::status),"error":self.density_error,"cold_bytes":footfall::COLD_BYTES});
        status["arrival_candidate"]=serde_json::json!({"pending":self.arrival_request.is_some()||self.arrival.is_some(),"candidate":self.arrival.as_ref().map(|a|a.status()),"error":self.arrival_error});
        status
    }
    /// The Source cache's CPU, owner by owner, read from the actual owners
    /// (never derived from differences): each resident's own invoice (its
    /// PreparedTile `cpu_budget_bytes` + the renderer page metadata it was
    /// admitted with), this State's named loans, the job/cook loan, and the
    /// host's named owners passed in. `unattributed` = cache temporary CPU
    /// minus every named loan: 0 when the ledger is closed; anything else is
    /// reported, not hidden (e.g. a transient preparation credit).
    pub fn cpu_ledger(&self, host: &[(&'static str, usize)]) -> serde_json::Value {
        let counts = self.cache.counts();
        let mut resident = 0usize;
        let residents = self.cache.residents().map(|r| {
            resident += r.cpu_bytes;
            let payload = r.payload.as_ref().map(|p| p.cpu_budget_bytes);
            serde_json::json!({"tile":r.ticket.tile,"generation":r.ticket.generation,"readiness":r.readiness,"required":r.required(),
                "cpu_bytes":r.cpu_bytes,"payload_cpu":payload,"page_cpu":payload.map(|p|r.cpu_bytes.saturating_sub(p)),"gpu_bytes":r.gpu_bytes})
        }).collect::<Vec<_>>();
        let mut owners = serde_json::Map::new();
        let mut named = 0usize;
        let own = [
            ("shared", self._retained.bytes()),
            ("source_tile_order",self.order.as_ref().map_or(0,|o|o.bytes())),
            ("materials", self.material.as_ref().map_or(0, |m| m._permit.bytes())),
            ("physics_scene", self.physics.as_ref().map_or(0, |p| p.cpu_reservation())),
            ("job_loan", self.active_loan),
            ("roof_only_donors",self.roofs.bytes()),
            ("traffic_ground_donors",self.grounds.as_ref().map_or(0,grounds::State::bytes)),
            ("weather_ground_donors",self.weather_grounds.as_ref().map_or(0,weather_grounds::State::bytes)),
            ("traffic_city",self.traffic.as_ref().map_or(0,|t|t.bytes())),
            ("police_wrappers",self.traffic.as_ref().map_or(0,|t|t.wanted.wrapper_cpu_bytes())),
            ("police_air_picture",self.police_air_cpu.as_ref().map_or(0,TemporaryCpu::bytes)),
            ("traffic_graph",self.traffic.as_ref().map_or(0,|t|t.graph_bytes())),
            ("source_metro",self.metro.as_ref().map_or(0,|m|m.bytes()+m.extra_graph_bytes(self.traffic.as_ref().map(|c|&c.graph)))),("scheduled_bus_cache",self.bus_cpu_bytes()),("tram_catalogue",self.tram_catalogue_bytes()),
            ("source_footfall",self.density.as_ref().map_or(0,footfall::Prepared::bytes)),
            ("arrival_candidate",self.arrival.as_ref().map_or(0,|a|a.cpu_bytes())+self.arrival_request.as_ref().map_or(0,|r|r.loan.bytes())),
            ("imported_scene_inputs",self.arrival_credit.as_ref().map_or(0,TemporaryCpu::bytes)),
        ];
        for (name, bytes) in own.iter().chain(host) {
            named += bytes;
            owners.insert((*name).into(), (*bytes).into());
        }
        let temporary = counts.cpu_bytes.saturating_sub(resident);
        serde_json::json!({"limit":self.cache.cpu_limit(),"used":counts.cpu_bytes,"headroom":self.cache.cpu_limit().saturating_sub(counts.cpu_bytes),
            "residents":residents,"resident_cpu":resident,"temporary_cpu":temporary,"owners":owners,"named_cpu":named,
            "unattributed_cpu":temporary as i64 - named as i64,"job_recipe_bytes":JOB,"job_active":self.active.as_ref().map(|(t,_)|*t)})
    }
}

/// The same strict Ground with a separate authenticated roof-only provider.
pub(crate) struct SourceGround<'a>{pub ground:sop_world::cache_ground::CacheGround<'a>,pub roofs:&'a roofs::State,pub sources:&'a Arc<TileSources>,pub grounds:Option<&'a grounds::State>}
impl<'a> std::ops::Deref for SourceGround<'a>{type Target=sop_world::cache_ground::CacheGround<'a>;fn deref(&self)->&Self::Target{&self.ground}}
impl SourceGround<'_>{
    fn donor(&self,x:f64,y:f64)->Option<(u64,&sop_world::bounded::World)>{
        let tile=self.coverage.at([x,y])?;
        if let Some(ticket)=self.cache.resident(tile).map(|r|r.ticket)
            &&let Some(world)=grounds::resident_support(self.cache,self.index,self.sources,ticket){return Some((ticket.generation,world));}
        self.grounds?.world(self.index,self.sources,tile).map(|(key,w)|(key.serial,w.as_ref()))
    }
}
impl Ground for SourceGround<'_>{
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        if self.ground.ready(x, y) {
            self.ground.tram_track(x, y, level)
        } else {
            self.donor(x, y)?.1.tram_track(x, y, level)
        }
    }
    fn ready(&self,x:f64,y:f64)->bool{self.ground.ready(x,y)||self.donor(x,y).is_some()}
    fn ready_region(&self,b:[[f64;2];2])->bool{
        if !b.iter().flatten().all(|v|v.is_finite())||(0..2).any(|a|b[0][a]>b[1][a]){return false;}
        let (Some(a),Some(z))=(self.coverage.at(b[0]),self.coverage.at(b[1]))else{return false;};
        if (i64::from(z.0)-i64::from(a.0)+1)*(i64::from(z.1)-i64::from(a.1)+1)>25{return false;}
        (a.0..=z.0).all(|i|(a.1..=z.1).all(|j|{
            let id=TileId(i,j);let p=[(f64::from(i)+0.5)*self.index.tile-self.index.origin[0],(f64::from(j)+0.5)*self.index.tile-self.index.origin[1]];
            self.ready(p[0],p[1])&&self.coverage.at(p)==Some(id)
        }))
    }
    fn height(&self,x:f64,y:f64)->f64{if self.ground.ready(x,y){self.ground.height(x,y)}else{self.donor(x,y).map_or(f64::NAN,|(_,w)|w.height(x,y))}}
    fn solid(&self,x:f64,y:f64)->bool{if self.ground.ready(x,y){self.ground.solid(x,y)}else{self.donor(x,y).is_none_or(|(_,w)|w.solid(x,y))}}
    fn road_at(&self,x:f64,y:f64)->Option<bool>{if self.ground.ready(x,y){self.ground.road_at(x,y)}else{self.donor(x,y)?.1.road_at(x,y)}}
    fn terrain_height(&self,x:f64,y:f64)->f64{if self.ground.ready(x,y){self.ground.terrain_height(x,y)}else{self.donor(x,y).map_or(f64::NAN,|(_,w)|w.terrain_height(x,y))}}
    fn water_at(&self,x:f64,y:f64)->Option<bool>{if self.ground.ready(x,y){self.ground.water_at(x,y)}else{self.donor(x,y)?.1.water_at(x,y)}}
    fn water_height(&self,x:f64,y:f64)->f64{if self.ground.ready(x,y){self.ground.water_height(x,y)}else{self.donor(x,y).map_or(f64::NAN,|(_,w)|w.water_height(x,y))}}
    fn rooftop_at(&self,x:f64,y:f64)->f64{if self.ground.ready(x,y){self.ground.rooftop_at(x,y)}else{self.donor(x,y).map_or(f64::NEG_INFINITY,|(_,w)|w.rooftop_at(x,y))}}
    fn level_height(&self,x:f64,y:f64,l:i32)->f64{if self.ground.ready(x,y){self.ground.level_height(x,y,l)}else{self.donor(x,y).map_or(f64::NAN,|(_,w)|w.level_height(x,y,l))}}
    fn raw_level_height(&self,x:f64,y:f64,l:i32)->f64{if self.ground.ready(x,y){self.ground.raw_level_height(x,y,l)}else{self.donor(x,y).map_or(f64::NAN,|(_,w)|w.raw_level_height(x,y,l))}}
    fn each_level(&self,x:f64,y:f64,v:&mut dyn FnMut(i32,f64)){if self.ground.ready(x,y){self.ground.each_level(x,y,v)}else if let Some((_,w))=self.donor(x,y){w.each_level(x,y,v)}}
    fn has_levels(&self,x:f64,y:f64)->bool{if self.ground.ready(x,y){self.ground.has_levels(x,y)}else{self.donor(x,y).is_some_and(|(_,w)|w.has_levels(x,y))}}
    fn base_cell(&self,x:f64,y:f64)->u8{if self.ground.ready(x,y){self.ground.base_cell(x,y)}else{self.donor(x,y).map_or(255,|(_,w)|w.base_cell(x,y))}}
    fn cell_at(&self,x:f64,y:f64,l:i32,z:f64)->u8{if self.ground.ready(x,y){self.ground.cell_at(x,y,l,z)}else{self.donor(x,y).map_or(255,|(_,w)|w.cell_at(x,y,l,z))}}
    fn revision(&self,x:f64,y:f64)->u64{if self.ground.ready(x,y){self.ground.revision(x,y)}else{self.donor(x,y).map_or(0,|(revision,_)|revision)}}
}
/// Sized borrowed union: Core's ordinary Game APIs remain shared and unchanged.
pub(crate) enum View<'a> {
    Legacy(&'a sop_world::bounded::World),
    Source(SourceGround<'a>),
}
impl<'a> View<'a> {
    pub fn new(source: Option<&'a State>, mvp: &'a sop_app::mvp::Mvp) -> Self {
        source.map_or(Self::Legacy(&mvp.world), |s| Self::Source(SourceGround{ground:s.ground(),roofs:&s.roofs,sources:&s.sources,grounds:s.grounds.as_ref()}))
    }
}
macro_rules! delegate {($self:ident,$method:ident($($arg:expr),*))=>{match $self {Self::Legacy(w)=>w.$method($($arg),*),Self::Source(w)=>w.$method($($arg),*)}}}
impl Ground for View<'_> {
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        delegate!(self, tram_track(x, y, level))
    }
    fn ready_region(&self, b: [[f64; 2]; 2]) -> bool {
        delegate!(self, ready_region(b))
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        delegate!(self, ready(x, y))
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        delegate!(self, height(x, y))
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        delegate!(self, solid(x, y))
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        delegate!(self, road_at(x, y))
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        delegate!(self, terrain_height(x, y))
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        delegate!(self, water_at(x, y))
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        delegate!(self, water_height(x, y))
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        delegate!(self, rooftop_at(x, y))
    }
    fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        delegate!(self, level_height(x, y, l))
    }
    fn raw_level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        delegate!(self, raw_level_height(x, y, l))
    }
    fn each_level(&self, x: f64, y: f64, v: &mut dyn FnMut(i32, f64)) {
        delegate!(self, each_level(x, y, v))
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        delegate!(self, has_levels(x, y))
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        delegate!(self, base_cell(x, y))
    }
    fn cell_at(&self, x: f64, y: f64, l: i32, z: f64) -> u8 {
        delegate!(self, cell_at(x, y, l, z))
    }
    fn revision(&self, x: f64, y: f64) -> u64 {
        delegate!(self, revision(x, y))
    }
}

/// Cooperative boundary between complete upload batches; never a simulation clock.
pub(crate) async fn yield_browser() -> Result<()> {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0);
        }
    });
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|e| anyhow::anyhow!("Source cooperative yield: {e:?}"))?;
    Ok(())
}
