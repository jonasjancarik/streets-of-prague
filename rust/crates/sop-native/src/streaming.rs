//! Native workers and bounded installation; shared cache owns readiness.
mod download_retry;
mod reclaim;
pub(crate) use download_retry::{Attempts, transport};
mod passenger_ahead;
mod photo;
pub(crate) use passenger_ahead::PassengerAhead;
mod ground_spacing;
mod gpu_profile;
#[cfg(feature = "rapier-physics")]
pub(crate) use gpu_profile::transient_load;
pub(crate) mod view_distance;
mod required_gpu;
mod overlay_ground;
mod crowd_fences;
mod crowd_grid;
use crate::{
    Event,
    assets::Assets,
    profiling::{Trace, TrackedAssets},
};
use anyhow::{Context,Result};
use sop_core::play::Ground;
use sop_render::Renderer;
use sop_world::{
    MapIndex,
    bounded::World,
    streaming::{Budget, Cache, Coverage, Readiness, Ticket, TileId},
    tile_job::{PreparedTile, TileBytes},
};
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::event_loop::EventLoopProxy;
mod r1_upgrade;
mod source_priority;
mod sun_shadows;
mod probe_interest;
mod local_mist;
mod lamp_shadows;
mod landmarks;
mod worker_pool;
mod support_residency;
const RESTORE_FLOOR_STEPS: u64 = 12 * 60;
#[cfg(feature="rapier-physics")]
fn step_handoff_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("SOP_STEP_HANDOFF").as_deref()
        == Some(std::ffi::OsStr::new("1")))
}
mod service_support;
pub(crate) use service_support::ServicePages;
mod cold_donors;
mod drive_retention;
mod parking_window;
mod returned_donors;
mod scatter_handoff;
pub(crate) mod placement;

// Initial resume also uses the menu writer. Its population and auto write
// belong to the same unpublished scene, including its prepaid tile loans.
pub(super) fn replacing_live_scene(loading: bool, startup_pending: bool) -> bool {
    loading && !startup_pending
}
pub(crate) use cold_donors::Finished as ColdDonor;
pub(crate) use r1_upgrade::Finished as UpgradeFinished;

/// Source Photo terrain is optional support interest, never a gameplay gate.
pub const PHOTO_TARGET_PRIORITY: u64 = 1800;
// The two retained loans plus the pinned wgpu SmallVec callback/current/drain
// capacity overlap. Reserved in the SAME CPU ledger before boxing a callback.
pub(crate) const RENDER_RETIRE_CPU_BYTES:usize=std::mem::size_of::<(sop_world::streaming::TemporaryGpu,sop_world::streaming::TemporaryCpu)>()+6*std::mem::size_of::<Box<dyn FnOnce()+Send>>();
/// Retire an already funded upload or draw without draining unrelated work.
/// Queue writes can still be pending even when this camera is never drawn.
pub(crate) fn retire_after_submission(
    renderer: &Renderer,
    gpu: sop_world::streaming::TemporaryGpu,
    cpu: sop_world::streaming::TemporaryCpu,
) {
    debug_assert!(cpu.bytes() >= RENDER_RETIRE_CPU_BYTES);
    renderer.queue.submit([]);
    renderer.queue.on_submitted_work_done(move || drop((gpu, cpu)));
}
#[derive(Clone,Copy,serde::Serialize)]
struct CpuAttempt {ticket:Ticket,rejection:sop_world::streaming::CpuRejection,headroom_before:usize}
// Added fixed typed retry metadata and the bounded two worker envelopes.
#[cfg(feature="rapier-physics")]
const POLE_NATIVE_BYTES:usize=std::mem::size_of::<crate::native_wire_poles::State>()+std::mem::size_of::<crate::native_lamp_posts::State>();
#[cfg(not(feature="rapier-physics"))]
const POLE_NATIVE_BYTES:usize=0;
/// Ground relief/sky-view atlas slots: the 49 resident pages, the one R1
/// replacement page that coexists with its old page, and one spare.
pub(crate) const GROUND_RELIEF_CAPACITY:u32=51;
// Profile selection is retained with this Cache through map/reset/recovery.
// The render atlas and Rapier keep their independent 49-owner bounds.
// During arrival, origin support and a new 16-world destination query
// can coexist until the population transaction publishes.
// These are metadata slots only. Payloads still need full Cache byte credit.
const CITY_SUPPORT_HALF: f64 = 8.;
pub(crate) const CPU_WORLDS:usize=sop_world::streaming::NATIVE_CPU_WORLDS;
const _: () = assert!(CPU_WORLDS == crate::native_physics_main::SOURCE_CHUNKS + 2 * 16);
const PARKING_SOURCE_CLAIM_BYTES:usize=std::mem::size_of::<parking_window::Window>()+2*std::mem::size_of::<Option<Ticket>>() + std::mem::size_of::<[Option<Ticket>;49]>();
type FloorJoin = Option<(Ticket, tokio::task::JoinHandle<()>)>;
type MedicalPages = std::cell::RefCell<Option<ServicePages>>;
const CPU_ADMISSION_BYTES:usize=std::mem::size_of::<MedicalPages>()+std::mem::size_of::<FloorJoin>()+std::mem::size_of::<placement::Trial>()+std::mem::size_of::<returned_donors::Returns>()+std::mem::size_of::<crate::native_touch_timetable::State>()+std::mem::size_of::<cold_donors::Donors>()+std::mem::size_of::<crate::native_overhead_zoom::State>()+crate::native_foot_shade::PROOF_BYTES+std::mem::size_of::<gpu_profile::Profile>()+std::mem::size_of::<gpu_profile::Governor>()+sop_render::hero_sky::CPU_BYTES+r1_upgrade::UPGRADE_CPU_BYTES+PARKING_SOURCE_CLAIM_BYTES+sop_render::HUD_PLACEMENT_CPU_BYTES+sop_render::mission_portraits::SLOT_CPU_BYTES+std::mem::size_of::<crate::native_mission_portraits::State>()+std::mem::size_of::<Option<u64>>() /* same-wait scoped cancellation revision */+crate::native_cutaway::CPU_BYTES+2*std::mem::size_of::<Option<crate::native_service_gpu::Credit>>() /* current/candidate SELF credit headers */+8*std::mem::size_of::<Option<crate::native_service_gpu::Credit>>() /* Medical/Fire/Refuse/Tram current+candidate */+std::mem::size_of::<Option<crate::native_avatar_donors::GpuCredit>>()+std::mem::size_of::<Option<Box<crate::native_avatar_donors::Warm>>>()+crate::native_population_quality::CPU_BYTES+std::mem::size_of::<Option<sop_world::streaming::TemporaryCpu>>() /* R1 retirement loan header */+required_gpu::CPU_BYTES+overlay_ground::CPU_BYTES+crate::native_standing_trees::NATIVE_HEADERS+probe_interest::CPU_BYTES+crate::native_car_probe::CPU_BYTES+crate::native_view_distance::CPU_BYTES+view_distance::CPU_BYTES+sop_render::SOURCE_VIEW_PAGE_CPU_BYTES+sop_render::signal_heads::CUE_CPU_BYTES+sop_render::source_mirror::DRIVER_HEADER_CPU_BYTES+sop_render::car_probe::SHADER_CPU_BYTES+sop_render::car_probe::OFF_CPU_BYTES+sop_render::simple_people::SHADOW_CPU_BYTES+crate::native_parking_picture::HANDOFF_CPU_BYTES+crate::native_antialiasing::CPU_BYTES+sop_render::antialiasing::COLD_RECIPE_CPU_BYTES+crate::native_castle_horizon::NATIVE_HEADERS+std::mem::size_of::<Option<usize>>() /* exact required actor GPU wait */+std::mem::size_of::<Option<usize>>()+std::mem::size_of::<Option<sop_world::streaming::TemporaryGpu>>() /* independent required sign quote and unused loan */+std::mem::size_of::<usize>() /* recurring selected-cohort GPU overlap */+std::mem::size_of::<u64>() /* Source retirement readiness header/alignment */+crate::native_street_ironwork::NATIVE_HEADERS+std::mem::size_of::<Option<crate::native_police_gpu::Credit>>()+2*std::mem::size_of::<Option<crate::native_police_gpu::AirCredit>>()+sop_render::texture_resolution::POLICY_CPU_BYTES+std::mem::size_of::<String>()+4*sop_app::settings::WIDTH+4*std::mem::size_of::<u64>() /* aligned bounded Settings snapshot delta */+crate::native_render_targets::CPU_BYTES+sop_render::texture_filtering::RETAINED_CPU_BYTES+sop_render::light_fx::CPU_ALLOWANCE_BYTES+std::mem::size_of::<Option<Box<crate::native_light_fx::State>>>()+sop_render::source_wear::CPU_BYTES+sop_render::car_shade::CPU_BYTES+std::mem::size_of::<Option<sop_world::streaming::TemporaryGpu>>() +sop_render::standing_trees::LOOK_CPU_BYTES+ground_spacing::CPU_BYTES+std::mem::size_of::<crate::native_road_signs::State>()+sop_render::surface_sheen::CPU_ALLOWANCE_BYTES+sop_render::land_use::ROAD_PAINT_COORDINATOR_CPU_BYTES+sop_render::land_use::CROSSING_COORDINATOR_CPU_BYTES+sop_render::land_use::WALL_CPU_BYTES+sop_render::land_use::DEPTH_COORDINATOR_CPU_BYTES+sop_render::land_use::SPORTS_COORDINATOR_CPU_BYTES+sop_render::land_use::LATE_LAYERS_CPU_BYTES+sop_world::streaming::GPU_LEDGER_CPU_BYTES+3*std::mem::size_of::<sop_world::streaming::TemporaryGpu>()+sop_render::shadow_quality::SHADER_CPU_BYTES+crate::native_graphics_settings::INPUT_CPU_BYTES+sop_render::heavy_road::ENVIRONMENT_CPU_BYTES+sop_render::ambulance_service::ENVIRONMENT_CPU_BYTES+sop_render::fire_service::ENVIRONMENT_CPU_BYTES+sop_render::bus_service::ENVIRONMENT_CPU_BYTES+sop_render::city_cycles::ENVIRONMENT_CPU_BYTES+sop_render::charles_stone::CPU_ALLOWANCE_BYTES+sop_render::charles_statues::CPU_ALLOWANCE_BYTES+std::mem::size_of::<crate::native_charles_arches::State>()+sop_render::charles_arches::CPU_ALLOWANCE_BYTES+std::mem::size_of::<u64>() /* constructor admission alignment reserve */+sop_render::native_windows::ROOF_CPU_ALLOWANCE_BYTES+sop_render::chimney_smoke::CPU_ALLOWANCE_BYTES+sop_render::skids::CPU_ALLOWANCE_BYTES+sop_render::spray::CPU_ALLOWANCE_BYTES+std::mem::size_of::<Option<crate::native_spray::State>>()+sop_render::umbrellas::CPU_ALLOWANCE_BYTES+sop_render::umbrellas::birds::CPU_BYTES+sop_core::birds::CPU_BYTES+crate::native_markets::CPU+sop_render::umbrellas::festive::CPU+sop_world::terraces::CPU_BYTES+sop_render::umbrellas::terraces::CPU_BYTES+std::mem::size_of::<crowd_fences::Field>()+local_mist::CPU_BYTES+sop_render::local_mist::CPU_BYTES+std::mem::size_of::<Option<sop_world::streaming::Replacement>>()+CPU_WORLDS*std::mem::size_of::<Option<Ticket>>() +sop_render::precipitation::LAMP_CPU_BYTES+ crate::native_lamp_shadows::CPU_BYTES+sop_render::lamp_shadows::CPU_BYTES+sun_shadows::BYTES+sop_render::sun_shadows::CPU_BYTES+sop_render::tram_wires::ACTOR_METADATA_BYTES+sop_render::street_lamps::POST_CPU_BYTES+sop_render::street_lamps::BANNER_CPU_BYTES+POLE_NATIVE_BYTES+std::mem::size_of::<Option<SupportRegion>>()+32*1024+32*1024 /* close shade weak-bank snapshots */+CPU_WORLDS*std::mem::size_of::<Option<sop_world::streaming::CpuRejection>>()+sop_render::ground_relief::CPU_ALLOWANCE_BYTES
    +std::mem::size_of::<Option<sop_world::streaming::TemporaryGpu>>() /* prepaid waiting actor buffer */
    +std::mem::size_of::<Option<(&'static str, usize)>>() /* last collision wait */
    +std::mem::size_of::<reclaim::Task>()
    +2*std::mem::size_of::<sop_world::streaming::RetainedPermit>()+std::mem::size_of::<u64>()+2*std::mem::size_of::<usize>()
    +2*std::mem::size_of::<sop_world::tile_job::physics_budget::WorkerBudget>()+2*std::mem::size_of::<sop_world::streaming::TemporaryCpu>() /* bounded retry recipe slots and dual completion headers */
    +4*2*std::mem::size_of::<usize>() /* at most two worker/retained Arc allocation headers */
    +download_retry::CPU_BYTES
    +8*std::mem::size_of::<Option<CpuAttempt>>()
    +std::mem::size_of::<sop_world::streaming::TemporaryCpu>()+std::mem::size_of::<Arc<sop_world::streaming::TemporaryCpu>>()
    +std::mem::size_of::<Option<sop_world::streaming::TemporaryCpu>>()
    +std::mem::size_of::<worker_pool::SourceWorkerPool>()+std::mem::size_of::<Option<Ticket>>() /* required Source-credit hold */+std::mem::size_of::<Option<Ticket>>() /* mandatory parking wire home */+std::mem::size_of::<Vec<sop_world::streaming::Demand>>()+crate::native_stream_wires::MAX_HOMES*std::mem::size_of::<sop_world::streaming::Demand>()+4*std::mem::size_of::<usize>() /* reused-phase mandatory donor demand scratch */
    +std::mem::size_of::<Option<Arc<TrackedAssets>>>()+std::mem::size_of::<TrackedAssets>()+2*std::mem::size_of::<usize>()+4096
    +51*(std::mem::size_of::<Vec<usize>>()+std::mem::size_of::<Option<usize>>()+std::mem::size_of::<Option<std::sync::Weak<World>>>());
pub struct StreamView<'a> {
    pub(crate) precredit_pages: Option<&'a ServicePages>,
    pub(crate) ambulances: &'a [crate::native_medical::Rig],
    pub eye: [f64; 2],
    pub precipitation_origin: Option<[f64; 2]>,
    /// Actual accepted overhead camera's Source load radius. None preserves
    /// the conservative stopped/transition/street image ownership contract.
    pub overhead_load: Option<([f64; 2], f64)>,
    pub photo_target: Option<([f64; 2], f64)>,
    pub load_target: Option<([f64; 2], f64)>,
    /// Optional real mission support interest, separate from actor identities
    /// and the required destination of an in-progress save restore.
    pub activity_target: Option<[f64; 2]>,
    /// Exact missing Source sight tile, required without a new physics capture.
    pub support_target: Option<[f64;2]>,
}
#[derive(Clone,Copy,PartialEq)]
enum SupportRegion { Boat([[f64;2];2]), Rider([[f64;2];2]), SourceCrowd([[f64;2];2]), SourceConsumer([[f64;2];2]) }
// One discriminant plus the same aligned four f64 values as the old two-way
// owner; adding the CPU query role does not grow this prepaid inline storage.
const _:()=assert!(std::mem::size_of::<SupportRegion>()==5*std::mem::size_of::<f64>());
impl SupportRegion { fn bounds(self)->[[f64;2];2]{match self{Self::Rider(b)|Self::Boat(b)|Self::SourceCrowd(b)|Self::SourceConsumer(b)=>b}} }
// Validate the full actual ticket/map union before changing the retained bank.
// This borrows the paid Cohort keys and needs no candidate allocation.
pub(crate) fn claim_parking_sources(cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,claimed:&mut[Option<Ticket>;49],tickets:&[Ticket])->Result<bool>{
    anyhow::ensure!(tickets.len()<=claimed.len(),"parking complete constructor home capacity");
    for (i,ticket) in tickets.iter().enumerate(){
        anyhow::ensure!(!tickets[..i].contains(ticket)&&cache.resident(ticket.tile).is_some_and(|r|r.ticket==*ticket&&r.payload.as_ref().is_some_and(|p|p.world.source_ground&&p.world.standing.is_some()&&Arc::ptr_eq(&p.world.index,index))),"parking constructor actual current Source home");
    }
    if claimed.iter().flatten().copied().eq(tickets.iter().copied()){return Ok(false);}
    claimed.fill(None);for (slot,ticket) in claimed.iter_mut().zip(tickets){*slot=Some(*ticket);}Ok(true)
}
pub struct Streaming {
    #[cfg(feature="rapier-physics")]
    pub(super) bridge_rims:Option<crate::native_bridge::Cache>,
    gpu_profile:gpu_profile::Profile,
    memory:gpu_profile::Governor,
    pub(crate) shadow_gpu:sop_world::streaming::TemporaryGpu,
    pub(crate) shadow_wait: Option<crate::native_graphics_settings::ShadowWait>,
    pub(crate) car_shade_gpu:Option<sop_world::streaming::TemporaryGpu>,
    /// A failed submission may still own Queue resources. Held until device retirement.
    pub(crate) shadow_failed_gpu:Option<sop_world::streaming::TemporaryGpu>,
    pub(crate) spray:Option<crate::native_spray::State>,
    pub(crate) light_fx:Option<Box<crate::native_light_fx::State>>,
    pub(crate) ironwork:Option<Box<crate::native_street_ironwork::State>>,
    pub(crate) umbrellas:Option<crate::native_umbrellas::State>,
    crowd_fences:crowd_fences::Field,
    local_mist:std::cell::RefCell<local_mist::State>,
    shadow_interest:std::sync::Mutex<Option<sun_shadows::ShadowInterest>>,
    passenger_ahead:PassengerAhead,
    platform_origin:Option<[f64;2]>,
    platform_tiles:Option<sop_world::streaming::NearbyTiles>,
    platform_missing:Option<TileId>,
    rider_support:Option<SupportRegion>,
    constructor_tickets:[Option<Ticket>;CPU_WORLDS],
    constructor_required:bool,
    placement:placement::Trial,
    scatter_pending:bool,
    scatter_window: Option<scatter_handoff::Handoff>,
    restore_handoff:Option<Instant>,
    load_now_target:Option<[f64;2]>,
    constructor_replacement: Option<sop_world::streaming::Replacement>,
    pub(super) close:crate::native_close_facades::State,
    pub(super) markets:crate::native_markets::Markets,
    pub(super) benches:crate::native_benches::State,
    #[cfg(feature="rapier-physics")]
    pub(super) wire_poles:crate::native_wire_poles::State,
    #[cfg(feature="rapier-physics")] pub(super) lamp_posts:crate::native_lamp_posts::State,
    pub(crate) shelter_effects:crate::native_shelter_effects::State,
    pub cache: Cache<PreparedTile>,
    required_gpu:required_gpu::State,
    pub(crate) street_vegetation:Option<crate::native_street_vegetation::State>,
    pub coverage: Arc<Coverage>,
    pub navigation: crate::navigation::Navigation,
    route_interest: crate::native_route_interest::Planner,
    mission_interest:crate::native_route_interest::Planner,
    navigation_union:crate::native_route_interest::Union,navigation_union_len:usize,
    navigation_extra:Vec<TileId>,navigation_extra_len:usize,
    _navigation_storage:sop_world::streaming::TemporaryCpu,
    navigation_attempt_epoch:Option<u64>,navigation_attempt_bytes:Option<usize>,
    route_epoch: Option<u64>,
    route_request: Option<crate::native_route_interest::Interest>,
    route_error: Option<String>,
    route_interest_error: Option<crate::native_route_interest::Error>,
    index: Arc<MapIndex>,
    source: Arc<TrackedAssets>,
    country_charge:Option<Arc<sop_world::streaming::TemporaryCpu>>,
    country_places:crate::native_country_places::State,
    built_up:crate::native_built_up::State,
    signs_requested:bool,
    road_signs:crate::native_road_signs::State,
    shell_request:sop_world::building_shell::Request,
    /// Source ground relief/sky view, requested with the seed's profile.
    pub(crate) ground_relief_request:sop_world::ground_relief::Request,
    ground_spacing:Option<sop_world::ground_quality::Spacing>,
    ground_spacing_synced:Option<u64>,
    roof_clutter:bool,
    roof_clutter_synced:Option<u64>,
    standing_request:sop_world::standing_trees::Request,
    land_use_request:sop_world::land_use::Request,
    mapped_fences_request:sop_world::mapped_fences::Request,
    static_tram_request:sop_world::static_tram::Request,
    facades: Option<Arc<TrackedAssets>>,
    landmark_assets: Option<Arc<TrackedAssets>>,
    pub(crate) view_distance:view_distance::State,
    probe_interest:probe_interest::State,
    uploads: BTreeMap<Ticket, usize>,
    #[cfg(feature="rapier-physics")]
    collision_wait: Option<(&'static str, usize)>,
    last_demand: Option<Instant>,
    required_actor_gpu_wait: Option<usize>,
    actor_gpu_revision:Option<u64>,
    reserved_actor_gpu: Option<sop_world::streaming::TemporaryGpu>,
    required_sign_gpu_wait: Option<usize>,
    reserved_sign_gpu: Option<sop_world::streaming::TemporaryGpu>,
    sign_gpu_overlap: usize,
    source_retirement_ready:bool,
    ready: bool,
    sources: Option<Arc<sop_world::tile_sources::TileSources>>,
    bin_catalogue: Option<Arc<sop_world::native_bins::Catalogue>>,
    bin_catalogue_error: Option<String>,
    _bin_catalogue_charge: Option<sop_world::streaming::TemporaryCpu>,
    joined: u64,
    charles_stone_needed: Option<bool>,
    wires: crate::native_stream_wires::State,
    wire_revision: u64,
    pub(super) shades: crate::native_foot_shade::State,
    pub(super) water:crate::native_water_jobs::State,
    _water_charge:Option<sop_world::streaming::TemporaryCpu>,
    pub(super) tram_rails:crate::native_static_tram_jobs::State,
    overlay_ground:overlay_ground::State,
    _tram_coordinators_charge:Option<sop_world::streaming::TemporaryCpu>,
    pub(super) tram_bed:crate::native_static_tram_jobs::State,
    shade_revision:u64,
    downloads: download_retry::Pending,
    wire_backpressure: Option<&'static str>,
    parking_gap:parking_window::Window,
    parking_share:Option<Ticket>,
    parking_retry:Option<Ticket>,
    parking_wire_home:Option<Ticket>,
    parking_recipe_blocked:bool,
    parking_source_homes:[Option<Ticket>;49],
    donors:cold_donors::Donors,
    returned:returned_donors::Returns,
    pub(crate) medical_pages: MedicalPages,
    floor_join: FloorJoin,
    reclaim_job: reclaim::Task,
    physics_jobs: BTreeMap<Ticket, crate::native_physics_io::Cancel>,
    upgrades: r1_upgrade::State,
    source_epoch:u64,
    // Acquire conservative source-worker credit after restore placement. Live
    // workers retain their token; optional close work uses the same lane.
    pub(super) worker_pool: worker_pool::SourceWorkerPool,
    cpu_admission_attempts:u64,
    cpu_admission_recent:[Option<CpuAttempt>;8],
    _cpu_admission_charge:Arc<sop_world::streaming::TemporaryCpu>,
    map_scope:Option<Arc<crate::native_physics_main::MapScope>>,
}
impl Drop for Streaming {
    fn drop(&mut self) {
        self.navigation.cancel_metadata();
        self.wires.cancel_all();
        self.upgrades.cancel_worker();
        self.water.cancel_all();self.shades.cancel_all();self.tram_rails.cancel_all();self.tram_bed.cancel_all();
        for cancel in self.physics_jobs.values(){cancel.store(true,std::sync::atomic::Ordering::Release);}
    }
}
impl Streaming {
    pub fn with_countryside(mut self,base:&str,cache:Option<&str>)->Result<Self>{
        match(&self.index.countryside,cache){
            (None,None)=>{},
            (Some(extent),Some(location))=>{
                let credit=self.cache.reserve_temporary_cpu(Assets::country_source_bytes()).ok_or_else(||anyhow::anyhow!("country source transport owner exceeds actual Cache"))?;
                let source=Assets::from_prepared_country(base,location,extent.clone())?;
                self.source=Arc::new(TrackedAssets{inner:source,trace:self.source.trace.clone(),kind:"country-stream"});self.country_charge=Some(Arc::new(credit));
            }
            _=>anyhow::bail!("country source/seed receipt configuration differs"),
        }
        Ok(self)
    }
    pub fn with_dynamic_country(mut self,base:&str,archive:&str,elevation:Option<&str>)->Result<Self>{
        let extent=self.index.countryside.as_ref().ok_or_else(||anyhow::anyhow!("dynamic country seed receipt absent"))?.clone();
        let credit=self.cache.reserve_temporary_cpu(Assets::country_source_bytes_dynamic()).ok_or_else(||anyhow::anyhow!("dynamic country transport owner exceeds actual Cache"))?;
        let credit=Arc::new(credit);let source=Assets::from_dynamic_country(base,archive,elevation,extent,credit.clone(),&self.cache)?;
        self.source=Arc::new(TrackedAssets{inner:source,trace:self.source.trace.clone(),kind:"country-dynamic"});self.country_charge=Some(credit);
        Ok(self)
    }
    pub fn built_up_status(&self,point:[f64;2])->serde_json::Value{
        use sop_world::ambience_spatial::Beyond;
        let mut value=self.built_up.status(self.navigation.revision());value["ready"]=self.built_up_ready().into();
        value["sample"]=match self.built_up_at(point[0],point[1]){
            Beyond::BuiltUp(f)=>serde_json::json!({"point":point,"kind":"owned_building_area","fraction":f,"beyond":f*0.01}),
            Beyond::CheckedSourceAbsent=>serde_json::json!({"point":point,"kind":"source_map_key_absent","fraction":0.,"beyond":0.}),
            Beyond::Missing=>serde_json::json!({"point":point,"kind":"foreign_or_invalid"})
        };value
    }
    pub fn built_up_ready(&self)->bool{self.built_up.ready(self.navigation.revision())}
    pub fn built_up_at(&self,x:f64,y:f64)->sop_world::ambience_spatial::Beyond{self.built_up.at(&self.index,x,y)}
    pub fn built_up_busy(&self,x:f64,y:f64)->Result<f64,sop_core::network::NetworkError>{
        use sop_world::ambience_spatial::Beyond;
        if !self.built_up.ready(self.navigation.revision()){return Err(sop_core::network::NetworkError::Limit("built-up publication readiness"));}
        match self.built_up_at(x,y){Beyond::BuiltUp(v)=>Ok(v*0.01),Beyond::CheckedSourceAbsent=>Ok(0.),Beyond::Missing=>Err(sop_core::network::NetworkError::Limit("built-up publication readiness"))}
    }
    pub fn request_country_place(&mut self, epoch: u64, point: [f64;2]) {
        self.country_places.request(crate::native_country_places::Query{epoch,at:point});
    }
    pub fn country_place(&self,p:[f64;2])->Option<&str>{self.country_places.at(p)}
    pub fn complete_country_places(&mut self,done:crate::native_country_places::Finished){self.country_places.complete(done,&self.index);}
    pub fn countryside_status(&self)->serde_json::Value{
        self.index.countryside.as_ref().map_or_else(||serde_json::json!({"requested":false}),|c|serde_json::json!({"requested":true,"profile":c.recipe().profile,"daily":c.dynamic_source().and_then(|d|d.daily.as_ref()).map(|b|serde_json::json!({"build":b.key(),"attribution":b.attribution()})),"source_digest":sop_world::countryside::hex(c.digest()),"tiles":c.recipe().records.iter().map(|t|t.tile).collect::<Vec<_>>(),"retained_bytes":c.retained_bytes().ok(),"transport_credit":self.country_charge.as_ref().map(|c|c.bytes()),"base_area":self.index.area,"base_size":self.index.size,"base_origin":self.index.origin,"country_size":c.size(),"dynamic":c.dynamic_source().is_some(),"generation_phase_bytes":sop_world::countryside::memory::WORKING_BYTES,"generation_max_with_loan":sop_world::countryside::memory::MAX_WORKING_BYTES,"places":self.country_places.status(),"built_up":self.built_up.status(self.navigation.revision())}))
    }
    fn poles_cpu_wait(&self)->bool{
        #[cfg(feature="rapier-physics")] {self.wire_poles.preparation_cpu_bytes().is_some()||self.wire_poles.waiting_source()||self.lamp_posts.preparation_cpu_bytes().is_some()||self.lamp_posts.waiting_source()}
        #[cfg(not(feature="rapier-physics"))] {false}
    }
    pub fn enable_landmarks(&mut self,location:&str,trace:Arc<Trace>)->Result<()> {
        anyhow::ensure!(location.len()<=4096,"landmark asset location metadata bound");
        self.landmark_assets=Some(Arc::new(TrackedAssets{inner:Assets::new(location)?,trace,kind:"landmark"}));Ok(())
    }
    pub(crate) fn parking_should_yield(&self)->bool{self.required_source_cpu_wait()||self.worker_pool.priority()}
    pub(crate) fn parking_cpu_donor_should_yield(&self,held_fixed:bool,paused_parking:bool)->bool{worker_pool::yield_parking_for_cpu_donor(&self.cache,held_fixed,paused_parking)}
    pub(crate) fn start_poster_spare(&self)->bool{
        !self.memory.pressure() && !self.actor_gpu_waiting() && self.shadow_wait.is_none()
            && !self.required_source_cpu_wait()
            && self.cache.gpu_limit().saturating_sub(self.cache.counts().gpu_bytes)
                >= sop_render::start_poster::GPU_BYTES
    }
    pub(crate) fn parking_cache_spare(&self) -> bool {
        !self.memory.pressure() && self.cache.cpu_headroom() >= sop_world::tile_job::physics_budget::WORKER_BYTES
    }
    pub(crate) fn parking_source(&self)->Assets{self.source.inner.clone()}
    pub(crate) fn service_source(&self)->Assets{self.source.inner.clone()}
    // Observe the actual first refusal, never replay a predicate. The later
    // r2_parking_transition after=None marks gate release, not this loan grant.
    pub(crate) fn parking_credit(&mut self, ticket: Ticket, bytes: usize, live: bool, physics_jobs: usize, stamp: (u32,u64)) -> Option<Arc<sop_world::streaming::TemporaryCpu>> {
        static ENABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let trace = live && *ENABLE.get_or_init(|| std::env::var("SOP_NATIVE_PARKING_TRACE").as_deref() == Ok("1"));
        let snapshot = trace.then(|| (self.worker_pool.parking_snapshot(), self.cache.cpu_headroom()));
        let mut quote = None;
        let result = self.parking_decision(ticket, bytes, live, physics_jobs, &mut quote);
        // Only a live refusal on the shared lane requests a retry. The normal
        // parking path must still revalidate all inputs and pay for its worker.
        self.parking_retry = (live && matches!(&result, Err("pool_busy"))
            && self.parking_wire_priority() == Some(ticket)).then_some(ticket);
        if live && result.is_ok() && parking_window::gap_enabled() {
            self.parking_gap.granted(Instant::now(),[ticket.tile.0,ticket.tile.1]);
        }
        if let Some(((busy, required, constructor, bootstrap, lent_bytes, optional), headroom_before)) = snapshot {
            type Key = (u32, Ticket, &'static str, Option<Ticket>, Option<Ticket>);
            thread_local! {
                static LAST: std::cell::Cell<(Option<Key>, u16)> = const { std::cell::Cell::new((None, 0)) };
            }
            let (last, count) = LAST.get();
            let (epoch, frame) = stamp;
            let mut jobs = self.physics_jobs.keys().copied();
            let donor = jobs.next();
            let second = jobs.next();
            let reason = result.as_ref().err().copied().unwrap_or("granted");
            let key = (epoch, ticket, reason, donor, second);
            // Grants only close the same observed denial. A superseding ticket
            // is not evidence that the earlier request received a permit.
            let paired = last.is_some_and(|k| (k.0, k.1) == (epoch, ticket));
            if count < 256 && last != Some(key) && (result.is_err() || paired) {
                tracing::info!(epoch, frame, ?ticket, reason, ?donor, ?second,
                    ordinal=count+1, capped=(count==255), bytes, ?quote,
                    worker_limit=sop_world::tile_job::physics_budget::WORKER_BYTES,
                    job_limit=self.cache.job_limit(), pending=self.cache.counts().pending_jobs,
                    world_jobs=self.physics_jobs.len(), physics_jobs,
                    busy, required, constructor, bootstrap, lent_bytes, optional,
                    upgrade_running=self.upgrades.worker_running(),
                    headroom_before, headroom_after=self.cache.cpu_headroom(), "parking_credit_transition");
                LAST.set((result.is_err().then_some(key), count + 1));
            } else if result.is_ok() {
                LAST.set((None, count));
            }
        }
        result.ok()
    }

    fn parking_decision(&mut self, ticket: Ticket, bytes: usize, live: bool, physics_jobs: usize, quoted: &mut Option<usize>) -> std::result::Result<Arc<sop_world::streaming::TemporaryCpu>, &'static str> {
        if self.parking_wire_priority() != Some(ticket) { return Err("wire_priority"); }
        // Avoid bouncing the same work through the event loop for typed
        // parsing and constructor credit when the full quote fits twice.
        // Completed::retain refunds the unused balance after the worker joins.
        let full = sop_world::tile_job::physics_budget::WORKER_BYTES;
        let pressure = self.memory.pressure();
        let spare = !pressure && self.cache.cpu_headroom() >= 2 * full;
        // A full parking loan is an optimization. After a transfer it can
        // push already paid pedestrian worlds over the Auto target for one
        // frame. Keep the requested minimum and let Work quote later phases.
        let guard = live && spare && self.memory.auto_expansion()
            && std::env::var_os("SOP_PARKING_TARGET").as_deref() == Some(std::ffi::OsStr::new("1"));
        let quote = if spare && (!guard || self.memory.companion_fits(self.cache.counts(), full)) {
            bytes.max(full)
        } else {
            bytes
        };
        *quoted = Some(quote);
        let permit = if let Some((&donor, cancel)) = self.physics_jobs.iter().next() {
            if !live { return Err("not_live"); }
            if !spare { return Err(if pressure { "pressure" } else { "headroom" }); }
            if self.physics_jobs.len() != 1 { return Err("donor_count"); }
            if cancel.load(std::sync::atomic::Ordering::Acquire) { return Err("donor_cancelled"); }
            if physics_jobs != 0 { return Err("physics_jobs"); }
            if self.upgrades.active() { return Err("upgrade"); }
            if self.optional_source_jobs() != 0 { return Err("optional_source"); }
            if self.wires.pending_jobs() != 0 { return Err("wire_jobs"); }
            if self.shades.pending_jobs() != 0 { return Err("shade_jobs"); }
            if self.tram_rails.pending_jobs() != 0 { return Err("rail_jobs"); }
            if self.tram_bed.pending_jobs() != 0 { return Err("bed_jobs"); }
            if self.water.pending_jobs() != 0 { return Err("water_jobs"); }
            if self.navigation.pending_metadata_jobs() != 0 { return Err("navigation_jobs"); }
            let optional = self.parking_share==Some(donor) && !self.required_gpu.protected(donor)
                && self.memory.companion_fits(self.cache.counts(),quote);
            let result=self.worker_pool.reserve_parking_beside_donor(&self.cache, donor, quote, optional);
            if optional && result.is_ok() {
                tracing::debug!(target:"sop_native::road",?donor,?ticket,"parking used free slot");
            }
            result
        } else if live && spare && physics_jobs == 0 && self.upgrades.worker_running()
            && std::env::var_os("SOP_PARKING_DECODE").as_deref()==Some(std::ffi::OsStr::new("1"))
            && let Some(other) = self.upgrades.optional_decode(&self.cache)
            && ticket.tile != other.tile && self.source.inner.dynamic_country().is_none()
            && self.optional_source_jobs() == 0 && self.wires.pending_jobs() == 0
            && self.shades.pending_jobs() == 0 && self.tram_rails.pending_jobs() == 0
            && self.tram_bed.pending_jobs() == 0 && self.water.pending_jobs() == 0
            && self.navigation.pending_metadata_jobs() == 0 && !self.parking_should_yield()
            && self.memory.companion_fits(self.cache.counts(), quote)
        {
            let result=self.worker_pool.reserve_parking_beside_decode(&self.cache,quote);
            if result.is_ok() {
                tracing::debug!(target:"sop_native::scatter",?ticket,?other,quote,"parking beside decode");
            }
            result
        } else {
            self.worker_pool.reserve_parking(&self.cache, quote)
        };
        // Wire production has already finished here. Its smaller invoice no
        // longer describes the actual home, post snapshot and recipe worker.
        // Mark only a joined, uncharged optional upload for ordinary stale
        // retirement. The caller retries after its buffers really drop.
        if permit.is_err() {
            self.parking_credit_refused(ticket, bytes);
        } else {
            if live && spare && bytes < full {
                tracing::debug!(target:"sop_native::scatter", ?ticket, bytes, quote, guard,
                    charged=self.cache.counts().cpu_bytes, "parking loan");
            }
            self.parking_recipe_blocked = false;
        }
        permit
    }
    pub(crate) fn parking_credit_refused(&mut self, ticket: Ticket, bytes: usize) {
        if self.parking_wire_priority() == Some(ticket) && self.parking_wire_receipt(ticket).is_some() {
            if bytes > self.cache.cpu_headroom() && !self.parking_recipe_blocked {
                self.parking_recipe_blocked = true;
                self.last_demand = None;
            }
            self.upgrades.yield_for_parking_recipe(bytes, self.cache.cpu_headroom());
        }
    }
    pub(crate) fn set_parking_wire_home(&mut self,home:Option<Ticket>)->Result<()>{
        anyhow::ensure!(home.is_none_or(|t|self.cache.resident(t.tile).is_some_and(|r|r.ticket==t&&r.payload.is_some())),"parking wire actual accepted home");
        if self.parking_wire_home!=home{self.parking_wire_home=home;self.parking_retry=None;self.parking_recipe_blocked=false;self.last_demand=None;}Ok(())
    }
    pub(crate) fn set_parking_source_homes(&mut self,tickets:&[Ticket])->Result<()>{
        if claim_parking_sources(&self.cache,&self.index,&mut self.parking_source_homes,tickets)?{self.last_demand=None;}Ok(())
    }
    pub(crate) fn parking_source_home_current(&self,ticket:Ticket)->bool{
        crate::native_crowd_main::support::claimed_source_home(&self.cache,&self.parking_source_homes,ticket,|p|p.world.source_ground&&p.world.standing.is_some()&&Arc::ptr_eq(&p.world.index,&self.index))
    }
    pub(crate) fn clear_parking_source_claims(&mut self){
        let changed=self.parking_wire_home.take().is_some()||self.parking_source_homes.iter().any(Option::is_some);
        self.parking_recipe_blocked=false;
        self.parking_retry=None;
        self.parking_source_homes.fill(None);if changed{self.last_demand=None;}
    }
    fn parking_wire_priority(&self)->Option<Ticket>{self.parking_wire_home.filter(|t|self.cache.resident(t.tile).is_some_and(|r|r.ticket==*t&&r.payload.is_some()))}
    fn parking_wire_cpu_need(&self)->Result<Option<(usize,bool)>>{
        let Some(home)=self.parking_wire_priority()else{return Ok(None);};
        if self.parking_wire_receipt(home).is_some(){return Ok(None);}
        let demands=self.wires.parking_demands(&self.cache,home)?;
        if demands.iter().any(|d|self.cache.resident(d.tile).is_none_or(|r|r.payload.is_none())){return Ok(Some((self.r1_worker_budget().bytes(),true)));}
        let Some(plan)=self.wires.plan_for_parking(&self.cache,home)?else{return Ok(None);};
        let bytes=plan.temporary_bytes().checked_add(if self.source.inner.dynamic_country().is_some(){sop_world::countryside::memory::WORKING_BYTES}else{0}).ok_or_else(||anyhow::anyhow!("mandatory wire actual worker invoice"))?;
        // start_wire_job cannot enter while ANY Cache job owns its lane,
        // including a joined private replacement waiting for optional GPU.
        // Account that real exclusion even when the CPU byte quote already fits.
        Ok(Some((bytes,self.cache.counts().pending_jobs!=0)))
    }
    pub(crate) fn parking_wire_receipt(&self,ticket:Ticket)->Option<&Arc<sop_world::native_wires::Receipt>>{
        self.wires.receipt(&self.cache,ticket).or_else(||self.cache.resident(ticket.tile).filter(|r|r.ticket==ticket).and_then(|r|r.payload.as_ref()).and_then(|p|p.wires.as_ref().ok()))
    }
    pub(crate) fn cancel_city_source(&mut self){*self.medical_pages.get_mut()=None;self.prune_private(true);self.set_private_target(None);self.parking_share=None;self.parking_gap=Default::default();self.navigation.cancel_city();self.passenger_ahead=PassengerAhead::default();self.platform_tiles=None;self.platform_origin=None;self.platform_missing=None;self.rider_support=None;self.clear_parking_source_claims();}
    pub(crate) fn set_crowd_constructor_tickets(&mut self,tickets:&[Ticket],required:bool,scatter:bool,load_now_target:Option<[f64;2]>)->Result<()> {
        anyhow::ensure!(tickets.len()<=CPU_WORLDS,"Source constructor support ticket envelope");
        let mut next=[None;CPU_WORLDS];for (n,ticket) in tickets.iter().enumerate(){
            anyhow::ensure!(self.cache.resident(ticket.tile).is_some_and(|r|r.ticket==*ticket&&r.payload.is_some()),"Source constructor support owner retired");next[n]=Some(*ticket);
        }
        if self.scatter_pending != scatter {
            self.scatter_pending = scatter;
            if let Some(window) = &mut self.scatter_window {
                *window = Default::default();
            }
            self.last_demand = None;
        }
        if self.load_now_target!=load_now_target {
            // Several live placement passes follow the private save roster.
            // Bridge that gap using only already paid floors. A new restore
            // supersedes the handoff, even if the old pass never started.
            self.restore_handoff=load_now_target.is_none().then(Instant::now);
            self.load_now_target=load_now_target;
            self.last_demand=None;
        }
        if next!=self.constructor_tickets||required!=self.constructor_required{self.constructor_tickets=next;self.constructor_required=required;self.last_demand=None;}
        // sync_support has consumed the opaque transfer, or the real cold
        // lifetime has ended. A subsequent publication may now hand off again.
        self.constructor_replacement = None;
        Ok(())
    }
    pub(crate) fn crowd_constructor_replacement(
        &self,
    ) -> Option<&sop_world::streaming::Replacement> {
        self.constructor_replacement.as_ref()
    }
    pub(crate) fn set_boat_support(&mut self, bounds:[[f64;2];2]) {
        self.set_support_region(Some(SupportRegion::Boat(bounds)));
    }
    pub(crate) fn set_rider_support(&mut self, bounds:Option<[[f64;2];2]>) {self.set_support_region(bounds.map(SupportRegion::Rider));}
    pub(crate) fn set_consumer_support(&mut self,bounds:[[f64;2];2]){self.set_support_region(Some(SupportRegion::SourceConsumer(bounds)));}
    #[cfg(feature="rapier-physics")]
    pub(crate) fn consumer_support(&self)->Option<[[f64;2];2]>{match self.rider_support{Some(SupportRegion::SourceConsumer(bounds))=>Some(bounds),_=>None}}
    pub(crate) fn set_source_crowd_support(&mut self,bounds:[[f64;2];2]) {self.set_support_region(Some(SupportRegion::SourceCrowd(bounds)));}
    fn set_support_region(&mut self,region:Option<SupportRegion>){if self.rider_support!=region{self.rider_support=region;self.last_demand=None;}}
    pub fn navigation_route_status(&self) -> serde_json::Value {
        serde_json::json!({
            "requested":self.route_request.is_some(),
            "ready":self.route_error.is_none() && self.navigation.metadata_ready(),
            "preparing":self.route_request.is_some() && self.route_error.is_none()
                && !self.navigation.metadata_ready() && self.navigation.pending_metadata_jobs()>0,
            "error":self.route_error,
            "planner":self.route_interest.status(),"mission_planner":self.mission_interest.status(),"union_tiles":self.navigation_union_len,"extra_tiles":self.navigation_extra_len,
            "metadata":self.navigation.metadata_status(),
            "from":self.route_request.as_ref().map(|r|r.from),
            "goal":self.route_request.as_ref().map(|r|r.goal),
        })
    }
    pub fn cancel_navigation(&mut self) {

        let _ = self.route_interest.reconcile(&self.coverage, None);
        let _ = self.mission_interest.reconcile(&self.coverage,None);self.navigation_union_len=0;self.navigation_extra_len=0;self.navigation_attempt_epoch=None;self.navigation_attempt_bytes=None;
        self.route_epoch = None;
        self.route_request = None;
        self.route_error = None;
        self.route_interest_error = None;
        self.navigation.withdraw_metadata();
    }
    pub fn start_navigation(
        &mut self,
        runtime: &tokio::runtime::Runtime,
        proxy: &EventLoopProxy<Event>,
    ) {
        if self.built_up.waiting(){return;}
        if let Err(error) = crate::native_navigation_io::start(
            &mut self.navigation,
            self.source.clone(),
            runtime,
            proxy,
        ) {
            self.route_error = Some(format!("navigation worker: {error:#}"));
        }
    }
    pub fn complete_navigation(&mut self, finished: crate::navigation::MetadataFinished) {
        if let Err(error) = self.navigation.complete_metadata(finished) {
            self.route_error = Some(format!("navigation completion: {error:#}"));
        }
    }
    pub fn navigation_worker_failed(&mut self, key: crate::navigation::MetadataKey, error: String) {
        if let Err(error) = self.navigation.metadata_worker_failed(key, error) {
            self.route_error = Some(format!("navigation worker completion: {error:#}"));
        }
    }
    #[allow(dead_code,reason="Legacy single-interest wrapper preserves ordinary callers")]
    pub fn update_navigation(
        &mut self,
        epoch: u64,
        from: [f64; 2],
        goal: Option<[f64; 2]>,
        runtime: &tokio::runtime::Runtime,
        proxy: &EventLoopProxy<Event>,
    ) {
        if self.navigation_extra_len!=0 {
            self.navigation_extra_len=0;
            self.navigation_attempt_epoch=None;
        }
        self.update_navigation_with_interests(epoch,from,goal,false,None,runtime,proxy)
    }
    /// Use the already charged union scratch, then copy only a complete,
    /// changed service request. The accepted graph remains untouched on error.
    pub fn stage_city_interests(&mut self,tiles:impl Iterator<Item=TileId>)->Result<()> {
        let next=self.navigation_union.collect_tiles(tiles)?;
        anyhow::ensure!(next.len()<=self.navigation_extra.len(),"combined service metadata exceeds {} tiles",self.navigation_extra.len());
        if self.navigation_extra[..self.navigation_extra_len]!=*next {
            self.navigation_extra[..next.len()].copy_from_slice(next);
            self.navigation_extra_len=next.len();
            self.navigation_attempt_epoch=None;
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update_navigation_with_interests(&mut self,epoch:u64,from:[f64;2],goal:Option<[f64;2]>,pending_pick:bool,mission:Option<[f64;2]>,runtime:&tokio::runtime::Runtime,proxy:&EventLoopProxy<Event>){
        // The real Main scene epoch is also the regular Source replacement
        // epoch; navigation goal readiness is not its identity authority.
        self.source_epoch=epoch;
        self.route_request=goal.or(mission).map(|goal|crate::native_route_interest::Interest{epoch,from,goal});
        let a=self.route_interest.reconcile_goal(&self.coverage,goal.map(|goal|crate::native_route_interest::Interest{epoch,from,goal}),pending_pick);
        let b=self.mission_interest.reconcile(&self.coverage,mission.map(|goal|crate::native_route_interest::Interest{epoch,from,goal}));
        if self.route_epoch.is_some_and(|old|old!=epoch){self.navigation.cancel_metadata();self.route_epoch=None;}
        let changed=match(a,b){(Ok(a),Ok(b))=>a||b,(Err(error),_)|(_,Err(error))=>{self.navigation_attempt_epoch=None;self.route_interest_error=Some(error);self.route_error=Some(format!("navigation interest: {error:?}"));return;}};
        self.route_interest_error=None;
        // A held topology cannot be replaced. Leave the input dirty even
        // when the same byte usage survives the last held tick.
        if self.navigation.city_is_held(){self.navigation_attempt_epoch=None;return;}
        let input_changed=changed||self.navigation_attempt_epoch!=Some(epoch);
        let usage=self.navigation.drive.budget().usage().bytes;
        if !input_changed && self.route_error.is_some() && self.navigation_attempt_bytes==Some(usage){return;}
        if input_changed || self.route_error.is_some(){
            self.navigation_attempt_epoch=Some(epoch);self.navigation_attempt_bytes=Some(usage);
            let wanted=match self.navigation_union.collect([
                self.route_interest.tiles(),self.mission_interest.tiles(),&self.navigation_extra[..self.navigation_extra_len],
            ]) {
                Ok(tiles)=>tiles,
                Err(error)=>{self.route_error=Some(format!("combined navigation interest: {error}"));return;}
            };
            let len=wanted.len();
            if len==0{self.navigation.withdraw_metadata();self.route_epoch=None;self.navigation_union_len=0;self.navigation_extra_len=0;self.route_error=None;return;}
            if let Err(error)=self.navigation.reconcile_metadata(self.index.clone(),epoch,wanted){self.route_error=Some(format!("navigation interest admission: {error:#}"));return;}
            self.navigation_union_len=len;self.route_epoch=Some(epoch);
        }
        self.route_error=None;self.start_navigation(runtime,proxy);
    }
    pub fn signs_requested(&self)->bool{self.signs_requested}
    pub(crate) fn retire_held_prop_owners(&mut self, epoch:u64, physics:&crate::native_physics_main::State)->Result<()> {
        anyhow::ensure!(!physics.has_scene(),"fresh prop retirement requires the real Scene to be gone");
        self.benches.retire_for_held_start(epoch)?;
        self.road_signs.retire_for_held_start(epoch)?;
        Ok(())
    }
    pub fn signal_delta(&self,epoch:u64,physics:&crate::native_physics_main::State,id:u32)->Result<Option<[[f64;4];4]>> {
        self.road_signs.signal_delta(epoch,physics,id)
    }
    pub fn stop_post_pose(&self,epoch:u64,physics:&crate::native_physics_main::State,key:u32)->Result<Option<crate::native_stop_bank::Mount>>{
        self.road_signs.stop_pose(epoch,physics,key)
    }
    pub fn road_signs_status(&self,renderer:Option<&Renderer>)->serde_json::Value{let mut status=self.road_signs.status(&self.cache,renderer);status["recurring_overlap_bytes"]=serde_json::json!(self.sign_gpu_overlap);status["actor_gpu_wait_bytes"]=serde_json::json!(self.required_sign_gpu_wait);status["reserved_actor_gpu_bytes"]=serde_json::json!(self.reserved_sign_gpu.as_ref().map(sop_world::streaming::TemporaryGpu::bytes));status}
    #[allow(clippy::too_many_arguments,reason="Same Source epoch/Cache/Scene and exact unpublished picture scope")]
    pub fn update_road_signs(&mut self,epoch:u64,physics:&mut crate::native_physics_main::State,renderer:&mut Renderer,runtime:&tokio::runtime::Runtime,walker:Option<[f64;2]>,street:bool,preview:bool,stops:Option<crate::native_stop_bank::StopPosts<'_>>,signals:Option<&crate::native_signal_placement::State>)->Result<()>{
        let before=self.required_sign_gpu_wait;
        let result=self.road_signs.update(epoch,&self.cache,renderer,runtime,physics,walker,street,preview,stops,signals,&mut|bytes,future|reserve_sign_gpu_for(&self.cache,&mut self.required_sign_gpu_wait,&mut self.reserved_sign_gpu,&mut self.sign_gpu_overlap,bytes,future));
        if before!=self.required_sign_gpu_wait{self.last_demand=None;}
        #[cfg(feature="rapier-physics")] if !preview {physics.hold_sign_posts(!self.road_signs.props_ready()||!physics.post_sources_initialized(epoch)?);}
        self.road_signs.error=result.as_ref().err().map(|e|format!("{e:#}"));
        let complete=result?;
        anyhow::ensure!(complete||!preview&&self.road_signs.props_ready(),"Source signs actual standing/physical publication pending");Ok(())
    }
    pub fn index(&self) -> &Arc<MapIndex> {
        &self.index
    }
    pub fn joined(&self) -> u64 {
        self.joined
    }
    // Slab materials are immutable for a published street. Reconsider
    // them on CPU publication, replacement or eviction. Device readiness
    // and failed funding can still retry independently of this answer.
    pub(super) fn needs_charles_stone(&mut self) -> bool {
        *self.charles_stone_needed.get_or_insert_with(|| {
            self.cache.residents().filter_map(|r| r.payload.as_ref()).any(|p| {
                p.chunks.iter().any(|c| c.material == sop_world::MaterialFamily::CharlesStone)
            })
        })
    }
    pub fn geometry_changed(&mut self) {
        self.charles_stone_needed = None;
        self.built_up.changed();
        self.joined = self
            .joined
            .checked_add(1)
            .expect("world revision exhausted");
    }
    fn sound_at(
        &self,
        x: f64,
        y: f64,
    ) -> Result<&sop_world::sound_surface::PreparedTile, sop_world::sound_surface::Error> {
        use sop_world::sound_surface::{Error, Missing};
        let tile = self
            .coverage
            .at([x, y])
            .and_then(|id| self.cache.resident(id))
            .and_then(|r| r.payload.as_ref())
            .ok_or(Error::Missing(Missing::Tile))?;
        tile.sound
            .as_ref()
            .map_err(|_| Error::Missing(Missing::Preparation))
    }
    pub fn foot_surface(
        &self,
        x: f64,
        y: f64,
        level: i32,
        support_ready: bool,
    ) -> Result<sop_world::sound_surface::Footing, sop_world::sound_surface::Error> {
        self.sound_at(x, y)?
            .foot_surface(x, y, level, support_ready)
    }
    pub fn passage_at(&self, x: f64, y: f64) -> Result<bool, sop_world::sound_surface::Error> {
        self.sound_at(x, y)?.passage_at(x, y)
    }
    pub fn sound_probe(
        &self,
        x: f64,
        y: f64,
        level: i32,
        support_ready: bool,
    ) -> serde_json::Value {
        let tile = self
            .coverage
            .at([x, y])
            .and_then(|id| self.cache.resident(id))
            .and_then(|r| r.payload.as_ref());
        let Some(tile) = tile else {
            return serde_json::json!({"ready":false,"error":"sound tile is not resident"});
        };
        match &tile.sound {
            Ok(sound) => {
                let footing = sound.foot_surface(x, y, level, support_ready);
                let passage = sound.passage_at(x, y);
                serde_json::json!({"ready":true,"footing":footing.as_ref().ok(),"footing_error":footing.err().map(|e|format!("{e:?}")),"passage":passage.as_ref().ok(),"passage_error":passage.err().map(|e|format!("{e:?}")),"bytes":sound.retained_bytes()})
            }
            Err(error) => serde_json::json!({"ready":false,"error":error}),
        }
    }
    pub fn sound_status(&self) -> serde_json::Value {
        let tiles = self
            .cache
            .residents()
            .filter_map(|r| r.payload.as_ref().map(|p| (r.ticket, &p.sound)));
        let mut ready = 0;
        let mut bytes = 0;
        let mut errors = Vec::new();
        for (ticket, sound) in tiles {
            match sound {
                Ok(sound) => {
                    ready += 1;
                    bytes += sound.retained_bytes();
                }
                Err(error) => errors.push(serde_json::json!({"ticket":ticket,"error":error})),
            }
        }
        serde_json::json!({"ready_tiles":ready,"bytes":bytes,"context_known":self.sources.as_ref().is_some_and(|s|s.known()),"context_bytes":self.retained_source_bytes(),"errors":errors})
    }
    pub fn retained_source_bytes(&self) -> usize {
        self.sources
            .as_ref()
            .map_or(0, |s| s.retained_bytes() + 2 * std::mem::size_of::<usize>())
    }
    pub fn shed_status(&self)->Vec<serde_json::Value>{self.cache.residents().filter_map(|r|r.payload.as_ref().filter(|p|p.world.sheds.requested).map(|p|serde_json::json!({"ticket":r.ticket,"source_digest":p.source_digest,"counts":p.world.sheds,"ready":r.readiness,"tile_cpu_bytes":p.cpu_budget_bytes}))).collect()}
    pub fn road_paint_status(&self)->serde_json::Value{serde_json::json!({"tiles":self.cache.residents().filter_map(|r|r.payload.as_ref().filter(|p|p.world.road_paint.requested).map(|p|serde_json::json!({"ticket":r.ticket,"source_digest":p.source_digest,"readiness":r.readiness,"stats":p.world.road_paint,"cpu_bytes":p.cpu_budget_bytes}))).collect::<Vec<_>>()})}
    pub fn road_marking_status(&self)->Vec<serde_json::Value>{self.cache.residents().filter_map(|r|r.payload.as_ref().filter(|p|p.world.road_markings.requested).map(|p|serde_json::json!({"ticket":r.ticket,"source_digest":p.source_digest,"counts":p.world.road_markings,"ready":r.readiness,"tile_cpu_bytes":p.cpu_budget_bytes}))).collect()}
    pub fn sports_status(&self)->Vec<serde_json::Value>{self.cache.residents().filter_map(|r|r.payload.as_ref().filter(|p|p.world.sports.lines>0||p.world.tiles.iter().any(|t|t.metadata.areas.keys().any(|k|k.starts_with("pitch")))).map(|p|serde_json::json!({"ticket":r.ticket,"source_digest":p.source_digest,"counts":p.world.sports,"surfaces":p.land_use.as_ref().ok().and_then(Option::as_ref).map(|bank|sop_world::land_use::SPECS.iter().enumerate().filter(|(_,s)|s.name.starts_with("pitch")).map(|(i,s)|serde_json::json!({"name":s.name,"layer":i,"parts":bank.parts.iter().filter(|p|usize::from(p.layer)==i).count()})).collect::<Vec<_>>()),"ready":r.readiness,"tile_cpu_bytes":p.cpu_budget_bytes}))).collect()}
    pub fn utility_status(&self)->Vec<serde_json::Value>{self.cache.residents().filter_map(|r|r.payload.as_ref().filter(|p|p.world.utility.rows>0).map(|p|serde_json::json!({"ticket":r.ticket,"source_digest":p.source_digest,"counts":p.world.utility,"ready":r.readiness,"tile_cpu_bytes":p.cpu_budget_bytes}))).collect()}
    pub fn shelter_status(&self,particles:Option<&crate::native_fire_particles::Particles>)->serde_json::Value{serde_json::json!({"effects":self.shelter_effects.status(particles),"tiles":self.cache.residents().filter_map(|r|r.payload.as_ref().and_then(|p|p.world.shelters.as_ref().map(|s|serde_json::json!({"ticket":r.ticket,"source":s.status(),"cpu_bytes":p.cpu_budget_bytes})))).collect::<Vec<_>>()})}
    pub fn passage_status(&self)->Vec<serde_json::Value>{self.cache.residents().filter_map(|r|r.payload.as_ref().filter(|t|t.world.passages.declared>0).map(|t|serde_json::json!({"ticket":r.ticket,"readiness":r.readiness,"source":t.world.passages.status(),"source_ground":t.world.source_ground,"world_bytes":t.cpu_budget_bytes}))).collect()}
    pub fn landmark_status(&self)->serde_json::Value{serde_json::json!({"asset_source":self.landmark_assets.is_some(),"tiles":self.cache.residents().filter_map(|r|r.payload.as_ref().filter(|p|p.world.landmarks.attempted).map(|p|serde_json::json!({"ticket":r.ticket,"readiness":r.readiness,"source_ground":p.world.source_ground,"errors":p.world.landmarks.errors,"models":p.world.landmarks.replacements.iter().map(|m|serde_json::json!({"name":m.model.name,"digest":m.model.digest,"authority_home":m.home,"neighbor_grids":m.neighbors.iter().map(|n|self.landmark_neighbor_status(n)).collect::<Vec<_>>(),"parents":m.parents.len(),"solid_rows":m.solids,"partial_solid_rows":m.partial_solids,"house_rows":m.houses,"vertices":m.model.vertices.len(),"triangles":m.model.triangles.len(),"bounds":m.model.bounds,"cpu_bytes":m.retained_bytes(),"gpu_bytes":m.model.gpu_bytes(),"roof_bytes":m.model.roofs.retained_bytes(),"current_owner":m.model.owns(&self.index)})).collect::<Vec<_>>(),"cpu_bytes":p.cpu_budget_bytes}))).collect::<Vec<_>>()})}
    pub fn facade_status(&self) -> serde_json::Value {
        let mut tiles = Vec::new();
        let mut errors = Vec::new();
        for resident in self.cache.residents() {
            let Some(tile) = &resident.payload else {
                continue;
            };
            if let Some(facades) = &tile.facades {
                tiles.push(serde_json::json!({
                    "ticket":resident.ticket,"readiness":resident.readiness,
                    "groups":facades.groups().len(),"passage_excluded_fine_groups":facades.passage_excluded_groups(),"parents":facades.replacement_parents().count(),
                    "primary_triangles":facades.primary_triangles(),"kinds":facades.triangle_counts(),
                    "prepared_cpu_bytes":facades.retained_bytes(),
                    "tile_cpu_bytes":tile.cpu_budget_bytes,
                    "facade_chunks":tile.facade_chunks.len(),
                    "facade_gpu_bytes":tile.facade_chunks.iter().map(|c|c.bytes()).sum::<usize>(),
                    "stone_chunks":tile.facade_chunks.iter().filter(|c|c.family==sop_world::facade_route::FacadeFamily::Stone).count(),
                    "display_chunks":tile.facade_chunks.iter().filter(|c|c.family==sop_world::facade_route::FacadeFamily::Display).count(),
                    "atlas_chunks":tile.facade_chunks.iter().filter(|c|c.family==sop_world::facade_route::FacadeFamily::Atlas).count()
                }));
            }
            if let Ok(Some(shell))=&tile.shell {tiles.push(serde_json::json!({"ticket":resident.ticket,"readiness":resident.readiness,"source_shell":shell.stats,"source_shell_digest":shell.source_digest,"source_osm":tile.world.osm_buildings.as_ref().map(|p|p.stats),"source_roofs":tile.world.source_roof_readiness(),"roof_surface_chunks":tile.facade_chunks.iter().filter(|c|c.family==sop_world::facade_route::FacadeFamily::RoofSurface).count(),"roof_clutter_current":tile.world.render_roof_clutter,"osm_chunks":tile.facade_chunks.iter().filter(|c|c.family==sop_world::facade_route::FacadeFamily::OsmBuilding).count(),"close_source":shell.close_status(),"current_owner":shell.owns(&self.index),"shell_samples":tile.facade_chunks.iter().filter(|c|matches!(c.family,sop_world::facade_route::FacadeFamily::Shell|sop_world::facade_route::FacadeFamily::OsmBuilding)).take(32).map(|c|{let g=&c.geometry;let p=g.indices[..3].iter().map(|&i|g.vertices[i as usize].position).collect::<Vec<_>>();serde_json::json!({"point":[(p[0][0]+p[1][0]+p[2][0])/3.,(p[0][1]+p[1][1]+p[2][1])/3.,(p[0][2]+p[1][2]+p[2][2])/3.],"normal":g.vertices[g.indices[0]as usize].normal,"facade":g.attributes[g.indices[0]as usize].facade})}).collect::<Vec<_>>(),"tile_cpu_bytes":tile.cpu_budget_bytes,"facade_chunks":tile.facade_chunks.len()}));}
            if let Err(error)=&tile.shell {errors.push(serde_json::json!({"ticket":resident.ticket,"shell_error":error}));}
            if let Some(error) = &tile.facade_error {
                errors.push(serde_json::json!({"ticket":resident.ticket,"error":error}));
            }
        }
        let mut status = serde_json::json!({"requested":self.facades.is_some(),"shell_requested":self.shell_request==sop_world::building_shell::Request::Requested});
        status["tiles"] = serde_json::Value::Array(tiles);
        status["errors"] = serde_json::Value::Array(errors);
        status
    }
    pub fn bin_status(&self) -> serde_json::Value {
        let mut rows = Vec::new();
        let mut bytes = 0;
        let mut instances = 0;
        for resident in self.cache.residents() {
            let Some(tile) = &resident.payload else {
                continue;
            };
            match &tile.bins {
                Ok(Some(receipt)) => {
                    bytes += receipt.retained_bytes();
                    instances += receipt.instances().len();
                    rows.push(serde_json::json!({"ticket":resident.ticket,"ready":true,
                        "inferred_bins_benches_planters":receipt.inferred(),
                        "rows":receipt.instances().iter().map(|instance|instance.row).collect::<Vec<_>>(),
                        "bytes":receipt.retained_bytes()}));
                }
                Err(error) => rows.push(
                    serde_json::json!({"ticket":resident.ticket,"ready":false,"error":error}),
                ),
                Ok(None) => {}
            }
        }
        serde_json::json!({"profile":"source_furniture_bins",
            "requested":self.bin_catalogue.is_some()||self.bin_catalogue_error.is_some(),
            "catalogue_error":self.bin_catalogue_error,
            "catalogue_bytes":self.bin_catalogue.as_ref().map_or(0,|catalogue|catalogue.retained_bytes()),
            "mapped_kind_counts":self.bin_catalogue.as_ref().map(|c|c.mapped_counts()),
            "catalogue_rows":self.bin_catalogue.as_ref().map_or(0,|catalogue|catalogue.mapped_bins()),
            "survey_rows":self.bin_catalogue.as_ref().map_or(0,|catalogue|catalogue.survey_rows()),
            "map_scope":self.map_scope.as_ref().map(|scope|scope.status()),
            "retained_tile_bytes":bytes,"instances":instances,"tiles":rows})
    }
    #[allow(dead_code,reason="Legacy unrequested physics constructor remains available")]
    pub fn new(
        seed: PreparedTile,
        location: &str,
        facade_cache: Option<&str>,
        trace: Arc<Trace>,
    ) -> Result<Self> {
        Self::new_with_physics(seed,location,facade_cache,trace,false)
    }
    pub fn new_with_physics(
        seed:PreparedTile,location:&str,facade_cache:Option<&str>,trace:Arc<Trace>,physics:bool,
    )->Result<Self> {
        Self::new_with_physics_mode(seed,location,facade_cache,trace,physics,false)
    }
    pub fn new_with_physics_mode(
        seed:PreparedTile,location:&str,facade_cache:Option<&str>,trace:Arc<Trace>,physics:bool,r2:bool,
    )->Result<Self> {
        Self::new_with_shadow_quality(seed,location,facade_cache,trace,physics,r2,Default::default(),None)
    }
    pub(super) fn standing_gpu_allowance_bytes(&self)->u64{if self.standing_request==sop_world::standing_trees::Request::Requested{sop_render::standing_trees::GPU_ALLOWANCE_BYTES}else{0}}
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_shadow_quality(
        seed:PreparedTile,location:&str,facade_cache:Option<&str>,trace:Arc<Trace>,physics:bool,r2:bool,quality:sop_render::shadow_quality::Quality,adapter:Option<&wgpu::Adapter>,
    )->Result<Self> {
        quality.validate()?;
        let gpu_profile=gpu_profile::Profile::detect(r2,adapter);
        anyhow::ensure!(!r2||physics,"R2 Scene reservation requires physics");
        let shell_request=if seed.shell_requested{sop_world::building_shell::Request::Requested}else{Default::default()};
        // Requested exactly when the seed was (Ok(None) is the unrequested receipt).
        let ground_relief_request=if matches!(seed.ground_relief,Ok(None)){Default::default()}else{sop_world::ground_relief::Request::Requested};
        let relief_gpu=if ground_relief_request==sop_world::ground_relief::Request::Requested{usize::try_from(sop_render::ground_relief::gpu_bytes(GROUND_RELIEF_CAPACITY,seed.world.index.tile)?)?}else{0};
        let standing_request=seed.world.standing_request;let land_use_request=seed.world.land_use_request;let mapped_fences_request=seed.world.mapped_fences_request;let static_tram_request=seed.world.static_tram_request;
        let index = seed.world.index.clone();
        let markets=crate::native_markets::Markets::new(&index)?;
        let sources = seed.source_context.clone();
        let bin_catalogue = seed.bin_catalogue().cloned();
        let bin_catalogue_error = bin_catalogue
            .is_none()
            .then(|| seed.bins.as_ref().err().cloned())
            .flatten();
        let coverage = Arc::new(Coverage::new(&index));
        let mut cache = Cache::new(Budget {
            tiles: if matches!(gpu_profile,gpu_profile::Profile::FullCity(_)) { CPU_WORLDS } else { crate::native_physics_main::SOURCE_CHUNKS },
            jobs: 2,
            cpu_bytes: gpu_profile.cpu(),
            // Prepaid independent post actor buffers; tile GPU budget remains
            // a tile cache envelope, not an all-renderer memory guarantee.
            gpu_bytes: gpu_profile.bytes().checked_sub(sop_render::car_probe::OFF_GPU_BYTES as usize + sop_render::simple_people::SHADOW_GPU_ALLOWANCE_BYTES as usize + sop_render::land_use::WALL_GPU_BYTES+sop_render::land_use::SPORTS_GPU_ALLOWANCE_BYTES as usize + sop_render::land_use::LATE_LAYERS_GPU_ALLOWANCE_BYTES + sop_render::mapped_water::QUALITY_GPU_ALLOWANCE_BYTES as usize + sop_render::charles_stone::GPU_ALLOWANCE_BYTES as usize + sop_render::charles_statues::GPU_ALLOWANCE_BYTES as usize + sop_render::charles_arches::GPU_ALLOWANCE_BYTES as usize + sop_render::native_windows::ROOF_GPU_ALLOWANCE_BYTES as usize + sop_render::chimney_smoke::GPU_ALLOWANCE_BYTES as usize + sop_render::skids::GPU_ALLOWANCE_BYTES as usize + sop_render::spray::GPU_ALLOWANCE_BYTES as usize + sop_render::umbrellas::GPU_ALLOWANCE_BYTES as usize + sop_render::umbrellas::birds::GPU_BYTES + sop_render::umbrellas::terraces::GPU_BYTES + sop_render::umbrellas::festive::GPU + sop_render::local_mist::GPU_ALLOWANCE_BYTES as usize + sop_render::tram_wires::ACTOR_GPU_ALLOWANCE_BYTES as usize + sop_render::street_lamps::BANNER_GPU_ALLOWANCE_BYTES as usize + relief_gpu + if standing_request==sop_world::standing_trees::Request::Requested{(sop_render::standing_trees::GPU_ALLOWANCE_BYTES+sop_render::light_fx::GPU_ALLOWANCE_BYTES) as usize}else{0}).context("Source shadow/current world GPU envelope")?,
        })?;
        let street_vegetation=if mapped_fences_request==sop_world::mapped_fences::Request::Requested{Some(crate::native_street_vegetation::State::new(&cache)?)}else{None};
        let ironwork=if mapped_fences_request==sop_world::mapped_fences::Request::Requested{Some(Box::new(crate::native_street_ironwork::State::new(&cache)?))}else{None};
        let shadow_gpu=cache.reserve_temporary_gpu(usize::try_from(quality.gpu_allowance_bytes()).context("Source shadow GPU invoice")?).context("Source current shadow GPU reservation")?;
        // A genuine Source profile reserves its current/candidate/Queue region
        // before any page admission; no static-carve/reserve gap or cap change.
        let car_shade_gpu=if static_tram_request==sop_world::static_tram::Request::Requested{Some(cache.reserve_temporary_gpu(sop_render::car_shade::GPU_BYTES).context("Source under-car GPU reservation")?)}else{None};
        let cpu_admission_charge=Arc::new(cache.reserve_temporary_cpu(CPU_ADMISSION_BYTES).ok_or_else(||anyhow::anyhow!("tile CPU admission metadata exceeds cache budget"))?);
        let map_scope=if physics {
            Some(crate::native_physics_main::MapScope::prepare_for_mode(index.clone(),coverage.clone(),sources.clone(),
                bin_catalogue.clone().ok_or_else(||anyhow::anyhow!("R1 mapped catalogue unavailable: {:?}",bin_catalogue_error))?,&cache,r2)?)
        }else{None};
        let bin_catalogue_charge = bin_catalogue.as_ref().filter(|_|!physics)
            .map(|catalogue| {
                cache
                    .reserve_temporary_cpu(catalogue.retained_bytes())
                    .ok_or_else(|| {
                        anyhow::anyhow!("shared mapped-bin catalogue exceeds tile CPU budget")
                    })
            })
            .transpose()?;
        let tile = &seed.world.tiles[0].metadata;
        cache.reconcile([sop_world::streaming::Demand { cpu_required: false, gpu_requested: true,
            tile: sop_world::streaming::TileId(tile.i, tile.j),
            priority: 0,
            required: true,
        }])?;
        let ticket = cache.requests()[0];
        let bytes = seed.cpu_budget_bytes;
        cache.finish(ticket, Ok((seed, bytes)));
        let mut navigation = if r2{crate::navigation::Navigation::full_city(&index)?}else{crate::navigation::Navigation::default()};
        navigation.queue(ticket);
        let mut wires = crate::native_stream_wires::State::new()?;
        wires.reconcile(&cache)?;
        let water_charge=if static_tram_request==sop_world::static_tram::Request::Requested{Some(cache.reserve_temporary_cpu(crate::native_water_jobs::COORDINATOR_BYTES).ok_or_else(||anyhow::anyhow!("water coordinator CPU budget"))?)}else{None};
        let tram_coordinators_charge=if static_tram_request==sop_world::static_tram::Request::Requested{Some(cache.reserve_temporary_cpu(crate::native_static_tram_jobs::COORDINATORS_CPU_BYTES).ok_or_else(||anyhow::anyhow!("static tram coordinator cache budget"))?)}else{None};
        let shelter_effects=crate::native_shelter_effects::State::new(&cache,&index)?;
        let capacity = navigation.metadata_limit();
        let combined=navigation.combined_metadata_limit();
        let storage = 2 * crate::native_route_interest::Planner::storage_bytes(capacity)
            + capacity * std::mem::size_of::<TileId>()
            + crate::native_route_interest::Union::storage_bytes(combined)?;
        let navigation_storage = cache.reserve_temporary_cpu(storage)
            .ok_or_else(||anyhow::anyhow!("route metadata storage budget"))?;
        let tile_rows = || -> anyhow::Result<Vec<TileId>> {
            let mut rows = Vec::new();
            rows.try_reserve_exact(capacity)?;
            anyhow::ensure!(rows.capacity() == capacity, "route metadata storage capacity");
            rows.resize(capacity, TileId(0,0));
            Ok(rows)
        };
        let planner = || if r2 { crate::native_route_interest::Planner::with_limit(capacity) }
            else { crate::native_route_interest::Planner::new() };
        let mut built_up=crate::native_built_up::State::new(&index,&cache,navigation.built_up_capacity())?;
        built_up.refresh(&index,&cache,navigation.revision(),navigation.built_up_receipts())?;
        Ok(Self {
            #[cfg(feature="rapier-physics")]
            bridge_rims:if r2{Some(crate::native_bridge::Cache::new(&cache)?)}else{None},
            gpu_profile,
            memory:Default::default(),
            umbrellas:None,spray:None,light_fx:None,
            shadow_interest:std::sync::Mutex::new(None),
            crowd_fences:Default::default(),
            local_mist:std::cell::RefCell::new(local_mist::State::new()?),
            passenger_ahead:PassengerAhead::default(),
            platform_origin:None,
            platform_tiles:None,
            platform_missing:None,
            rider_support:None,
            constructor_tickets:[None;CPU_WORLDS],
            constructor_required:true,
            placement:Default::default(),
            scatter_pending:false,
            scatter_window: (std::env::var_os("SOP_SCATTER_WINDOW").as_deref()
                == Some(std::ffi::OsStr::new("1"))).then(scatter_handoff::Handoff::default),
            restore_handoff:None,
            load_now_target:None,
            constructor_replacement:None,
            ground_spacing:None,
            ground_spacing_synced:None,roof_clutter:true,roof_clutter_synced:None,
            shelter_effects,
            signs_requested:land_use_request==sop_world::land_use::Request::Requested&&sources.as_ref().is_some_and(|s|s.traffic_sign_source().is_some()),road_signs:Default::default(),
            shell_request,ground_relief_request,standing_request,land_use_request,mapped_fences_request,static_tram_request,
            cache,required_gpu:required_gpu::State::new(),
            coverage,
            navigation,
            mission_interest:planner()?,
            _navigation_storage:navigation_storage,
            navigation_union:crate::native_route_interest::Union::new(combined)?,navigation_union_len:0,navigation_extra:tile_rows()?,navigation_extra_len:0,navigation_attempt_epoch:None,navigation_attempt_bytes:None,
            route_interest: planner()?,
            route_epoch: None,
            route_request: None,
            route_error: None,
            route_interest_error: None,
            index,
            country_charge:None,
            country_places:Default::default(),
            built_up,
            source: Arc::new(TrackedAssets {
                inner: Assets::new(location)?,
                trace: trace.clone(),
                kind: "stream",
            }),
            landmark_assets: None,
            view_distance:Default::default(),probe_interest:Default::default(),
            facades: facade_cache
                .map(|location| {
                    Ok::<_, anyhow::Error>(Arc::new(TrackedAssets {
                        inner: Assets::new(location)?,
                        trace,
                        kind: "facade_cache",
                    }))
                })
                .transpose()?,
            uploads: BTreeMap::new(),
            #[cfg(feature="rapier-physics")]
            collision_wait: None,
            last_demand: None,
            required_actor_gpu_wait: None,
            actor_gpu_revision:Some(0),
            reserved_actor_gpu: None,
            required_sign_gpu_wait: None,
            reserved_sign_gpu: None,
            sign_gpu_overlap: 0,
            source_retirement_ready:true,
            ready: false,
            sources,
            bin_catalogue,
            bin_catalogue_error,
            _bin_catalogue_charge: bin_catalogue_charge,
            joined: 1,
            charles_stone_needed: None,
            wires,
            wire_revision: 1,
            shades:crate::native_foot_shade::State::new()?,close:Default::default(),markets,benches:Default::default(),
            #[cfg(feature="rapier-physics")] wire_poles:Default::default(),
            #[cfg(feature="rapier-physics")] lamp_posts:Default::default(),
            _tram_coordinators_charge:tram_coordinators_charge,
            water:crate::native_water_jobs::State::new()?,_water_charge:water_charge,
            tram_rails:crate::native_static_tram_jobs::State::new(sop_world::static_tram::Kind::Rail)?,
            overlay_ground:Default::default(),
            tram_bed:crate::native_static_tram_jobs::State::new(sop_world::static_tram::Kind::Trambed)?,
            shade_revision:u64::MAX,
            downloads: Default::default(),
            wire_backpressure: None,
            parking_gap:Default::default(),parking_share:None,
            parking_retry:None,parking_wire_home:None,parking_recipe_blocked:false,parking_source_homes:[None;49],
            donors:Default::default(),
            returned:Default::default(),
            medical_pages: Default::default(),
            floor_join: None,
            reclaim_job: None,
            physics_jobs: BTreeMap::new(),
            upgrades: Default::default(),
            source_epoch:0,
            worker_pool: Default::default(),
            cpu_admission_attempts:0,
            cpu_admission_recent:[None;8],
            _cpu_admission_charge:cpu_admission_charge,
            ironwork,street_vegetation,shadow_gpu,shadow_failed_gpu:None,shadow_wait:None,car_shade_gpu,
            map_scope,
        })
    }
    pub(crate) fn street_detail_admission_ready(&self,bytes:usize)->bool{
        if self.required_source_cpu_wait()||self.worker_pool.priority()||self.benches.preparation_cpu_bytes().is_some()||self.poles_cpu_wait()||self.rider_support.is_some_and(|region|match region{SupportRegion::Rider(b)=>!self.ready_region(b),SupportRegion::Boat(b)|SupportRegion::SourceCrowd(b)|SupportRegion::SourceConsumer(b)=>!self.source_crowd_region_ready(b)}){return false;}
        let worker=self.r1_worker_budget().bytes().saturating_sub(self.worker_pool.idle_bytes()+self.worker_pool.lent_bytes());
        bytes.checked_add(worker).is_some_and(|need|need<=self.cache.cpu_limit().saturating_sub(self.cache.counts().cpu_bytes))
    }
    pub(crate) fn reserve_street_detail_cpu(&self,bytes:usize)->Option<sop_world::streaming::TemporaryCpu>{if self.street_detail_admission_ready(bytes){self.cache.reserve_temporary_cpu(bytes)}else{None}}
    pub fn physics_map_scope(&self)->Option<&Arc<crate::native_physics_main::MapScope>>{self.map_scope.as_ref()}
    pub fn physics_tile_complete(&mut self,ticket:Ticket) {
        if self.floor_join.as_ref().is_some_and(|(t,_)| *t==ticket) { self.floor_join=None; }
        self.physics_jobs.remove(&ticket);
        self.restore_r1_worker();
    }
    fn r1_worker_budget(&self) -> sop_world::tile_job::physics_budget::WorkerBudget {
        sop_world::tile_job::physics_budget::WorkerBudget::for_facade_cache(self.facades.is_some())
    }
    fn constructor_source_bounds(&self)->Option<[[f64;2];2]> {
        match self.rider_support {Some(SupportRegion::SourceCrowd(b)) if self.constructor_required=>Some(b),_=>None}
    }
    fn constructor_source_pending(&self)->bool {
        (self.signs_requested||self.source.inner.dynamic_country().is_some())&&self.constructor_source_bounds().is_some_and(|b|self.coverage.source_support(b)
            .is_ok_and(|mut tiles|tiles.any(|t|(self.placement.target!=Some(b)||!self.placement.ready(t)) && self.cache.resident(t).is_none_or(|r|r.payload.is_none()))))
    }
    fn constructor_worker_budget(&self)->sop_world::tile_job::physics_budget::WorkerBudget {
        // Fresh requests below never apply a render-spacing override. Country
        // generation retains its existing full worker/scope recipe.
        let source_ground=self.shell_request==sop_world::building_shell::Request::Requested
            ||self.signs_requested&&self.sources.as_ref().is_some_and(|s|s.traffic_sign_source().is_some());
        worker_pool::source_budget(source_ground,false,false,self.facades.is_some(),self.source.inner.dynamic_country().is_some())
    }
    pub(crate) fn restore_r1_worker(&mut self) {
        if self.map_scope.is_some() {
            let budget=if self.worker_pool.constructor_only(){self.constructor_worker_budget()}else{self.r1_worker_budget()};
            self.worker_pool.restore_with_budget(
                &self.cache,
                !self.physics_jobs.is_empty() || self.upgrades.worker_running(),
                budget,
            );
        }
    }
    /// GPU candidates prepared under an earlier material request must publish
    /// or retire before an image-sampler transaction can start. CPU-only jobs
    /// are compatible: their later GPU preparation reads the accepted request.
    pub(super) fn filtering_quiescent(&self)->bool{self.uploads.is_empty()&&!self.upgrades.active()}
    // Check the actual demand every admitted diagnostic redraw. Otherwise
    // worker latency decides which simultaneous neighbors enter a generation.
    pub(super) fn replay_demand(&mut self) { self.last_demand = None; }

    // Only wait on work that returns via the event loop. An upgrade with
    // a candidate still needs real redraws for its GPU upload and commit.
    pub(super) fn replay_workers_busy(&self) -> bool {
        let joined = usize::from(self.upgrades.awaiting_publication(&self.cache));
        self.cache.counts().pending_jobs > joined || !self.physics_jobs.is_empty()
            || self.upgrades.worker_running() || self.optional_source_jobs() != 0
            || self.wires.pending_jobs() != 0 || self.shades.pending_jobs() != 0
            || self.tram_rails.pending_jobs() != 0 || self.tram_bed.pending_jobs() != 0
            || self.water.pending_jobs() != 0 || self.navigation.pending_metadata_jobs() != 0
    }

    pub(super) fn optional_source_jobs(&self) -> usize {
        self.close
            .pending_jobs()
            .max(self.worker_pool.optional_jobs())+self.country_places.pending()
    }
    fn r1_worker_lent(&self) -> bool {
        self.worker_pool.lent()
    }
    fn take_r1_worker(&mut self) -> Option<sop_world::streaming::TemporaryCpu> {
        self.worker_pool.take()
    }
    pub fn cpu_admission_status(&self)->serde_json::Value{
        let rows:Vec<_>=self.cache.residents().filter_map(|r|r.cpu_rejection.map(|rejection|serde_json::json!({"ticket":r.ticket,"state":r.readiness,"rejection":rejection}))).collect();
        // Failure status only: distinguish an actual required loading ticket
        // from a queued tile waiting behind an old, already-retired worker.
        let pending:Vec<_>=self.cache.residents().filter(|r|matches!(r.readiness,Readiness::Queued|Readiness::Loading)).map(|r|serde_json::json!({"ticket":r.ticket,"state":r.readiness,"required":r.required(),"cpu_required":r.cpu_required(),"gpu_requested":r.gpu_requested(),"has_payload":r.payload.is_some()})).collect();
        // Status-only detail for a real collision-ready page whose render
        // promotion holds a constructor. No frame history or new reservation.
        let coarse:Vec<_>=self.cache.residents().filter(|r|r.readiness==Readiness::Collision).filter_map(|r|r.payload.as_ref().map(|tile|serde_json::json!({
            "ticket":r.ticket,"required":r.required(),"cpu_required":r.cpu_required(),"gpu_requested":r.gpu_requested(),"gpu_reserved_bytes":r.gpu_bytes,"upload_part":self.uploads.get(&r.ticket),
            "normal_parts":tile.chunks.len(),"facade_parts":tile.facade_chunks.len(),
            "normal_max_upload_bytes":tile.chunks.iter().map(|c|c.bytes()).max().unwrap_or(0),
            "facade_max_upload_bytes":tile.facade_chunks.iter().map(|c|c.bytes()).max().unwrap_or(0),
            "land_use_max_upload_bytes":tile.land_use.as_ref().ok().and_then(Option::as_ref).and_then(|p|p.parts.iter().map(|p|p.gpu_bytes()).max()).unwrap_or(0)
        }))).collect();
        serde_json::json!({"attempts":self.cpu_admission_attempts,"cpu_world_limit":self.cache.tile_limit(),"render_world_limit":crate::native_physics_main::SOURCE_CHUNKS,"metadata_reserved_bytes":CPU_ADMISSION_BYTES,"recent":self.cpu_admission_recent,"limit_bytes":self.cache.cpu_limit(),"headroom_bytes":self.cache.cpu_headroom(),"tiles":rows,"receiver_only":self.overlay_ground.status(&self.cache),"pending_tiles":pending,"memory_plan":self.gpu_profile.evidence(),"memory_policy":self.memory,"charged_now":gpu_profile::Governor::charged(self.cache.counts(),self.gpu_profile.bytes()-self.cache.gpu_capacity()),"source_gpu_profile":self.gpu_profile.tag(),"source_gpu_profile_bytes":self.gpu_profile.bytes(),"gpu_limit_bytes":self.cache.gpu_limit(),"required_actor_gpu_wait_bytes":self.required_actor_gpu_wait,"required_sign_gpu_wait_bytes":self.required_sign_gpu_wait,"coarse_pending":coarse,"required_render_gpu":self.required_gpu_status(),"source_support":self.rider_support.map(SupportRegion::bounds),"constructor_required":self.constructor_required,"constructor_tickets":self.constructor_tickets.iter().flatten().collect::<Vec<_>>()})
    }
    pub fn physics_io_status(&self)->serde_json::Value {
        serde_json::json!({"captured_jobs":self.physics_jobs.len(),"constructor_source_pending":self.constructor_source_pending(),"scatter_pending":self.scatter_pending,"source_retirement_ready":self.source_retirement_ready,
            "idle_cook_reservation_bytes":self.worker_pool.idle_bytes(),
            "direct_cook_worker_reservation_bytes":self.worker_pool.lent_bytes(),
            "optional_source_worker_reservation_bytes":self.worker_pool.optional_bytes(),
            "shared_map_scope":self.map_scope.as_ref().map(|s|s.status()),
            "captured_worker_reservation_bytes":self.physics_jobs.len()*self.r1_worker_budget().bytes(),
            "cache_cpu_bytes_including_temporary":self.cache.counts().cpu_bytes,
            "cancelled_jobs":self.physics_jobs.values().filter(|c|c.load(std::sync::atomic::Ordering::Acquire)).count(),"upgrade":self.r1_upgrade_status(),"cpu_admission":self.cpu_admission_status()})
    }
    /// Exact actor quote retains priority until its same-cache admission succeeds.
    /// No actor allocation or page credit is waived while the Queue still owns it.
    pub(crate) fn require_actor_gpu(&mut self, bytes: Option<usize>) {
        advance_actor_revision(&mut self.actor_gpu_revision);
        if self.reserved_actor_gpu.as_ref().is_some_and(|p|Some(p.bytes())!=bytes){
            // This is an unused reservation: no GPU object has been allocated.
            self.reserved_actor_gpu=None;
        }
        if self.required_actor_gpu_wait != bytes {
            self.required_actor_gpu_wait = bytes;
            self.last_demand = None;
        }
    }
    pub(crate) fn actor_funding(&mut self)->ActorFunding<'_>{ActorFunding{cache:&self.cache,scope:&self._cpu_admission_charge,revision:&mut self.actor_gpu_revision,wait:&mut self.required_actor_gpu_wait,reserved:&mut self.reserved_actor_gpu,last:&mut self.last_demand}}
    pub(crate) fn reserve_actor_gpu(&mut self, bytes:usize)->Option<sop_world::streaming::TemporaryGpu>{
        advance_actor_revision(&mut self.actor_gpu_revision);
        let before=self.required_actor_gpu_wait;
        let credit=reserve_actor_gpu_for(&self.cache,&mut self.required_actor_gpu_wait,&mut self.reserved_actor_gpu,bytes);
        if before!=self.required_actor_gpu_wait{self.last_demand=None;}
        credit
    }
    fn actor_gpu_waiting(&self)->bool{self.required_actor_gpu_wait.is_some()||self.required_sign_gpu_wait.is_some()}
    pub(crate) fn set_source_retirement_ready(&mut self,ready:bool){self.source_retirement_ready=ready;}
    pub fn invalidate(&mut self) {
        self.last_demand = None;
    }
    // Prioritize the mandatory neighbourhood before warming the optional
    // eye tier around the seed. No render upload, constructor, Scene
    // admission or simulated tick belongs to the adapter notification.
    pub(super) fn queue_cold_view(&mut self,point:[f64;2])->Result<()> {
        if !self.signs_requested || self.source.inner.dynamic_country().is_some()
            || self.cache.residents().count()!=1 || self.cache.counts().pending_jobs!=0
            {return Ok(());}
        let seed=self.cache.residents().next().unwrap();
        if seed.payload.is_none() || self.coverage.at(point)!=Some(seed.ticket.tile){return Ok(());}
        let Some(radius)=self.memory.collision_lookahead() else{return Ok(());};
        let ring=cold_player_ring(&self.coverage,point,seed.ticket.tile,self.index(),radius,self.cache.tile_limit())?;
        if ring.len()>self.cache.tile_limit(){return Ok(());}
        if matches!(self.gpu_profile,gpu_profile::Profile::FullCity(_))&&self.map_scope.is_some(){
            self.donors.plan(&self.coverage,&self.index,&ring,point,self.cache.tile_limit(),radius);
        }
        let retired=self.cache.reconcile(ring)?;
        anyhow::ensure!(retired.is_empty(),"cold local view displaced seed");
        Ok(())
    }

    pub(super) fn pump_cold_view(&mut self,game:&sop_core::play::Game,
        physics:&mut crate::native_physics_main::State,runtime:&tokio::runtime::Runtime,
        proxy:&EventLoopProxy<Event>)->Result<()> {
        if self.memory.collision_lookahead().is_none() || !self.physics_jobs.is_empty()
            || self.cache.counts().pending_jobs!=0
            || physics.pending_jobs()!=0 || self.optional_source_jobs()!=0 {return Ok(());}
        if !self.memory.below_targets(self.cache.counts(),self.gpu_profile.bytes()-self.cache.gpu_capacity()){return Ok(());}
        // Finish the player's requested streets first. Cook their nearby
        // collision sources before speculative support for more distant
        // streets uses the remaining CPU target. The optional donors can
        // still fill idle time once the local sources are ready.
        if !self.cache.residents().any(|r| r.readiness == Readiness::Queued) {
            #[cfg(feature="rapier-physics")]
            if !self.r1_worker_lent() && !self.upgrades.active()
                && let Some(scope) = &self.map_scope
                && let Some(work) = physics.plan_initial_recipe(&self.cache,
                    crate::native_traffic::population_point(game, None), scope, self.memory.collision_cpu_target())
            {
                crate::native_physics_io::start_cook(work, runtime, proxy);
                return Ok(());
            }
            if !self.donors.more() {
                return Ok(());
            }
        }
        self.worker_pool.set_phase(false,true,false);
        self.restore_r1_worker();
        self.dispatch_world_tiles(game,crate::native_traffic::population_point(game,None),None,None,Some(physics),runtime,proxy,0,true,false,None)
    }

    fn dispatch_world_tiles(&mut self,game:&sop_core::play::Game,player:[f64;2],destination:Option<([f64;2],f64)>,
        landmark_home: Option<TileId>,
        physics:Option<&crate::native_physics_main::State>,runtime:&tokio::runtime::Runtime,
        proxy:&EventLoopProxy<Event>,external:usize,cold:bool,scatter_handoff:bool,road:Option<&sop_world::streaming::RoadAhead>)->Result<()> {
        self.downloads.poll(&mut self.cache, Instant::now());
        // Retained-capacity failures have their own requeue policy.
        // Their measured-size permit must exist before requests marks Loading.
        self.check_live_donors(Instant::now(), game, runtime);
        self.cache.requeue_cpu_capacity();
        let mut retry_permits:[Option<sop_world::streaming::RetainedPermit>;2]=[None,None];let mut retry_reserved=0;let mut retry_rows=[None;2];
        let mut permits:[Option<(Ticket,sop_world::streaming::TemporaryCpu,sop_world::tile_job::physics_budget::WorkerBudget)>;2]=[None,None];
        let mut reserved=0;
        let worker_budget=self.r1_worker_budget();
        let constructor_budget=self.constructor_worker_budget();
        let constructor_support=self.constructor_source_bounds();

        let mut idle_worker=self.take_r1_worker();
        let worker_lent=self.r1_worker_lent();
        let optional_worker=self.worker_pool.optional_jobs()!=0;
        let coverage=&self.coverage;
        // Two independent ordinary tiles may share the existing job window.
        // Never pass a capture, paid retry or country generation in the queue.
        let mut pairable=self.signs_requested && self.source.inner.dynamic_country().is_none()
            && matches!(self.gpu_profile,gpu_profile::Profile::FullCity(_))
            && !self.memory.pressure() && self.parking_wire_priority().is_none();
        let now = Instant::now();
        let driving = !cold && game.driving && destination.is_none() && !self.scatter_pending
            && !scatter_handoff && constructor_support.is_none() && self.rider_support.is_none()
            && !self.worker_pool.priority() && !self.required_source_cpu_wait() && pairable;
        static PAIR: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let floor_trial = !cold && game.driving && destination.is_none() && self.scatter_pending
            && constructor_support.is_some() && self.placement.target.is_none() && pairable
            && constructor_budget == sop_world::tile_job::physics_budget::WorkerBudget::SourceGround
            && *PAIR.get_or_init(|| std::env::var_os("SOP_LATE_FLOOR_PAIR").as_deref()==Some(std::ffi::OsStr::new("1")));
        let late = self.floor_join.as_ref().filter(|(first,job)| floor_trial && external==0
            && self.physics_jobs.len()==1 && !job.is_finished()
            && self.physics_jobs.get(first).is_some_and(|c| !c.load(std::sync::atomic::Ordering::Acquire))
            && !physics.is_some_and(|p| p.capture_required(first.tile))
            && constructor_support.is_some_and(|b|coverage.source_support(b).is_ok_and(|mut ids|ids.any(|t|t==first.tile))))
            .map(|(first,_)| *first);
        let mut joined_late=false;
        let allow_gap = driving && parking_window::gap_enabled();
        let optional_turn=self.view_distance.yield_optional(now);
        let mut tickets=self.cache.requests_along_road(external,road,|cache,ticket| {
            let pause_candidate=self.view_distance.yield_candidate(ticket.tile, now);
            let constructor=constructor_support.is_some_and(|b|coverage.source_support(b).is_ok_and(|mut tiles|tiles.any(|t|t==ticket.tile)));
            // The simulation consumes a completed scatter choice on the next
            // redraw. Keep its slot free for one turn (or the bounded trial) so an unrelated build
            // cannot occupy both source workers before the next choice.
            if scatter_handoff && !constructor
                && !physics.is_some_and(|p|p.capture_required(ticket.tile))
            {
                return false;
            }
            if !cold && !constructor
                && (pause_candidate || optional_turn)
                && !physics.is_some_and(|p|p.capture_required(ticket.tile))
                && cache.resident(ticket.tile).is_some_and(|r|!r.cpu_required() && r.cpu_rejection.is_none()
                    && (!r.required() || pause_candidate))
            {
                return false;
            }
            let worker_budget=if constructor&&!physics.is_some_and(|p|p.capture_required(ticket.tile)){constructor_budget}else{worker_budget};
            if self.upgrades.active() && cache.resident(ticket.tile).is_some_and(|r|!r.required()&&!r.cpu_required()) {return false;}
            if !physics.is_some_and(|p|p.capture_required(ticket.tile))&&!self.source.inner.needs_country_worker(ticket.tile)&&!self.signs_requested{
                if cache.resident(ticket.tile).is_none_or(|r|r.cpu_rejection.is_none()){return true;}
                if retry_reserved==retry_permits.len(){return false;}
                let Some(rejection)=cache.resident(ticket.tile).and_then(|r|r.cpu_rejection)else{return false;};
                let headroom_before=cache.cpu_headroom();
                let Some(permit)=cache.reserve_retained_retry(ticket)else{return false;};
                retry_rows[retry_reserved]=Some(CpuAttempt{ticket,rejection,headroom_before});
                retry_permits[retry_reserved]=Some(permit);retry_reserved+=1;return true;
            }
            if worker_lent || optional_worker || self.upgrades.active(){return false;}
            if !self.physics_jobs.is_empty() {
                let Some(first)=late else {return false;};
                if !constructor || reserved!=0 || physics.is_some_and(|p|p.capture_required(ticket.tile))
                    || self.source.inner.needs_country_worker(ticket.tile)
                    || !self.memory.companion_fits(cache.counts(),worker_budget.bytes()) {return false;}
                let Some(loan)=worker_pool::late_floor_pair(cache,first,ticket) else {return false;};
                permits[0]=Some((ticket,loan,worker_budget));
                reserved=1;
                joined_late=true;
                return true;
            }
            pairable &= !physics.is_some_and(|p|p.capture_required(ticket.tile))
                && !self.source.inner.needs_country_worker(ticket.tile)
                && cache.resident(ticket.tile).is_some_and(|r|r.cpu_rejection.is_none());
            if reserved!=0 {
                if reserved!=1 || !pairable || !self.memory.companion_fits(cache.counts(),worker_budget.bytes()) {return false;}
                let (prior,first,budget)=permits[0].as_ref().expect("first admitted source loan");
                // Do not fill both slots with optional scenery during a drive.
                // A required companion can still take its ordinary turn.
                if driving && [*prior,ticket].into_iter().all(|t|
                    !self.required_gpu.protected(t) && cache.resident(t.tile)
                        .is_some_and(|r|!r.cpu_required() && !r.required())) {
                    return false;
                }
                if allow_gap && [*prior,ticket].into_iter().all(|t|
                    !self.required_gpu.protected(t) && cache.resident(t.tile)
                        .is_some_and(|r|r.cpu_required() && !r.gpu_requested()))
                    && self.parking_gap.take(now,[prior.tile.0,prior.tile.1],[ticket.tile.0,ticket.tile.1])
                {
                    // Start the first job now. No later job may jump the companion.
                    pairable=false;
                    tracing::debug!(target:"sop_native::road",?prior,?ticket,"parking reserved companion slot");
                    return false;
                }
                // Background ground and prefetch tickets can both request
                // eventual GPU data. Traffic still needs the spare worker
                // when the player is on foot. Keep both slots available
                // during startup and for genuinely required render pages.
                // Keep the normal order for arrival, capture and paid retries.
                if !cold && destination.is_none() && !self.scatter_pending
                    && !scatter_handoff && constructor_support.is_none()
                    && physics.is_some_and(|p| p.has_scene() && (game.driving
                        || (self.load_now_target.is_none() && p.scripted_sequence().unwrap_or(0) > 0)))
                    && [*prior, ticket].into_iter().all(|t| cache.resident(t.tile)
                        .is_some_and(|r| !r.required()) && !self.required_gpu.protected(t))
                {
                    return false;
                }
                let Some(permit)=worker_pool::reserve_companion(cache,first,*budget,worker_budget) else {
                    pairable=false;
                    return false;
                };
                permits[1]=Some((ticket,permit,worker_budget));
                reserved+=1;
                return true;
            }
            let bounded_required=cache.resident(ticket.tile).is_some_and(|r|r.required()||r.cpu_required())
                && !physics.is_some_and(|p|p.capture_required(ticket.tile))&&!self.source.inner.needs_country_worker(ticket.tile)
                && matches!(worker_budget,sop_world::tile_job::physics_budget::WorkerBudget::SourceGround|sop_world::tile_job::physics_budget::WorkerBudget::Generated);
            if bounded_required
                && let Some(rejection)=cache.resident(ticket.tile).and_then(|r|r.cpu_rejection)
            {
                if retry_reserved==retry_permits.len(){return false;}
                let headroom_before=cache.cpu_headroom();
                let Some(retry)=worker_pool::reserve_measured_retry(cache,ticket,worker_budget,&mut idle_worker)else{return false;};
                retry_rows[retry_reserved]=Some(CpuAttempt{ticket,rejection,headroom_before});
                retry_permits[retry_reserved]=Some(retry.retained);retry_reserved+=1;
                permits[reserved]=Some((ticket,retry.worker,retry.budget));reserved+=1;return true;
            }
            if bounded_required {
                let Some((permit,budget))=worker_pool::reserve_available_worker(cache,worker_budget,&mut idle_worker)else{return false;};
                permits[reserved]=Some((ticket,permit,budget));reserved+=1;return true;
            }
            // Preserve the existing conservative capture worker overlap.
            if let Some(rejected)=cache.resident(ticket.tile).and_then(|r|r.cpu_rejection)
                && cache.cpu_headroom()<(if idle_worker.is_some(){0}else{worker_budget.bytes()}).saturating_add(rejected.needed_bytes){return false;}
            // Idle credit is lent, never reserved twice.
            let Some(permit)=idle_worker.take().or_else(||cache.reserve_temporary_cpu(worker_budget.bytes())) else{return false;};
            if permit.bytes()<worker_budget.bytes(){idle_worker=Some(permit);return false;}
            permits[reserved]=Some((ticket,permit,worker_budget));reserved+=1;
            true
        });
        if let Some(prediction)=road {
            for ticket in &tickets {
                let eta=prediction.rank(ticket.tile);
                tracing::debug!(target:"sop_native::road",tile=?ticket.tile,eta_ms=?((eta!=u16::MAX).then_some(eta)),"road queue dispatch");
            }
        }
        let mut private=[None,None];
        if cold && pairable && tickets.is_empty() && !worker_lent && !optional_worker
            && !self.upgrades.active() && self.cache.residents().all(|r|r.payload.is_some())
            && self.cache.cpu_headroom()>=3*sop_world::tile_job::physics_budget::WORKER_BYTES {
            while reserved<2 && self.donors.more(){
                let permit=if let Some((_,first,budget))=&permits[0]{
                    if !self.memory.companion_fits(self.cache.counts(),worker_budget.bytes()){break;}
                    worker_pool::reserve_companion(&self.cache,first,*budget,worker_budget)
                }else{idle_worker.take().or_else(||self.cache.reserve_temporary_cpu(worker_budget.bytes()))};
                let Some(permit)=permit.filter(|p|p.bytes()>=worker_budget.bytes())else{break};
                let Some(id)=self.donors.next()else{break};
                if physics.is_some_and(|p|p.capture_required(id)){continue;}
                let Some(job)=self.cache.claim_preparation(id,external)else{break};
                tickets.push(job.ticket());
                permits[reserved]=Some((job.ticket(),permit,worker_budget));
                private[reserved]=Some(job);
                reserved+=1;
            }
        }
        if let Some(permit)=idle_worker {self.worker_pool.give_back(permit);}
        for row in retry_rows.into_iter().flatten(){self.cpu_admission_recent[(self.cpu_admission_attempts%8)as usize]=Some(row);self.cpu_admission_attempts=self.cpu_admission_attempts.saturating_add(1); }
        let mut previous=if joined_late {
            self.floor_join.take().map(|(_,job)|job)
        } else {None};
        for (slot,ticket) in tickets.into_iter().enumerate() {
            let donor=private.get_mut(slot).and_then(Option::take);
            if !cold && donor.is_none() && self.placement.target.is_some()
                && self.placement.target==constructor_support
                && let (Some(p),Some(bounds))=(physics,constructor_support)
                && !p.capture_required(ticket.tile)
                && !retry_permits.iter().flatten().any(|r|r.ticket()==ticket)
                && let Some(funded)=permits.iter_mut().find(|p|p.as_ref().is_some_and(|(t,_,_)|*t==ticket))
                && self.can_dispatch_private(ticket,funded.as_ref().unwrap().1.bytes())
                && let Some(job)=self.cache.detach_preparation(ticket) {
                let (_,loan,_)=funded.take().unwrap();
                previous=Some(self.dispatch_placement(p,runtime,proxy,bounds,job,loan,previous.take()));
                continue;
            }
            let coverage=&self.coverage;
            let capture=physics.is_some_and(|p|p.capture_required(ticket.tile));
            let constructor=constructor_support.is_some_and(|b|coverage.source_support(b).is_ok_and(|mut tiles|tiles.any(|t|t==ticket.tile)));
            let worker_budget=if constructor&&!capture{constructor_budget}else{worker_budget};
            let source_worker=capture||self.source.inner.needs_country_worker(ticket.tile)||self.signs_requested;
            let ground_work=physics.map_or(Default::default(),|p|p.source_ground_work_profile());
            let roof_clutter=self.roof_clutter;let signs_requested=self.signs_requested;let shell_request=self.shell_request;let ground_relief_request=self.ground_relief_request;let standing_request=self.standing_request;let land_use_request=self.land_use_request;let mapped_fences_request=self.mapped_fences_request;let static_tram_request=self.static_tram_request;
            let source=self.source.clone();let index=self.index.clone();let proxy=proxy.clone();
            let sources=self.sources.clone();let catalogue=self.bin_catalogue.clone();let facades=self.facades.clone();
            let map_scope=self.map_scope.clone();
            let mut prepared=permits.iter_mut().find(|p|p.as_ref().is_some_and(|(t,_,_)|*t==ticket)).and_then(Option::take);
            // No change to demand, Scene admission or the order of the funded jobs.
            // Retain the same IR a later mandatory replacement would have to rebuild.
            let centre=[(f64::from(ticket.tile.0)+0.5)*index.tile-index.origin[0],
                        (f64::from(ticket.tile.1)+0.5)*index.tile-index.origin[1]];
            // The first streets beyond the view are often already built as
            // private parking neighbours during renderer startup. A funded
            // capture here travels with that same paid, one-shot payload.
            let cold_neighbor = cold && donor.is_some() && self.donor_room();
            // A private donor can already own exactly the collision input
            // needed here. Let the usual ticket/profile/loan checks below
            // consume it instead of launching a second identical producer.
            let captured_donor = !cold && donor.is_none() && retry_reserved == 0
                && landmark_home != Some(ticket.tile) && self.donors.captured(ticket.tile);
            // Some streets start life as CPU ground for a visible neighbour.
            // Preserve their collision input during that same build. Use the
            // existing startup and driving radii, with no new demand or upload.
            // The first scatter also visits the immediate neighbours of
            // the visible ring. If this normal constructor owns a full,
            // upgradeable loan, seal the exact input here. Do not retry
            // a smaller recipe, add a job, or fund a speculative permit.
            let opening_support = constructor && !cold && donor.is_none()
                && external == 0 && reserved == 1 && retry_reserved == 0
                && (self.load_now_target.is_some()
                    || physics.is_some_and(|p| p.scripted_sequence().unwrap_or(0) == 0));
            let local = !cold && !constructor && destination.is_none();
            let startup = local && (self.load_now_target.is_some()
                || physics.is_some_and(|p| p.scripted_sequence().unwrap_or(0) == 0));
            let local_page = self.cache.resident(ticket.tile).is_some_and(|r|
                r.gpu_requested() || (r.cpu_required() && local
                    && (startup || (game.driving && !self.scatter_pending))));
            let mut prepaid_capture = false;
            let warm=(donor.is_none() || cold_neighbor) && !capture && signs_requested && shell_request==sop_world::building_shell::Request::Requested
                && !captured_donor
                && matches!(self.gpu_profile,gpu_profile::Profile::FullCity(_))
                && physics.is_some_and(|p|p.requested())
                && source.inner.dynamic_country().is_none()
                && (cold_neighbor || self.cache.resident(ticket.tile).is_some_and(|r|r.cpu_rejection.is_none()))
                && self.memory.collision_lookahead().is_some_and(|radius|
                    worker_pool::journey_source(player, centre, index.tile, radius,
                            cold_neighbor || opening_support || (startup && local_page),
                        (local && game.driving).then_some([game.car.vx, game.car.vy]))
                    // Opening support can become an actor's road much later,
                    // just like parking donors. Use the same narrow departure
                    // projection only on an already scheduled constructor.
                    || (cold_neighbor || opening_support) && worker_pool::departure_source(
                        player, centre, index.tile, radius,
                        if game.driving { game.car.h } else { game.walker.h })
                    // Placement requests precede the wider startup cohort.
                    // Keep the live view and cap speculative collision work
                    // at the smaller of the placement and accepted view radii.
                    || destination.is_some_and(|(point, limit)|
                        worker_pool::near_source(point,centre,index.tile,radius.min(limit))))
                && prepared.as_mut().is_some_and(|(_,permit,budget)| {
                    if worker_pool::fund_lookahead(&self.cache,permit,budget,self.r1_worker_budget(),opening_support) {
                        return true;
                    }
                    // A separately paid projection cannot consume this tile's
                    // capture allowance. Retain the single world, job-window
                    // and follow-up worker guarantees under the small budget.
                    let projection_only = external == 1
                        && self.tram_rails.pending_jobs() + self.tram_bed.pending_jobs()
                            + self.shades.pending_jobs() + self.water.pending_jobs() == 1;
                    // A running collision lookahead owns its entire quote.
                    // A single funded city job beside it can still retain
                    // its own collision input on join, exactly as with shade.
                    let paid_shape = external == 1 && physics.is_some_and(|p| p.cooking_ahead());
                    prepaid_capture = donor.is_none() && !constructor
                        && (external == 0 || projection_only || paid_shape)
                        && reserved == 1 && retry_reserved == 0 && self.physics_jobs.is_empty()
                        && local_page
                        && worker_pool::prepaid_capture(&self.cache, permit, *budget);
                    prepaid_capture
                });
            tracing::debug!(target:"sop_native::residency", ?ticket, capture, warm, cold, startup,
                local_page, constructor, opening_support, prepaid_capture, captured_donor, external, reserved, retry_reserved,
                live_drive=driving, active=game.driving, protected=self.required_gpu.protected(ticket),
                visual=self.cache.resident(ticket.tile).is_some_and(|r| r.gpu_requested()),
                needed=self.cache.resident(ticket.tile).is_some_and(|r| r.required()),
                cpu=self.cache.resident(ticket.tile).is_some_and(|r| r.cpu_required()),
                headroom=self.cache.cpu_headroom(), budget=?worker_budget, "tile recipe");
            let worker_budget=prepared.as_ref().map_or(worker_budget,|(_,_,budget)|*budget);
            let permit=prepared.map(|(_,permit,_)|Arc::new(permit));
            anyhow::ensure!(source_worker==permit.is_some(),"Source worker reservation mismatch");
            anyhow::ensure!(permit.as_ref().is_none_or(|p|p.bytes()>=worker_budget.bytes()),"R1 capture recipe not reserved");
            let retry_permit=retry_permits.iter_mut().find(|p|p.as_ref().is_some_and(|p|p.ticket()==ticket)).and_then(Option::take).map(Arc::new);
            let retry_scope=retry_permit.as_ref().map(|_|self._cpu_admission_charge.clone());
            let cancel=source_worker.then(||Arc::new(std::sync::atomic::AtomicBool::new(false)));
            if let Some(cancel)=&cancel {self.physics_jobs.insert(ticket,cancel.clone());}
            // The destination can otherwise require a complete second World
            // just to install a placed model. Only use the funded warm job
            // when all offers use independent placement, never donor grids.
            let initial_models = self.landmark_assets.as_ref().filter(|_| {
                warm && landmark_home == Some(ticket.tile)
                    && sources.as_ref().is_some_and(|s| s.landmark_entries(ticket.tile)
                        .is_ok_and(|mut entries| {
                            let mut home = false;
                            entries.all(|entry| {
                                home |= entry.home == Some(ticket.tile);
                                entry.placed && entry.face.is_none()
                            }) && home
                        }))
            }).cloned();
            let staged=if !cold && !capture && !warm && retry_permit.is_none(){
                permit.as_ref().and_then(|loan|{
                    let staged=self.donors.take(ticket.tile,ground_work,&index,loan);
                    if !returned_donors::enabled() || self.source.inner.dynamic_country().is_some(){return staged}
                    if returned_donors::people() {
                        // Only CPU-only placement jobs seed this cache. A later
                        // ordinary request may consume the same complete preparation.
                        // Captures, lookahead and retry permits were excluded above.
                        if staged.is_none() && donor.is_none() && signs_requested
                            && !self.memory.pressure() && physics.is_some_and(|p| p.requested())
                            && self.cache.resident(ticket.tile).is_some_and(|r| r.cpu_rejection.is_none())
                        {
                            let seed = self.scatter_pending && constructor
                                && self.cache.resident(ticket.tile).is_some_and(|r|
                                    r.cpu_required() && !r.gpu_requested());
                            if seed {
                                self.returned.mark(ticket,ground_work,&self.cache);
                            }
                            let reuse = self.returned.take(ticket,ground_work,&index,loan)
                                .filter(|p| p.world.render_roof_clutter == roof_clutter);
                            if reuse.is_some() && !seed {
                                tracing::debug!(target:"sop_native::scatter", ?ticket, constructor,
                                    "ordinary tile reuse");
                            }
                            return reuse;
                        }
                        return staged;
                    }
                    if staged.is_some() {
                        self.returned.mark(ticket,ground_work,&self.cache);
                        return staged;
                    }
                    if self.scatter_pending && constructor && !self.memory.pressure() {
                        return self.returned.take(ticket,ground_work,&index,loan);
                    }
                    None
                })
            }else{None};
            if driving && parking_window::share_enabled() && !capture && !warm && !constructor
                && donor.is_none() && retry_permit.is_none() && staged.is_none()
                && !self.required_gpu.protected(ticket)
                && self.cache.resident(ticket.tile).is_some_and(|r|!r.cpu_required()&&!r.required())
            {
                self.parking_share=Some(ticket);
            }
            let scratch = if source_worker && staged.is_none() {
                source.inner.country_scratch(&self.cache, ticket.tile)
            } else { None };
            // The worker still builds the ordinary collision, navigation,
            // furniture and paint data in the same order. Only the final
            // land mesh can wait. Never defer a donor, capture or shared page.
            let remote = |point| coverage.at(point).is_some_and(|home|
                home.0.abs_diff(ticket.tile.0).max(home.1.abs_diff(ticket.tile.1)) > 3);
            let defer_land = self.scatter_pending && constructor && !cold && !capture && !warm
                && donor.is_none() && staged.is_none() && retry_permit.is_none()
                && physics.is_some_and(|p|p.requested()) && signs_requested
                && land_use_request == sop_world::land_use::Request::Requested
                && source.inner.dynamic_country().is_none()
                && self.parking_wire_priority().is_none() && !self.memory.pressure()
                && remote(player) && destination.is_none_or(|(point,_)|remote(point))
                && self.cache.resident(ticket.tile).is_some_and(|r| r.cpu_required() && !r.gpu_requested())
                && std::env::var_os("SOP_DEFER_PEDESTRIAN_LAND").as_deref()==Some(std::ffi::OsStr::new("1"));
            // The extended bank only replaces the final land mesh. A funded
            // lookahead still builds its own physics and all shared support.
            // Mandatory captures and retries stay on the original path.
            let extended_land = self.scatter_pending && std::env::var_os("SOP_LAND_EXTENDED")
                .as_deref() == Some(std::ffi::OsStr::new("1"));
            let land_trial = self.scatter_pending && !cold && !capture
                && ((constructor && !warm) || extended_land)
                && initial_models.is_none()
                && !defer_land && donor.is_none() && staged.is_none() && retry_permit.is_none()
                && physics.is_some_and(|p| p.requested()) && signs_requested
                && source.inner.dynamic_country().is_none() && !self.memory.pressure()
                && self.parking_wire_priority().is_none()
                && self.cache.resident(ticket.tile).is_some_and(|r| r.cpu_required() && !r.gpu_requested())
                && std::env::var_os("SOP_LAND_BANK").is_some();
            let save_join=floor_trial && reserved==1 && !joined_late && constructor && !capture && !warm
                && staged.is_none() && retry_permit.is_none() && donor.is_none()
                && worker_budget==constructor_budget && self.cache.resident(ticket.tile)
                    .is_some_and(|r|r.cpu_required() && !r.gpu_requested());
            let prior=previous.take();
            let scatter_trace = self.scatter_pending
                && tracing::enabled!(target: "sop_native::scatter", tracing::Level::DEBUG);
            if tracing::enabled!(target:"sop_native::scatter",tracing::Level::DEBUG)
                && let Some(row)=self.cache.resident(ticket.tile)
                && row.priority()==1900 {
                tracing::debug!(target:"sop_native::scatter",?ticket, constructor,capture,warm,
                    required=row.required(), cpu=row.cpu_required(),gpu=row.gpu_requested(),
                    scatter=self.scatter_pending, restoring=self.load_now_target.is_some(),
                    pending=?constructor_support, handoff=scatter_handoff,"dispatch 1900");
            }
            if scatter_trace {
                tracing::debug!(target:"sop_native::scatter", ?ticket, constructor, capture, warm, defer_land,
                    paired=prior.is_some(), joined_late, external, pairable, worker_bytes=worker_budget.bytes(),
                    bounds=?constructor_support, "dispatch");
            }
            let job=runtime.spawn(async move {
                let build=|capture:bool|{
                    let facades=facades.clone();let index=index.clone();let sources=sources.clone();
                    let catalogue=catalogue.clone();let cancel=cancel.clone();let source=source.clone();
                    let initial_models=initial_models.as_ref();
                    let map_scope=&map_scope;let permit=&permit;let retry_permit=&retry_permit;let scratch=scratch.as_ref();
                    async move {
                    let country=if source_worker&&source.inner.dynamic_country().is_some(){Some(source.inner.scoped_country(index.clone(),ticket.tile,cancel.clone().ok_or_else(||anyhow::anyhow!("country worker cancellation owner absent"))?,crate::assets::dynamic_country::Credit::Worker(permit.as_ref().ok_or_else(||anyhow::anyhow!("country worker credit absent"))?))?.with_scratch(scratch)?)}else{None};
                    let attempts=crate::streaming::download_retry::Attempts::default();
                let mut bytes=if let Some(scope)=&country{TileBytes::fetch(&attempts.input(&crate::native_physics_io::CountryCapped{scope,trace:&source.trace}),&index,ticket.tile).await?}else if source_worker{TileBytes::fetch(&attempts.input(&crate::native_physics_io::Capped(&source)),&index,ticket.tile).await?}else{TileBytes::fetch(&attempts.input(&*source),&index,ticket.tile).await?};
                    bytes=bytes.with_ground_work(ground_work).with_roof_clutter(roof_clutter).with_standing_request(standing_request).with_land_use_request(land_use_request).with_mapped_fences_request(mapped_fences_request).with_static_tram_request(static_tram_request).with_ground_relief_request(ground_relief_request);
                    if let Some(scope)=&country{bytes.fetch_shell(&attempts.input(&crate::native_physics_io::CountryCapped{scope,trace:&source.trace}),&index,shell_request).await;}else if source_worker{bytes.fetch_shell_reusing(&attempts.input(&crate::native_physics_io::Capped(&source)),&index,shell_request,map_scope.as_ref().and_then(|s|s.shell_reuse())).await;}else{bytes.fetch_shell(&attempts.input(&*source),&index,shell_request).await;}
                    if signs_requested{let context=sources.as_ref().ok_or_else(||anyhow::anyhow!("sign actual Source map context"))?;let check=||cancel.as_ref().is_some_and(|c|c.load(std::sync::atomic::Ordering::Acquire));if let Some(scope)=&country{bytes.fetch_traffic_signs(&attempts.input(&crate::native_physics_io::CountryCapped{scope,trace:&source.trace}),&index,context,Default::default(),&check).await?;}else{bytes.fetch_traffic_signs(&attempts.input(&crate::native_physics_io::Capped(&source)),&index,context,Default::default(),&check).await?;}}
                    // After the shell: its neighbour shapes are reused for the sky view.
                    if let Some(scope)=&country{bytes.fetch_ground_relief(&attempts.input(&crate::native_physics_io::CountryCapped{scope,trace:&source.trace}),&index).await;}else if source_worker{bytes.fetch_ground_relief(&attempts.input(&crate::native_physics_io::Capped(&source)),&index).await;}else{bytes.fetch_ground_relief(&attempts.input(&*source),&index).await;}
                    if capture && let (Some(assets), Some(context)) = (initial_models, &sources) {
                        let overlap = sop_world::streaming::checked_bytes([
                            bytes.landmark_input_bytes()?, 16 * 1024 * 1024,
                            index.retained_bytes()?, context.retained_bytes(), 64 * 1024,
                        ])?;
                        if overlap <= worker_budget.bytes() {
                            bytes.fetch_landmarks_with_neighbors(
                                &attempts.input(&landmarks::Capped(assets)),
                                &attempts.input(&landmarks::DataCapped::new(&source, context)),
                                &index, context, &[], &[],
                            ).await?;
                        }
                    }
                    if let Some(cache)=facades {if let Some(scope)=&country{bytes.fetch_facades(&attempts.input(&*cache),&attempts.input(&crate::native_physics_io::CountryCapped{scope,trace:&source.trace})).await;}else{bytes.fetch_facades(&attempts.input(&*cache),&attempts.input(&*source)).await;}}
                    drop(country);if source_worker{bytes=bytes.with_worker_budget(worker_budget);}
                    let trace=source.trace.clone();
                    if defer_land && !capture {bytes=bytes.defer_land_mesh();}
                    if land_trial && (!capture || warm) { bytes = bytes.with_land_trial(); }
                    let build_scope=map_scope.clone();
                    let worker_pin=permit.clone();let retained_pin=retry_permit.clone();
                    let (result,_build_scope,_worker_pin,_retained_pin)=tokio::task::spawn_blocking(move|| {
                        let begin=Instant::now();
                        let result=if capture {bytes.with_worker_budget(worker_budget).build_r1(index,sources,catalogue,||cancel.as_ref().is_some_and(|c|c.load(std::sync::atomic::Ordering::Acquire)))} else {bytes.build_with_sources_and_coverage_and_bins(index,sources,&[],catalogue,||cancel.as_ref().is_some_and(|c|c.load(std::sync::atomic::Ordering::Acquire)))};
                        trace.span(format!("tile_build_{}_{}",ticket.tile.0,ticket.tile.1),begin,result.as_ref().ok().map(|p|p.cpu_budget_bytes));
                        if warm && capture {
                            trace.span(format!("ir_lookahead_{}_{}",ticket.tile.0,ticket.tile.1),begin,
                                result.as_ref().ok().and_then(|p|p.physics.as_ref().ok()?.as_ref()).map(|ir|ir.retained_bytes()));
                        }
                        // A detached join destroys its result BEFORE these
                        // exact loans. Fetch/error paths retain the outer pins.
                        (result,build_scope,worker_pin,retained_pin)
                    }).await?;
                    result
                }};
                let result=if let Some(tile)=staged {
                    source.trace.span(format!("cold_donor_hit_{}_{}",ticket.tile.0,ticket.tile.1),Instant::now(),Some(tile.cpu_budget_bytes));
                    Ok(tile)
                }else{match build(capture||warm).await {
                    Err(e) if warm && !cancel.as_ref().is_some_and(|c|c.load(std::sync::atomic::Ordering::Acquire))=>{
                        // Only the optional attempt may fall back to the original
                        // render job. A subsequent Scene demand still requires IR.
                        tracing::warn!("Source lookahead {:?}: {e:#}",ticket.tile);
                        drop(e);
                        build(false).await
                    }
                    result=>result,
                }};
                let retry_download=result.as_ref().is_err_and(download_retry::transport);
                if scatter_trace {
                    tracing::debug!(target:"sop_native::scatter", ?ticket, ok=result.is_ok(),
                        cancelled=cancel.as_ref().is_some_and(|c|c.load(std::sync::atomic::Ordering::Acquire)),
                        bytes=?result.as_ref().ok().map(|p|p.cpu_budget_bytes), "worker complete");
                }
                let result=result.map_err(|e:anyhow::Error|format!("{e:#}"));
                drop(scratch);
                let permit=permit.map(|p|Arc::try_unwrap(p).unwrap_or_else(|_|panic!("joined Source worker still borrowed")));
                let retry_permit=retry_permit.map(|p|Arc::try_unwrap(p).unwrap_or_else(|_|panic!("joined retained retry still borrowed")));
                if let Some(job)=donor{
                    let worker=permit.expect("private tile must have an ordinary worker");
                    let done=Box::new(ColdDonor{job,result,worker,map:map_scope,work:ground_work});
                    let _=proxy.send_event(Event::ColdDonor(worker_pool::in_ticket_order(done,prior).await));
                    return;
                }
                let event=match (permit,retry_permit){
                    (Some(worker),Some(retained))=>Event::StreamPhysicsTile(retry_download,Box::new(crate::native_physics_io::TileFinished::new_dual_with_scope(ticket,result,worker,retained,map_scope,retry_scope.expect("dual retry scope")))),
                    (Some(permit),None)=>{
                        // Both the generation job and optional capture have
                        // joined. Transfer the retained result once, including
                        // a visual-only page, before admitting another job.
                        let done=Box::new(crate::native_physics_io::TileFinished::joined_build(
                            ticket, result, permit, map_scope));
                        // Keep both the payload and its loan through ordered enqueue,
                        // even when a later fetch fails or finishes first.
                        Event::StreamPhysicsTile(retry_download,worker_pool::in_ticket_order(done,prior).await)
                    },
                    (None,Some(permit))=>Event::StreamPhysicsTile(retry_download,Box::new(crate::native_physics_io::TileFinished::new_retained_with_scope(result,permit,map_scope,retry_scope.expect("retained retry scope")))),
                    (None,None)=>Event::StreamTile(retry_download,ticket,result,map_scope),
                };
                let _=proxy.send_event(event);
            });
            if reserved==2 {previous=Some(job);} else if save_join {self.floor_join=Some((ticket,job));}
        }
        Ok(())
    }

    #[allow(
        dead_code,
        reason = "Legacy host wrapper preserves default readiness and demand"
    )]
    pub fn update(
        &mut self,
        game: &mut sop_core::play::Game,
        view: StreamView,
        city: impl IntoIterator<Item = ([f64; 2], [f64; 2])>,
        renderer: &mut Renderer,
        runtime: &tokio::runtime::Runtime,
        proxy: &EventLoopProxy<Event>,
    ) -> Result<()> {
        self.update_with_options(
            game,
            view,
            city,
            Default::default(),
            renderer,
            runtime,
            proxy,
        )
    }
    /// SAME live cache/worker path, with only actor-local parked-car policy.
    /// The caller passes the same options to Game readiness/tick. Optional
    /// parked bodies keep their owned pose/support when residency is unavailable.
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn update_with_options(
        &mut self,
        game: &mut sop_core::play::Game,
        view: StreamView,
        city: impl IntoIterator<Item = ([f64; 2], [f64; 2])>,
        options: sop_core::play::PlayOptions,
        renderer: &mut Renderer,
        runtime: &tokio::runtime::Runtime,
        proxy: &EventLoopProxy<Event>,
    ) -> Result<()> {
        self.update_with_physics(game,view,city,options,renderer,runtime,proxy,None,None,[],None)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update_with_physics(
        &mut self,
        game: &mut sop_core::play::Game,
        view: StreamView,
        city: impl IntoIterator<Item = ([f64; 2], [f64; 2])>,
        options: sop_core::play::PlayOptions,
        renderer: &mut Renderer,
        runtime: &tokio::runtime::Runtime,
        proxy: &EventLoopProxy<Event>,
        mut physics: Option<&mut crate::native_physics_main::State>,
        continuation:Option<(u64,u64)>,
        consumer_regions:impl IntoIterator<Item=Result<Option<[[f64;2];2]>>>,
        scripted_fault:Option<&mut crate::native_scripted_fault::Fault>,
    ) -> Result<()> {
        // Subdivide the native interactive trace only. Loading redraws
        // without presentations can outnumber real frames by thousands.
        let timing = crate::native_cpu_spans_enabled()
            && tracing::Span::current().metadata().is_some_and(|m| m.name()=="native_cpu_phase");
        let phase = |name| if timing { crate::native_cpu_phase(name) } else { None };
        let upgrade_phase = phase("world_upgrade");
        let density_ready=self.built_up.refresh(&self.index,&self.cache,self.navigation.revision(),self.navigation.built_up_receipts())?;
        // A retired optional page can free credit while physical post readiness
        // still prevents the parking caller from retrying. Hold the exact loan
        // first, then let its real static-picture dependencies upload again.
        // Optional uploads cannot steal this space before the caller consumes it.
        if let Some(bytes)=self.required_sign_gpu_wait {
            let before=self.required_sign_gpu_wait;
            if self.reserved_sign_gpu.is_none() { self.reserved_sign_gpu=self.cache.reserve_temporary_gpu(0); }
            if self.reserved_sign_gpu.as_mut().is_some_and(|p|self.cache.resize_unused_gpu_claim(p,bytes)) {
                self.required_sign_gpu_wait=None;
            }
            if before!=self.required_sign_gpu_wait { self.last_demand=None; }
        }
        if let Some(bytes)=self.required_actor_gpu_wait
            && let Some(credit)=self.cache.reserve_temporary_gpu(bytes){
            self.reserved_actor_gpu=Some(credit);
            self.required_actor_gpu_wait=None;
            self.last_demand=None;
        }
        if !density_ready{self.last_demand=None;}
        let StreamView {
            eye,
            overhead_load,
            precipitation_origin,
            photo_target,
            load_target,
            activity_target,
            support_target,
            precredit_pages, ambulances,
        } = view;
        let mut bytes_left = sop_world::models::landmarks::upload_budget::FRAME_BYTES;
        let landmark_walker=(!game.driving&&game.boarding.play.is_none()&&game.walker_support.level.unwrap_or(0)==0&&game.walker.flight.is_none()&&!options.external_walker_motion&&self.rider_support.is_none()).then_some([game.walker.x,game.walker.y]);
        if let Some(p)=physics.as_deref_mut(){self.refresh_landmark_physics(p,landmark_walker)?;}
        let point = crate::native_traffic::population_point(game, options.player_air.map(|(_,air)|air.point));
        let cpu_needed = physics.as_deref().is_some_and(|p| p.needs_cpu_preparation(&self.cache));
        let busy = !self.physics_jobs.is_empty() || self.upgrades.worker_running()
            || physics.as_deref().is_some_and(|p| p.pending_jobs() != 0);
        let bootstrap = !cpu_needed && (load_target.is_some()
            || physics.as_deref().is_some_and(|p| p.awaiting_configuration()));
        let pending=self.constructor_source_pending();
        let constructor_changed=self.worker_pool.set_constructor(pending);
        let eligible_handoff=!pending && self.scatter_pending
            && self.constructor_source_bounds().is_some() && !cpu_needed;
        let scatter_handoff = match &mut self.scatter_window {
            Some(window) => window.hold(Instant::now(), constructor_changed, eligible_handoff),
            None => constructor_changed && eligible_handoff,
        };
        if self.worker_pool.set_phase(cpu_needed, bootstrap, busy)||constructor_changed {
            self.last_demand = None;
        }
        // Releasing an idle construction loan can return a whole worker here.
        // Trim optional collision recipes only after that refund, before
        // making any new claim. Otherwise a single resident hit can throw
        // away several other streets and start recooking them on this frame.
        #[cfg(feature="rapier-physics")]
        if let Some(p) = physics.as_deref_mut() {
            if let Some(worker) = p.deferred_worker() {
                self.worker_pool.yield_to_finished(worker);
            }
            let target = if self.required_source_cpu_wait() { 0 } else { self.memory.collision_cpu_target() };
            p.trim_recipes(&self.cache, target, point, self.worker_pool.credit().map(|p| p.as_ref()),
                self.memory.collision_lookahead().is_some() || self.memory.checking_cpu(),
                self.upgrades.replacement_worker_bytes(&self.cache));
        }
        self.restore_r1_worker();
        // Establish the mandatory claim before an optional R1 candidate can
        // reserve GPU bytes; refresh again after the actual demand publication.
        let overhead=overhead_load;
        self.sync_required_gpu(renderer,physics.as_deref(),continuation,overhead)?;
        // A held parking retirement blocks publication, but must not prevent
        // an optional decoder from noticing the new physical support claim.
        // A scatter query can require a new donor after a visual decode
        // has borrowed the only worker. Dispatch cannot start that donor
        // until completion returns the cancelled worker and its permit.
        self.upgrades.interrupt_optional_decode(cpu_needed || self.worker_pool.constructor_only());
        let before_upgrade=self.joined;
        if let Some(p)=physics.as_deref_mut() {
            #[cfg(feature="rapier-physics")]
            if continuation.is_none(){p.retire_unused()?;}
            if self.source_retirement_ready||continuation.is_some() {self.update_r1_upgrade(p,renderer,&mut bytes_left,eye,continuation)?;}
            else {self.upgrades.hold_source_retirement();}
        }
        // A replacement may change an explicitly ground-only donor Ticket.
        // Derive its current role from a fresh complete demand transaction,
        // before joined-gated coordinators can see the replacement payload.
        if self.joined!=before_upgrade{self.last_demand=None;}
        // A newly published R1 packet can be evicted by this SAME update's
        // demand reconciliation. Keep its failure in the caller's fixed witness
        // before any ownership retirement; no diagnostic JSON or extra owner.
        if let Some(witness)=scripted_fault
            && witness.get().is_none()
            && let Some(error)=self.cache.residents().find_map(|resident|
                resident.payload.as_ref().and_then(|packet|packet.static_tram.as_ref().err()))
        { witness.record("static tram packet",error); }
        // A completed final source/cook changes CPU priority at this SAME
        // boundary. Physics mode or a renderer hold cannot retain idle credit.
        let cpu_needed=physics.as_deref().is_some_and(|p|p.needs_cpu_preparation(&self.cache));
        let busy=!self.physics_jobs.is_empty()||self.upgrades.worker_running()||physics.as_deref().is_some_and(|p|p.pending_jobs()!=0);
        let bootstrap=!cpu_needed&&(load_target.is_some()||physics.as_deref().is_some_and(|p|p.awaiting_configuration()));
        let constructor_changed=self.worker_pool.set_constructor(self.constructor_source_pending());
        if self.worker_pool.set_phase(cpu_needed,bootstrap,busy)||constructor_changed{self.last_demand=None;}
        self.restore_r1_worker();
        drop(upgrade_phase);
        // A wall timer can expire in the middle of a blocked placement
        // even though the simulation has not moved. On a fresh R2 scene
        // test a fixed step horizon for the already paid restore floors.
        #[cfg(feature="rapier-physics")]
        let restore_step = if self.restore_handoff.is_some() && step_handoff_enabled() {
            physics.as_deref().and_then(|p| p.scripted_sequence())
        } else { None };
        #[cfg(not(feature="rapier-physics"))]
        let restore_step: Option<u64> = None;
        if restore_step.is_some_and(|step| step >= RESTORE_FLOOR_STEPS) {
            self.restore_handoff = None;
            self.last_demand = None;
            tracing::debug!(target:"sop_native::scatter", ?restore_step, "restore floor horizon");
        }
        let demand_phase = phase("world_demand");
        if self
            .last_demand
            .is_none_or(|t| t.elapsed() >= Duration::from_millis(100))
        {
            #[cfg(feature="rapier-physics")]
            let population_support_consumed=if let Some((scope,p))=continuation.zip(physics.as_deref()){
                p.population_world_support_consumed(scope)?
            }else{false};
            #[cfg(not(feature="rapier-physics"))]
            let population_support_consumed=false;
            let mut demand = actor_demands_with_current_support(
                &self.coverage,
                game,
                StreamView {
                    eye,
                    overhead_load,
                    precipitation_origin,
                    photo_target,
                    load_target,
                    activity_target,
                    support_target,
                    precredit_pages, ambulances,
                },
                city,
                options,
                population_support_consumed,
                // GPU reset retains these accepted CPU/collision payloads while
                // Coarse/Fine becomes Collision. Their actual current actors
                // must keep the same support ticket until reupload completes.
                |tile| (!density_ready||self.rider_support.is_some()||self.navigation.city_is_held()) && self.cache.resident(tile).is_some_and(|r| r.payload.is_some()),
            )?;
            if let Some(pages) = self.medical_pages.get_mut() {
                service_support::request_pages(&mut demand, pages.held());
            }
            #[cfg(feature="rapier-physics")]
            if self.bridge_rims.is_some() && game.driving && game.car_support.level.is_some_and(|l|l>0) {
                for tile in crate::native_bridge::owners(&self.coverage,game,self.index.tile)? {
                    demand.push(sop_world::streaming::Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false});
                }
            }
            // Street precipitation samples the complete 3x3 roof neighbourhood
            // of each home. Keep CPU owners through all nine incremental draws,
            // including paused camera changes. No GPU or physics claim.
            if let Some(origin) = precipitation_origin {
                for tile in self.precipitation_tiles(origin)? {
                    let roof = sop_world::streaming::Demand { tile, priority:1,
                        required:false, cpu_required:true, gpu_requested:false };
                    if let Some(row)=demand.iter_mut().find(|r| r.tile==tile) {
                        merge_demand_role(row,roof);
                    } else {
                        demand.push(roof);
                    }
                }
            }
            self.passenger_ahead.request(&mut demand);
            self.platform_demand(&mut demand);
            // main.ts awaits loadNow(380) before constructor RNG. This is a CPU
            // World obligation, independent of the current lens and GPU tier.
            if let Some(target)=self.load_now_target {
                let mut nearby=sop_world::streaming::NearbyTiles::new(128)?;
                self.coverage.around(target,380.,&mut nearby)?;
                for &(_,tile) in nearby.entries() {
                    let owner=sop_world::streaming::Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false};
                    if let Some(old)=demand.iter_mut().find(|row|row.tile==tile) {
                        merge_demand_role(old,owner);
                    } else {demand.push(owner);}
                }
            }
            // Source anywhere loads its real initial380m cohort before Crowd,
            // stock and Footfall may observe it. These are World demands only;
            // actual physics capture still follows the existing actor demands.
            if self.index.is_source_anywhere()&&let Some((target,_))=load_target{
                let tile=self.index.tile;let origin=self.index.origin;
                let lo=[((target[0]-380.+origin[0])/tile).floor() as i32,((target[1]-380.+origin[1])/tile).floor() as i32];
                let hi=[((target[0]+380.+origin[0])/tile).floor() as i32,((target[1]+380.+origin[1])/tile).floor() as i32];
                anyhow::ensure!(TileId(lo[0],lo[1]).cells_through(TileId(hi[0],hi[1])).unwrap_or(u64::MAX)<=64,"Source initial country cohort bound");
                for i in lo[0]..=hi[0]{for j in lo[1]..=hi[1]{let tile=TileId(i,j);if !self.index.contains_tile(tile){continue;}
                    if let Some(row)=demand.iter_mut().find(|row|row.tile==tile){row.cpu_required=true;}else{demand.push(sop_world::streaming::Demand{ cpu_required: true, gpu_requested: false,tile,priority:1,required:false});}
                }}
            }
            for ticket in self.constructor_tickets.iter().flatten().filter(|_|self.constructor_required){
                anyhow::ensure!(self.cache.resident(ticket.tile).is_some_and(|r|r.ticket==*ticket&&r.payload.is_some()),"Source constructor held World ticket changed");
                if let Some(row)=demand.iter_mut().find(|row|row.tile==ticket.tile){row.cpu_required=true;row.priority=0;}else{demand.push(sop_world::streaming::Demand{ cpu_required: true, gpu_requested: false,tile:ticket.tile,priority:0,required:false});}
            }
            if let Some(p)=physics.as_deref() {
                for needed in p.demands() {
                    // Rapier needs the authenticated CPU world, not a GPU page
                    // for every distant actor in its constructor/support set.
                    if let Some(old)=demand.iter_mut().find(|d|d.tile==needed.tile){old.cpu_required=true;old.priority=old.priority.min(needed.priority);}else{demand.push(sop_world::streaming::Demand{cpu_required:true,gpu_requested:false,required:false,..*needed});}
                }
            }
            // Retained finite Traffic cars also consume the wider Source
            // legacy-effect square. Their ±8m actor/prediction interest does
            // not own its outer tiles; keep the exact live consumer envelope
            // through the current body lifetime, even when another Source
            // constructor or preflight holds the single selected query.
            for region in consumer_regions {
                if let Some(bounds)=region? {self.coverage.require_source_support(&mut demand,bounds)?;}
            }
            // An in-flight render replacement owns OLD and candidate bytes
            // together until its queue acknowledgement/publication. Do not
            // render-retire OLD while that transaction still owns its charge.
            if let Some(ticket)=self.upgrades.render_pin()
                && let Some(row)=demand.iter_mut().find(|d|d.tile==ticket.tile)
                && self.cache.resident(ticket.tile).is_some_and(|r|r.ticket==ticket){row.gpu_requested=true;row.cpu_required=true;}
            self.placement.candidates=Default::default();
            if let Some(region)=self.rider_support {
                if let SupportRegion::SourceCrowd(bounds)|SupportRegion::SourceConsumer(bounds)=region {
                    for tile in self.coverage.source_support(bounds)? {
                        // Only subtract a new demand owned solely by this relocation.
                        // A shared page keeps its ordinary priority and publication.
                        if !demand.iter().any(|d| d.tile==tile)
                            && self.placement_candidate(tile,bounds,crate::native_traffic::population_point(game,options.player_air.map(|(_,air)|air.point)),load_target,physics.as_deref(),
                                (game.driving && options.player_air.is_none() && overhead_load.is_none()
                                    && photo_target.is_none() && load_target.is_none() && activity_target.is_none())
                                    .then_some([game.car.vx, game.car.vy]))
                            {
                            if self.placement.slot(tile).is_some(){continue;}
                            // Keep new requests in ordinary priority order until both
                            // workers have their credits and publication positions.
                            if let Some(c)=self.placement.candidates.iter_mut().find(|c|c.is_none()){*c=Some(tile);}
                        }
                        if let Some(row)=demand.iter_mut().find(|row|row.tile==tile){row.cpu_required=true;row.priority=0;}else{demand.push(sop_world::streaming::Demand{ cpu_required: true, gpu_requested: false,tile,priority:0,required:false});}
                    }
                }
                // A boat can coast alongside a trimmed bank. Keep full rider
                // priority for every published tile, including landmark owners.
                if let SupportRegion::Boat(bounds) = region {
                    for tile in self.coverage.source_support(bounds)? {
                        if let Some(row) = demand.iter_mut().find(|row| row.tile == tile) {
                            row.required = true;
                            row.gpu_requested = true;
                            row.priority = 0;
                        } else {
                            demand.push(sop_world::streaming::Demand {
                                tile, cpu_required: false, gpu_requested: true, priority: 0, required: true,
                            });
                        }
                    }
                }
                if let SupportRegion::Rider(bounds)=region {
                let lo=self.coverage.at(bounds[0]).ok_or_else(||anyhow::anyhow!("actual rider support outside map"))?;
                let hi=self.coverage.at(bounds[1]).ok_or_else(||anyhow::anyhow!("actual rider support outside map"))?;
                anyhow::ensure!(lo.cells_through(hi).unwrap_or(u64::MAX)<=16,"actual chosen rider support envelope");
                for i in lo.0..=hi.0{for j in lo.1..=hi.1{
                    let tile=TileId(i,j);if let Some(row)=demand.iter_mut().find(|row|row.tile==tile){row.required=true;row.priority=0;}else{demand.push(sop_world::streaming::Demand{ cpu_required: false, gpu_requested: true,tile,priority:0,required:true});}
                }}
            }
            }
            self.add_landmark_source_demands(&mut demand,physics.as_deref(),landmark_walker)?;
            let cold_support=load_target.is_some() || self.constructor_source_bounds().is_some();
            self.add_passage_ground_demands(&mut demand, physics.as_deref(), renderer, cold_support)?;

            self.add_local_mist_demands(&mut demand);
            // These are normal retirement tickets, not discarded actors. All
            // actual support and Source owner pins above remain required.
            // A refused mandatory actor transaction needs residency room, not
            // the source cooker's entire worker reservation. The typed exact
            // byte request remains with its real owner until admission.
            if self.actor_gpu_waiting() {
                // Keep actual submitted page owners until the existing render-only
                // retirement path transfers their bytes to its Queue fence. These
                // are current payloads, not extra source jobs or actor support.
                for resident in self.cache.residents().filter(|r|r.gpu_bytes!=0) {
                    if let Some(row)=demand.iter_mut().find(|d|d.tile==resident.ticket.tile) {
                        row.cpu_required=true;
                    } else {
                        demand.push(sop_world::streaming::Demand{tile:resident.ticket.tile,priority:0,required:false,cpu_required:true,gpu_requested:false});
                    }
                }
            }
            // A live parking home stays pinned through the complete recipe.
            // Once its wires exist, the home alone is not a request for more
            // memory. Evicting its neighbors here destroys their identities
            // and sends the next parking pass back through the same tiles.
            let parking = self.parking_wire_priority();
            let parking_pressure = parking.is_some_and(|ticket|
                self.parking_recipe_blocked || self.parking_wire_receipt(ticket).is_none());
            let cpu_blocked = self.memory.needs_world_room(
                &self.cache, self.gpu_profile.bytes().saturating_sub(self.cache.gpu_capacity()),
            ) || (parking.is_some() && self.parking_recipe_blocked)
                || self.required_source_cpu_wait() || self.benches.preparation_cpu_bytes().is_some()
                || self.poles_cpu_wait();
            let needs_room=cpu_blocked||self.actor_gpu_waiting()||parking_pressure||!density_ready;
            let mandatory_residency=needs_room||parking.is_some()||self.worker_pool.priority()||self.rider_support.is_some();
            if !needs_room && let Some(pages) = precredit_pages {
                pages.retain_paid(&mut demand, |id| self.cache.playable(id));
            }
            if mandatory_residency {
                let pinned=self.upgrades.render_pin().map(|t|t.tile);
                let parking_only = parking.is_some() && !self.worker_pool.priority()
                    && self.rider_support.is_none() && self.worker_pool.optional_jobs() != 0;
                let funded = self.worker_pool.funded_source(&self.cache, self.r1_worker_budget());
                support_residency::retain(&self.cache, &mut demand, pinned, needs_room, parking_only || funded);
                if self.worker_pool.priority()||self.actor_gpu_waiting(){
                    // A CPU support pin may also occur in the ordinary optional
                    // camera ring. The same applies to a refused actual actor
                    // buffer quote: its next real loan precedes optional art.
                    // Do not let that incidental overlap fill GPU
                    // credit ahead of the Source/collider replacement that is
                    // holding the sole solve. Near-view/actor pages and an
                    // already charged replacement retain their real images.
                    let keep_paid = !needs_room
                        && matches!(self.gpu_profile, gpu_profile::Profile::FullCity(_));
                    support_residency::defer_images(&self.cache, &mut demand, pinned, keep_paid);
                }
            }
            self.add_shadow_demands(&mut demand);
            // Optional wall anchors can cross a source tile edge. They may use
            // spare residency only; they never displace actor/camera demand.
            let mut wanted: std::collections::BTreeSet<_> = demand.iter().map(|d| d.tile).collect();
            #[cfg(feature="rapier-physics")]
            for neighbor in self.wires.pole_neighbor_demands(&self.cache,self.wire_poles.source_wait())?{
                if let Some(old)=demand.iter_mut().find(|d|d.tile==neighbor.tile){merge_demand_role(old,neighbor);}else{demand.push(neighbor);}
            }
            if let Some(home)=self.parking_wire_priority(){for neighbor in self.wires.parking_demands(&self.cache,home)?{
                if let Some(old)=demand.iter_mut().find(|d|d.tile==neighbor.tile){merge_demand_role(old,neighbor);}else{demand.push(neighbor);}
                wanted.insert(neighbor.tile);
            }}
            // The complete private constructor cohort needs CPU identities,
            // including already completed recipes, until actual publication.
            // It grants no additional main/GPU requirement.
            for home in self.parking_source_homes.iter().flatten(){
                if let Some(old)=demand.iter_mut().find(|d|d.tile==home.tile){old.cpu_required=true;old.priority=0;}
                else{demand.push(sop_world::streaming::Demand{tile:home.tile,priority:0,required:false,cpu_required:true,gpu_requested:false});}
                wanted.insert(home.tile);
            }
            for neighbor in self.wires.neighbor_demands(&self.cache) {
                if mandatory_residency {
                    break;
                }
                if wanted.contains(&neighbor.tile) || wanted.len() >= 49 {
                    continue;
                }
                wanted.insert(neighbor.tile);
                demand.push(neighbor);
            }
            // Actual extra row allocation remains paid until reconcile consumes
            // and drops the private demand Vec; actor/support entries stay intact.
            let _view_demand_cpu=self.add_view_distance_demands(&mut demand)?;
            let _photo_credit=if let Some(circle)=photo_target && self.view_distance.error.is_none(){
                match photo::add(&self.cache,&self.coverage,self.index.tile,circle,&mut demand) {
                    Ok(credit)=>credit,
                    Err(error)=>{
                        if !self.view_distance.refusal_logged {
                            tracing::warn!("Photo view preparation refused: {error:#}");
                            self.view_distance.refusal_logged=true;
                        }
                        self.view_distance.error=Some("Photo view preparation refused");
                        None
                    }
                }
            }else{None};
            // A refused complete view plan cannot evict the accepted cone.
            // Drop its grown Vec BEFORE releasing its same-cache CPU loan.
            let render_union=if self.view_distance.error.is_some(){None}else{match self.plan_render_union(renderer,physics.as_deref(),&mut demand,overhead){Ok(union)=>Some(union),Err(error)=>{
                if !self.view_distance.refusal_logged{
                    tracing::warn!("protected render union refused: {error:#}");
                    self.view_distance.refusal_logged=true;
                }
                self.view_distance.error=Some("complete independent render/current owner union refused");None}}};
            if render_union.is_some() && !cpu_blocked && self.cache.cpu_headroom() >= sop_world::tile_job::physics_budget::WORKER_BYTES {
                if !cold_support && !needs_room {
                    self.retain_openings(&mut demand);
                }
                // During Auto startup an accepted parking support world can
                // lose its last pin just before the first wider view needs it.
                // Keep only paid collision rows, with the same spare capacity
                // required for private cold donors. No extra opening requests.
                if matches!(self.gpu_profile, gpu_profile::Profile::FullCity(_)) {
                    // A missing parking wire or actor image can suspend new
                    // work without needing CPU bytes. Only retain paid CPU
                    // rows after the whole mandatory union has been funded.
                    let expansion = self.memory.auto_expansion() && self.donor_room();
                    if !needs_room && (!cold_support || expansion) {
                        // A save restore scatters the private roster before the
                        // live crowd can report a pending pass. Reuse its paid
                        // CPU floors across searches beyond the 49 image slots.
                        // The save request has already moved into the candidate
                        // at this point. Stock owns the target until commit.
                        let restoring = expansion && (self.load_now_target.is_some()
                            // Separate waves revisit tiles 6–8 s after the
                            // scene appears. Keep the spare margin check on
                            // every demand, including between placement holds.
                            || self.restore_handoff.is_some_and(|t| restore_step.is_some()
                                || t.elapsed() < Duration::from_secs(12)));
                        support_residency::reuse_support(
                            &self.cache, &mut demand, self.scatter_pending || restoring,
                        );
                    } else if !needs_room && self.scatter_pending && game.driving
                        && load_target.is_none() && self.constructor_source_bounds().is_some()
                        && std::env::var_os("SOP_DRIVE_FLOORS").as_deref()==Some(std::ffi::OsStr::new("1"))
                        && self.donor_room()
                    {
                        // A driving scatter can displace paid parking floors even
                        // below both memory targets. Retain only collision rows,
                        // with no new work and no borrowing beyond the usual 49.
                        let before=demand.len();
                        support_residency::reuse_support(&self.cache,&mut demand,false);
                        tracing::debug!(target:"sop_native::scatter",before,after=demand.len(),
                            headroom=self.cache.cpu_headroom(),"driving floor reuse");
                    } else if !needs_room && self.scatter_pending
                        && let Some(release) = self.memory.scatter_release(
                            self.cache.counts(), self.gpu_profile.bytes().saturating_sub(self.cache.gpu_capacity()),
                        )
                    {
                        support_residency::trim_scatter(&self.cache, &mut demand, release);
                    }
                    if !ambulances.is_empty() && !expansion && !needs_room
                        && !cold_support && self.donor_room()
                    {
                        let kept = support_residency::retain_matching(&self.cache, &mut demand, |p|
                            service_support::near_patient(p.world.bounds, ambulances));
                        if kept != 0 {
                            tracing::debug!(target:"sop_native::residency", kept, "retained patient ground");
                        }
                    }
                    // A fixed preset also narrows briefly while the opening
                    // support set is assembled. Preserve paid worlds through
                    // that handoff only with the same two-worker margin. The
                    // 49-row cap and ordinary image retirement still apply.
                    if expansion || (cold_support && !needs_room && !self.scatter_pending && self.donor_room()) {
                        let kept=support_residency::retain_expansion(&self.cache,&mut demand);
                        if kept!=0 {
                            let name=if expansion { "auto_retained_expansion_cpu" } else { "cold_retained_expansion_cpu" };
                            self.source.trace.span(name,Instant::now(),Some(kept));
                        }
                    }
                }
            }
            if let Some((union,_,_))=&render_union {
                // Observe the final union, including paid reuse, without adding demands.
                // A missing row differs from an optional row displaced by ranking.
                let trace_scatter = self.scatter_pending
                    && tracing::enabled!(target: "sop_native::scatter", tracing::Level::DEBUG);
                // Placement can finish before the next residency pass. Preserve
                // the reason for bulk releases even after the scatter flag clears.
                if tracing::enabled!(target: "sop_native::residency", tracing::Level::DEBUG) {
                    let mut omitted = 0usize;
                    for row in self.cache.residents().filter(|r| {
                        (r.payload.is_some() || r.readiness == Readiness::Loading)
                            && !demand.iter().any(|d| d.tile == r.ticket.tile)
                    }) {
                        omitted += usize::from(row.payload.is_some());
                        tracing::debug!(target:"sop_native::residency",
                            ticket=?row.ticket, state=?row.readiness, bytes=row.cpu_bytes,
                            visual=row.gpu_requested(), needed=row.required(), cpu=row.cpu_required(),
                            rows=demand.len(), needs_room, cpu_blocked, cold_support,
                            pressure=self.memory.pressure(), worker_priority=self.worker_pool.priority(),
                            donor_room=self.donor_room(), "outgoing street");
                    }
                    if omitted > 0 {
                        let counts = self.cache.counts();
                        tracing::debug!(target:"sop_native::residency",
                            revision=self.navigation.revision(), scatter=self.scatter_pending,
                            ready=counts.collision_ready, wanted=counts.wanted, omitted,
                            rows=demand.len(), capacity=demand.capacity(), slots=self.cache.tile_limit(),
                            cpu=counts.cpu_bytes, headroom=self.cache.cpu_headroom(),
                            needs_room, cpu_blocked, parking_pressure, density_ready, cold_support,
                            pressure=self.memory.pressure(), actor_wait=self.actor_gpu_waiting(),
                            upgrade_wait=self.required_source_cpu_wait(), cpu_needed,
                            worker_priority=self.worker_pool.priority(), donor_room=self.donor_room(),
                            expansion=self.memory.auto_expansion(), "paid worlds omitted");
                    }
                }
                if trace_scatter {
                    for r in self.cache.residents().filter(|r| !demand.iter().any(|d| d.tile == r.ticket.tile)) {
                        tracing::debug!(target:"sop_native::scatter", ticket=?r.ticket, state=?r.readiness,
                            cpu=r.cpu_bytes, gpu=r.gpu_bytes, requested=r.gpu_requested(),
                            priority=r.priority(), required=r.cpu_required(), rows=demand.len(),
                            capacity=demand.capacity(), slots=self.cache.tile_limit(),
                            headroom=self.cache.cpu_headroom(), needs_room, cpu_blocked, parking_pressure,
                            density_ready, cold_support, expansion=self.memory.auto_expansion(),
                            donor_room=self.donor_room(), bounds=?self.constructor_source_bounds(), "omitted");
                    }
                }
                let retire_cpu = phase("retire_world");
                let mut reclaim = reclaim::Batch::new();
                let retired=if returned_donors::enabled(){
                    let now=Instant::now();
                    let room=!cpu_blocked && !self.memory.pressure() && self.donor_room();
                    let returned=&mut self.returned;
                    returned.expire(now,room);
                    self.cache.reconcile_fenced_with_retirement(demand,union.slice(),RENDER_RETIRE_CPU_BYTES,
                        |cache,row|returned.retire(cache,row,room,now))?
                } else if self.reclaim_job.as_ref().is_none_or(|job| job.is_finished()) {
                    self.cache.reconcile_fenced_with_retirement(demand, union.slice(), RENDER_RETIRE_CPU_BYTES,
                        |cache, row| reclaim.take(cache, row))?
                } else {
                    self.cache.reconcile_fenced(demand, union.slice(), RENDER_RETIRE_CPU_BYTES)?
                };
                drop(retire_cpu);
                if trace_scatter {
                    for ticket in &retired.tickets {
                        tracing::debug!(target:"sop_native::scatter", ?ticket, "retired");
                    }
                }
                let retire_gpu = phase("retire_render");
                // Submit the entire cohort before any fallible simulation cleanup.
                // Unfinished uploads also own real queue writes.
                for &ticket in &retired.tickets {
                    self.uploads.remove(&ticket);
                    self.wires.retire(ticket);
                    #[cfg(feature="rapier-physics")]
                    let recipe = physics.as_deref_mut().and_then(|p| p.detach_recipe(ticket));
                    #[cfg(not(feature="rapier-physics"))]
                    let recipe = None;
                    reclaim.attach(ticket, self.detach_page_images(ticket, renderer), recipe);
                }
                reclaim.submit(renderer, runtime, retired.fence, &mut self.reclaim_job);
                drop(retire_gpu);
                for ticket in retired.tickets {
                    let retire_physics = phase("retire_physics");
                    if let Some(p)=physics.as_deref_mut(){p.retire(ticket)?;}
                    if let Some(cancel)=self.physics_jobs.get(&ticket){cancel.store(true,std::sync::atomic::Ordering::Release);}
                    self.geometry_changed();
                    drop(retire_physics);
                    let _navigation = phase("retire_navigation");
                    self.navigation.retire(ticket);
                }
            } else { drop(demand); }
            let private = phase("retire_private");
            self.prune_private(false);
            drop(private);
            let images = phase("retire_images");
            // Queue ownership, not CPU support retirement, releases render credit.
            let mut retire_render = [None; 49];
            for (slot, row) in retire_render.iter_mut().zip(self.cache.residents().filter(|r| !r.gpu_requested() && r.gpu_bytes != 0 && render_union.as_ref().is_some_and(|(u,_,_)|!u.slice().contains(&r.ticket.tile)))) {
                *slot = Some(row.ticket);
            }
            for ticket in retire_render.into_iter().flatten() {
                // The callback/credit owner is funded before any resource changes.
                let Some(cpu) = self.cache.reserve_temporary_cpu(
                    RENDER_RETIRE_CPU_BYTES
                ) else { continue };
                let gpu = self.cache.retire_render(ticket)?;
                self.uploads.remove(&ticket);
                self.wires.retire_render(ticket);
                self.forget_page_images(ticket,renderer);
                retire_after_submission(renderer, gpu, cpu);
            }
            drop(images);
            let _receivers = phase("retire_receivers");
            if let Some((_,ground,_))=&render_union
                &&self.overlay_ground.accept(&self.cache,ground){
                // Eligibility may change without replacing World/Ticket: a
                // CPU receiver can become a real source, or the reverse.
                self.tram_rails.reconcile_receivers(&mut self.cache,Some(renderer),self.overlay_ground.tickets())?;
                self.tram_bed.reconcile_receivers(&mut self.cache,Some(renderer),self.overlay_ground.tickets())?;
            }
            self.last_demand = Some(Instant::now());
        }
        self.restore_r1_worker();
        drop(demand_phase);
        let request_phase = phase("world_requests");
        self.crowd_fences.refresh(&self.cache,self.joined);
        if self.shade_revision!=self.joined {
            self.shades.reconcile(&mut self.cache,Some(renderer))?;
            self.water.reconcile(&mut self.cache,Some(renderer))?;
            if self.overlay_ground.current(&self.cache){
                self.tram_rails.reconcile_receivers(&mut self.cache,Some(renderer),self.overlay_ground.tickets())?;
                self.tram_bed.reconcile_receivers(&mut self.cache,Some(renderer),self.overlay_ground.tickets())?;
            }
            self.shade_revision=self.joined;
        }
        if self.wire_revision != self.joined {
            self.wires.reconcile(&self.cache)?;
            self.wire_revision = self.joined;
        }
        #[cfg(feature="rapier-physics")]
        self.refresh_private_pages(physics.as_deref());
        if let Some(ticket) = self.navigation.next_ticket() {
            let began = Instant::now();
            if let Some(source)=self.placement.nav(ticket){self.navigation.install_with_support(&self.cache,Some(source));}else{self.navigation.install_next(&self.cache);}
            self.source.trace.span(
                format!("navigation_install_{}_{}", ticket.tile.0, ticket.tile.1),
                began,
                Some(self.navigation.retained_graph_bytes()),
            );
        }
        let mut plan_upgrade = false;
        if let Some(p)=physics.as_deref_mut() {
            let other=self.cache.counts().pending_jobs+self.optional_source_jobs()+self.wires.pending_jobs()+self.shades.pending_jobs()+self.tram_rails.pending_jobs()+self.tram_bed.pending_jobs()+self.water.pending_jobs();
            #[cfg(feature="rapier-physics")]
            let work = {
                let available = other < self.cache.job_limit().min(2) && !self.r1_worker_lent()
                    && self.worker_pool.optional_jobs() == 0 && self.physics_jobs.is_empty();
                let target = self.memory.collision_cpu_target();
                let beside_visual = self.upgrades.companion_cook_span(p, &self.cache).filter(|_| available)
                    .map(|span| (span, worker_pool::companion_cook(&self.cache, target, other)));
                // The in-flight build keeps its independent loan. Only lend
                // the spare slot when the complete cook quote fits beside it.
                // The same vehicle support can stop the city while the
                // player is walking. Keep both independent reservations
                // and the ordinary job ceiling in either camera mode.
                let beside_city = load_target.is_none()
                    && self.constructor_source_bounds().is_none() && !self.scatter_pending
                    && !self.upgrades.active() && !self.r1_worker_lent()
                    && self.physics_jobs.len() == 1;
                let beside_optional = load_target.is_none()
                    && self.physics_jobs.is_empty() && !self.upgrades.active()
                    && !self.scatter_pending && self.constructor_source_bounds().is_none()
                    && self.worker_pool.optional_jobs() == 1;
                let city_credit = || {
                    let (ticket, cancel) = self.physics_jobs.iter().next()?;
                    if cancel.load(std::sync::atomic::Ordering::Acquire) { return None; }
                    Some(worker_pool::city_companion(&self.cache, *ticket, target, other))
                };
                let companion = beside_visual.or_else(|| {
                    if beside_optional {
                        return Some(("collision_beside_optional",
                            self.worker_pool.required_beside_optional(&self.cache, other)));
                    }
                    if !beside_city { return None; }
                    city_credit().map(|cap| ("collision_beside_city", cap))
                });
                let planned = if let Some((span, cap)) = companion.filter(|&(_, cap)| cap != 0) {
                    let refresh = || if beside_optional {
                        self.worker_pool.required_beside_optional(&self.cache, other)
                    } else if beside_city {
                        city_credit().unwrap_or(0)
                    } else {
                        worker_pool::companion_cook(&self.cache, target, other)
                    };
                    let work = p.plan_cook_with_cap(&self.cache, cap, None, Some((point, &refresh)))?;
                    if work.is_some(){self.source.trace.span(span,Instant::now(),None);}
                    work
                } else {
                    p.plan_stream_cook(&self.cache,available && !self.upgrades.active(),self.worker_pool.credit())?
                };
                if tracing::enabled!(target: "sop_native::residency", tracing::Level::DEBUG) {
                    let wait = (planned.is_none() && p.pending_jobs()==0 && p.missing_required_source(&self.cache)).then(|| {
                        let why = if let Some((span, _)) = companion { span }
                            else if self.r1_worker_lent() { "lent" }
                            else if self.upgrades.active() { "replacement" }
                            else if !self.physics_jobs.is_empty() { "city" }
                            else if !available { "slots" }
                            else { "source_or_credit" };
                        (why, other)
                    });
                    if self.collision_wait != wait && let Some((why, _)) = wait {
                        tracing::debug!(target:"sop_native::residency", why, other,
                            pending=self.cache.counts().pending_jobs, city=self.physics_jobs.len(),
                            close=self.close.pending_jobs(), optional=self.worker_pool.optional_jobs(),
                            shades=self.shades.pending_jobs(), wires=self.wires.pending_jobs(),
                            cap=companion.map_or(0, |c| c.1), target_bytes=target,
                            headroom=self.cache.cpu_headroom(), pressure=self.memory.pressure(),
                            "collision wait");
                    }
                    self.collision_wait = wait;
                }
                planned
            };
            #[cfg(not(feature="rapier-physics"))]
            let work=p.plan(&self.cache,other)?;
            if let Some(work)=work {crate::native_physics_io::start_cook(work,runtime,proxy);}
            let other=self.optional_source_jobs()+self.wires.pending_jobs()+self.shades.pending_jobs()+self.tram_rails.pending_jobs()+self.tram_bed.pending_jobs()+self.water.pending_jobs()+p.pending_jobs();
            // A sequence of private replacements can monopolize the idle
            // cache boundary indefinitely. A blocked physical pole needs its
            // authenticated wire job at that same boundary. Give it first
            // refusal before planning another replacement, retaining all
            // current tickets, worker limits and real temporary CPU charges.
            #[cfg(feature="rapier-physics")]
            let blocked_posts = self.wire_poles.waiting_source();
            #[cfg(not(feature="rapier-physics"))]
            let blocked_posts = false;
            if blocked_posts && other == 0 {
                self.start_wire_job(runtime, proxy, true)?;
            }
            plan_upgrade = self.worker_pool.optional_jobs() == 0
                && !(blocked_posts && self.wires.pending_jobs() != 0);
        }
        let mut external=self.optional_source_jobs()+self.wires.pending_jobs()+self.shades.pending_jobs()+self.tram_rails.pending_jobs()+self.tram_bed.pending_jobs()+self.water.pending_jobs()+physics.as_deref().map_or(0,|p|p.pending_jobs());
        // A selected wall can be waiting solely on its shade while the
        // optional camera ring continually refills. A chain of private
        // page replacements can claim every gap between publications.
        // Give the selected home a turn at this boundary, after physical
        // work and before the next replacement claims its slot.
        if external == 0 && continuation.is_none() && !self.memory.pressure()
            && self.required_gpu.complete && !self.actor_gpu_waiting()
            && self.parking_wire_priority().is_none() && !self.upgrades.active()
            && !self.worker_pool.priority()
            && let Some(ticket) = self.close.shade_waiting
            && physics.as_deref().is_none_or(|p| !p.needs_cpu_preparation(&self.cache))
            && (self.physics_jobs.is_empty() || (
                self.physics_jobs.len() == 1
                && self.cache.counts().pending_jobs == 1
                && self.physics_jobs.iter().all(|(loading, cancel)| {
                    !cancel.load(std::sync::atomic::Ordering::Acquire)
                        && self.cache.resident(loading.tile).is_some_and(|r|
                            r.ticket == *loading && r.ticket != ticket
                                && !r.required() && !r.cpu_required() && r.cpu_rejection.is_none())
                })
            ))
            && self.cache.resident(ticket.tile).is_some_and(|r| r.ticket == ticket && r.gpu_requested())
            && self.cache.residents().all(|r| !(r.required() || r.cpu_required()) || r.payload.is_some())
        {
            self.start_foot_shade(renderer, runtime, proxy, external, Some(ticket))?;
            external += self.shades.pending_jobs();
        }
        // Count a newly issued shade job against the same hard job ceiling.
        if plan_upgrade && let Some(p) = physics.as_deref_mut() {
            self.plan_r1_upgrade(p, external, eye, renderer, runtime, proxy, continuation)?;
        }
        // Project the occupied street before speculative view fetches refill
        // the queue. A valid bank alone cannot draw its ground-level rails.
        let home = self.coverage.at(point);
        if external == 0 && continuation.is_none() && !self.memory.pressure()
            && self.required_gpu.complete && !self.actor_gpu_waiting()
            && self.parking_wire_priority().is_none() && !self.upgrades.active()
            && self.physics_jobs.is_empty() && !self.worker_pool.priority()
            && self.overlay_ground.current(&self.cache)
            && let Some(page) = home.and_then(|tile| self.cache.resident(tile))
            && page.gpu_requested() && self.cache.playable(page.ticket.tile)
            && self.cache.residents().all(|r| !(r.required() || r.cpu_required()) || r.payload.is_some())
        {
            let ticket = page.ticket;
            self.start_static_tram_jobs(renderer, runtime, proxy, external, Some(ticket))?;
            external += self.tram_rails.pending_jobs() + self.tram_bed.pending_jobs();
        }
        let landmark_home = load_target
            .filter(|_| renderer.native_landmarks_ready())
            .and_then(|(target, _)| self.coverage.at(target));
        // A live image request can arrive while a CPU-only job is
        // running. Recheck demand every frame and keep the original ticket.
        if external == 0 && !self.upgrades.active() && self.physics_jobs.is_empty()
            && self.cache.counts().pending_jobs==0 {
            let ticket=self.cache.residents()
                .filter(|r| r.gpu_requested() && r.payload.as_ref().is_some_and(|p|p.deferred_land.is_some()))
                .min_by_key(|r|(!self.required_gpu.protected(r.ticket),r.priority(),r.ticket))
                .map(|r|r.ticket);
            if let Some(ticket)=ticket && let Some(job)=self.cache.begin_land(ticket,external){
                let proxy=proxy.clone();
                runtime.spawn_blocking(move||{
                    let _=proxy.send_event(Event::LandMesh(Box::new(job.run())));
                });
            }
        }
        static ROAD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let road = if game.driving && *ROAD.get_or_init(|| std::env::var_os("SOP_ROAD_AHEAD").as_deref()==Some(std::ffi::OsStr::new("1")))
            && !options.car_absent && options.player_air.is_none() && load_target.is_none()
            && !self.scatter_pending && !self.memory.pressure() && !self.worker_pool.priority()
            && !self.upgrades.active() && self.source.inner.dynamic_country().is_none()
            && game.car.vx.hypot(game.car.vy)>=6.
            && self.cache.counts().pending_jobs+external < self.cache.job_limit()
            && self.cache.residents().filter(|r| r.readiness==sop_world::streaming::Readiness::Queued)
                .try_fold(0, |n,r| (!self.required_gpu.protected(r.ticket)).then_some(n+1)).is_some_and(|n| n>=2)
        {
            let car = [game.car.x,game.car.y];
            self.coverage.at(car).and_then(|id|self.navigation.overview_batch(id).ok())
                .map(|local|sop_world::streaming::RoadAhead::predict(&self.coverage,&self.navigation.drive,
                    local,car,[game.car.vx,game.car.vy],game.car_support.level))
        } else { None };
        self.dispatch_world_tiles(game,point,load_target,landmark_home,physics.as_deref(),runtime,proxy,external,false,scatter_handoff,road.as_ref())?;
        drop(request_phase);
        let projection_phase = phase("world_projection");
        let _project_jobs=phase("project_jobs");
        // Give the player's actual water page the first idle optional cook.
        // Subsequent planners see the normal pending job and worker credit.
        if external==0 && !self.memory.pressure()
            && let Some(page)=home.and_then(|tile|self.cache.resident(tile))
            && page.gpu_requested() && matches!(page.readiness, Readiness::Coarse | Readiness::Fine)
        {
            self.start_water_job(renderer,runtime,proxy,self.optional_source_jobs()+physics.as_deref().map_or(0,|p|p.pending_jobs()),Some(page.ticket))?;
        }
        if external==0 {self.start_wire_job(runtime,proxy,false)?;}
        self.start_foot_shade(renderer,runtime,proxy,self.optional_source_jobs()+physics.as_deref().map_or(0,|p|p.pending_jobs())+self.tram_rails.pending_jobs()+self.tram_bed.pending_jobs()+self.water.pending_jobs(),None)?;
        if self.overlay_ground.current(&self.cache){self.start_static_tram_jobs(renderer,runtime,proxy,self.optional_source_jobs()+physics.as_deref().map_or(0,|p|p.pending_jobs()),None)?;}
        self.start_water_job(renderer,runtime,proxy,self.optional_source_jobs()+physics.as_deref().map_or(0,|p|p.pending_jobs()),None)?;
        let idle = external == 0 && self.cache.counts().pending_jobs == 0
            && self.physics_jobs.is_empty() && !self.upgrades.active()
            && self.navigation.pending_metadata_jobs() == 0
            && physics.as_deref().is_none_or(|p| p.pending_jobs() == 0);
        if idle && let Err(error) = self.country_places.start(
            self.index.clone(), self.source.clone(), self.navigation.drive.budget(),
            self.source_epoch, runtime, proxy,
        ) {
            tracing::debug!(%error,"country place names await shared Graph credit");
        }
        self.sync_required_gpu(renderer,physics.as_deref(),continuation,overhead)?;
        // Last in the existing worker queue. No new demand, world, Rapier
        // owner or renderer dependency is created to populate this cache.
        // A parking recipe waiting for this same lane has no running job
        // yet. Do not send another speculative cook ahead of that claim.
        // Required cooks above still run even when parking is waiting.
        #[cfg(feature="rapier-physics")]
        let peer = self.upgrades.lookahead_peer().filter(|_| {
            external == 0 && load_target.is_none() && !self.scatter_pending
                && self.constructor_source_bounds().is_none() && !self.r1_worker_lent()
                && self.physics_jobs.is_empty() && self.navigation.pending_metadata_jobs() == 0
                && !self.required_source_cpu_wait() && self.required_gpu.base_complete
        });
        #[cfg(feature="rapier-physics")]
        if (idle && self.required_gpu.complete || peer.is_some()) && continuation.is_none()
            && self.parking_wire_priority().is_none()
            && self.optional_source_jobs() == 0
            && self.wires.pending_jobs() + self.shades.pending_jobs() + self.tram_rails.pending_jobs()
                + self.tram_bed.pending_jobs() + self.water.pending_jobs() == 0
            && let Some(p) = physics.as_deref_mut()
            && let Some(radius) = self.memory.collision_lookahead()
            && let Some(work) = p.plan_lookahead(&self.cache, point,
                worker_pool::journey_point(point, self.index.tile, radius,
                    (game.driving && !options.car_absent && options.player_air.is_none()
                        && load_target.is_none()).then_some([game.car.vx, game.car.vy])), peer)
        {
            crate::native_physics_io::start_cook(work,runtime,proxy);
        }
        // A recovered page can already be drawable while its own rail bed
        // and water still compete with the entire optional camera ring.
        // Spend the same frame credit on the current player's committed
        // page first, behind physical, actor and required page admission.
        if self.required_gpu.complete && !self.actor_gpu_waiting() && self.shadow_wait.is_none()
            && let Some(page) = home.and_then(|tile| self.cache.resident(tile))
            && page.gpu_requested() && matches!(page.readiness, Readiness::Coarse | Readiness::Fine)
        {
            let home_ticket = page.ticket;
            let only = Some(home_ticket);
            self.water.upload(&mut self.cache, renderer, &mut bytes_left, only)?;
            self.tram_rails.upload(&mut self.cache, renderer, &mut bytes_left, only)?;
            self.tram_bed.upload(&mut self.cache, renderer, &mut bytes_left, only)?;
            for bank in [&mut self.tram_rails, &mut self.tram_bed] {
                if bytes_left != 0 && let Some(ticket) = bank.crossing(
                    &self.cache, home_ticket, point, |t| renderer.static_tram_page_ready(t),
                ) {
                    bank.upload(&mut self.cache, renderer, &mut bytes_left, Some(ticket))?;
                }
            }
        }
        drop(_project_jobs);
        let _project_primary=phase("project_primary");
        let mut ready: Vec<_> = self
            .cache
            .residents()
            .filter(|e| e.readiness == Readiness::Collision && e.gpu_requested())
            .map(|e| e.ticket)
            .collect();
        ready.sort_by_key(|t| (!self.required_gpu.protected(*t),!self.initial_source_upload_required(physics.as_deref(),*t),!self.cache.resident(t.tile).unwrap().required(), Some(t.tile) != home, *t));
        for ticket in ready {
            let resident=self.cache.resident(ticket.tile).unwrap();
            // A Scene-required resident may need its first Coarse publication
            // before the existing captured replacement can start. Blocking it
            // on Scene CPU readiness would block that very prerequisite. This
            // adds no demand: only the already-requested, fully reserved normal
            // upload below is eligible, with the same cursor/commit/ACK gates.
            if !source_priority::initial_upload(resident.readiness==Readiness::Collision,resident.gpu_requested(),
                self.required_gpu.protected(ticket),self.required_gpu.complete && self.shadow_wait.is_none(),
                self.initial_source_upload_required(physics.as_deref(),ticket)){continue;}
            if resident.gpu_bytes == 0 && !self.required_gpu.protected(ticket)
                && !self.initial_source_upload_required(physics.as_deref(), ticket)
                && self.water.defer_new_page(&self.cache, ticket) {
                continue;
            }
            let tile = self
                .cache
                .resident(ticket.tile)
                .unwrap()
                .payload
                .as_ref()
                .unwrap();
            if tile.deferred_land.is_some() {continue;}
            let total = view_distance::page_gpu_bytes(tile,renderer)?;
            let admitted=if self.upgrades.fallback_ticket(&self.cache,ticket).is_some(){self.cache.reserve_upload(ticket,total)}else if self.required_gpu.protected(ticket){self.required_gpu.claim.as_mut().is_some_and(|claim|self.cache.reserve_upload_from_claim(ticket,total,claim))}else{self.cache.reserve_upload(ticket,total)};
            if !admitted {continue;}
            let tile = self
                .cache
                .resident(ticket.tile)
                .unwrap()
                .payload
                .as_ref()
                .unwrap();
            let at = self.uploads.entry(ticket).or_default();
            let land=tile.land_use.as_ref().ok().and_then(Option::as_ref);
            renderer.expect_tile_land_use(ticket,land)?;
            if tile.world.tiles[0].metadata.has_water_overlay(){renderer.expect_water_ground_owner(ticket,&tile.chunks)?;}
            let fences=tile.mapped_fences.as_ref().ok().and_then(|p|p.as_deref()).filter(|_|renderer.mapped_fences_ready());
            renderer.expect_tile_mapped_fences(ticket,fences)?;
            let tram=tile.static_tram.as_ref().ok().and_then(|p|p.as_deref()).filter(|_|renderer.static_tram_ready());renderer.expect_tile_static_tram(ticket,tram)?;
            renderer.expect_tile_landmarks(ticket,&tile.world)?;
            let smoke=tile.chimney_smoke.as_ref().filter(|_|renderer.chimney_smoke_ready());renderer.expect_tile_chimney_smoke(ticket,smoke)?;
            // The Source relief/sky view is one more part of the same page.
            let relief=tile.ground_relief.as_ref().ok().and_then(Option::as_ref).filter(|_|renderer.ground_relief_ready());renderer.expect_tile_ground_relief(ticket,relief)?;
            let normal=tile.chunks.len();let typed=tile.facade_chunks.len();
            let land_end=normal+typed+land.map_or(0,|p|p.parts.len());
            let fence_end=land_end+fences.map_or(0,|p|p.upload_parts());
            let tram_end=fence_end+tram.map_or(0,|p|p.upload_parts());
            let relief_end=tram_end+usize::from(relief.is_some());
            let smoke_end=relief_end+smoke.map_or(0,|p|p.upload_parts());
            let count=smoke_end+tile.world.landmarks.replacements.len();
            while *at < count {
                if *at>=smoke_end {
                    if !renderer.upload_landmark_model_bounded(ticket,&tile.world,*at-smoke_end,&mut bytes_left)?{break;}
                    *at+=1;continue;
                }
                if *at>=relief_end {
                    let source=smoke.unwrap();let bytes=std::mem::size_of_val(source.part(*at-relief_end)?);
                    if bytes>bytes_left{break;}renderer.upload_chimney_smoke_part(ticket,source,*at-relief_end)?;bytes_left-=bytes;*at+=1;continue;
                }
                if *at>=tram_end {
                    let source=relief.unwrap();let bytes=source.upload_bytes();
                    if bytes>bytes_left{break;}renderer.upload_ground_relief(ticket,source)?;bytes_left-=bytes;*at+=1;continue;
                }
                if *at<normal+typed {
                    let n=renderer.upload_primary_batch(ticket,&tile.chunks,&tile.facade_chunks,*at,&mut bytes_left)?;
                    if n==0 {break;}
                    *at+=n;
                    continue;
                }
                if *at >= fence_end {
                    let n = renderer.upload_static_tram_batch(ticket, tram.unwrap(), &tile.world, *at - fence_end, &mut bytes_left)?;
                    if n == 0 { break; }
                    *at += n;
                    continue;
                }
                if *at < land_end {
                    let n = renderer.upload_land_use_batch(ticket, land.unwrap(), *at - normal - typed, &mut bytes_left)?;
                    if n == 0 { break; }
                    *at += n;
                    continue;
                }
                let bytes = fences.unwrap().upload_part(*at - land_end)?.bytes();
                if bytes > bytes_left {
                    break;
                }
                renderer.upload_mapped_fence_part(ticket, fences.unwrap(), *at - land_end)?;
                bytes_left = bytes_left.saturating_sub(bytes);
                *at += 1;
            }
            if *at == count {
                renderer.commit_tile_with_facades(
                    ticket,
                    tile.chunks.len(),
                    tile.facade_chunks.len(),
                )?;
                let retained=view_distance::page_retained_gpu_bytes(tile,renderer,&self.cache);
                anyhow::ensure!(renderer.acknowledged_landmark_gpu_bytes(ticket,&tile.world)?==tile.world.landmarks.retained_gpu_bytes(),"completed landmark retained invoice changed");
                anyhow::ensure!(self.cache.coarse_ready(ticket, retained),"completed Source page GPU publication lost exact ticket");
                if self.view_distance.published(ticket) {
                    renderer.recover_source_primary_history(ticket)?;
                }
                self.uploads.remove(&ticket);
            }
            if bytes_left == 0 {
                break;
            }
        }
        drop(_project_primary);
        let _project_extras=phase("project_extras");
        self.retire_render_fallbacks(renderer)?;
        self.sync_required_gpu(renderer,physics.as_deref(),continuation,overhead)?;
        // The exact mandatory actor claim is retried at the start of this
        // update. Optional fine banks must not race it while still refused;
        // all current geometry/CPU/physics owners stay retained and drawable.
        if self.required_gpu.complete && !self.actor_gpu_waiting() && self.shadow_wait.is_none() {
        self.upload_wires(renderer, &mut bytes_left)?;
        self.shades.upload(&mut self.cache,renderer,&mut bytes_left)?;
        self.water.upload(&mut self.cache,renderer,&mut bytes_left,None)?;
        self.tram_rails.upload(&mut self.cache,renderer,&mut bytes_left,None)?;
        self.tram_bed.upload(&mut self.cache,renderer,&mut bytes_left,None)?;
        }
        drop(_project_extras);
        drop(projection_phase);
        // Reconciliation can retire a world or attach a navigation batch after
        // the opening density pass. Publish its receipts before deciding whether
        // to advance. Missing real page credit still leaves tick_wait in force.
        if density_ready && !self.built_up_ready() {
            self.built_up.refresh(
                &self.index, &self.cache, self.navigation.revision(),
                self.navigation.built_up_receipts(),
            )?;
        }
        let ready = self.can_tick_with_options(game, options);
        if ready && !self.ready {
            game.camera.fresh = true;
        }
        self.ready = ready;
        Ok(())
    }
    fn market_cell(&self,id:TileId,world:&World,x:f64,y:f64)->bool{
        self.markets.active() && self.cache.resident(id).is_some_and(|r|self.markets.occupied(r.ticket, || world.base_index(x,y)))
    }
    fn street_furniture(&self,id:TileId,world:&World,x:f64,y:f64)->u8{
        if self.market_cell(id,world,x,y){255}else{self.benches.crowd_cell(&self.cache,id,x,y)}
    }
    fn resident_world(&self, x: f64, y: f64) -> Option<(TileId, &World)> {
        let id = self.coverage.at([x, y])?;
        let tile = self.cache.resident(id)?.payload.as_ref()?;
        Some((id, &tile.world))
    }
    fn world(&self, x: f64, y: f64) -> Option<&World> {
        self.resident_world(x, y).map(|(_, world)| world)
    }
    pub fn ground(&self, x: f64, y: f64) -> f64 {
        self.world(x, y).map_or(0., |w| w.ground(x, y))
    }
    pub fn blocked(&self, x: f64, y: f64) -> bool {
        // Physical callers retain the lower surface even where the
        // unlevelled pedestrian query can see a bridge above it.
        let Some((id, world)) = self.resident_world(x, y) else { return true; };
        let base = match self.landmark_base_cell_in(id,x,y) {
            landmarks::BaseCell::Unready => return true,
            landmarks::BaseCell::Unchanged => None,
            landmarks::BaseCell::Authored(blocked) => Some(blocked),
        };
        self.market_cell(id,world,x,y)||world.blocked_with_base(x,y,base)
    }
    #[allow(dead_code, reason = "Legacy host wrapper preserves default readiness")]
    pub fn can_tick(&self, g: &sop_core::play::Game) -> bool {
        self.can_tick_with_options(g, Default::default())
    }
    pub fn can_tick_with_options(
        &self,
        g: &sop_core::play::Game,
        options: sop_core::play::PlayOptions,
    ) -> bool {
        self.current_view_ready() && self.built_up.ready(self.navigation.revision()) && actors_playable_with(&self.coverage, g, options,|id|self.cache.resident(id).is_some_and(|r|self.coarse_image_ready(r.ticket)))
    }
    pub fn retry(&mut self) {
        self.downloads = Default::default();
        self.navigation.retry();
        self.wires.retry_failures(&self.cache);
        self.wire_backpressure = None;
        let ids: Vec<_> = self
            .cache
            .residents()
            .filter(|e| e.readiness == Readiness::Failed)
            .map(|e| e.ticket.tile)
            .collect();
        for id in ids {
            self.cache.retry(id);
        }
    }
    pub fn errors(&self) -> Vec<serde_json::Value> {
        self.cache
            .residents()
            .filter_map(|r| {
                // Capacity is visible backpressure, never a Source/data error.
                // Impossible single packets remain explicit terminal errors.
                if r.cpu_rejection.is_some_and(|r|r.needed_bytes<=r.limit_bytes){return None;}
                r.error
                    .as_ref()
                    .map(|e| serde_json::json!({"ticket":r.ticket,"error":e}))
            })
            .collect()
    }
    pub(crate) fn scripted_error(&self)->Option<(&'static str,&str)>{
        if let Some(error)=self.upgrades.scripted_first_error(){return Some(("physics.io.upgrade.error",error));}
        if let Some(error)=self.navigation.scripted_error(){return Some(error);}
        for r in self.cache.residents(){
            if r.cpu_rejection.is_some_and(|r|r.needed_bytes<=r.limit_bytes){continue;}
            if let Some(error)=r.error.as_deref(){return Some(("tile_errors",error));}
        }
        None
    }
    pub(crate) fn scripted_resource_check(&self)->Result<(),(&'static str,usize,usize)>{
        let c=self.cache.counts();
        for(field,used,limit)in [("cache.cpu_bytes",c.cpu_bytes,self.cache.cpu_limit()),("cache.gpu_bytes",c.gpu_bytes,self.cache.gpu_limit()),("cache.gpu_including_queue",c.gpu_bytes+c.external_gpu_bytes,self.gpu_profile.bytes()),("cache.tiles",c.wanted,self.cache.tile_limit()),("cache.jobs",c.pending_jobs,2)]{
            if used>limit{return Err((field,used,limit));}
        }
        if self.cache.cpu_limit()!=self.gpu_profile.cpu(){return Err(("cache.profile_cpu",self.cache.cpu_limit(),self.gpu_profile.cpu()));}
        Ok(())
    }
    fn forget_page_images(&mut self, ticket:Ticket, renderer:&mut Renderer) {
        drop(self.detach_page_images(ticket, renderer));
    }
    fn detach_page_images(&mut self, ticket: Ticket, renderer: &mut Renderer) -> sop_render::RetiredTile {
        self.shades.retire_render(ticket, renderer);
        self.water.retire_render(ticket, renderer);
        self.tram_rails.retire_render(ticket, renderer);
        self.tram_bed.retire_render(ticket, renderer);
        renderer.detach_tile(ticket)
    }
    pub(super) fn release_donors(&mut self){self.donors.clear();self.returned=Default::default();}
    pub(crate) fn refresh_memory(&mut self,adapter:&wgpu::Adapter,choice:sop_app::persistence::graphics::Choice,settings:&sop_app::persistence::graphics::Effective,half:bool,chip:u8,now:std::time::Instant) {
        let demand=gpu_profile::Demand::accepted(choice,settings,half,chip);
        let before=self.memory.pressure();
        self.memory.update(&mut self.gpu_profile,&mut self.cache,adapter,demand,now);
        if self.memory.collision_lookahead().is_none() {
            self.release_donors();
        } else {
            self.trim_cold_support();
        }
        if returned_donors::enabled(){
            let room=!self.memory.pressure() && self.donor_room();
            self.returned.expire(now,room);
        }
        if before!=self.memory.pressure(){self.last_demand=None;}
    }
    pub(crate) fn refresh_before_renderer(&mut self) {
        self.gpu_profile.before_renderer(&mut self.cache);
    }

    pub(crate) fn bind_cold_memory(&mut self, adapter: &wgpu::Adapter) -> Result<()> {
        self.bind_memory(adapter)?;
        self.memory.cold_adapter = Some(adapter.clone());
        Ok(())
    }

    pub(crate) fn bind_memory(&mut self, adapter: &wgpu::Adapter) -> Result<()> {
        if matches!(self.gpu_profile, gpu_profile::Profile::Historical) { return Ok(()); }
        let carve = self.gpu_profile.bytes().checked_sub(self.cache.gpu_capacity()).context("fixed renderer carve")?;
        let next = gpu_profile::Profile::rebind(adapter,gpu_profile::Governor::charged(self.cache.counts(),carve));
        let capacity = next.bytes().checked_sub(carve).context("available device budget below renderer carve")?;
        if self.memory.cold_adapter.take().as_ref() == Some(adapter)
            && self.memory.publish_cold(&mut self.gpu_profile, &mut self.cache, next, std::time::Instant::now())
        {
            return Ok(());
        }
        self.cache.set_memory_limits(next.cpu(), capacity)?;
        self.gpu_profile = next;
        self.memory=Default::default();
        Ok(())
    }
    pub fn device_reset(&mut self) {
        self.set_source_retirement_ready(true);
        advance_actor_revision(&mut self.actor_gpu_revision);
        self.required_gpu.reset();
        // Called after the old renderer retires, BEFORE replacement admission,
        // and idempotently at publication (including the initial renderer).
        // CPU geometry, collision and source jobs keep their existing owners.
        self.required_actor_gpu_wait=None;
        self.reserved_actor_gpu=None;
        self.required_sign_gpu_wait=None;
        self.reserved_sign_gpu=None;
        self.sign_gpu_overlap=0;
        self.last_demand=None;
        self.shadow_failed_gpu=None;
        self.shadow_wait=None;
        self.uploads.clear();
        self.wires.gpu_reset();
        self.water.reset_render();self.shades.reset_render();self.tram_rails.reset_render();self.tram_bed.reset_render();self.close.reset_render();
        self.cache.reset_render();
        self.upgrades.forget_fallbacks();
    }
    pub(super) fn wires_pending(&self)->usize {self.wires.pending_jobs()}
    pub(super) fn wire_lamp_revision(&self) -> u64 { self.wires.lamp_revision() }
    pub(super) fn wire_lamp_heads(&self) -> impl Iterator<Item=[f64;3]> + Clone + '_ {
        self.wires.lamp_heads(&self.cache)
    }
    pub fn wire_status(&self) -> serde_json::Value {
        let status=serde_json::json!({"cpu":self.wires.status(), "backpressure":self.wire_backpressure,"parking_home":self.parking_wire_priority(),"actor_gpu_allowance":sop_render::tram_wires::ACTOR_GPU_ALLOWANCE_BYTES,"actor_gpu_buffers":sop_render::tram_wires::ACTOR_GPU_BYTES,"actor_upload_limit":sop_render::tram_wires::ACTOR_UPLOAD_BYTES});
        #[cfg(feature="rapier-physics")] let status={let mut status=status;status["poles"]=self.wire_poles.status();status};
        status
    }
    fn start_wire_job(
        &mut self,
        runtime: &tokio::runtime::Runtime,
        proxy: &EventLoopProxy<Event>,
        posts_only: bool,
    ) -> Result<()> {
        if self.water.pending_jobs()!=0 || self.wires.pending_jobs() != 0 {
            return Ok(());
        }
        let pending = self.cache.counts().pending_jobs;
        // A missing physical post holds the entire next step. Its receipt
        // pins only current residents, so a still Loading street cannot be
        // an input. Use the same paid second slot as a required shape cook.
        // Leave parking and optional wire work behind the coarse queue.
        #[cfg(feature="rapier-physics")]
        let peer = if pending == 0 {
            None
        } else {
            if !posts_only || self.memory.pressure() || self.upgrades.active()
                || self.r1_worker_lent() || self.physics_jobs.len() != 1
                || self.source.inner.dynamic_country().is_some()
            {
                return Ok(());
            }
            let Some((ticket, cancel)) = self.physics_jobs.iter().next() else { return Ok(()); };
            if cancel.load(std::sync::atomic::Ordering::Acquire) { return Ok(()); }
            let cap = worker_pool::city_companion(&self.cache, *ticket,
                self.memory.collision_cpu_target(), pending);
            if cap == 0 { return Ok(()); }
            Some((*ticket, cap))
        };
        #[cfg(not(feature="rapier-physics"))]
        if pending != 0 { return Ok(()); }
        #[cfg(feature="rapier-physics")]
        let post = self.wires.plan_for_posts(&self.cache,self.wire_poles.source_wait())?;
        #[cfg(not(feature="rapier-physics"))]
        let post = None;
        let selected = if post.is_some() || posts_only {
            post
        } else if let Some(home) = self.parking_wire_priority() {
            self.wires.plan_for_parking(&self.cache,home)?
        } else {
            self.wires.plan(&self.cache)?
        };
        let Some(plan) = selected else {
            return Ok(());
        };
        #[cfg(feature="rapier-physics")]
        let plan = {
            let mut plan = plan;
            let available = peer.map_or_else(|| self.cache.cpu_headroom(), |(_, cap)| cap);
            if self.source.inner.dynamic_country().is_none() && available < plan.temporary_bytes() {
                plan.fit_required_post(&self.cache,self.wire_poles.source_wait(),available)?;
            }
            if peer.is_some() && plan.temporary_bytes() > available { return Ok(()); }
            plan
        };
        let plan=if self.source.inner.dynamic_country().is_some(){plan.with_country_working()?}else{plan};
        let Some(permit) = self.cache.reserve_temporary_cpu(plan.temporary_bytes()) else {
            self.wires.budget_refused(plan.ticket());
            self.wire_backpressure = Some("shared CPU budget");
            return Ok(());
        };
        #[cfg(feature="rapier-physics")]
        if posts_only {
            tracing::debug!(target:"sop_native::residency", ticket=?plan.ticket(), ?peer,
                bytes=plan.temporary_bytes(), "physical wire preparation");
        }
        let work = self.wires.start(&self.cache, plan, permit)?;
        self.wire_backpressure = None;
        let key = work.completion_key();
        let source = self.source.clone();
        let proxy = proxy.clone();
        let scratch = source.inner.country_scratch(&self.cache, work.ticket().tile);
        runtime.spawn(async move {
            let fetched = async {
                anyhow::ensure!(!work.cancelled(), "fine-wire fetch cancelled");
                let country=if source.inner.dynamic_country().is_some(){Some(source.inner.scoped_country(work.index(),work.ticket().tile,work.cancel_flag(),crate::assets::dynamic_country::Credit::Worker(work.permit()))?.with_scratch(scratch.as_ref())?)}else{None};
                let bounded = crate::native_wire_assets::Bounded::new(
                    &source,
                    work.ticket().tile,
                    work.expected_encoded_limit(),
                    work.cancel_flag(),
                )?.with_country(country.as_ref());
                sop_world::tile_job::WireInputs::fetch(&bounded, work.home()).await
            }
            .await;
            drop(scratch);
            let result = match fetched {
                Ok(bytes) => tokio::task::spawn_blocking(move || work.prepare(bytes))
                    .await
                    .map_err(|e| format!("fine-wire worker: {e}")),
                Err(error) => Ok(work.fetch_failed(error)),
            };
            let event = match result {
                Ok(done) => Event::StreamWires(Box::new(done)),
                Err(error) => Event::StreamWiresFailed(key, error),
            };
            let _ = proxy.send_event(event);
        });
        Ok(())
    }
    pub fn complete_wires(
        &mut self,
        done: crate::native_stream_wires::Finished<sop_world::streaming::TemporaryCpu>,
    ) -> Result<bool> {
        let mut candidate = self.wires.complete(&self.cache, done);
        let ticket = candidate.ticket();
        let bytes = candidate.bytes();
        let ready = candidate.receipt().is_some();
        if let Some(error) = candidate.error() {
            tracing::debug!(?ticket, kind=error.kind, message=%error.message, "standing wire preparation refused");
        }
        // A single event owns this publication. Release temporary pins/staging
        // before charging its retained CPU receipt under the same cache cap.
        candidate.release_reservation();
        let accepted = ready && self.cache.add_fine_cpu_bytes(ticket, bytes);
        if accepted {
            self.wires.publish(&self.cache, candidate)?;
            self.wire_backpressure = None;
        } else if ready {
            self.wire_backpressure = Some("shared retained CPU budget");
        }
        self.invalidate(); // A coverage refusal may have discovered a neighbor.
        Ok(accepted)
    }
    pub fn wire_worker_failed(
        &mut self,
        key: crate::native_stream_wires::CompletionKey,
        error: String,
    ) -> bool {
        self.wires.worker_failed(&self.cache, key, error)
    }
    #[cfg(feature="rapier-physics")]
    pub fn update_wire_poles(&mut self,epoch:u64,physics:&mut crate::native_physics_main::State,renderer:&mut Renderer,walker:Option<[f64;2]>)->Result<()>{
        let result=self.wire_poles.update(epoch,&self.cache,&self.wires,physics,renderer,walker);
        physics.hold_wire_poles(result.is_err()||!physics.post_sources_initialized(epoch)?);self.wire_poles.error=result.as_ref().err().map(|e|format!("{e:#}"));result
    }
    fn upload_wires(&mut self, renderer: &mut Renderer, bytes_left: &mut usize) -> Result<()> {
        if !renderer.native_wires_ready() {
            return Ok(());
        }
        loop {
            let next = self
                .wires
                .uploads(&self.cache)
                .find(|(ticket, _)| {
                    self.cache
                        .resident(ticket.tile)
                        .is_some_and(|r| r.ticket == *ticket && r.readiness == Readiness::Coarse)
                })
                .map(|(ticket, receipt)| (ticket, Arc::clone(receipt)));
            let Some((ticket, receipt)) = next else {
                break;
            };
            let g = &receipt.geometry;
            let geometry = sop_render::tram_wires::Geometry {
                wires: &g.wires,
                garlands: &g.garlands,
                poles: &g.poles,
                bounds: g.bounds,
            };
            let bytes = g.wires.len() * sop_render::tram_wires::WIRE_STRIDE as usize
                + g.poles.len() * sop_render::tram_wires::POLE_STRIDE as usize
                + g.garlands.len() * sop_render::tram_wires::GARLAND_STRIDE as usize;
            if bytes > *bytes_left {
                break;
            }
            if renderer.can_install_wire_tile(ticket, geometry).is_err() {
                self.wire_backpressure = Some("standing wire GPU bank");
                break;
            }
            if !self.cache.fine_ready(ticket, bytes) {
                self.wire_backpressure = Some("shared GPU budget");
                break;
            }
            renderer.install_wire_tile(ticket, geometry)?;
            anyhow::ensure!(
                self.wires.mark_uploaded(&self.cache, ticket),
                "wire upload lost CPU owner"
            );
            *bytes_left -= bytes;
        }
        Ok(())
    }
}

#[cfg(test)]
fn actors_playable<T>(
    coverage: &Coverage,
    cache: &Cache<T>,
    g: &sop_core::play::Game,
    options: sop_core::play::PlayOptions,
) -> bool {
    actors_playable_with(coverage,g,options,|id|cache.playable(id))
}
fn actors_playable_with(coverage:&Coverage,g:&sop_core::play::Game,options:sop_core::play::PlayOptions,playable:impl Fn(TileId)->bool)->bool{
    let car = [g.car.x, g.car.y];
    let foot = options.player_air.map_or([g.walker.x,g.walker.y],|(_,s)|s.point);
    let points = if g.requires_car_support(options) {
        [Some(car), (!g.driving).then_some(foot)]
    } else {
        [Some(foot), None]
    };
    points.into_iter().flatten().all(|p| {
        [-8., 8.].into_iter().all(|x| {
            [-8., 8.].into_iter().all(|y| {
                coverage
                    .at([p[0] + x, p[1] + y])
                    .is_some_and(&playable)
            })
        })
    })
}
fn optional_car_interest(
    coverage: &Coverage,
    demand: &mut Vec<sop_world::streaming::Demand>,
    position: [f64; 2],
    predicted: [f64; 2],
) -> Result<()> {
    for (priority, point) in [(1500, position), (2500, predicted)] {
        anyhow::ensure!(
            point.into_iter().all(f64::is_finite),
            "invalid optional car streaming point"
        );
        // Same complete 8m footprint as NativeKnown car preflight. Unknown map
        // cells never mint tiles or become required; body/lease stays retained.
        for x in [-8., 0., 8.] {
            for y in [-8., 0., 8.] {
                if let Some(tile) = coverage.at([point[0] + x, point[1] + y]) {
                    demand.push(sop_world::streaming::Demand { cpu_required: false, gpu_requested: true,
                        tile,
                        priority,
                        required: false,
                    });
                }
            }
        }
    }
    Ok(())
}
/// Same complete 8m footprint used by actors_playable / NativeKnown.
fn required_footprint(
    coverage: &Coverage,
    demand: &mut Vec<sop_world::streaming::Demand>,
    point: [f64; 2],
    priority: u64,
) -> Result<()> {
    anyhow::ensure!(
        point.into_iter().all(f64::is_finite),
        "invalid required actor streaming point"
    );
    for x in [-8., 0., 8.] {
        for y in [-8., 0., 8.] {
            if let Some(tile) = coverage.at([point[0] + x, point[1] + y]) {
                demand.push(sop_world::streaming::Demand { cpu_required: false, gpu_requested: true,
                    tile,
                    priority,
                    required: true,
                });
            }
        }
    }
    Ok(())
}
fn cold_player_ring(coverage:&Coverage,point:[f64;2],seed:TileId,index:&MapIndex,radius:f64,limit:usize)->Result<Vec<sop_world::streaming::Demand>> {
    let mut ring=coverage.demand(point,point,point,2)?;
    // The first camera may move at publication. Only queue discretionary
    // eye tiles inside the current preset's measured lookahead. They keep
    // normal eye priority and can retire on the first actual reconciliation.
    ring.retain(|d|{
        if d.required {return true;}
        let centre=[(f64::from(d.tile.0)+0.5)*index.tile-index.origin[0],
                    (f64::from(d.tile.1)+0.5)*index.tile-index.origin[1]];
        worker_pool::near_source(point,centre,index.tile,radius)
    });
    // Coincident player, eye and prediction generate duplicate rows. Keep
    // the same minimum priority as Cache::reconcile for each actual tile.
    ring.sort_unstable_by_key(|d|(d.tile,d.priority));
    ring.dedup_by_key(|d|d.tile);
    if ring.len()>limit {ring.retain(|d|d.required);}
    for d in &mut ring{d.required=d.tile==seed;}
    Ok(ring)
}

fn merge_demand_role(old:&mut sop_world::streaming::Demand,needed:sop_world::streaming::Demand){
    debug_assert_eq!(old.tile,needed.tile);
    old.required|=needed.required;old.cpu_required|=needed.cpu_required;
    old.gpu_requested|=needed.gpu_requested;old.priority=old.priority.min(needed.priority);
}
fn ground_interest(demand: &mut Vec<sop_world::streaming::Demand>, tile: TileId, priority: u64, required: bool) {
    if let Some(row) = demand.iter_mut().find(|row| row.tile == tile) {
        row.priority = row.priority.min(priority);
        row.cpu_required |= required;
    } else {
        demand.push(sop_world::streaming::Demand {
            tile, priority, cpu_required: required, gpu_requested: false, required: false,
        });
    }
}
#[cfg(test)]
fn actor_demands(
    coverage: &Coverage,
    game: &sop_core::play::Game,
    view: StreamView,
    city: impl IntoIterator<Item = ([f64; 2], [f64; 2])>,
    options: sop_core::play::PlayOptions,
) -> Result<Vec<sop_world::streaming::Demand>> {
    actor_demands_with_current_support(coverage, game, view, city, options, false, |_| false)
}

const CITY_INTEREST_LIMIT:usize=1024 + sop_core::crowd::population::PEOPLE*sop_core::crowd::population::MAX_FACTOR+sop_core::crowd::population::EXTRA_PICTURES+1326+64;

fn actor_demands_with_current_support(
    coverage: &Coverage,
    game: &sop_core::play::Game,
    view: StreamView,
    city: impl IntoIterator<Item = ([f64; 2], [f64; 2])>,
    options: sop_core::play::PlayOptions,
    population_support_consumed: bool,
    retain_current: impl Fn(TileId) -> bool,
) -> Result<Vec<sop_world::streaming::Demand>> {
    let StreamView {
        eye,
        overhead_load: _,
        precipitation_origin: _,
        photo_target,
        load_target,
        activity_target,
        support_target,
        precredit_pages, ambulances: _,
    } = view;
    let (p, v) = if let Some((_,s))=options.player_air{(s.point,s.velocity)}else if game.driving {
        ([game.car.x, game.car.y], [game.car.vx, game.car.vy])
    } else {
        (
            [game.walker.x, game.walker.y],
            [game.walker.vx, game.walker.vy],
        )
    };
    let predicted = [p[0] + v[0] * 3., p[1] + v[1] * 3.];
    let mut demand = coverage.demand(p, eye, predicted, 2)?;
    // Keep the ordinary view/prediction workload, but reserve only the real
    // support footprint as required. Coverage::demand's blanket neighboring
    // rings otherwise retain search-only worlds ahead of a required cook.
    for row in &mut demand {
        row.required = false;
    }
    required_footprint(coverage, &mut demand, p, 0)?;
    required_footprint(coverage, &mut demand, predicted, 1000)?;
    required_footprint(coverage, &mut demand, eye, 2000)?;
    if !game.driving && game.requires_car_support(options) {
        required_footprint(coverage, &mut demand, [game.car.x, game.car.y], 0)?;
    }
    if !options.car_absent && !game.requires_car_support(options) {
        optional_car_interest(
            coverage,
            &mut demand,
            [game.car.x, game.car.y],
            [game.car.x + game.car.vx * 3., game.car.y + game.car.vy * 3.],
        )?;
    }
    // Keep the current scene intact while an owned load candidate waits
    // for real destination collision/coarse data. No actor teleport yet.
    if let Some((target,radius)) = load_target {
        let mut nearby = sop_world::streaming::NearbyTiles::new(64)?;
        coverage.around(target, radius, &mut nearby)?;
        for (distance, tile) in nearby.entries() {
            demand.push(sop_world::streaming::Demand { cpu_required: false, gpu_requested: true,
                tile: *tile,
                priority: *distance as u64,
                required: true,
            });
        }
    }
    if let Some((target,_)) = photo_target {
        anyhow::ensure!(
            target.into_iter().all(f64::is_finite),
            "invalid Photo terrain point"
        );
        if let Some(tile) = coverage.at(target) {
            demand.push(sop_world::streaming::Demand { cpu_required: false, gpu_requested: true,
                tile,
                priority: PHOTO_TARGET_PRIORITY,
                required: false,
            });
        }
    }
    if let Some(pages) = precredit_pages {
        for &tile in pages.held() { ground_interest(&mut demand, tile, 0, true); }
    }
    if let Some(target)=support_target {
        let tile=coverage.at(target).ok_or_else(||anyhow::anyhow!("police sight demand outside map"))?;
        demand.push(sop_world::streaming::Demand{ cpu_required: false, gpu_requested: true,tile,priority:0,required:true});
    }
    if let Some(target) = activity_target {
        anyhow::ensure!(
            target.into_iter().all(f64::is_finite),
            "invalid mission streaming point"
        );
        // Actual spawnAt standAt searches up to 20m. Cover that search and its
        // support footprint without making the remote job hold the player.
        for x in [-24., 0., 24.] {
            for y in [-24., 0., 24.] {
                if let Some(tile) = coverage.at([target[0] + x, target[1] + y]) {
                    demand.push(sop_world::streaming::Demand { cpu_required: false, gpu_requested: true,
                        tile,
                        priority: 1750,
                        required: false,
                    });
                }
            }
        }
    }
    // Collision/coarse interest follows actual city actors too. Unknown
    // coordinates outside the declared map never become invented tiles.
    for (n, (position, predicted)) in city.into_iter().enumerate() {
        // The host chains vehicle, Crowd, pending, parking, service and transit
        // interests. This bounds the combined iterator, independent of leases.
        anyhow::ensure!(n < CITY_INTEREST_LIMIT, "logical Source city streaming interest budget");
        for (tier, point) in [(1500, position), (2500, predicted)] {
            anyhow::ensure!(
                point.into_iter().all(f64::is_finite),
                "invalid city streaming point"
            );
            for x in [-CITY_SUPPORT_HALF, CITY_SUPPORT_HALF] {
                for y in [-CITY_SUPPORT_HALF, CITY_SUPPORT_HALF] {
                    if let Some(tile) = coverage.at([point[0] + x, point[1] + y]) {
                        // The acknowledged Population tail still owns its
                        // topology and pending choice, but no longer queries
                        // far logical actors' old floors in this same frame.
                        // Actual Scene/constructor/chosen-support/render pins
                        // are added independently by their existing owners.
                        let required=tier==1500&&!population_support_consumed&&retain_current(tile);
                        ground_interest(&mut demand, tile, tier, required);
                    }
                }
            }
        }
    }
    Ok(demand)
}

/// CPU-only Source constructor grid. GPU reupload cannot change its choices;
/// absent/unprepared Source cells stay solid. It supplies no playable support.
pub(crate) struct ConstructorGrid<'a>(pub(crate) &'a Streaming);
impl Ground for ConstructorGrid<'_> {
    fn walker_fence(&self,x:f64,y:f64,up:f64,ground:Option<f64>)->Result<bool,sop_core::network::NetworkError>{
        self.0.walker_fence(x,y,up,ground)
    }
    fn doorstep_at(&self,x:f64,y:f64)->bool{self.0.doorstep_at(x,y)}
    fn crowd_fence(&self, x:f64, y:f64, radius:f64, up:f64, include:&dyn Fn(i32,i32)->bool) -> Result<bool, sop_core::network::NetworkError> {
        self.0.standing_fence(x,y,radius,up,include)
    }
    fn ready(&self,x:f64,y:f64)->bool {self.0.ready(x,y)}
    fn height(&self,_x:f64,_y:f64)->f64 {f64::NAN}
    fn solid(&self,x:f64,y:f64)->bool {self.base_cell(x,y)!=0}
    fn base_cell(&self,x:f64,y:f64)->u8 {
        self.0.grid_at(x,y)
    }
}

/// Read-only CPU collision/support for presentation bootstrap before GPU pages
/// are installed. GroundView also authenticates CPU query support; controlled
/// actor visibility and Scene/R2 collider readiness are checked independently.
pub struct PreparedGround<'a> {
    bounded: &'a World,
    stream: Option<&'a Streaming>,
}
impl<'a> PreparedGround<'a> {
    pub fn new(bounded: &'a World, stream: Option<&'a Streaming>) -> Self {
        Self { bounded, stream }
    }
    fn world(&self, x: f64, y: f64) -> Option<&World> {
        if let Some(stream) = self.stream {
            stream.world(x, y)
        } else {
            let b = self.bounded.bounds;
            (x >= b[0] && y >= b[1] && x <= b[2] && y <= b[3]).then_some(self.bounded)
        }
    }
}
impl Ground for PreparedGround<'_> {
    fn tram_level(&self,x:f64,y:f64)->Option<i32>{self.world(x,y).and_then(|w|w.tram_level(x,y))}
    fn tram_stop_lanes(&self,x:f64,y:f64)->&[sop_core::play::TramStopLane]{self.world(x,y).map_or(&[],|w|w.tram_stop_lanes(x,y))}
    fn placement_cell(&self, x: f64, y: f64) -> Option<u8> {
        match self.stream {
            Some(stream) => stream.placement_cell(x,y),
            None => self.world(x,y)?.placement_cell(x,y),
        }
    }
    fn walker_cell_at(&self,x:f64,y:f64,level:i32,z:f64)->u8{
        self.world(x,y).map_or(255,|w|w.walker_cell_at(x,y,level,z))
    }
    fn walker_fence(&self,x:f64,y:f64,up:f64,ground:Option<f64>)->Result<bool,sop_core::network::NetworkError>{
        self.stream.map_or_else(||self.bounded.walker_fence(x,y,up,ground),|s|s.walker_fence(x,y,up,ground))
    }
    fn doorstep_at(&self,x:f64,y:f64)->bool{self.stream.is_some_and(|s|s.doorstep_at(x,y))}
    fn crowd_fence(&self, x:f64, y:f64, radius:f64, up:f64, include:&dyn Fn(i32,i32)->bool) -> Result<bool, sop_core::network::NetworkError> {
        self.stream.map_or_else(||self.bounded.crowd_fence(x,y,radius,up,include), |s| s.standing_fence(x,y,radius,up,include))
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world(x, y).and_then(|w| w.road_at(x, y))
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        self.world(x, y).is_some()
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        self.world(x, y).map_or(f64::NAN, |w| w.ground(x, y))
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        self.world(x, y)
            .map_or(f64::NAN, |w| w.terrain_height(x, y))
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.world(x, y).is_none_or(|w| w.blocked(x, y))
    }
    fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        self.world(x, y).map_or(255, |w| w.cell_at(x, y, level, z))
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        self.world(x, y).map_or(255, |w| w.base_cell(x, y))
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.world(x, y)
            .map_or(f64::NAN, |w| w.level_height(x, y, level))
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.world(x, y)
            .map_or(f64::NAN, |w| w.raw_level_height(x, y, level))
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        self.stream
            .map_or_else(|| self.bounded.rooftop_at(x, y), |s| s.rooftop_at(x, y))
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world(x, y).and_then(|w| w.water_at(x, y))
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        self.world(x, y).map_or(f64::NAN, |w| w.water_height(x, y))
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        self.world(x, y).is_some_and(|w| w.has_levels(x, y))
    }
    fn each_level(&self, x: f64, y: f64, f: &mut dyn FnMut(i32, f64)) {
        if let Some(w) = self.world(x, y) {
            w.each_level(x, y, f)
        }
    }
    fn revision(&self, x: f64, y: f64) -> u64 {
        self.stream.map_or(0, |s| s.revision(x, y))
    }
}

pub enum GroundView<'a> {
    Bounded(&'a World),
    Stream(&'a Streaming),
}
impl<'a> GroundView<'a> {
    pub(super) fn needs_tunnel_cut(&self,x:f64,y:f64,level:i32)->bool {
        level<0 && self.boat_world(x,y).is_none_or(|w|w.needs_tunnel_cut(x,y,level))
    }
    pub(super) fn sight_trunk(&self,x:f64,y:f64)->bool{
        let Some(world)=self.boat_world(x,y)else{return true};
        world.standing_error.is_some()||world.standing.as_ref().is_some_and(|p|p.occupancy.blocked(x,y))
    }
    pub fn boat_waters(&self)->BoatWaters<'_,'a>{BoatWaters{ground:self}}
    fn boat_world(&self,x:f64,y:f64)->Option<&World>{match self{Self::Stream(s)=>s.world(x,y),Self::Bounded(w)=>{let b=w.bounds;(x>=b[0]&&y>=b[1]&&x<b[2]&&y<b[3]).then_some(*w)}}}

    pub fn new(bounded: &'a World, stream: Option<&'a Streaming>) -> Self {
        stream.map_or(Self::Bounded(bounded), Self::Stream)
    }
    pub fn ground(&self, x: f64, y: f64) -> f64 {
        match self {
            Self::Bounded(w) => w.ground(x, y),
            Self::Stream(w) => w.ground(x, y),
        }
    }
    pub fn blocked(&self, x: f64, y: f64) -> bool {
        match self {
            Self::Bounded(w) => w.blocked(x, y),
            Self::Stream(w) => w.blocked(x, y),
        }
    }
}
impl Ground for GroundView<'_> {
    fn tram_level(&self,x:f64,y:f64)->Option<i32>{match self{Self::Stream(w)=>w.tram_level(x,y),Self::Bounded(w)=>w.tram_level(x,y)}}
    fn tram_stop_lanes(&self,x:f64,y:f64)->&[sop_core::play::TramStopLane]{match self{Self::Stream(w)=>w.tram_stop_lanes(x,y),Self::Bounded(w)=>w.tram_stop_lanes(x,y)}}
    fn placement_region_ready(&self, bounds:[[f64;2];2])->bool { self.source_crowd_region_ready(bounds) }
    fn outside_coverage(&self, x:f64, y:f64) -> bool {
        match self { Self::Stream(w)=>w.outside_coverage(x,y), Self::Bounded(w)=>w.outside_coverage(x,y) }
    }
    fn unloaded_tile(&self, x: f64, y: f64) -> bool {
        matches!(self, Self::Stream(w) if w.unloaded_tile(x, y))
    }
    fn walker_cell_at(&self,x:f64,y:f64,level:i32,z:f64)->u8{
        match self {Self::Stream(w)=>w.walker_cell_at(x,y,level,z),Self::Bounded(w)=>w.walker_cell_at(x,y,level,z)}
    }
    fn placement_cell(&self,x:f64,y:f64)->Option<u8> {
        match self { Self::Stream(w)=>w.placement_cell(x,y), Self::Bounded(w)=>w.placement_cell(x,y) }
    }
    fn walker_fence(&self,x:f64,y:f64,up:f64,ground:Option<f64>)->Result<bool,sop_core::network::NetworkError>{
        match self { Self::Stream(w)=>w.walker_fence(x,y,up,ground), Self::Bounded(w)=>w.walker_fence(x,y,up,ground) }
    }
    fn doorstep_at(&self,x:f64,y:f64)->bool{matches!(self, Self::Stream(w) if w.doorstep_at(x,y))}
    fn crowd_fence(&self, x:f64, y:f64, radius:f64, up:f64, include:&dyn Fn(i32,i32)->bool) -> Result<bool, sop_core::network::NetworkError> {
        match self { Self::Stream(w)=>w.standing_fence(x,y,radius,up,include), Self::Bounded(w)=>w.crowd_fence(x,y,radius,up,include) }
    }
    fn ready_region(&self,bounds:[[f64;2];2])->bool {match self{Self::Bounded(w)=>w.ready_region(bounds),Self::Stream(w)=>w.ready_region(bounds)}}
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        match self {
            Self::Bounded(w) => w.road_at(x, y),
            Self::Stream(w) => w.road_at(x, y),
        }
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        match self {
            Self::Bounded(w) => w.rooftop_at(x, y),
            Self::Stream(w) => w.rooftop_at(x, y),
        }
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        match self {
            Self::Bounded(w) => w.water_at(x, y),
            Self::Stream(w) => w.water_at(x, y),
        }
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        match self {
            Self::Bounded(w) => w.water_height(x, y),
            Self::Stream(w) => w.water_height(x, y),
        }
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        match self {
            Self::Bounded(w) => w.ready(x, y),
            Self::Stream(w) => w.ready(x, y),
        }
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        self.ground(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.blocked(x, y)
    }
    fn base_cell(&self,x:f64,y:f64)->u8 {
        match self {
            Self::Bounded(w) => w.base_cell(x,y),
            Self::Stream(w) => w.base_cell(x,y),
        }
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        match self {
            Self::Bounded(w) => w.level_height(x, y, level),
            Self::Stream(w) => w.level_height(x, y, level),
        }
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        match self {
            Self::Bounded(w) => w.raw_level_height(x, y, level),
            Self::Stream(w) => w.raw_level_height(x, y, level),
        }
    }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        match self {
            Self::Bounded(w) => w.each_level(x, y, visit),
            Self::Stream(w) => w.each_level(x, y, visit),
        }
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        match self {
            Self::Bounded(w) => w.has_levels(x, y),
            Self::Stream(w) => w.has_levels(x, y),
        }
    }
    fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        match self {
            Self::Bounded(w) => w.cell_at(x, y, level, z),
            Self::Stream(w) => w.cell_at(x, y, level, z),
        }
    }
    fn revision(&self, x: f64, y: f64) -> u64 {
        match self {
            Self::Bounded(w) => w.revision(x, y),
            Self::Stream(w) => w.revision(x, y),
        }
    }
}
impl Streaming {
    pub(crate) fn placement_tiles(&self, bounds: [[f64;2];2]) -> Option<Vec<serde_json::Value>> {
        Some(self.coverage.source_support(bounds).ok()?.map(|id| {
            let item = self.cache.resident(id);
            serde_json::json!({
                "tile":id, "generation":item.map(|r|r.ticket.generation),
                "resident":item.is_some_and(|r|r.payload.is_some()),
                "landmarks":self.landmark_tile_ready(id)
            })
        }).collect())
    }
    pub(crate) fn source_crowd_region_ready(&self,bounds:[[f64;2];2])->bool {
        self.coverage.source_support(bounds).is_ok_and(|mut tiles|tiles.all(|id|self.cache.resident(id).is_some_and(|r|r.payload.is_some())&&self.landmark_tile_ready(id)))
    }
}
impl GroundView<'_> {
    pub(crate) fn source_crowd_region_ready(&self,bounds:[[f64;2];2])->bool {
        match self {Self::Bounded(w)=>w.ready_region(bounds),Self::Stream(w)=>w.source_crowd_region_ready(bounds)}
    }
}
impl Streaming {
    fn overlay_cell_at(&self, x: f64, y: f64, level: i32, z: f64,walker:bool) -> u8 {
        let Some((id, world)) = self.resident_world(x, y) else { return 255 };
        if level == sop_core::support::ROOFTOP {
            return if (self.rooftop_at(x, y) - z).abs() <= sop_core::support::CLIMB {
                0
            } else {
                255
            };
        }
        let base=match self.landmark_base_cell_in(id,x,y){landmarks::BaseCell::Unready=>return 255,landmarks::BaseCell::Unchanged=>None,landmarks::BaseCell::Authored(blocked)=>Some(blocked)};
        let furniture=self.street_furniture(id,world,x,y);
        let raw=world.tile_cell(x,y,base,walker,furniture);
        if raw==0 && level==0 {
            return self.close.overlay_cell(raw,x,y,level);
        }
        world.project_cell(x,y,level,z,raw)
    }
}
impl Ground for Streaming {
    fn tram_level(&self,x:f64,y:f64)->Option<i32>{self.world(x,y).and_then(|w|w.tram_level(x,y))}
    fn tram_stop_lanes(&self,x:f64,y:f64)->&[sop_core::play::TramStopLane]{self.world(x,y).map_or(&[],|w|w.tram_stop_lanes(x,y))}
    fn placement_region_ready(&self, bounds:[[f64;2];2])->bool { self.source_crowd_region_ready(bounds) }
    fn outside_coverage(&self, x: f64, y: f64) -> bool {
        x.is_finite() && y.is_finite() && self.coverage.at([x,y]).is_none()
    }
    fn unloaded_tile(&self, x: f64, y: f64) -> bool {
        self.coverage.at([x, y]).is_some_and(|id| self.coverage.contains_tile(id) && self.cache.resident(id).is_none())
    }
    fn base_cell(&self,x:f64,y:f64)->u8 {
        let Some((id, world))=self.resident_world(x,y) else {return 255};
        // tiles.ts support guesses and tracked bridge entry read the raw
        // worker grid. Contact probes still use the authored collision mask.
        if matches!(self.landmark_base_cell_in(id,x,y), landmarks::BaseCell::Unready) {
            return 255;
        }
        world.placement_raw(x,y,self.street_furniture(id,world,x,y))
    }
    fn placement_cell(&self,x:f64,y:f64)->Option<u8> {
        let Some((id, world)) = self.resident_world(x,y) else {
            return self.outside_coverage(x,y).then_some(255);
        };
        // Keep the cross-tile readiness barrier. Authored triangle deltas
        // affect physical contacts, not tiles.ts worker outlines.
        if matches!(self.landmark_base_cell_in(id,x,y), landmarks::BaseCell::Unready) {
            return None;
        }
        let furniture = self.street_furniture(id,world,x,y);
        let cell = world.crowd_grid_at(x,y,furniture);
        if self.scatter_pending && tracing::enabled!(target:"sop_native::placement", tracing::Level::TRACE)
            && let Some(row) = self.cache.resident(id)
        {
            tracing::trace!(target:"sop_native::placement", i=id.0, j=id.1,
                generation=row.ticket.generation, x, y, cell, furniture,
                published=self.benches.published_fixings(row.ticket).is_some(),
                market=self.market_cell(id,world,x,y), doorstep=self.close.overlay_cell(0,x,y,0)!=0,
                models=world.landmarks.replacements.len(), "cell");
        }
        Some(cell)
    }
    fn walker_fence(&self,x:f64,y:f64,up:f64,ground:Option<f64>)->Result<bool,sop_core::network::NetworkError>{
        self.standing_fence_at(x,y,0.15,up,&|_,_|true,ground)
    }
    fn doorstep_at(&self,x:f64,y:f64)->bool{self.close.overlay_cell(0,x,y,0)!=0}
    fn crowd_fence(&self, x:f64, y:f64, radius:f64, up:f64, include:&dyn Fn(i32,i32)->bool) -> Result<bool, sop_core::network::NetworkError> {
        self.standing_fence(x,y,radius,up,include)
    }
    fn ready_region(&self,bounds:[[f64;2];2])->bool {
        if !bounds.iter().flatten().all(|v|v.is_finite())||(0..2).any(|a|bounds[0][a]>bounds[1][a]){return false;}
        let Some(lo)=self.coverage.at(bounds[0])else{return false;};let Some(hi)=self.coverage.at(bounds[1])else{return false;};
        if lo.cells_through(hi).unwrap_or(u64::MAX)>16{return false;}
        (lo.0..=hi.0).all(|i|(lo.1..=hi.1).all(|j|self.cache.resident(TileId(i,j)).is_some_and(|r|r.payload.is_some())&&self.landmark_tile_ready(TileId(i,j))))
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        let road = self.world(x, y).and_then(|w| w.road_at(x, y));
        if self.scatter_pending && tracing::enabled!(target:"sop_native::placement", tracing::Level::TRACE)
            && let Some(id) = self.coverage.at([x,y])
        {
            tracing::trace!(target:"sop_native::placement",i=id.0,j=id.1,x,y,road,"road");
        }
        road
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        use sop_world::streaming::TileId;
        let Some(home) = self
            .coverage
            .at([x, y])
            .filter(|_| self.world(x, y).is_some())
        else {
            return f64::NEG_INFINITY;
        };
        let mut top = f64::NEG_INFINITY;
        for i in home.0.saturating_sub(1)..=home.0.saturating_add(1) {
            for j in home.1.saturating_sub(1)..=home.1.saturating_add(1) {
                if let Some(tile) = self
                    .cache
                    .resident(TileId(i, j))
                    .and_then(|r| r.payload.as_ref())
                {
                    top = top.max(tile.world.rooftop_owned(x, y));
                }
            }
        }
        top
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world(x, y).and_then(|w| w.water_at(x, y))
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        self.world(x, y).map_or(f64::NAN, |w| w.water_height(x, y))
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        self.resident_world(x, y).is_some_and(|(id, _)|
            !matches!(self.landmark_base_cell_in(id,x,y),landmarks::BaseCell::Unready))
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        self.ground(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.blocked(x, y)||self.close.overlay_cell(0,x,y,0)!=0||self.benches.overlay_cell(&self.cache,0,x,y,0)!=0
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        if level == sop_core::support::ROOFTOP {
            return self.rooftop_at(x, y);
        }
        self.world(x, y)
            .map_or(f64::NAN, |w| w.level_height(x, y, level))
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.world(x, y)
            .map_or(f64::NAN, |w| w.raw_level_height(x, y, level))
    }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        if let Some(w) = self.world(x, y) {
            w.each_level(x, y, visit);
        }
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        self.world(x, y).is_some_and(|w| w.has_levels(x, y))
    }
    fn walker_cell_at(&self,x:f64,y:f64,level:i32,z:f64)->u8 {
        self.overlay_cell_at(x,y,level,z,true)
    }
    fn cell_at(&self,x:f64,y:f64,level:i32,z:f64)->u8{
        self.overlay_cell_at(x,y,level,z,false)
    }
    fn revision(&self, x: f64, y: f64) -> u64 {
        if self.coverage.at([x,y]).is_some_and(|id|self.landmark_ground_required(id)){return self.joined;}
        self.coverage
            .at([x, y])
            .and_then(|id| self.cache.resident(id))
            .map_or(0, |r| r.ticket.generation)
    }
}

impl Streaming {
 pub(super) fn finish_close(&mut self,finished:crate::native_close_facades::Finished,renderer:Option<&mut Renderer>)->Result<bool>{let mut state=std::mem::take(&mut self.close);let result=state.finish(finished,&mut self.cache,renderer,&mut self.shades);self.close=state;result}
 #[allow(clippy::too_many_arguments)]
 pub(super) fn update_close(
     &mut self,
     epoch: u64,
     eye: [f64; 3],
     street:sop_app::persistence::graphics::Street,
     active: bool,
     walker: Option<[f64; 2]>,
     physics: &mut crate::native_physics_main::State,
     renderer: &mut Renderer,
     runtime: &tokio::runtime::Runtime,
     proxy: &EventLoopProxy<Event>,
 ) -> Result<()> {
     let other = self.cache.counts().pending_jobs
         + self.wires.pending_jobs()
         + self.shades.pending_jobs()
         + self.tram_rails.pending_jobs()
         + self.tram_bed.pending_jobs()
         + self.water.pending_jobs()
         + physics.pending_jobs();
     let mut state = std::mem::take(&mut self.close);
     let result = state.advance(
         epoch,
         self.joined,
         eye,
         street,
         active,
         walker,
         &mut self.cache,
         &mut self.shades,
         physics,
         renderer,
         self.source.clone(),
         runtime,
         proxy,
         other,
         |cache, bytes| self.worker_pool.reserve_optional(cache, bytes),
     );
     self.close = state;
     result
 }
}

/// Borrow actual coverage and the same live collision overlays as walking.
pub struct BoatWaters<'a,'b>{ground:&'a GroundView<'b>}
impl sop_core::boats::Waters for BoatWaters<'_,'_>{
 fn water_at(&self,x:f64,y:f64)->Option<bool>{self.ground.water_at(x,y)}
 fn terrain_at(&self,x:f64,y:f64,water:bool)->f64{if !self.ground.ready(x,y){return f64::NAN}
 if water{self.ground.water_height(x,y)}else{self.ground.terrain_height(x,y)}}
 fn cell_at(&self,x:f64,y:f64,level:i32,z:f64)->u8{self.ground.cell_at(x,y,level,z)}
 fn fences_block(&self,x:f64,y:f64,r:f64,up:f64)->bool{
     if let GroundView::Stream(stream)=self.ground
         && stream.has_section_fences()
     {
         // Keep WaterView's coverage gate. A section can project beyond
         // its owning tile, so the five samples cannot select its owner.
         let d=r+0.4;
         if [[x,y],[x-d,y-d],[x+d,y-d],[x+d,y+d],[x-d,y+d]]
             .into_iter().any(|[a,b]|stream.world(a,b).is_none()){
             return true;
         }
         return stream.standing_fence(x,y,r,up,&|_,_|true).unwrap_or(true);
     }
     sop_world::models::boats::WaterView{world:|x,y|self.ground.boat_world(x,y)}.fences_block(x,y,r,up)
 }
}

/// Recurring selected-sign overlap is UNUSED paid quota, not current GPU storage.
/// Keep partial quota on failed growth; split candidates without a ledger gap.
fn reserve_sign_gpu_for<T>(cache:&sop_world::streaming::Cache<T>,wait:&mut Option<usize>,reserved:&mut Option<sop_world::streaming::TemporaryGpu>,future:&mut usize,bytes:usize,next:Option<usize>)->Option<sop_world::streaming::TemporaryGpu>{
    if let Some(next)=next { *future=next; }
    let target=bytes.max(*future);
    if reserved.as_ref().is_some_and(|p|!cache.owns_temporary_gpu(p)){*reserved=None;}
    if reserved.is_none(){*reserved=cache.reserve_temporary_gpu(0);}
    let claim=reserved.as_mut()?;
    if !cache.resize_unused_gpu_claim(claim,target) {
        *wait=Some(target);
        // An unpaid future refill blocks optional detail, not an already-funded
        // genuine next candidate or an unchanged live physical cohort.
        if bytes>claim.bytes() && !cache.resize_unused_gpu_claim(claim,bytes) { return None; }
        if bytes==0 && next.is_some() { return None; }
    }
    let candidate=claim.split_owned(bytes).ok()?;
    *wait=(claim.bytes()<*future).then_some(*future);
    Some(candidate)
}

/// A loan here is still unused: no GPU resource has been allocated. Matching
/// consumption never touches another owner's wait/reservation. Live current or
/// Queue-owned resource credit is retained by its existing publication owner.
fn reserve_actor_gpu_for<T>(cache:&sop_world::streaming::Cache<T>,wait:&mut Option<usize>,reserved:&mut Option<sop_world::streaming::TemporaryGpu>,bytes:usize)->Option<sop_world::streaming::TemporaryGpu>{
    if let Some(credit)=reserved.take(){
        if credit.bytes()==bytes&&cache.owns_temporary_gpu(&credit){*wait=None;return Some(credit);}
        drop(credit);
    }
    let credit=cache.reserve_temporary_gpu(bytes);
    *wait=if credit.is_none(){Some(bytes)}else{None};
    credit
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::play::{Game, PlayOptions};
    use sop_world::streaming::{Demand, TileId};

    #[test]
    fn sign_and_parking_actor_gpu_waits_preserve_independent_exact_loans(){
        let cache=Cache::<()>::new(sop_world::streaming::Budget{gpu_bytes:128,..Default::default()}).unwrap();
        let mut parking=cache.reserve_temporary_gpu(8);let mut parking_wait=Some(8);
        let optional=cache.reserve_temporary_gpu(80).unwrap();
        let mut signs=None;let mut sign_wait=None;
        assert!(reserve_actor_gpu_for(&cache,&mut sign_wait,&mut signs,64).is_none());
        assert_eq!(sign_wait,Some(64));assert_eq!(parking.as_ref().unwrap().bytes(),8);
        // The real render retirement path keeps this loan until its Queue ACK.
        drop(optional);signs=cache.reserve_temporary_gpu(64);assert!(signs.is_some());
        assert!(cache.reserve_temporary_gpu(64).is_none(),"optional uploads cannot steal the chosen actor room");
        drop(reserve_actor_gpu_for(&cache,&mut parking_wait,&mut parking,0));
        assert_eq!(parking_wait,None);assert_eq!(signs.as_ref().unwrap().bytes(),64);
        let current=reserve_actor_gpu_for(&cache,&mut sign_wait,&mut signs,64).unwrap();
        assert_eq!(sign_wait,None);assert!(signs.is_none());assert_eq!(cache.gpu_limit(),64);
        assert!(reserve_actor_gpu_for(&cache,&mut sign_wait,&mut signs,80).is_none());
        assert_eq!(sign_wait,Some(80));assert_eq!(current.bytes(),64,"current actor is retained on replacement refusal");
        drop(current);let replacement=reserve_actor_gpu_for(&cache,&mut sign_wait,&mut signs,80).unwrap();
        assert_eq!(sign_wait,None);let queued=cache.reserve_temporary_gpu(32).unwrap();
        assert!(reserve_actor_gpu_for(&cache,&mut sign_wait,&mut signs,32).is_none());
        drop(queued);let next=reserve_actor_gpu_for(&cache,&mut sign_wait,&mut signs,32).unwrap();
        assert_eq!(cache.gpu_limit(),16);drop(next);drop(replacement);assert_eq!(cache.gpu_limit(),128);
        let foreign=Cache::<()>::new(sop_world::streaming::Budget{gpu_bytes:128,..Default::default()}).unwrap();
        signs=foreign.reserve_temporary_gpu(64);let authentic=reserve_actor_gpu_for(&cache,&mut sign_wait,&mut signs,64).unwrap();
        assert!(cache.owns_temporary_gpu(&authentic));assert_eq!(foreign.gpu_limit(),128);
    }

    #[test]
    fn watching_keeps_the_platform_set_without_a_corridor_to_the_vehicle() {
        let map=test_coverage(16,16,250.);
        let tiles=passenger_ahead::platform_tiles(&map,[750.,750.]).unwrap();
        let mut keys:Vec<_>=tiles.entries().iter().map(|&(_,tile)|tile).collect();
        keys.sort();
        assert_eq!(keys,[TileId(2,2),TileId(2,3),TileId(3,2),TileId(3,3)]);
        let centred=passenger_ahead::platform_tiles(&map,[875.,875.]).unwrap();
        assert_eq!(centred.entries().len(),5);
        assert!(centred.entries().iter().all(|(distance,_)|*distance<=160.));
    }
    #[test]
    fn fast_passenger_route_preserves_support_and_reaches_round_corners() {
        let map=test_coverage(80,80,60.);
        let mut path=PassengerAhead::default();
        let mut demand=vec![sop_world::streaming::Demand{tile:TileId(1,1),priority:3,required:true,cpu_required:true,gpu_requested:true}];
        let mut samples=0;
        // A 20 m/s taxi, bus or tram checks 480 m. Curve east and then
        // north off the three-second straight velocity prediction.
        for point in [[90.,90.],[149.,90.],[209.,90.],[269.,90.],[269.,150.],[269.,210.],[269.,270.],[269.,330.],[269.,390.]] {
            let ready=point[1]<390.;
            assert_eq!(path.probe(&map,point,||{samples+=1;ready}),Some(ready));
        }
        assert_eq!(path.probe(&map,[90.,90.],||true),Some(true));
        assert_eq!(path.probe(&map,[-60.,90.],||panic!("outside coverage")),None);
        assert_eq!(samples,9);
        path.request(&mut demand);
        path.request(&mut demand);
        assert_eq!(demand.len(),9);
        assert!(demand[0].required&&demand[0].cpu_required&&demand[0].gpu_requested);
        assert_eq!(demand[0].priority,3);
        assert_eq!(demand[1].tile,TileId(4,6));
        assert!(demand[1..].iter().all(|d|!d.required&&!d.cpu_required&&!d.gpu_requested));
        // Even when speculative retention is full, the actual blocker wins.
        for n in 10..70 {
            let ready=n<69;
            assert_eq!(path.probe(&map,[90.,n as f64*60.+5.],||ready),Some(ready));
        }
        demand.clear();
        path.request(&mut demand);
        assert_eq!(demand.len(),33);
        assert_eq!(demand[0].tile,TileId(1,69));
        demand.clear();
        PassengerAhead::default().request(&mut demand);
        assert!(demand.is_empty());
    }
    fn test_coverage(cols:u32,rows:u32,tile:f64)->Coverage{Coverage::new(&test_index(cols,rows,tile))}
    fn test_index(cols: u32, rows: u32, tile: f64) -> MapIndex {
        let tiles: Vec<_> = (0..cols)
            .flat_map(|i| (0..rows).map(move |j| [i, j, 0]))
            .collect();
        MapIndex::decode(serde_json::json!({"format":2,"area":"role-cache","built":"test","size":[f64::from(cols)*tile,f64::from(rows)*tile],"origin":[0,0],"tile":tile,"cols":cols,"rows":rows,"tiles":tiles,"terrain":{"n":2,"step":tile}}).to_string().as_bytes()).unwrap()
    }
    fn local() -> PlayOptions {
        PlayOptions {
            actor_local_parked_car: true,
            ..Default::default()
        }
    }
    fn view() -> StreamView<'static> {
        StreamView {
            eye: [50., 50.],
            overhead_load: None,
            precipitation_origin: None,
            photo_target: None,
            load_target: None,
            activity_target: None,
            support_target: None,
            precredit_pages: None, ambulances: &[],
        }
    }

    #[test]
    #[cfg(feature="rapier-physics")]
    fn bridge_readback_reserves_the_roof_cohort_across_deck_seams_only(){
        let coverage=test_coverage(8,8,250.);
        let mut game=Game::default();game.driving=true;
        game.car.x=625.;game.car.y=625.;
        let cohort=|g:&Game|crate::native_bridge::owners(&coverage,g,250.).unwrap().collect::<std::collections::BTreeSet<_>>();
        assert!(cohort(&game).is_empty());
        game.car_support.level=Some(1);
        assert_eq!(cohort(&game).len(),9);
        game.car.x=499.75;game.car.y=500.25;
        let seam=cohort(&game);
        assert_eq!(seam.len(),16);
        assert!(seam.contains(&TileId(0,0)) && seam.contains(&TileId(3,3)));
        game.car_support.overboard=Some(sop_core::support::Overboard{level:1,z:12.,down:true});
        assert!(cohort(&game).is_empty());
        game.driving=false;game.car_support.overboard=None;
        assert!(cohort(&game).is_empty());
    }
    #[test]
    fn cold_ring_is_a_subset_of_live_view_and_does_not_promote_neighbors() {
        let index=test_index(8,8,250.);
        let coverage=Coverage::new(&index);
        for (point,n) in [([625.,625.],9),([499.9,500.1],9),([12.,1.],4),([1999.,1200.],6)] {
            let seed=coverage.at(point).unwrap();
            let ring=cold_player_ring(&coverage,point,seed,&index,0.,64).unwrap();
            let mut game=Game::default();
            game.walker.x=point[0];game.walker.y=point[1];game.driving=false;
            let live=actor_demands(&coverage,&game,StreamView{eye:point,..view()},[],local()).unwrap();
            assert_eq!(ring.len(),n);
            let wide=cold_player_ring(&coverage,point,seed,&index,1000.,64).unwrap();
            assert!(wide.len()>n && wide.len()<=25);
            assert_eq!(cold_player_ring(&coverage,point,seed,&index,1000.,n).unwrap().len(),n);
            assert!(wide.iter().all(|d|d.required==(d.tile==seed) && !d.cpu_required &&
                live.iter().any(|r|r.tile==d.tile && r.priority==d.priority && r.gpu_requested)));
            assert!(ring.iter().all(|d|!d.cpu_required && d.required==(d.tile==seed)
                && live.iter().any(|r|r.tile==d.tile && r.priority==d.priority && r.gpu_requested)));
            let mut cache=Cache::<()>::new(Default::default()).unwrap();
            cache.reconcile(wide).unwrap();
            let jobs=cache.requests();
            assert_eq!(jobs[0].tile,seed);
            assert!(cache.reconcile(live).unwrap().is_empty());
            for job in jobs {assert!(cache.finish(job,Ok(((),1))));}
        }
    }

    #[test]
    fn required_actor_and_restore_search_match_real_readiness_footprints() {
        let coverage = test_coverage(8, 8, 250.);
        let mut game = Game::default();
        game.walker.x = 625.;
        game.walker.y = 625.;
        game.car.x = 625.;
        game.car.y = 625.;
        let mut first_view = view();
        first_view.eye = [625., 625.];
        let demand = actor_demands(&coverage, &game, first_view, [], local()).unwrap();
        let required: std::collections::BTreeSet<_> = demand
            .iter()
            .filter(|d| d.required)
            .map(|d| d.tile)
            .collect();
        assert_eq!(required, std::collections::BTreeSet::from([TileId(2, 2)]));
        assert_eq!(
            demand
                .iter()
                .map(|d| d.tile)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            25,
            "ordinary view ring remains wanted"
        );
        let target = [1375., 1375.];
        let mut restore_view = view();
        restore_view.eye = [625., 625.];
        restore_view.load_target = Some((target,150.));
        let demand = actor_demands(&coverage, &game, restore_view, [], local()).unwrap();
        let mut nearby = sop_world::streaming::NearbyTiles::new(64).unwrap();
        coverage.around(target, 150., &mut nearby).unwrap();
        for (_, tile) in nearby.entries() {
            assert!(demand.iter().any(|d| d.required && d.tile == *tile));
        }
        let expected = nearby
            .entries()
            .iter()
            .map(|(_, tile)| *tile)
            .chain([TileId(2, 2)])
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            demand
                .iter()
                .filter(|d| d.required)
                .map(|d| d.tile)
                .collect::<std::collections::BTreeSet<_>>(),
            expected
        );
    }
    #[test]
    fn photo_eye_and_target_have_distinct_actual_coverage_and_current_scene_ownership() {
        let coverage=test_coverage(16,16,250.);
        let mut game=Game::default();game.walker.x=50.;game.walker.y=50.;game.car.x=50.;game.car.y=50.;
        let mut photo=crate::native_photo::State::default();
        photo.enter(7,sop_core::Camera{eye:[1750.,437.5,-1749.999],target:[1750.,37.5,-1750.],up:[0.,0.,-1.],fov:55.,near:1.},43200.,false).unwrap();
        photo.orbit(7,0.,75.).unwrap();
        photo.wheel(7,(400./photo.wanted().unwrap().height).ln()/0.0012).unwrap();
        let interest=photo.streaming(7).unwrap().unwrap();
        assert_eq!(interest.epoch,7);
        let camera=photo.wanted().unwrap().frame(37.5).unwrap();
        assert_eq!(interest.eye,[camera.eye[0],-camera.eye[2]]);
        let eye=coverage.at(interest.eye).unwrap();let target=coverage.at(interest.terrain).unwrap();
        assert_ne!(eye,target);
        let base=actor_demands(&coverage,&game,StreamView{eye:interest.eye,overhead_load:None,precipitation_origin:None,photo_target:None,load_target:None,activity_target:None,support_target:None,precredit_pages:None,ambulances:&[]},[],local()).unwrap();
        assert!(!base.iter().any(|d|d.tile==target));
        let actual=actor_demands(&coverage,&game,StreamView{eye:interest.eye,overhead_load:None,precipitation_origin:None,photo_target:Some((interest.terrain,300.)),load_target:None,activity_target:Some([850.,50.]),support_target:None,precredit_pages:None,ambulances:&[]},[],local()).unwrap();
        assert!(actual.iter().any(|d|d.tile==eye&&!d.required));
        assert!(actual.iter().any(|d|d.tile==target&&!d.required&&d.priority==PHOTO_TARGET_PRIORITY));
        assert!(actual.iter().any(|d|d.tile==TileId(3,0)&&d.priority==1750),"mission interest must remain separate");
        let required=|items:&[Demand]|items.iter().filter(|d|d.required).map(|d|d.tile).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(required(&actual),required(&base));
        // At this tilt the target neighbourhood is absent from the eye ring.
        let cache=Cache::<()>::new(Budget::default()).unwrap();
        let before=cache.cpu_headroom();
        let mut rows=actual.into_boxed_slice().into_vec();
        let occupied=cache.reserve_temporary_cpu(before).unwrap();
        let circle=(interest.terrain,300.);
        let initial=rows.len();
        assert!(photo::add(&cache,&coverage,250.,circle,&mut rows).is_err());
        assert_eq!(rows.len(),initial);
        assert_eq!(required(&rows),required(&base));
        drop(occupied);
        let credit=photo::add(&cache,&coverage,250.,circle,&mut rows).unwrap().unwrap();
        assert_eq!(cache.cpu_headroom()+credit.bytes(),before);
        // tiles.ts around(1750,1750,300), T=250. Four corner tiles lie
        // beyond 300 + 0.71*T, all twelve remaining tiles must be present.
        for i in 5..=8 {for j in 5..=8 {
            let corner=(i==5||i==8)&&(j==5||j==8);
            assert_eq!(rows.iter().any(|d|d.tile==TileId(i,j)&&d.gpu_requested),!corner);
        }}
        assert_eq!(required(&rows),required(&base));
        assert!(rows.iter().any(|d|d.tile==target&&d.priority==PHOTO_TARGET_PRIORITY));
        assert!(photo::add(&cache,&coverage,250.,circle,&mut rows).unwrap().is_none());
        drop(rows);drop(credit);
        assert_eq!(cache.cpu_headroom(),before);
        assert_eq!(photo.streaming(8),Err(crate::native_photo::Error::Stale));
        photo.reset_on_commit();assert_eq!(photo.streaming(8),Ok(None));
    }
    #[test]
    fn mission_interest_is_optional_bounded_and_preserves_required_actor_tiles() {
        let coverage = test_coverage(10, 1, 100.);
        let mut game = Game::default();
        game.walker.x = 50.;
        game.walker.y = 50.;
        game.car.x = 50.;
        game.car.y = 50.;
        let base = actor_demands(&coverage, &game, view(), [], local()).unwrap();
        let mut mission = view();
        mission.activity_target = Some([850., 50.]);
        let actual = actor_demands(&coverage, &game, mission, [], local()).unwrap();
        let required = |items: &[sop_world::streaming::Demand]| {
            items
                .iter()
                .filter(|d| d.required)
                .map(|d| d.tile)
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(required(&actual), required(&base));
        assert!(
            actual
                .iter()
                .any(|d| d.tile == TileId(8, 0) && !d.required && d.priority == 1750)
        );
        assert!(actual.len() <= base.len() + 9);
        let mut outside = view();
        outside.activity_target = Some([10000., 10000.]);
        assert_eq!(
            actor_demands(&coverage, &game, outside, [], local())
                .unwrap()
                .len(),
            base.len()
        );
        let mut invalid = view();
        invalid.activity_target = Some([f64::NAN, 0.]);
        assert!(actor_demands(&coverage, &game, invalid, [], local()).is_err());
    }
    #[test]
    fn real_cache_holds_only_required_actor_and_keeps_optional_original_interest() {
        let coverage = test_coverage(7, 1, 100.);
        let mut game = Game::default();
        game.walker.x = 50.;
        game.walker.y = 50.;
        game.car.x = 550.;
        game.car.y = 50.;
        let legacy = actor_demands(&coverage, &game, view(), [], Default::default()).unwrap();
        assert!(legacy.iter().any(|d| d.tile == TileId(5, 0) && d.required));
        let demand = actor_demands(&coverage, &game, view(), [], local()).unwrap();
        assert!(demand.iter().any(|d| d.tile == TileId(5, 0) && !d.required));
        assert!(!demand.iter().any(|d| d.tile == TileId(5, 0) && d.required));
        assert!(demand.iter().any(|d| d.tile == TileId(0, 0) && d.required));
        let mut cache = Cache::<()>::new(Budget {
            tiles: 7,
            jobs: 7,
            cpu_bytes: 32,
            gpu_bytes: 32,
        })
        .unwrap();
        cache.reconcile(demand).unwrap();
        let jobs = cache.requests();
        let home = *jobs.iter().find(|t| t.tile == TileId(0, 0)).unwrap();
        assert!(cache.finish(home, Ok(((), 1))));
        // Real cache collision alone does not permit simulation, including the
        // opted-in role path. No ground or GPU readiness is fabricated here.
        assert!(!actors_playable(&coverage, &cache, &game, local()));
        assert!(cache.coarse_ready(home, 1));
        assert!(actors_playable(&coverage, &cache, &game, local()));
        assert!(!actors_playable(
            &coverage,
            &cache,
            &game,
            Default::default()
        ));
        assert!(cache.resident(TileId(5, 0)).is_some());
        assert!(!cache.resident(TileId(5, 0)).unwrap().required());
        game.driving = true;
        assert!(!actors_playable(&coverage, &cache, &game, local()));
        assert!(
            actor_demands(&coverage, &game, view(), [], local())
                .unwrap()
                .iter()
                .any(|d| d.tile == TileId(5, 0) && d.required)
        );
        game.driving = false;
        game.boarding
            .enter(&game.walker, game.car.interaction_geometry.doors[0], false);
        assert!(game.requires_car_support(local()));
        assert!(!actors_playable(&coverage, &cache, &game, local()));
        assert!(
            actor_demands(&coverage, &game, view(), [], local())
                .unwrap()
                .iter()
                .any(|d| d.tile == TileId(5, 0) && d.required)
        );
        game.boarding.cancel(&game.car, &mut game.walker);
        assert!(actors_playable(&coverage, &cache, &game, local()));
        cache.reset_render();
        assert!(!actors_playable(&coverage, &cache, &game, local()));
        assert!(cache.resident(TileId(0, 0)).unwrap().payload.is_some());
        assert!(cache.coarse_ready(home, 1));
        assert!(actors_playable(&coverage, &cache, &game, local()));
        // Complete Source cone adds GPU demand without changing a real CPU
        // support row; optional circle intent is complete before Cache ranking.
        let coverage=test_coverage(16,16,250.);
        let view=sop_world::streaming::StreetView::new([1125.,1125.],[1.,0.],55.,1.5,1000,250.,[0.,0.]).unwrap();
        let cpu=Demand{tile:TileId(15,15),priority:0,required:false,cpu_required:true,gpu_requested:false};
        let mut demand=Vec::with_capacity(256);demand.push(cpu);let mut tiles=sop_world::streaming::ViewTiles::default();
        view_distance::State::add(&coverage,view,&mut tiles,&mut demand,49).unwrap();
        assert_eq!(demand.len(),tiles.len()+1);assert!(demand.iter().any(|d|d.tile==cpu.tile&&d.cpu_required));
        for(_,id)in tiles.iter(){let row=demand.iter().find(|r|r.tile==id).unwrap();assert_eq!(row.required,view.in_cone(id));assert!(row.gpu_requested);}
        //49 genuine existing map owners cannot be silently truncated for a new
        // render cone. Preflight leaves all flags/priorities/ownership intact.
        demand.clear();demand.extend((0..16).flat_map(|i|(0..16).map(move|j|TileId(i,j))).filter(|id|!view.in_cone(*id)).take(49).map(|tile|Demand{tile,priority:17,required:false,cpu_required:true,gpu_requested:false}));
        assert_eq!(demand.len(),49);let before=demand.iter().map(|r|(r.tile,r.priority,r.required,r.cpu_required,r.gpu_requested)).collect::<Vec<_>>();
        assert!(view_distance::State::add(&coverage,view,&mut tiles,&mut demand,49).is_err());
        assert_eq!(demand.iter().map(|r|(r.tile,r.priority,r.required,r.cpu_required,r.gpu_requested)).collect::<Vec<_>>(),before);

        let index=test_index(16,16,250.);let coverage=Coverage::new(&index);
        let cube=probe_interest::collect(&coverage,&index,[1125.,1125.],None).unwrap();assert_eq!(cube.len,9);
        assert!(cube.iter().any(|id|id==TileId(3,3)));assert!(cube.iter().any(|id|id==TileId(5,5)));
        let both=probe_interest::collect(&coverage,&index,[1125.,1125.],Some([1875.,1875.])).unwrap();assert_eq!(both.len,18);
        let mut circular=sop_world::streaming::NearbyTiles::new(9).unwrap();coverage.around([1125.,1125.],150.,&mut circular).unwrap();assert_eq!(circular.entries().len(),5,"radius query omits four real cube corners");
        assert!(probe_interest::collect(&coverage,&index,[149.,1125.],None).is_err());
        let mut hole=index.clone();hole.tiles.retain(|t|t[0]!=3||t[1]!=3);assert!(probe_interest::collect(&Coverage::new(&hole),&hole,[1125.,1125.],None).is_err());
        demand.clear();demand.extend((0..16).flat_map(|i|(0..16).map(move|j|TileId(i,j))).filter(|id|!cube.iter().any(|t|t==*id)).take(49).map(|tile|Demand{tile,priority:17,required:false,cpu_required:true,gpu_requested:false}));
        let before=demand.iter().map(|r|(r.tile,r.priority,r.required,r.cpu_required,r.gpu_requested)).collect::<Vec<_>>();assert!(cube.add(&mut demand,49).is_err());assert_eq!(demand.iter().map(|r|(r.tile,r.priority,r.required,r.cpu_required,r.gpu_requested)).collect::<Vec<_>>(),before);

    }

    #[cfg(feature="rapier-physics")]
    #[test]
    fn new_live_home_gets_a_bounded_turn_between_world_pairs() {
        let mut state=view_distance::State::default();
        let now=Instant::now();
        // R666 52_60 joined 6ms after tick 169, before R2 saw
        // it. 55_55 and 56_56 occupied both slots on that redraw.
        assert!(!state.yield_optional(now));
        state.offer_live_parking(now);
        assert!(state.yield_optional(now+Duration::from_millis(11)));
        let later=now+Duration::from_millis(34);
        assert!(!state.yield_optional(later));
        state.parking_home_joined(later);
        assert!(state.yield_optional(later));
        state.parking_ready();
        state.parking_home_joined(later);
        assert!(!state.yield_optional(later));
    }

    #[cfg(feature="rapier-physics")]
    #[test]
    fn auto_expansion_reserves_a_bounded_parking_turn_only_for_added_pages() {
        let index = test_index(16, 16, 250.);
        let coverage = Coverage::new(&index);
        let view = |distance| sop_world::streaming::StreetView::new(
            [1125.,1125.], [1.,0.], 55., 1.5, distance, 250., [0.,0.]
        ).unwrap();
        let mut state = view_distance::State::default();
        state.current = Some(view(500));
        state.candidate = Some(view(700));
        let now = Instant::now();
        state.offer_parking_turn(now);
        let mut rows = Vec::with_capacity(128);
        view_distance::State::add(&coverage, view(500), &mut Default::default(), &mut rows, 49).unwrap();
        let before = rows.len();
        state.add_candidate(&coverage, &mut rows, 49);
        assert!(state.error.is_none() && rows.len() > before);
        assert!(rows[..before].iter().all(|d| !state.yield_candidate(d.tile, now)));
        assert!(rows[before..].iter().all(|d| state.yield_candidate(d.tile, now)));
        let page = rows[before].tile;
        let later = now + Duration::from_millis(34);
        assert!(!state.yield_candidate(page, later));
        state.parking_home_joined(later);
        assert!(state.yield_candidate(page, later));
        // A newly discovered constructor or current view already claiming
        // this tile on replan must immediately take it out of the wait set.
        state.add_candidate(&coverage, &mut rows, 49);
        assert!(!state.yield_candidate(page, later));
        rows.truncate(before);
        state.add_candidate(&coverage, &mut rows, 49);
        assert!(state.yield_candidate(page, later));
        state.parking_ready();
        state.parking_home_joined(later);
        assert!(!state.yield_candidate(page, later));
        for candidate in [None, Some(view(300)), Some(view(500))] {
            state.candidate = candidate;
            state.offer_parking_turn(later);
            state.candidate = Some(view(700));
            rows.truncate(before);
            state.add_candidate(&coverage, &mut rows, 49);
            assert!(!state.yield_candidate(page, later));
        }
    }

    #[test]
    fn full_city_view_and_probe_admit_cpu_only_support_without_lending_image_slots() {
        let index=test_index(16,16,250.);
        let coverage=Coverage::new(&index);
        let point=[1125.,1125.];
        let cube=probe_interest::collect(&coverage,&index,point,None).unwrap();
        let view=sop_world::streaming::StreetView::new(point,[1.,0.],55.,1.5,300,250.,[0.,0.]).unwrap();
        let mut tiles=sop_world::streaming::ViewTiles::default();
        coverage.street_view_tiles(view,&mut tiles).unwrap();
        for probe in [false,true] {
            let count=if probe {cube.len} else {tiles.iter().filter(|(_,id)|view.in_cone(*id)).count()};
            assert!(count>0 && count<=9);
            let add=|rows:&mut Vec<Demand>,limit| {
                if probe { cube.add(rows,limit) } else {
                    view_distance::State::add(&coverage,view,&mut Default::default(),rows,limit)
                }
            };
            let mut rows=Vec::with_capacity(128);
            let row=|i:usize| Demand{
                tile:TileId(10+(i/16) as i32,(i%16) as i32),
                priority:0,required:i<49-count,cpu_required:i>=49-count,gpu_requested:i<49-count,
            };
            rows.extend((0..CPU_WORLDS-count).map(row));
            let original=rows.len();
            assert!(add(&mut rows,49).is_err());
            // A 66th home or a second row requesting an image for a
            // support-only ticket must refuse before any mutation.
            for extra in [row(original),Demand{cpu_required:false,gpu_requested:true,..row(original-1)}] {
                rows.push(extra);
                assert!(add(&mut rows,CPU_WORLDS).is_err());
                assert_eq!(rows.len(),original+1);
                rows.pop();
            }
            add(&mut rows,CPU_WORLDS).unwrap();
            assert_eq!(rows.iter().filter(|d| d.required).count(),49);
            assert_eq!(rows.iter().filter(|d| d.cpu_required && !d.gpu_requested).count(),16);
            let mut cache=Cache::<()>::new(Budget{tiles:CPU_WORLDS,..Default::default()}).unwrap();
            let pictures=rows.iter().filter(|d|d.required).map(|d|d.tile).collect::<Vec<_>>();
            cache.reconcile_render_union(rows,&pictures).unwrap();
            assert_eq!(cache.counts().wanted,CPU_WORLDS);
            for i in 0..original {assert!(cache.resident(row(i).tile).is_some());}
        }
    }

    #[test]
    fn held_contact_keeps_current_actor_floor_while_admitting_its_missing_neighbor() {
        let coverage = test_coverage(7, 1, 100.);
        let mut game = Game::default();
        game.walker.x = 50.; game.walker.y = 50.;
        game.car.x = 550.; game.car.y = 50.;
        let mut cache = Cache::<()>::new(Budget {
            tiles: 7, jobs: 7, cpu_bytes: 32, gpu_bytes: 32,
        }).unwrap();
        cache.reconcile([0,4,5].map(|i| Demand { cpu_required: false, gpu_requested: true,
            tile: TileId(i,0), priority: 1500, required: false,
        })).unwrap();
        for ticket in cache.requests() {
            assert!(cache.finish(ticket, Ok(((),1))));
            assert!(cache.coarse_ready(ticket,1));
        }
        let floor = cache.resident(TileId(4,0)).unwrap().ticket;
        let held = |cache: &Cache<()>| {
            let mut rows = actor_demands_with_current_support(
                &coverage, &game, view(),
                [([450.,50.],[550.,50.]),([650.,50.],[650.,50.])],
                local(), false, |tile| cache.resident(tile).is_some_and(|r|r.payload.is_some()),
            ).unwrap();
            // Same mandatory-residency pruning as a real held contact.
            rows.push(Demand { cpu_required: false, gpu_requested: true, tile: TileId(2,0), priority: 0, required: true });
            rows.retain(|d| d.required || d.cpu_required);
            rows
        };
        for _ in 0..3 {
            let retired = cache.reconcile(held(&cache)).unwrap();
            assert!(!retired.contains(&floor));
            assert_eq!(cache.resident(floor.tile).unwrap().ticket, floor);
            assert!(cache.playable(floor.tile));
            assert!(cache.resident(TileId(5,0)).is_none(), "known prediction is still optional");
            assert!(cache.resident(TileId(6,0)).is_none(), "unknown actors do not acquire a hold");
        }
        // Device loss must not prune a current actor's already accepted floor.
        cache.reset_render();
        assert!(!cache.playable(floor.tile));
        assert!(cache.resident(floor.tile).unwrap().payload.is_some());
        let retired = cache.reconcile(held(&cache)).unwrap();
        assert!(!retired.contains(&floor));
        assert_eq!(cache.resident(floor.tile).unwrap().ticket, floor);
        assert!(cache.resident(floor.tile).unwrap().cpu_required());
        assert!(!cache.resident(floor.tile).unwrap().gpu_requested());
        assert!(!cache.coarse_ready(floor,1), "CPU floor retention alone does not request a GPU page");
        for ticket in cache.requests() {
            assert_eq!(ticket.tile, TileId(2,0));
            assert!(cache.finish(ticket, Ok(((),1))));
            assert!(cache.coarse_ready(ticket,1));
        }
        assert!(cache.playable(TileId(2,0)));
        assert!(!cache.playable(floor.tile));
        assert!(cache.resident(floor.tile).unwrap().payload.is_some());
        // The real post-ACK Population proof changes only the consumed logical
        // floor claim. Keep the same actor, foreground support and held graph;
        // let its retained Source choice request a different CPU-only page.
        let mut tail=actor_demands_with_current_support(&coverage,&game,view(),
            [([450.,50.],[550.,50.])],local(),true,
            |tile|cache.resident(tile).is_some_and(|r|r.payload.is_some())).unwrap();
        tail.retain(|d|d.required||d.cpu_required);
        tail.push(Demand{tile:TileId(6,0),priority:0,required:false,cpu_required:true,gpu_requested:false});
        let retired=cache.reconcile(tail).unwrap();assert!(retired.contains(&floor));
        assert!(cache.resident(floor.tile).is_none(),"consumed far logical floor cannot block the retained Source choice");
        assert!(cache.resident(TileId(0,0)).unwrap().payload.is_some(),"foreground floor remains owned");
        let chosen=cache.resident(TileId(6,0)).unwrap();assert!(chosen.cpu_required());assert!(!chosen.gpu_requested());
        assert!(cache.requests().iter().any(|t|t.tile==TileId(6,0)));
    }

    #[test]
    fn optional_car_footprint_prediction_and_city_bounds_do_not_become_required() {
        let coverage = test_coverage(3, 3, 10.);
        let mut demand = Vec::<Demand>::new();
        optional_car_interest(&coverage, &mut demand, [15., 15.], [15., 15.]).unwrap();
        let tiles: std::collections::BTreeSet<_> = demand.iter().map(|d| d.tile).collect();
        assert_eq!(tiles.len(), 9);
        assert_eq!(demand.len(), 18);
        assert!(demand.iter().all(|d| !d.required));
        demand.clear();
        optional_car_interest(&coverage, &mut demand, [1000., 1000.], [1001., 1000.]).unwrap();
        assert!(demand.is_empty());
        assert!(optional_car_interest(&coverage, &mut demand, [f64::NAN, 0.], [0., 0.]).is_err());
        let coverage = test_coverage(7, 1, 100.);
        let mut game = Game::default();
        game.walker.x = 50.;
        game.walker.y = 50.;
        game.walker.vx = 100.;
        game.car.x = 550.;
        game.car.y = 50.;
        game.car.vx = -100.;
        let demand = actor_demands(
            &coverage,
            &game,
            view(),
            std::iter::repeat_n(([450., 50.], [350., 50.]), 14_430),
            local(),
        )
        .unwrap();
        assert!(
            demand.iter().any(|d| d.tile == TileId(3, 0) && d.required),
            "actual foot three-second prediction lost"
        );
        assert!(
            demand
                .iter()
                .any(|d| d.tile == TileId(2, 0) && !d.required && d.priority == 2500),
            "actual parked-car prediction lost"
        );
        assert!(!demand.iter().any(|d| d.tile == TileId(5, 0) && d.required));
        assert!(
            actor_demands(
                &coverage,
                &game,
                view(),
                std::iter::repeat_n(([50., 50.], [50., 50.]), 14_431),
                local()
            )
            .is_err()
        );
    }
}

/// Scoped borrow of the existing mandatory actor admission path. It owns no
/// allocator, Scene, clock or budget and cannot escape its actual Streaming.
pub(crate) struct ActorFunding<'a>{
    pub cache:&'a Cache<PreparedTile>,
    scope:&'a Arc<sop_world::streaming::TemporaryCpu>,
    revision:&'a mut Option<u64>,
    wait:&'a mut Option<usize>,
    reserved:&'a mut Option<sop_world::streaming::TemporaryGpu>,
    last:&'a mut Option<Instant>,
}
/// Identity of one optional request in the EXISTING actor wait. Not a resource
/// permit: only a matching unused request may be cancelled; live loans escape
/// separately. Weak uses the already-paid actual Cache admission Arc.
pub(crate) struct ActorGpuRequest {scope:std::sync::Weak<sop_world::streaming::TemporaryCpu>,revision:u64,bytes:usize,_header:sop_world::streaming::TemporaryCpu}
fn advance_actor_revision(revision:&mut Option<u64>){*revision=revision.and_then(|r|r.checked_add(1));}
impl ActorFunding<'_>{
    fn owns_request(&self,p:&ActorGpuRequest)->bool{
        p.scope.ptr_eq(&Arc::downgrade(self.scope))&&*self.revision==Some(p.revision)
            &&self.wait.is_none_or(|b|b==p.bytes)
            &&self.reserved.as_ref().is_none_or(|c|c.bytes()==p.bytes&&self.cache.owns_temporary_gpu(c))
            &&(self.wait.is_some()||self.reserved.is_some())
    }
    pub fn cancel_scoped(&mut self,pending:&mut Option<ActorGpuRequest>){
        let Some(p)=pending.take() else{return;};
        if !self.owns_request(&p){return;}
        *self.wait=None;*self.reserved=None;*self.last=None;advance_actor_revision(self.revision);
    }
    pub fn reserve_scoped(&mut self,bytes:usize,pending:&mut Option<ActorGpuRequest>)->Result<Option<sop_world::streaming::TemporaryGpu>>{
        let owned=pending.as_ref().is_some_and(|p|p.bytes==bytes&&self.owns_request(p));
        if !owned{
            self.cancel_scoped(pending);
            if self.wait.is_some()||self.reserved.is_some(){return Ok(None);}
            advance_actor_revision(self.revision);
        }
        let revision=(*self.revision).context("actor GPU request revision exhausted")?;
        let witness_cpu=if owned{None}else{Some(self.cache.reserve_temporary_cpu(2*std::mem::size_of::<usize>()).context("actor GPU request identity header")?)};
        let before=*self.wait;let credit=reserve_actor_gpu_for(self.cache,self.wait,self.reserved,bytes);
        if before!=*self.wait{*self.last=None;}
        if credit.is_some(){*pending=None;}else if !owned{*pending=Some(ActorGpuRequest{scope:Arc::downgrade(self.scope),revision,bytes,_header:witness_cpu.expect("new identity header prepaid")});}
        Ok(credit)
    }

    pub fn background_ready(&self,pending:Option<usize>)->bool{
        let current=(*self.wait).or_else(||self.reserved.as_ref().map(sop_world::streaming::TemporaryGpu::bytes));
        background_actor_quote_ready(current,pending)
    }
    pub fn reserve_background(&mut self,bytes:usize,pending:&mut Option<usize>)->Option<sop_world::streaming::TemporaryGpu>{
        if !self.background_ready(*pending){return None;}
        let credit=self.reserve(bytes);
        *pending=if credit.is_none(){Some(bytes)}else{None};
        credit
    }
    pub fn reserve(&mut self,bytes:usize)->Option<sop_world::streaming::TemporaryGpu>{
        advance_actor_revision(self.revision);
        let before=*self.wait;
        let credit=reserve_actor_gpu_for(self.cache,self.wait,self.reserved,bytes);
        if before!=*self.wait{*self.last=None;}
        credit
    }
}

fn background_actor_quote_ready(current:Option<usize>,pending:Option<usize>)->bool{current.is_none()||current==pending}
#[cfg(test)]
mod donor_priority_tests{
    #[test]
    fn scoped_background_cancel_never_steals_same_sized_replacement_or_live_credit(){
        use super::*;
        let cache=Cache::<PreparedTile>::new(Budget{tiles:1,jobs:1,cpu_bytes:1024,gpu_bytes:128}).unwrap();
        let scope=Arc::new(cache.reserve_temporary_cpu(16).unwrap());
        let(mut wait,mut reserved,mut last,mut revision)=(None,None,None,Some(0));
        let mut f=ActorFunding{cache:&cache,scope:&scope,revision:&mut revision,wait:&mut wait,reserved:&mut reserved,last:&mut last};
        let blocker=cache.reserve_temporary_gpu(120).unwrap();let mut pending=None;
        assert!(f.reserve_scoped(64,&mut pending).unwrap().is_none());assert_eq!(*f.wait,Some(64));
        f.cancel_scoped(&mut None);assert_eq!(*f.wait,Some(64));
        f.cancel_scoped(&mut pending);assert_eq!(*f.wait,None);assert!(pending.is_none());
        assert!(f.reserve_scoped(64,&mut pending).unwrap().is_none());
        assert!(f.reserve(64).is_none()); // DIFFERENT owner, identical bytes.
        f.cancel_scoped(&mut pending);assert_eq!(*f.wait,Some(64));
        *f.wait=None;advance_actor_revision(f.revision);
        assert!(f.reserve_scoped(64,&mut pending).unwrap().is_none());
        assert!(f.reserve(80).is_none());f.cancel_scoped(&mut pending);assert_eq!(*f.wait,Some(80));
        *f.wait=None;advance_actor_revision(f.revision);
        assert!(f.reserve_scoped(64,&mut pending).unwrap().is_none());
        drop(blocker);
        *f.reserved=cache.reserve_temporary_gpu(64);*f.wait=None; // Same unused promotion.
        f.cancel_scoped(&mut pending);assert!(f.reserved.is_none());
        let live=f.reserve_scoped(64,&mut pending).unwrap().unwrap();assert!(pending.is_none());
        f.cancel_scoped(&mut pending);assert_eq!(live.bytes(),64);assert!(cache.reserve_temporary_gpu(65).is_none());drop(live);
        let blocker=cache.reserve_temporary_gpu(120).unwrap();assert!(f.reserve_scoped(64,&mut pending).unwrap().is_none());
        let other_scope=Arc::new(cache.reserve_temporary_cpu(16).unwrap());
        f.scope=&other_scope;f.cancel_scoped(&mut pending);assert_eq!(*f.wait,Some(64)); // Actual admission identity changed.
        *f.wait=None;*f.revision=Some(u64::MAX);
        assert!(f.reserve_scoped(64,&mut pending).is_err());assert!(f.wait.is_none());drop(blocker);
    }

    #[test]
    fn background_donor_never_replaces_required_actor_quote(){
        use super::background_actor_quote_ready as ready;
        assert!(ready(None,None));assert!(ready(None,Some(64)));assert!(ready(Some(64),Some(64)));
        assert!(!ready(Some(96),Some(64)));assert!(!ready(Some(96),None));
    }
}
