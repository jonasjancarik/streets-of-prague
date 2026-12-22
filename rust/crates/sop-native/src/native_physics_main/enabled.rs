//! R1 host owner: one CPU scene, real prepared sources and bounded cook work.
//! No renderer, IO, gameplay RNG or alternate movement implementation.
use super::MapScope;
use super::clock::FixedClock;
use crate::native_physics::{CookLimits, Cooked, HatchProxy, LegacyHatchRole, Scene, bins};
use anyhow::{Context, Result, ensure};
use sop_core::driving::Car;
use sop_world::{
    MapIndex,
    models::furniture_bins::PreparedBins,
    native_bins::RigidPose,
    streaming::{Cache, Coverage, Demand, NearbyTiles, TemporaryCpu, Ticket, TileId},
    tile_job::PreparedTile,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[cfg(test)]
#[path = "enabled/tests.rs"]
mod tests;

#[cfg(test)]
const HOME: TileId = TileId(2, 1);
// The real Home/northern boundary alone retains 68,137,456 shape bytes.
// Reserve this native Scene share from the existing 768 MiB cache before
// optional scenery; do not lower collider fidelity or increase that cache.
#[cfg(test)]
use super::SCENE_RESERVATION;
use super::scene_reservation;
struct CookQuote {
    source_bytes: usize,
    conversion_bytes: usize,
    limits: CookLimits,
    bytes: usize,
}
impl State {
    fn cook_worker_quote(&self, tile: &PreparedTile, source: &sop_world::physics_source::Prepared)
        -> Result<CookQuote> {
        let conversion_bytes = Cooked::conversion_bytes(source)
            .map_err(|e| anyhow::anyhow!("R1 converted input preflight: {e:?}"))?;
        let (source_bytes, limits) = if self.r2_requested && source.capture_profile()
            == sop_world::ground_work::Profile::NativeFullCityCache49
        {
            // No renderer chunks, parking, navigation or facade packets
            // escape with a cook. Keep the actual World and IR paid even if
            // the ticket is retired, cancelled or the whole scene is reset.
            let scope = self.map_scope.as_ref().context("R1 resident cook scope absent")?;
            (scope.resident_cook_pin(tile, source)?, CookLimits::for_resident_worker(source))
        } else {
            (tile.cpu_budget_bytes, CookLimits::for_source(source))
        };
        let bytes = source_bytes.checked_add(conversion_bytes)
            .and_then(|n| n.checked_add(limits.reservation_bytes))
            .context("R1 source/conversion/construction pin overflow")?;
        ensure!(bytes <= sop_world::tile_job::physics_budget::WORKER_BYTES,
            "R1 sealed cook staging exceeds shared worker envelope");
        Ok(CookQuote { source_bytes, conversion_bytes, limits, bytes })
    }
}
const fn record_budget(r2:bool)->usize{if r2{super::NATIVE_R2_RECORD_BYTES}else{crate::native_physics::OWNER_RECORD_BYTES}}
fn shape_budget(r2:bool)->usize{scene_reservation(r2)-record_budget(r2)}
fn scene_limits(r2:bool)->crate::native_physics::Limits{
    crate::native_physics::Limits{props:if r2{crate::native_physics::NATIVE_R2_PROP_CAPACITY}else{crate::native_physics::BASE_PROP_CAPACITY},chunks:if r2{crate::native_physics::NATIVE_R2_SOURCE_CHUNKS}else{crate::native_physics::Limits::default().chunks},shape_bytes:shape_budget(r2),..Default::default()}
}
fn source_chunk_record_delta(r2:bool)->usize{
    // Both arguments are finite checked profile constants. Keep the original
    //128KiB host category, adding only storage beyond its existing9-item bank.
    Scene::source_chunk_record_capacity_bytes(scene_limits(r2).chunks).expect("bounded Native Source item profile")
        -Scene::source_chunk_record_capacity_bytes(crate::native_physics::Limits::default().chunks).expect("bounded historical Source item profile")
        +(scene_limits(r2).chunks-crate::native_physics::Limits::default().chunks)*std::mem::size_of::<Option<Ticket>>() // synchronous old-ticket retirement scratch
}
const _:()=assert!(super::R2_SCENE_RESERVATION==crate::native_physics::NATIVE_R2_SHAPE_BYTES+record_budget(true));
// Persistent full-profile post plan plus its synchronous candidate bank. The
// historical9-item banks remain inside the original host record category.
const STEP_SOURCES: usize = super::SOURCE_CHUNKS;
const STEP_FLIGHTS: usize = sop_world::building_close::MAX_DOORSTEP_FLIGHTS;
const POST_SOURCE_TILES:usize=crate::native_physics::NATIVE_R2_SOURCE_CHUNKS;
fn prop_record_delta(r2:bool)->usize{
    Scene::prop_record_capacity_bytes(scene_limits(r2).props).expect("bounded Native prop aggregate")-Scene::prop_record_capacity_bytes(crate::native_physics::BASE_PROP_CAPACITY).expect("historical prop bank")
}
// Admission, step checks and observer receipts must price identical banks.
// In particular native exclusions use all prop slots and all Source chunks.
fn record_invoice(cols: usize, rows: usize, r2: bool) -> Option<(usize, usize)> {
    let limits = scene_limits(r2);
    let host = cols.checked_mul(rows)?
        .checked_add(scene_inline_bytes())?
        .checked_add(128 * 1024)?
        .checked_add(POLICE_SOURCE_RECORD_BYTES)?
        .checked_add(source_chunk_record_delta(r2))?
        .checked_add(post_source_record_delta())?
        .checked_add(2 * (STEP_SOURCES - 16) * std::mem::size_of::<Option<TileId>>())?
        .checked_add((STEP_FLIGHTS - 16) * std::mem::size_of::<Option<&sop_world::building_close::Flight>>())?
        .checked_add(prop_record_delta(r2))?;
    let total = host
        .checked_add(if r2 { Scene::r2_record_capacity_bytes(limits) } else { 0 })?
        .checked_add(Scene::step_record_capacity_bytes())?
        .checked_add(Scene::board_record_capacity_bytes())?
        .checked_add(Scene::wire_pole_record_capacity_bytes())?
        .checked_add(Scene::lamp_post_record_capacity_bytes())?
        .checked_add(Scene::sign_post_record_capacity_bytes())?
        .checked_add(Scene::shelter_record_capacity_bytes())?
        .checked_add(Scene::bench_record_capacity_bytes(limits))?;
    Some((host, total))
}
fn post_source_record_delta()->usize{
    2*(POST_SOURCE_TILES-9)*std::mem::size_of::<Option<TileId>>()
}
// Heap Scene payload remains fully invoiced, plus conservative Box bookkeeping.
const SCENE_BOX_BYTES: usize = 2 * std::mem::size_of::<usize>();
const POLICE_SOURCE_RECORD_BYTES:usize=std::mem::size_of::<[Option<TileId>;64]>();
fn scene_inline_bytes() -> usize {
    (std::mem::size_of::<Scene>() + SCENE_BOX_BYTES).max(64 * 1024)
}
#[inline(never)]
fn cold_scene(
    epoch: u64,
    index: Arc<MapIndex>,
    assets: Arc<bins::Assets>,
    limits: crate::native_physics::Limits,
    memory_profile:crate::native_physics::SceneMemoryProfile,
) -> Result<Box<Scene>, crate::native_physics::Error> {
    Scene::new_boxed_with_memory_profile(epoch,index,assets,limits,memory_profile)
}
// Final shape topology plus bounded host records. Sealed-worker conversion
// overlap is separately charged beside its escaping source pin. Backend opaque
// allocator scratch is reported separately as unknown, never as RSS proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    epoch: u64,
    sequence: u64,
    ticket: Ticket,
}
// Support can leave and return many times within one resident generation.
// Retain a small number of fully paid, pre-install recipes. No dormant
// collider, shape handle or additional floor is published into Rapier.
struct Reusable {
    ticket: Ticket,
    cooked: crate::native_physics::CachedCook,
    loan: TemporaryCpu,
}

#[path = "enabled/recipes.rs"]
mod recipes;

struct Pending {
    // Lookahead owns a worker and a pin, never a Scene expectation.
    lookahead: Option<[f64; 2]>,
    // One finished cook retains its existing pin while exact shape credit waits.
    finished:Option<Finished>,
    key: Key,
    cancel: Arc<AtomicBool>,
    source_bytes: usize,
    conversion_bytes: usize,
    construction_bytes: usize,
    scene_reservation_bytes:usize,
}
enum CookPin {
    Retained { _permit:TemporaryCpu },
    Fresh { _permit:TemporaryCpu },
    SharedWorker { _permit:Arc<TemporaryCpu> },
}
impl CookPin {
    // At join the immutable shape is already inside the construction
    // reservation. Transfer its exact overlap to the scene and keep the
    // source, conversion and remainder paid until publication returns.
    fn shape_credit(&mut self, cache: &Cache<PreparedTile>, bytes: usize) -> Result<Option<TemporaryCpu>> {
        let permit = match self {
            Self::Fresh { _permit } | Self::Retained { _permit } => _permit,
            Self::SharedWorker { _permit } => {
                if !cache.owns_temporary_cpu(_permit) { anyhow::bail!("R1 foreign worker credit"); }
                let Some(exclusive) = Arc::get_mut(_permit) else {
                    // Preserve a reusable pool loan when the scene can
                    // already afford its supplement independently.
                    return Ok(cache.reserve_temporary_cpu(bytes));
                };
                exclusive
            }
        };
        let mut credit = cache.reserve_temporary_cpu(0).context("R1 resident shape ledger")?;
        permit.move_bytes_to(&mut credit, bytes)?;
        Ok(Some(credit))
    }
}
pub struct Work {
    key: Key,
    source: Arc<sop_world::physics_source::Prepared>,
    limits: CookLimits,
    conversion_bytes: usize,
    cancel: Arc<AtomicBool>,
    _pin: CookPin,
    _scene_charge: Option<Arc<TemporaryCpu>>,
    _map_scope: Arc<MapScope>,
}
pub struct Finished {
    key: Key,
    source: Arc<sop_world::physics_source::Prepared>,
    result: Result<Cooked, String>,
    _pin: CookPin,
    _scene_charge: Option<Arc<TemporaryCpu>>,
    _map_scope: Arc<MapScope>,
}
impl Work {
    pub fn key(&self) -> Key {
        self.key
    }
    pub fn prepare(self) -> Finished {
        let result = Cooked::prepare_with_conversion(
            &self.source,
            self.limits,
            self.conversion_bytes,
            || self.cancel.load(Ordering::Acquire),
        )
        .map_err(|e| format!("R1 source cook: {e:?}"));
        Finished {
            key: self.key,
            source: self.source,
            result,
            _pin: self._pin,
            _scene_charge: self._scene_charge,
            _map_scope: self._map_scope,
        }
    }
}
pub struct State {
    requested: bool,
    solve_timing: bool,
    benches_enabled:bool,
    benches_wait:bool,
    pole_wait:bool,
    lamp_wait:bool,
    sign_wait:bool,
    r2_requested: bool,
    r2_hold: Option<(TileId,usize)>,
    r2_consumer_wait:Option<&'static str>,
    epoch: u64,
    clock: FixedClock,
    scene: Option<Box<Scene>>,
    assets: Option<Arc<bins::Assets>>,
    map: Option<Arc<MapIndex>>,
    coverage: Option<Arc<Coverage>>,
    map_scope: Option<Arc<MapScope>>,
    home: Option<TileId>,
    home_rows: Vec<u32>,
    streamed_bins: bool,
    // A genuine not-yet-admitted Home bin may straddle a neighboring Source
    // tile. Keep its missing support required across unrelated pin refreshes.
    bin_support: Option<TileId>,
    _charge: Option<Arc<TemporaryCpu>>,
    required: Vec<Demand>,
    nearby: Option<NearbyTiles>,
    reusable: [Option<Box<Reusable>>; recipes::SLOTS],
    recipe_target: usize,
    recipe_unpressured: bool,
    warm_attempts: [u64; recipes::ATTEMPTS],
    warm_near: u64,
    warmed: u64,
    reused: u64,
    pending: Option<Pending>,
    sequence: u64,
    failed: Vec<Ticket>,
    error: Option<String>,
    before: Option<[[f64; 4]; 4]>,
    ready: bool,
    support_unready: bool,
    knocks: u64,
    last_knocks: Vec<crate::native_physics::Knock>,
    step_required:[Option<TileId>;STEP_SOURCES],
    lamp_required:[Option<TileId>;POST_SOURCE_TILES],
    landmark_required:[Option<TileId>;sop_world::landmarks::COUPLED_HOMES],
    // Actual chosen aircraft casts can cross several Source tiles before the
    // complete immutable frame is ready. Keep accepted demands through that
    // one frame, then hand support to the installed query footprints.
    air_required:[Option<TileId>;64],
    police_required:[Option<TileId>;64],
    step_wait:Option<&'static str>,
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
    }
}
#[path="wire_poles.rs"]
mod wire_poles;
#[path="lamp_posts.rs"]
mod lamp_posts;
#[path="sign_posts.rs"]
mod sign_posts;
impl State {
    pub fn hire_taxi(&mut self, epoch:u64, graph:&sop_core::network::DriveGraph, traffic:&mut sop_core::traffic::Traffic, booking:sop_core::traffic::taxi::Booking, draw:&mut dyn FnMut()->f64)->Result<bool>{
        ensure!(self.r2_requested && self.epoch==epoch,"taxi R2 epoch");
        self.scene.as_deref_mut().context("taxi R2 scene")?.hire_taxi(epoch,graph,traffic,booking,draw).map_err(|e|anyhow::anyhow!("taxi refit: {e:?}"))
    }
    pub fn fallen_sections(&self)->usize{self.scene.as_deref().map_or(0,Scene::fallen_sections)}
    // A just-joined CPU page can serve crowd queries before the first
    // renderer refresh. Apply the scene's falls at that boundary too.
    pub fn refresh_joined_fences(&self, cache: &Cache<PreparedTile>, ticket: Ticket) -> Result<()> {
        if self.fallen_sections() == 0 {
            return Ok(());
        }
        if let Some(bank) = cache.resident(ticket.tile)
            .filter(|r| r.ticket == ticket)
            .and_then(|r| r.payload.as_ref())
            .and_then(|p| p.mapped_fences.as_ref().ok())
            .and_then(Option::as_deref)
        {
            self.refresh_fence_page(bank)?;
        }
        Ok(())
    }
    pub fn refresh_private_fences(&self, tile:TileId, support:&sop_world::tile_job::SupportWorld)->Result<()> {
        self.scene.as_deref().context("missing placement scene")?
            .refresh_placement_fences(self.epoch,tile,support)
            .map_err(|e|anyhow::anyhow!("private fence history {e:?}"))
    }
    pub fn refresh_fence_page(&self,bank:&sop_world::mapped_fences::Prepared)->Result<()>{
        if let Some(scene)=&self.scene{scene.refresh_fence_page(self.epoch,bank).map_err(|e|anyhow::anyhow!("Source fence reload {e:?}"))?;}
        Ok(())
    }
    pub fn sync_markets(&mut self,epoch:u64,stalls:&[sop_world::festive::Obstacle])->Result<()> {
        if let Some(scene)=self.scene.as_deref_mut(){
            if scene.r2_pending_contacts(){return Ok(());}
            // The visual stamp can outlive a physical ticket. Keep the
            // complete set for the next install, even across a held step.
            let mut active = arrayvec::ArrayVec::<_, 100>::new();
            for p in stalls {
                if scene.tickets().any(|t| t == p.ticket) {
                    active.try_push(*p).map_err(|_| anyhow::anyhow!("market obstacle capacity"))?;
                }
            }
            scene.sync_markets(epoch,&active).map_err(|e|anyhow::anyhow!("market collision: {e:?}"))?;
        }
        Ok(())
    }
    pub fn has_scene(&self)->bool{self.scene.is_some()}

    pub fn plan_player_air_source(&mut self,epoch:u64,bounds:[[f64;2];2])->Result<()> {
        ensure!(epoch==self.epoch&&self.r2_requested,"aircraft actual Source demand epoch");
        ensure!(bounds.iter().flatten().all(|v|v.is_finite())&&(0..2).all(|a|bounds[0][a]<=bounds[1][a]),"aircraft actual Source demand bounds");
        let coverage=self.coverage.as_ref().context("aircraft Source coverage absent")?;
        let lo=coverage.at(bounds[0]).context("aircraft Source demand outside map")?;
        let hi=coverage.at(bounds[1]).context("aircraft Source demand outside map")?;
        ensure!(hi.0>=lo.0&&hi.1>=lo.1&&lo.cells_through(hi).unwrap_or(u64::MAX)<=9,"aircraft chosen query Source envelope");
        let mut wanted=self.air_required;
        for x in lo.0..=hi.0 {for y in lo.1..=hi.1 {
            let tile=TileId(x,y);
            if !wanted.contains(&Some(tile)){*wanted.iter_mut().find(|t|t.is_none()).context("aircraft complete Source demand capacity")?=Some(tile);}
        }}
        let added=wanted.iter().flatten().filter(|&&tile|!self.required.iter().any(|d|d.tile==tile)).count();
        ensure!(self.required.len()+added<=64,"complete aircraft Source demand capacity");
        self.air_required=wanted;
        for tile in wanted.into_iter().flatten(){self.add_demand(tile)?;}
        self.ready=false;
        Ok(())
    }
    /// Retained full-Police constructors request the canonical CPU/IR pages,
    /// independently of render interest. All active actor pins remain separate.
    pub(crate) fn plan_police_sources(&mut self,epoch:u64,regions:impl IntoIterator<Item=Result<[[f64;2];2],sop_core::network::NetworkError>>)->Result<()>{
        if !self.r2_requested||self.scene.is_none(){self.police_required.fill(None);return Ok(());}
        ensure!(epoch==self.epoch,"Police actual Source demand epoch");
        let coverage=self.coverage.as_ref().context("Police actual coverage absent")?;
        let mut wanted=[None;64];
        for bounds in regions{for tile in coverage.source_support(bounds?)?{
            if !wanted.contains(&Some(tile)){*wanted.iter_mut().find(|p|p.is_none()).context("Police complete Source demand capacity")?=Some(tile);}
        }}
        let added=wanted.iter().flatten().filter(|&&tile|!self.required.iter().any(|d|d.tile==tile)).count();
        ensure!(self.required.len()+added<=64,"complete Police/actor Source demand union");
        self.police_required=wanted;
        for tile in wanted.into_iter().flatten(){self.add_police_demand(tile)?;}
        Ok(())
    }
    fn add_police_demand(&mut self,tile:TileId)->Result<()>{
        if let Some(old)=self.required.iter_mut().find(|d|d.tile==tile){old.cpu_required=true;return Ok(());}
        ensure!(self.required.len()<64,"Police complete Source demand union");
        self.required.push(Demand{tile,priority:0,required:true,cpu_required:true,gpu_requested:false});Ok(())
    }
    pub fn finish_player_air_sources(&mut self){self.air_required.fill(None);}
    pub fn player_air_car_contact(&self,epoch:u64,key:sop_core::helicopter::Key,source:Option<sop_core::city_identity::CityActorId>,air:sop_core::helicopter::Snapshot,car:&Car,matrix:[[f64;4];4])->Result<Option<crate::native_physics::PlayerAirCarContact>>{
        self.scene.as_deref().context("aircraft contact Scene absent")?.player_air_car_contact(epoch,key,source,air,car,matrix).map_err(|e|anyhow::anyhow!("same-Scene aircraft/car query: {e:?}"))
    }
    pub fn apply_player_air_car_contact(&mut self,proof:crate::native_physics::PlayerAirCarContact,car:&mut Car,touch:bool)->Result<()>{
        self.scene.as_deref_mut().context("aircraft effect Scene absent")?.apply_player_air_car_contact(proof,car,touch).map_err(|e|anyhow::anyhow!("same-Scene aircraft/car effect: {e:?}"))
    }
    pub fn player_air_geometry_revision(&self)->Option<u64>{self.scene.as_deref().map(Scene::player_air_geometry_revision)}
    pub fn retire_player_air(&mut self,key:sop_core::helicopter::Key)->Result<bool>{
        let Some(scene)=self.scene.as_deref_mut()else{return Ok(true);};
        scene.retire_player_air(self.epoch,key).map_err(|e|anyhow::anyhow!("actual aircraft Source retirement: {e:?}"))
    }
    pub fn prepare_player_air_body(&mut self,cache:&Cache<PreparedTile>,
        source:&sop_world::models::police_air::PreparedPoliceAir,
        body:&sop_world::models::police_air::BodySource)->Result<bool>{
        ensure!(self.r2_requested,"player aircraft requires the actual R2 Scene");
        let Some(scene)=self.scene.as_deref_mut()else{return Ok(false);};
        if scene.player_air_body_ready(self.epoch,source,body){return Ok(true);}
        if scene.r2_pending_contacts(){return Ok(false);}
        ensure!(self._charge.as_ref().is_some_and(|p|cache.owns_temporary_cpu(p)),"player aircraft same-cache prepaid Scene");
        let Some(_staging)=cache.reserve_temporary_cpu(Scene::player_air_cook_bytes())else{return Ok(false);};
        match scene.prepare_player_air_body_funded(self.epoch,source,body,Some((cache,self._charge.as_deref().unwrap()))){Ok(())=>{},Err(crate::native_physics::Error::Funding)=>return Ok(false),Err(e)=>anyhow::bail!("actual aircraft body hull: {e:?}")};
        Ok(true)
    }
    pub fn player_air_relevant(&self,key:sop_core::helicopter::Key,point:[f64;2])->Result<bool>{
        let scene=self.scene.as_deref().context("aircraft query Scene absent")?;
        scene.player_air_relevant(self.epoch,self.r2_next_sequence()?,key,point)
            .map_err(|e|anyhow::anyhow!("aircraft real query union: {e:?}"))
    }
    pub fn cast_player_air(&self,key:sop_core::helicopter::Key,
        from:sop_core::helicopter::BodyPose,to:sop_core::helicopter::BodyPose)
        ->Result<Option<sop_core::helicopter::Sweep>,sop_core::helicopter::Error>{
        use crate::native_physics::Error as PhysicsError;
        use sop_core::helicopter::Error as AirError;
        let Some(scene)=self.scene.as_deref()else{return Err(AirError::Waiting([from.point[0],from.point[1]]));};
        scene.cast_player_air(self.epoch,key,from,to).map_err(|error|match error{
            PhysicsError::Support(tile)=>{
                let map=self.map.as_ref().expect("Scene owns its map");
                map.tile_interior(tile).map_or(AirError::Invalid, AirError::Waiting)
            }
            _=>AirError::Invalid,
        })
    }
    pub fn cast_flight_person(&self,from:&crate::native_physics::actors::Snapshot,to:&crate::native_physics::actors::Snapshot,support:Option<f64>)->Result<Option<sop_core::helicopter::Sweep>,sop_core::helicopter::Error>{
        use sop_core::helicopter::Error as AirError;
        let Some(scene)=self.scene.as_deref()else{return Err(AirError::Waiting([from.matrix[3][0],-from.matrix[3][2]]));};
        scene.cast_flight_person(self.epoch,from,to,support).map_err(|error|match error{
            crate::native_physics::Error::Support(tile)=>{let map=self.map.as_ref().expect("Scene owns its map");map.tile_interior(tile).map_or(AirError::Invalid, AirError::Waiting)},
            _=>AirError::Invalid,
        })
    }
    pub fn flight_contact_motion(&self,input:&crate::native_physics::actors::Snapshot)->Option<([f64;3],[f64;3])>{
        let scene=self.scene.as_deref()?;
        scene.flight_contact_motion(self.epoch,scene.steps(),input)
    }
    pub fn flight_person_readback(&self,expected:&crate::native_physics::actors::Snapshot)->bool{self.scene.as_deref().is_some_and(|s|s.flight_person_readback(self.epoch,s.steps(),expected))}
    pub fn player_air_readback(&self,key:sop_core::helicopter::Key,expected:sop_core::helicopter::Snapshot)->bool{
        self.scene.as_deref().is_some_and(|s|s.player_air_readback(self.epoch,s.steps(),key,expected))
    }
    fn reclaim_scene_credit(&mut self)->Result<()>{
        if self.scene.is_some()&&let(Some(scope),Some(current))=(&self.map_scope,&self._charge)&&let Some(reserved)=scope.reclaim_scene_credit(current)?{self._charge=Some(reserved);}
        Ok(())
    }
    pub fn enable_r2(&mut self,requested:bool)->Result<()> {
        ensure!(self.scene.is_none()&&!requested||self.scene.is_none()&&self.requested,"R2 admission requires the shared Scene before configuration");
        self.r2_requested=requested;Ok(())
    }
    pub fn native_full_city_cache49_selected(&self)->bool{
        self.requested&&self.r2_requested&&self.scene.as_deref().is_none_or(|s|s.memory_profile()==crate::native_physics::SceneMemoryProfile::NativeFullCityCache49)
    }
    #[allow(dead_code,reason="Single-body carrier compatibility beside the keyed pair host")]
    pub fn prepare_r2(&mut self,epoch:u64,car:&Car,matrix:[[f64;4];4],input:&crate::native_physics::actors::Inputs,trees:Option<&Arc<sop_world::models::standing_trees::PreparedTrees>>)->Result<bool> {
        self.prepare_r2_pair(epoch,car,matrix,input,trees,None)
    }
    pub fn r2_ridden_falls(&self)->impl Iterator<Item=(sop_core::city_identity::CityActorId,[f64;2])>+'_ {self.scene.as_deref().into_iter().flat_map(|s|s.r2_ridden_falls())}
    pub fn r2_police_ids(&self)->impl Iterator<Item=sop_core::city_identity::CityActorId>+'_ {self.scene.as_deref().into_iter().flat_map(|s|s.r2_police_ids())}
    pub fn return_r2_police(&mut self,epoch:u64,id:sop_core::city_identity::CityActorId,car:&mut Car,ground:&impl sop_core::play::Ground)->Result<bool>{
        ensure!(self.r2_requested&&epoch==self.epoch,"R2 police return source/epoch");
        self.scene.as_deref_mut().context("R2 police return Scene absent")?.return_police_to_legacy(epoch,id,car,ground).map_err(|e|anyhow::anyhow!("R2 police genuine return: {e:?}"))
    }
    pub fn r2_prepared_car_pairs(&self)->Option<usize>{self.scene.as_deref().and_then(Scene::r2_prepared_car_pairs)}
    pub fn r2_ridden_ids(&self)->impl Iterator<Item=sop_core::city_identity::CityActorId>+'_ {self.scene.as_deref().into_iter().flat_map(|s|s.r2_ridden_ids())}
    pub fn begin_r2_person_queries(&mut self, epoch: u64, plan: &crate::native_physics::driver::Plan, original: bool,
        owned: Option<sop_core::city_identity::CityActorId>) -> Result<()> {
        self.scene.as_deref_mut().context("R2 person query Scene absent")?.begin_r2_person_queries(epoch, plan, original, owned)
            .map_err(|e| anyhow::anyhow!("R2 person actual query bounds: {e:?}"))
    }
    pub fn r2_person_unknown_relevant(&self,epoch:u64,id:sop_core::city_identity::CityActorId,point:[f64;2],radius:f64)->Result<bool>{self.scene.as_deref().context("R2 person query Scene absent")?.r2_person_unknown_relevant(epoch,id,point,radius).map_err(|e|anyhow::anyhow!("R2 actual unknown person query: {e:?}"))}
    pub fn r2_person_proxy_relevant(&self, epoch: u64, candidate: &crate::native_physics::actors::Snapshot) -> Result<bool> {
        self.scene.as_deref().context("R2 person query Scene absent")?.r2_person_proxy_relevant(epoch, candidate)
            .map_err(|e| anyhow::anyhow!("R2 actual person relevance: {e:?}"))
    }
    pub fn r2_civilian_proxy(&self, epoch: u64, candidate: &crate::native_physics::actors::PersonQuery)
        -> Result<Option<crate::native_physics::actors::Snapshot>>
    {
        self.scene.as_deref().context("R2 person query Scene absent")?.r2_civilian_proxy(epoch, candidate)
            .map_err(|e| anyhow::anyhow!("R2 actual civilian relevance: {e:?}"))
    }
    pub fn r2_person_query_snapshot(&mut self,epoch:u64,s:&crate::native_physics::actors::Snapshot)->Result<()> {
        self.scene.as_deref_mut().context("R2 person query Scene absent")?.r2_person_query_snapshot(epoch,s).map_err(|e|anyhow::anyhow!("R2 Walker query: {e:?}"))
    }
    pub fn r2_person_query_cold_car(&mut self,epoch:u64,id:Option<sop_core::city_identity::CityActorId>,car:&Car,height:Option<f64>)->Result<()> {
        self.scene.as_deref_mut().context("R2 person query Scene absent")?.r2_person_query_cold_car(epoch,id,car,height).map_err(|e|anyhow::anyhow!("R2 cold car query: {e:?}"))
    }
    pub fn parked_prop_queries(&self,epoch:u64)->impl Fn(crate::native_physics::driver::ParkedProbe<'_>)->Result<bool>+'_ {
        let queries=self.scene.as_deref().map(|s|s.parked_prop_queries(epoch));
        move |probe|queries.as_ref().map_or(Ok(false),|q|q(probe).map_err(|e|anyhow::anyhow!("parked actual dynamic prop query: {e:?}")))
    }
    pub fn r2_prop_proxy_relevant(&self,epoch:u64,car:&Car,height:Option<f64>)->Result<bool>{
        self.scene.as_deref().map_or(Ok(false),|scene|scene.r2_prop_proxy_relevant(epoch,car,height).map_err(|e|anyhow::anyhow!("R2 actual prop query envelope: {e:?}")))
    }
    pub fn prepare_car_placement(&mut self,epoch:u64,bounds:[[f64;2];2])->Result<bool>{
        let Some(scene)=self.scene.as_deref()else{return Ok(false);};
        match scene.check_mission_search_region(epoch,bounds){
            Ok(())=>Ok(true),Err(crate::native_physics::Error::Support(tile))=>{self.add_demand(tile)?;Ok(false)},
            Err(crate::native_physics::Error::ForeignSource)=>Ok(false),
            Err(e)=>Err(anyhow::anyhow!("mission car region: {e:?}")),
        }
    }
    pub fn car_placement_region_ready(&self,epoch:u64,bounds:[[f64;2];2])->Result<bool>{
        let Some(scene)=self.scene.as_deref()else{return Ok(false);};
        match scene.check_mission_search_region(epoch,bounds){Ok(())=>Ok(true),Err(crate::native_physics::Error::Support(_)|crate::native_physics::Error::ForeignSource)=>Ok(false),Err(e)=>Err(anyhow::anyhow!("mission car region: {e:?}"))}
    }
    pub fn car_placement_clear(&self,epoch:u64,car:&Car,matrix:[[f64;4];4])->Result<bool>{
        self.scene.as_deref().ok_or_else(||anyhow::anyhow!("mission car Scene unavailable"))?.car_placement_clear(epoch,car,matrix).map_err(|e|anyhow::anyhow!("mission car actual query: {e:?}"))
    }
    pub fn sealed_placement_stamp(&self,epoch:u64)->Result<(u64,u64)>{
        ensure!(self.r2_requested,"sealed placement requires the actual R2 owner");
        let scene=self.scene.as_deref().context("sealed placement Scene absent")?;
        let stamp=scene.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("sealed placement receipt: {e:?}"))?;
        ensure!(stamp.0==epoch,"sealed placement Source epoch changed");
        let _=scene.sealed_placement(stamp).map_err(|e|anyhow::anyhow!("sealed placement phase: {e:?}"))?;Ok(stamp)
    }
    pub fn sealed_car_placement_region_ready(&self,stamp:(u64,u64),bounds:[[f64;2];2])->Result<bool>{
        let scene=self.scene.as_deref().context("sealed placement Scene absent")?;
        let query=scene.sealed_placement(stamp).map_err(|e|anyhow::anyhow!("sealed placement receipt: {e:?}"))?;
        match query.region(bounds){Ok(())=>Ok(true),Err(crate::native_physics::Error::Support(_))=>Ok(false),Err(e)=>Err(anyhow::anyhow!("sealed placement region: {e:?}"))}
    }
    pub fn sealed_mission_region_ready(&self,stamp:(u64,u64),bounds:[[f64;2];2])->Result<bool>{
        let scene=self.scene.as_deref().context("sealed placement Scene absent")?;
        let query=scene.sealed_placement(stamp).map_err(|e|anyhow::anyhow!("sealed placement receipt: {e:?}"))?;
        match query.mission_region(bounds){Ok(())=>Ok(true),Err(crate::native_physics::Error::Support(_))=>Ok(false),Err(e)=>Err(anyhow::anyhow!("sealed placement region: {e:?}"))}
    }
    /// Separate demand publication after a read-only sealed query reported a
    /// real missing indexed tile. Never changes the Scene/solve/receipt itself.
    pub fn prepare_sealed_car_placement(&mut self,stamp:(u64,u64),bounds:[[f64;2];2])->Result<bool>{
        let missing={
            let scene=self.scene.as_deref().context("sealed placement Scene absent")?;
            let query=scene.sealed_placement(stamp).map_err(|e|anyhow::anyhow!("sealed placement receipt: {e:?}"))?;
            match query.region(bounds){Ok(())=>return Ok(true),Err(crate::native_physics::Error::Support(tile))=>tile,Err(e)=>anyhow::bail!("sealed placement actual region: {e:?}")}
        };
        self.add_demand(missing)?;
        Ok(false)
    }
    pub fn sealed_car_placement_clear(&self,stamp:(u64,u64),car:&Car,matrix:[[f64;4];4])->Result<bool>{
        let scene=self.scene.as_deref().context("sealed placement Scene absent")?;
        scene.sealed_placement(stamp).map_err(|e|anyhow::anyhow!("sealed placement receipt: {e:?}"))?.clear(car,matrix).map_err(|e|anyhow::anyhow!("sealed placement geometry: {e:?}"))
    }
    pub fn r2_prop_centres(&self)->impl Iterator<Item=[f64;2]>+'_ {self.scene.as_deref().into_iter().flat_map(|s|s.r2_prop_centres())}
    pub fn r2_owned_id(&self)->Option<sop_core::city_identity::CityActorId>{self.scene.as_deref().and_then(Scene::r2_owned_id)}
    pub fn handback_r2_owned(&mut self,epoch:u64,id:sop_core::city_identity::CityActorId,car:&Car,matrix:[[f64;4];4])->Result<bool>{
        ensure!(self.r2_requested&&self.ready()&&epoch==self.epoch,"R2 returned owned Scene epoch/readiness");
        self.scene.as_deref_mut().context("R2 returned owned Scene absent")?.handback_r2_owned(epoch,id,car,matrix).map_err(|e|anyhow::anyhow!("R2 published owned handback: {e:?}"))
    }
    pub fn prepare_r2_pair(&mut self,epoch:u64,car:&Car,matrix:[[f64;4];4],input:&crate::native_physics::actors::Inputs,trees:Option<&Arc<sop_world::models::standing_trees::PreparedTrees>>,
        owned:Option<(sop_core::city_identity::CityActorId,&Car,[[f64;4];4])>)->Result<bool>{
        self.prepare_r2_pair_ridden(epoch,car,matrix,input,trees,owned,&Vec::new(),&[])
    }
    #[allow(clippy::too_many_arguments,reason="Explicit same-Scene source owners, immutable preflight and borrowed full-ID roster")]
    pub fn prepare_r2_pair_ridden(&mut self,epoch:u64,car:&Car,matrix:[[f64;4];4],input:&crate::native_physics::actors::Inputs,trees:Option<&Arc<sop_world::models::standing_trees::PreparedTrees>>,
        owned:Option<(sop_core::city_identity::CityActorId,&Car,[[f64;4];4])>,ridden:&crate::native_physics::ridden::PreparedInputs<'_>,retired:&[Option<sop_core::city_identity::CityActorId>])->Result<bool>{
        self.prepare_r2_original(epoch,Some((car,matrix)),matrix,None,input,trees,owned,ridden,retired)
    }
    #[allow(clippy::too_many_arguments,reason="Actual optional body and Walker support stay separate from the sole Scene step")]
    pub fn prepare_r2_original(&mut self,epoch:u64,original:Option<(&Car,[[f64;4];4])>,anchor:[[f64;4];4],walker:Option<([f64;2],[f64;2])>,input:&crate::native_physics::actors::Inputs,trees:Option<&Arc<sop_world::models::standing_trees::PreparedTrees>>,owned:Option<(sop_core::city_identity::CityActorId,&Car,[[f64;4];4])>,ridden:&crate::native_physics::ridden::PreparedInputs<'_>,retired:&[Option<sop_core::city_identity::CityActorId>])->Result<bool>{
        self.prepare_r2_original_with_previous(epoch,original,anchor,walker,input,trees,owned,ridden,retired,None,None)
    }
    #[allow(clippy::too_many_arguments,reason="Same exact current and previous owned leases, no additional simulation phase")]
    pub fn prepare_r2_original_with_previous(&mut self,epoch:u64,original:Option<(&Car,[[f64;4];4])>,anchor:[[f64;4];4],walker:Option<([f64;2],[f64;2])>,input:&crate::native_physics::actors::Inputs,trees:Option<&Arc<sop_world::models::standing_trees::PreparedTrees>>,owned:Option<(sop_core::city_identity::CityActorId,&Car,[[f64;4];4])>,ridden:&crate::native_physics::ridden::PreparedInputs<'_>,retired:&[Option<sop_core::city_identity::CityActorId>],previous:Option<(sop_core::city_identity::CityActorId,&Car,[[f64;4];4])>,cache:Option<&Cache<PreparedTile>>)->Result<bool>{
        ensure!(self.r2_requested&&self.ready()&&epoch==self.epoch,"R2 source/epoch not ready");
        let scene=self.scene.as_deref_mut().context("R2 Scene absent")?;
        scene.set_r2_rail_footprints(input).map_err(|e|anyhow::anyhow!("R2 actual rail support footprint: {e:?}"))?;
        scene.set_r2_walker_support(walker).map_err(|e|anyhow::anyhow!("R2 Walker support footprint: {e:?}"))?;
        scene.set_r2_ridden_footprints(ridden).map_err(|e|anyhow::anyhow!("R2 ridden support pins: {e:?}"))?;
        let home=self.home.context("R2 bin Home absent")?;
        let support=scene.prepare_r2_support_original(original,owned.map(|(_,c,m)|(c,m)));
        // Once R2 has the actual current footprints, reconciliation below
        // owns bin admission. A later support retry must not reinsert every
        // distant fixed Home row and crowd out a nearby collider.
        if support.is_ok() && cache.is_some() && scene.memory_profile() == crate::native_physics::SceneMemoryProfile::NativeFullCityCache49 {
            self.streamed_bins = true;
        }
        match support.and_then(|()|match cache{
            None=>Ok(()),
            Some(cache)=>scene.reconcile_bins(epoch,home,input,|ticket|{
                cache.resident(ticket.tile).filter(|r|r.ticket==ticket)?.payload.as_ref()?.bins.as_ref().ok()?.as_ref()
            }),
        }){
            Ok(())=>{},
            Err(crate::native_physics::Error::Support(tile))=>{
                if tracing::enabled!(target:"sop_native::residency", tracing::Level::DEBUG) {
                    for id in scene.support_vehicles(tile) {
                        if let Some(p) = ridden.iter().flatten().find(|p| p.vehicle.id() == id) {
                            let car = &p.vehicle.car;
                            tracing::debug!(target:"sop_native::residency", ?tile, ?id,
                                tick=scene.steps(), body=car.body_key(), x=car.x, y=car.y,
                                vx=car.vx, vy=car.vy, intent=?p.intent, "vehicle support wait");
                        }
                    }
                }
                self.refresh_demands(anchor)?;
                // Return the input buffer and cancel external contact staging
                // before installing anything. The host can retry this exact
                // fixed step once if an already paid recipe satisfies the pin.
                if cache.is_some() && self.before.is_some() {
                    self.support_unready = true;
                    self.ready = false;
                } else {
                    self.hold_support();
                }
                return Ok(false);
            },
            Err(e)=>anyhow::bail!("R2 actual complete support admission: {e:?}"),
        }
        let funding=if let Some(cache)=cache{Some((cache,self._charge.as_deref().context("actual retained Scene shape scope")?))}else{None};
        self.r2_hold=scene.prepare_r2_trunks_original_funded(epoch,trees,original,input,owned.map(|(_,c,m)|(c,m)),ridden,funding).map_err(|e|anyhow::anyhow!("R2 canonical standing-contact preflight: {e:?}"))?;
        if self.r2_hold.is_some(){self.discard_wall_debt();return Ok(false);}
        scene.prepare_r2_original(epoch,original,input).map_err(|e|anyhow::anyhow!("R2 actor admission: {e:?}"))?;
        if let Some((id,c,m))=owned{scene.prepare_r2_owned_original_with_previous(epoch,id,c,m,original,previous).map_err(|e|anyhow::anyhow!("R2 owned vehicle admission: {e:?}"))?;}
        if let Err(error)=scene.prepare_r2_ridden(epoch,ridden,retired){
            let sources=serde_json::Value::Array(ridden.iter().flatten().map(|p|serde_json::json!({
                "id":p.vehicle.id(),"intent":format!("{:?}",p.intent),"matrix":p.matrix,
                "physical":p.vehicle.car.physical.is_some(),"external":p.vehicle.car.external_motion,
                "kind":format!("{:?}",p.vehicle.car.kind()),"point":[p.vehicle.car.x,p.vehicle.car.y],
                "heading":p.vehicle.car.h,"parked":p.vehicle.source_parked_origin()
            })).collect());
            anyhow::bail!("R2 actual ridden admission: {error:?}; actual_sources={sources}");
        }
        if !scene.prepare_r2_contact_budget(epoch).map_err(|e|anyhow::anyhow!("R2 sparse contact admission: {e:?}"))?{self.r2_consumer_wait(Some("actual_sparse_contact_capacity"));return Ok(false);}
        Ok(true)
    }
    pub fn external_stop_epoch_ready(&self,epoch:u64)->Result<bool>{ensure!(self.r2_requested&&epoch==self.epoch,"actual stopped Scene epoch");self.scene.as_deref().map_or(Ok(false),|s|s.external_stop_epoch_ready(epoch).map_err(|e|anyhow::anyhow!("actual stopped Scene: {e:?}")))}
    pub fn external_car_stop_reference(&self,epoch:u64,id:Option<sop_core::city_identity::CityActorId>,car:&Car)->Result<Option<f64>>{self.scene.as_deref().context("actual stopped Scene absent")?.external_car_stop_reference(epoch,id,car).map_err(|e|anyhow::anyhow!("actual stopped Source reference: {e:?}"))}
    pub fn external_car_stop_ready(&self,epoch:u64,id:Option<sop_core::city_identity::CityActorId>,car:&Car)->Result<bool>{self.scene.as_deref().context("actual stopped Scene absent")?.external_car_stop_ready(epoch,id,car).map_err(|e|anyhow::anyhow!("actual stopped car: {e:?}"))}
    /// Read-only current Scene; callers still authenticate map/epoch/sole sequence.
    pub(crate) fn police_scene(&self)->Option<&Scene>{self.scene.as_deref()}
    pub fn r2_acknowledged(&self,epoch:u64)->Result<bool>{ensure!(self.r2_requested&&epoch==self.epoch,"parking acknowledged actual epoch");self.scene.as_deref().map_or(Ok(false),|s|s.r2_acknowledged(epoch).map_err(|e|anyhow::anyhow!("parking acknowledged Scene: {e:?}")))}
    pub fn parked_handback_ready(&self,epoch:u64,v:&sop_core::traffic::CityVehicle)->Result<bool>{
        ensure!(self.r2_requested&&epoch==self.epoch,"parked handback actual Scene epoch");
        self.scene.as_deref().map_or(Ok(false),|s|s.parked_handback_ready(epoch,v).map_err(|e|anyhow::anyhow!("parked acknowledged body: {e:?}")))
    }
    pub fn handback_r2_parked(&mut self,epoch:u64,v:&sop_core::traffic::CityVehicle)->Result<crate::native_physics::ParkedHandback>{
        ensure!(self.r2_requested&&epoch==self.epoch,"parked handback actual Scene epoch");
        self.scene.as_deref_mut().context("parked handback Scene absent")?.handback_r2_parked(epoch,v).map_err(|e|anyhow::anyhow!("parked acknowledged body handback: {e:?}"))
    }
    pub fn parked_source_retirement_ready(&self,epoch:u64,map:&Arc<MapIndex>,ids:&sop_core::city_identity::CityIds,vehicle:&sop_core::traffic::CityVehicle)->Result<()>{
        ensure!(self.r2_requested&&epoch==self.epoch,"parked Source retirement actual epoch");
        self.scene.as_deref().context("parked Source retirement Scene absent")?.source_parked_retirement_ready(epoch,map,ids,vehicle).map_err(|e|anyhow::anyhow!("parked Source retirement preflight id={:?},epoch={epoch}: {e:?}",vehicle.id()))
    }
    pub fn retire_source_parked_car(&mut self,epoch:u64,map:&Arc<MapIndex>,ids:&sop_core::city_identity::CityIds,vehicle:&sop_core::traffic::CityVehicle)->Result<()>{
        ensure!(self.r2_requested&&epoch==self.epoch,"parked Source retirement actual epoch");
        self.scene.as_deref_mut().context("parked Source retirement Scene absent")?.retire_source_parked_car(epoch,map,ids,vehicle).map_err(|e|anyhow::anyhow!("parked Source exact retirement id={:?},epoch={epoch}: {e:?}",vehicle.id()))
    }
    pub(crate) fn refresh_source_retirement_support(
        &mut self, epoch: u64, point: [f64; 2], cache: &Cache<PreparedTile>,
    ) -> Result<bool> {
        let was_ready = self.ready();
        ensure!(epoch==self.epoch&&self.r2_requested,"Source retirement support epoch");
        self.scene.as_deref_mut().context("Source retirement support Scene absent")?.refresh_source_retirement_support(epoch).map_err(|e|anyhow::anyhow!("Source surviving support refresh: {e:?}"))?;
        self.plan_lamp_post_sources(epoch)?;
        // During an admitted prefix keep its original, checked support anchor.
        let anchor = self.before.unwrap_or([[1.,0.,0.,0.],[0.,1.,0.,0.],
            [0.,0.,1.,0.],[point[0],0.,-point[1],1.]]);
        self.refresh_demands(anchor)?;
        self.retire_unused()?;
        // Retirement cannot grant admission. It can preserve a prior check
        // only if all surviving pins still match the cache AND the Scene.
        // Recheck the bench transaction as well, since chunks may have left.
        self.ready = was_ready && self.sources_ready(cache);
        Ok(self.ready())
    }
    pub fn retire_r2_car(&mut self,epoch:u64,id:Option<sop_core::city_identity::CityActorId>)->Result<()>{
        ensure!(self.r2_requested&&epoch==self.epoch,"R2 actual retirement epoch");
        self.scene.as_deref_mut().context("R2 retirement Scene absent")?.retire_r2_car(epoch,id).map_err(|e|anyhow::anyhow!("R2 exact body retirement: {e:?}"))
    }
    #[allow(dead_code,reason="Legacy single-body CPU carrier compatibility")]
    pub fn run_r2(&mut self,epoch:u64,car:&mut Car,controls:Option<sop_core::driving::Controls>,input:&crate::native_physics::actors::Inputs,road:sop_core::vehicle::RoadConditions)->Result<sop_core::play::native_car::Step> {
        ensure!(self.r2_requested&&self.before.is_some()&&epoch==self.epoch,"R2 fixed boundary absent");
        self.scene.as_deref_mut().context("R2 Scene absent")?.run_r2(epoch,car,controls,input,road).map_err(|e|anyhow::anyhow!("R2 one world step: {e:?}"))
    }
    #[allow(dead_code,reason="Keyed two-body CPU carrier compatibility")]
    pub fn run_r2_pair(&mut self,epoch:u64,car:&mut Car,controls:Option<sop_core::driving::Controls>,owned:Option<(sop_core::city_identity::CityActorId,&mut Car,Option<sop_core::driving::Controls>)>,input:&crate::native_physics::actors::Inputs,road:sop_core::vehicle::RoadConditions)->Result<(sop_core::play::native_car::Step,Option<sop_core::play::native_car::Step>)>{
        self.run_r2_pair_ridden(epoch,car,controls,owned,input,road,&mut Vec::new())
    }
    #[allow(clippy::too_many_arguments,reason="Explicit same-Scene source owners, immutable preflight and borrowed full-ID roster")]
    pub fn run_r2_pair_ridden(&mut self,epoch:u64,car:&mut Car,controls:Option<sop_core::driving::Controls>,owned:Option<(sop_core::city_identity::CityActorId,&mut Car,Option<sop_core::driving::Controls>)>,input:&crate::native_physics::actors::Inputs,road:sop_core::vehicle::RoadConditions,ridden:&mut crate::native_physics::ridden::Inputs<'_>)->Result<(sop_core::play::native_car::Step,Option<sop_core::play::native_car::Step>)>{
        ensure!(self.r2_requested&&self.before.is_some()&&epoch==self.epoch,"R2 fixed boundary absent");
        let _solve=crate::native_cpu_phase("r2_solve");
        self.scene.as_deref_mut().context("R2 Scene absent")?.run_r2_pair_ridden(epoch,car,controls,owned,input,road,ridden).map_err(|e|anyhow::anyhow!("R2 one keyed world step: {e:?}"))
    }
    pub fn run_r2_without_original(&mut self,epoch:u64,owned:Option<(sop_core::city_identity::CityActorId,&mut Car,Option<sop_core::driving::Controls>)>,input:&crate::native_physics::actors::Inputs,road:sop_core::vehicle::RoadConditions,ridden:&mut crate::native_physics::ridden::Inputs<'_>)->Result<Option<sop_core::play::native_car::Step>>{
        ensure!(self.r2_requested&&self.before.is_some()&&epoch==self.epoch,"R2 no-Original fixed boundary absent");
        let _solve=crate::native_cpu_phase("r2_solve");
        self.scene.as_deref_mut().context("R2 Scene absent")?.run_r2_without_original(epoch,owned,input,road,ridden).map_err(|e|anyhow::anyhow!("R2 actual body world step: {e:?}"))
    }
    pub fn r2_weather_supported(&self)->bool{self.r2_requested}
    pub fn r2_trunks_active(&self)->bool{self.scene.as_deref().is_some_and(Scene::r2_trunks_active)}
    pub fn note_spill_level(&mut self, row: u32, level: i32) {
        if let Some(scene) = self.scene.as_deref_mut() {
            scene.note_spill_level(row, level);
        }
    }
    pub fn bin_spill_motion(&self,row:u32)->Option<([f64;2],[f64;2],Option<i32>)>{
        self.scene.as_deref()?.bin_spill_motion(row)
    }
    pub fn take_r2_prop_impacts(&mut self,epoch:u64)->Result<crate::native_physics::prop_impacts::Batch>{
        ensure!(epoch==self.epoch&&self.r2_requested,"R2 prop owner absent");
        self.scene.as_deref_mut().context("R2 prop Scene absent")?.take_ordered_prop_impacts(epoch).map_err(|e|anyhow::anyhow!("R2 prop receipt: {e:?}"))
    }
    pub fn take_r2_npc_prop_impacts(&mut self,epoch:u64)->Result<crate::native_physics::npc_prop_impacts::Batch>{
        ensure!(epoch==self.epoch&&self.r2_requested,"R2 NPC prop owner absent");
        self.scene.as_deref_mut().context("R2 NPC prop Scene absent")?.take_r2_npc_prop_impacts(epoch).map_err(|e|anyhow::anyhow!("R2 NPC prop receipt: {e:?}"))
    }
    /// Attribution for the frame profiler only. Never feed an inferred wait
    /// into the fixed-step continuation or the real consumer readiness gate.
    pub fn consumer_wait_reason(&self, held: bool) -> Option<&'static str> {
        if self.r2_consumer_wait.is_some() || !held { return self.r2_consumer_wait; }
        if self.r2_hold.is_some() { return Some("r2_standing_source"); }
        if self.pending.is_some() && !self.ready { return Some("r1_pending_cook"); }
        if !self.ready { return Some("r1_source_or_bin"); }
        if self.support_unready { return Some("r1_support_pose"); }
        if self.pole_wait { return Some("r1_wire_pole"); }
        if self.lamp_wait { return Some("r1_lamp"); }
        if self.sign_wait { return Some("r1_sign"); }
        if !self.ready() { return Some("r1_bench"); }
        None
    }
    pub fn r2_consumer_wait(&mut self,reason:Option<&'static str>){self.r2_consumer_wait=reason;if reason.is_some(){self.discard_wall_debt();}}
    /// Population resumes after its physical/contact work. Only the exact
    /// acknowledged frame may stop pinning far logical actors' old Cache
    /// surfaces; Scene pins, chosen Source support and pictures remain owned.
    pub(crate) fn population_world_support_consumed(&self,scope:(u64,u64))->Result<bool>{
        if !self.r2_requested || scope.0!=self.epoch || scope.1==0 || self.before.is_some()
            || self.r2_consumer_wait!=Some("actual_source_crowd_place"){return Ok(false);}
        let scene=self.scene.as_deref().context("Population Source support Scene absent")?;
        if scene.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("Population Source support stamp: {e:?}"))?!=scope{return Ok(false);}
        scene.r2_acknowledged(scope.0).map_err(|e|anyhow::anyhow!("Population Source support ACK: {e:?}"))
    }
    /// Only these completed Source consumers may release their own wait. The
    /// physical/support readiness and all other consumer holds remain intact.
    pub fn finish_source_tail_wait(&mut self,scope:(u64,u64))->Result<()> {
        if !matches!(self.r2_consumer_wait,Some("actual_source_crowd_place"|"actual_source_loose_original_retirement"|"actual_police_air_source_surface_or_picture"|"actual_police_patrol"|"actual_police_wanted"|"actual_police_enlist"|"actual_police_send"|"actual_police_spawn"|"actual_police_trim"|"actual_police_car_shot"|"actual_police_car"|"actual_police_officer_shot"|"actual_police_officer"|"actual_police_response"|"actual_police_air"|"actual_refuse_source_prefix"|"actual_medical_source_prefix"|"actual_fire_source_prefix")){return Ok(());}
        ensure!(self.r2_requested&&scope.0==self.epoch&&scope.1>0&&self.before.is_none(),"completed Source consumer actual epoch/phase");
        let scene=self.scene.as_deref().context("completed Source consumer Scene absent")?;
        ensure!(scene.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("completed Source consumer stamp: {e:?}"))?==scope
            &&scene.r2_acknowledged(scope.0).map_err(|e|anyhow::anyhow!("completed Source consumer ACK: {e:?}"))?,"completed Source consumer contact acknowledgement");
        self.r2_consumer_wait=None;
        Ok(())
    }
    pub fn r2_contacts_stamp(&self)->Result<(u64,u64)>{self.scene.as_deref().context("R2 Scene absent")?.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("R2 actual contact stamp: {e:?}"))}
    pub fn r2_next_sequence(&self)->Result<u64>{self.scene.as_deref().context("R2 Scene absent")?.steps().checked_add(1).context("R2 sequence exhausted")}
    pub fn r2_contacts(&self)->impl Iterator<Item=&crate::native_physics::actors::Contact>{self.scene.as_deref().into_iter().flat_map(|s|s.r2_contacts())}
    pub fn r2_tram_overlap(&self,epoch:u32,id:sop_core::trams::TramId,source:Option<sop_core::city_identity::CityActorId>)->Option<sop_core::driving::body_contact::Contact>{
        self.scene.as_deref()?.r2_tram_overlap(epoch,id,source)
    }
    pub fn r2_tram_covers(&self,epoch:u32,id:sop_core::trams::TramId,roots:[[f64;2];3],velocity:[f64;2])->bool{self.scene.as_deref().is_some_and(|s|s.r2_tram_covers(epoch,id,roots,velocity))}
    pub fn r2_tram_shove(&mut self,key:Option<sop_core::city_identity::CityActorId>,car:&mut Car,right:[f64;2])->Result<()>{self.scene.as_deref_mut().context("R2 tram shove Scene absent")?.r2_tram_shove(key,car,right).map_err(|e|anyhow::anyhow!("R2 actual Source tram shove: {e:?}"))}
    pub fn r2_police_mass(
        &mut self,
        effect: sop_core::police::roadblock::MassEffect,
        car: &Car,
    ) -> Result<()> {
        let (key, _) = effect.owner();
        ensure!(
            self.r2_requested && u64::from(key.epoch) == self.epoch,
            "actual Source roadblock retained Scene prefix"
        );
        self.scene
            .as_mut()
            .context("actual Source roadblock Scene absent")?
            .sync_police_roadblock_mass(effect, car)
            .map_err(|e| anyhow::anyhow!("Source roadblock same finite body: {e:?}"))
    }
    pub fn r2_source_burn(&mut self,proof:sop_core::fire::Burn,car:&mut Car,source_stamp:u64)->Result<()>{
        ensure!(self.r2_requested&&u64::from(proof.epoch())==self.epoch,"actual Source burn retained Scene prefix");
        self.scene.as_deref_mut().context("actual Source burn Scene absent")?.commit_source_burn(proof,car,source_stamp).map_err(|e|anyhow::anyhow!("Source burn same finite body: {e:?}"))
    }
    pub fn r2_source_fire_motion(&mut self,epoch:u64,key:sop_core::fire::Key,car:&mut Car,delta:[f64;2],spin:f64)->Result<()>{
        ensure!(self.r2_requested&&epoch==self.epoch,"actual Source fire motion retained Scene prefix");
        self.scene.as_deref_mut().context("actual Source fire motion Scene absent")?.apply_source_fire_motion(epoch,key,car,delta,spin).map_err(|e|anyhow::anyhow!("Source fire motion same finite body: {e:?}"))
    }
    pub fn new(requested: bool) -> Self {
        Self {
            requested,
            solve_timing:false,
            benches_enabled:false,
            benches_wait:false,
            pole_wait:false,
            lamp_wait:false,sign_wait:false,
            r2_requested: false,
            r2_hold: None,
            r2_consumer_wait:None,
            epoch: 0,
            clock: Default::default(),
            scene: None,
            assets: None,
            map: None,
            coverage: None,
            map_scope: None,
            home: None,
            home_rows: Vec::new(),
            streamed_bins: false,
            _charge: None,
            required: Vec::new(),
            nearby: None,
            reusable: Default::default(),
            recipe_target: 0,
            recipe_unpressured: false,
            warm_attempts: [0; recipes::ATTEMPTS],
            warm_near: 0,
            warmed: 0,
            reused: 0,
            pending: None,
            sequence: 0,
            failed: Vec::new(),
            error: None,
            before: None,
            ready: false,
            support_unready: false,
            knocks: 0,
            last_knocks: Vec::new(),
            step_required:[None;STEP_SOURCES],
            lamp_required:[None;POST_SOURCE_TILES],
            landmark_required:[None;sop_world::landmarks::COUPLED_HOMES],
            air_required:[None;64],
            police_required:[None;64],
            bin_support:None,
            step_wait:None,
        }
    }
    pub fn requested(&self) -> bool {
        self.requested
    }
    pub fn set_solve_timing(&mut self,enabled:bool){
        self.solve_timing=enabled;
        if let Some(scene)=self.scene.as_deref_mut(){scene.set_solve_timing(enabled);}
    }
    /// One canonical Source intention per close pass. Per-page publication may
    /// wait or clean up another page without withdrawing this preparation lease.
    pub fn plan_step_sources<'a>(&mut self,epoch:u64,flights:impl IntoIterator<Item=&'a sop_world::building_close::Flight>)->Result<()>{
        if !self.requested||self.scene.is_none(){return Ok(());}
        ensure!(epoch==self.epoch,"doorstep Source plan epoch");
        let map=self.map.as_ref().context("doorstep actual map absent")?;
        let mut unique:[Option<&sop_world::building_close::Flight>;STEP_FLIGHTS]=[None;STEP_FLIGHTS];let mut count=0;
        let mut wanted=[None;STEP_SOURCES];let mut tiles=0;
        for f in flights {
            ensure!(f.owns_map(map)&&f.key().ticket.generation>0,"doorstep actual Source plan owner");
            if unique[..count].iter().flatten().any(|o|o.key().ticket.tile==f.key().ticket.tile&&o.key().wall==f.key().wall&&o.ordinal()==f.ordinal()&&o.key().digest==f.key().digest){continue;}
            ensure!(count<unique.len(),"doorstep canonical flight plan capacity");unique[count]=Some(f);count+=1;
            if !wanted.contains(&Some(f.key().ticket.tile)){ensure!(tiles<wanted.len(),"doorstep source tile capacity");wanted[tiles]=Some(f.key().ticket.tile);tiles+=1;}
        }
        self.step_required=wanted;
        for tile in wanted.into_iter().flatten(){self.add_demand(tile)?;}
        Ok(())
    }
    /// Cold close-wall admission. Pending Source tile demands survive ordinary
    /// support refreshes; no visual/cell bank publishes until the entire batch
    /// has actual installed physics source owners.
    #[cfg(test)]
    pub fn prepare_steps(&mut self,epoch:u64,flights:&[Arc<sop_world::building_close::Flight>],cache:&Cache<PreparedTile>,walker:Option<[f64;2]>)->Result<bool>{self.prepare_close(epoch,flights,&[],cache,walker)}
    pub fn prepare_close(&mut self,epoch:u64,flights:&[Arc<sop_world::building_close::Flight>],boards:&[Arc<sop_world::building_close::Board>],cache:&Cache<PreparedTile>,walker:Option<[f64;2]>)->Result<bool>{
        if !self.requested{return Ok(boards.is_empty());}
        if self.scene.is_none(){self.step_wait=Some("scene_preparing");return Ok(false);}
        if !self.scene.as_deref().unwrap().actor_bank_ready(){self.step_wait=Some("sealed_contacts_pending");return Ok(false);}
        ensure!(epoch==self.epoch&&flights.len()<=STEP_FLIGHTS&&boards.len()<=sop_world::building_close::MAX_FRONTAGE_BOARDS,"complete close Scene epoch/sidecar capacity");
        let map=self.map.as_ref().context("doorstep actual map absent")?;
        let mut wanted=[None;STEP_SOURCES];let mut n=0;
        for(i,f)in flights.iter().enumerate(){
            ensure!(f.owns_map(map)&&f.key().ticket.generation>0,"doorstep actual map/source ticket");
            ensure!(!flights[..i].iter().any(|o|o.key().ticket.tile==f.key().ticket.tile&&o.key().wall==f.key().wall&&o.ordinal()==f.ordinal()&&o.key().digest==f.key().digest),"duplicate Source doorway flight");
            if !wanted.contains(&Some(f.key().ticket.tile)){ensure!(n<wanted.len(),"doorstep source tile capacity");wanted[n]=Some(f.key().ticket.tile);n+=1;}
        }
        let mut source_ready=true;
        for f in flights{
            if let Some(resident)=cache.resident(f.key().ticket.tile)&&let Some(p)=resident.payload.as_ref(){
                ensure!(Arc::ptr_eq(&p.world.index,map),"doorstep cache Source map");
                let shell=p.shell.as_ref().map_err(|e|anyhow::anyhow!("doorstep actual shell: {e}"))?.as_ref().context("doorstep actual shell context absent")?;
                let close=shell.close.as_ref().map_err(|e|anyhow::anyhow!("doorstep actual close context: {e}"))?;
                ensure!(close.digest==f.key().digest,"doorstep shell/context Source digest");
                ensure!((resident.ticket==f.key().ticket&&f.owns_world(&p.world))||self.scene.as_deref().unwrap().retains_step(f),"doorstep cache World/ticket owner");
                if p.physics.as_ref().ok().and_then(Option::as_ref).is_none_or(|source|!self.scene.as_deref().unwrap().matches_source(resident.ticket,source)){source_ready=false;}
            }else{source_ready=false;}
        }
        for (i,b) in boards.iter().enumerate(){
            ensure!(b.owns_map(map)&&b.key().ticket.generation>0,"board actual map/Source ticket");
            ensure!(!boards[..i].iter().any(|o|o.key().ticket.tile==b.key().ticket.tile&&o.key().wall==b.key().wall&&o.ordinal()==b.ordinal()&&o.key().digest==b.key().digest),"duplicate Source board");
            if self.scene.as_deref().unwrap().retains_board(b){continue;}
            if !wanted.contains(&Some(b.key().ticket.tile)){ensure!(n<wanted.len(),"complete close Source demands");wanted[n]=Some(b.key().ticket.tile);n+=1;}
            if let Some(resident)=cache.resident(b.key().ticket.tile)&&let Some(p)=resident.payload.as_ref(){
                let close=p.shell.as_ref().ok().and_then(Option::as_ref).and_then(|s|s.close.as_ref().ok());
                ensure!(resident.ticket==b.key().ticket&&b.owns_world(&p.world)&&close.is_some_and(|s|s.digest==b.key().digest),"board actual cache/context/World owner");
                if p.physics.as_ref().ok().and_then(Option::as_ref).is_none_or(|source|!self.scene.as_deref().unwrap().matches_source(resident.ticket,source)){source_ready=false;}
            }else{source_ready=false;}
        }
        for tile in wanted.into_iter().flatten(){self.add_demand(tile)?;}
        if !source_ready{self.step_wait=Some("source_preparing");self.ready=false;return Ok(false);}
        match self.scene.as_deref_mut().unwrap().prepare_close_funded(epoch,flights,boards,walker,Some((cache,self._charge.as_deref().context("actual doorway Scene shape scope")?))){
            Ok(())=>{self.step_wait=None;Ok(true)},
            Err(crate::native_physics::Error::Support(tile))=>{if !self.step_required.contains(&Some(tile)){let slot=self.step_required.iter_mut().find(|t|t.is_none()).context("complete close support demand capacity")?;*slot=Some(tile);}self.add_demand(tile)?;self.step_wait=Some("physics_source_preparing");self.ready=false;Ok(false)},
            Err(crate::native_physics::Error::Pinned(_))=>{self.step_wait=Some("actual_actor_support_retains_sidecar");Ok(false)},
            Err(crate::native_physics::Error::Funding)=>{self.step_wait=Some("actual_scene_shape_credit");Ok(false)},
            Err(e)=>anyhow::bail!("complete Source doorway cluster refused: {e:?}"),
        }
    }
    pub fn can_retire_step(&self,epoch:u64,flight:&sop_world::building_close::Flight,walker:Option<[f64;2]>)->Result<bool>{
        if !self.requested{return Ok(true);}
        let Some(scene)=&self.scene else{return Ok(true);};
        scene.can_retire_step(epoch,flight,walker).map_err(|e|anyhow::anyhow!("actual doorway support lifetime: {e:?}"))
    }
    pub fn mark_landmark_support(&self, map: &Arc<MapIndex>, queries: &mut [([[f64; 3]; 2], bool)]) -> Result<()> {
        let Some(scene) = self.scene.as_deref().filter(|_| self.requested) else { return Ok(()) };
        scene.mark_landmark_support(self.epoch, map, queries)
            .map_err(|e| anyhow::anyhow!("actual landmark static-source support: {e:?}"))
    }
    pub fn plan_landmark_sources(&mut self,map:&Arc<MapIndex>,tiles:&[TileId])->Result<()> {
        ensure!(tiles.len()<=sop_world::landmarks::COUPLED_HOMES,"complete authored home source bank");
        if !self.requested||self.scene.is_none(){self.landmark_required.fill(None);return Ok(());}
        ensure!(self.map.as_ref().is_some_and(|own|Arc::ptr_eq(own,map)),"landmark Scene map owner");
        let mut wanted=[None;sop_world::landmarks::COUPLED_HOMES];
        for (i,&tile) in tiles.iter().enumerate() {
            ensure!(!tiles[..i].contains(&tile),"duplicate authored home source");
            let p=map.tile_interior(tile).context("invalid landmark home bounds")?;
            ensure!(self.coverage.as_ref().and_then(|c|c.at(p))==Some(tile),"landmark actual home Source tile");
            wanted[i]=Some(tile);
        }
        let added=tiles.iter().filter(|&&tile|!self.required.iter().any(|d|d.tile==tile)).count();
        ensure!(self.required.len()+added<=64,"complete authored support demand capacity");
        for &tile in tiles{self.add_demand(tile)?;}
        if added!=0{self.ready=false;}
        self.landmark_required=wanted;Ok(())
    }
    pub fn plan_board_sources(&mut self,epoch:u64,boards:&[Arc<sop_world::building_close::Board>])->Result<()>{
        if !self.requested||self.scene.is_none(){return Ok(());}
        ensure!(epoch==self.epoch&&boards.len()<=sop_world::building_close::MAX_FRONTAGE_BOARDS,"board Source plan epoch/capacity");
        let map=self.map.as_ref().context("board Source map absent")?;let mut wanted=self.step_required;
        for b in boards {ensure!(b.owns_map(map)&&b.key().ticket.generation>0,"board Source plan owner");if self.scene.as_deref().unwrap().retains_board(b){continue;}
            let c=b.centre();let radius=glam::DVec3::from_array(b.half()).length()+1.;
            self.coverage.as_ref().unwrap().around([c[0],-c[2]],radius,self.nearby.as_mut().unwrap())?;
            for &(_,tile)in self.nearby.as_ref().unwrap().entries(){if !wanted.contains(&Some(tile)){*wanted.iter_mut().find(|t|t.is_none()).context("complete close Source plan capacity")?=Some(tile);}}
        }
        self.step_required=wanted;for tile in wanted.into_iter().flatten(){self.add_demand(tile)?;}Ok(())
    }
    pub fn retain_boards(&mut self,epoch:u64,boards:&[Arc<sop_world::building_close::Board>],walker:Option<[f64;2]>)->Result<bool>{
        let Some(scene)=&mut self.scene else{return Ok(boards.is_empty());};
        if !scene.actor_bank_ready(){return Ok(false);}
        match scene.retain_boards(epoch,boards,walker){Ok(())=>Ok(true),Err(crate::native_physics::Error::Pinned(_))=>Ok(false),Err(e)=>anyhow::bail!("typed board retirement: {e:?}")}
    }
    pub fn bench_preparation_bytes(&self,epoch:u64,sources:&[sop_world::native_benches::LiveSource<'_>],wanted:&[Arc<sop_world::native_benches::Bench>],model:&sop_world::models::furniture_benches::PreparedBenches)->Result<usize>{self.scene.as_deref().context("bench actual Scene absent")?.bench_preparation_bytes(epoch,sources,wanted,model).map_err(|e|anyhow::anyhow!("bench current Source cold invoice: {e:?}"))}
    pub fn bench_transaction_needed(&self,sources:&[sop_world::native_benches::LiveSource<'_>],wanted:&[Arc<sop_world::native_benches::Bench>])->bool{self.scene.as_deref().is_some_and(|s|!s.bench_plan_current(sources,wanted))}
    /// A newly installed collision source still needs its bench transaction.
    /// A prior funding or renderer refusal waits for the normal final view.
    pub fn needs_bench_publication(&self) -> bool {
        self.r2_requested && self.benches_enabled && !self.benches_wait
            && self.ready && !self.support_unready && !self.pole_wait
            && !self.lamp_wait && !self.sign_wait
            && self.scene.as_deref().is_some_and(|s| !s.benches_current())
    }
    pub fn hold_benches(&mut self,wait:bool){self.benches_wait=wait;}
    pub fn enable_benches(&mut self,enabled:bool){self.benches_enabled=enabled;}
    pub fn bench_capacity(&self)->usize{self.scene.as_deref().map_or(0,Scene::bench_capacity)}
    pub fn bench_queries(&self)->impl Fn([f64;3])->bool + Copy + '_ {
        let q=self.scene.as_deref().map(Scene::bench_queries);
        move |point| q.as_ref().is_some_and(|query|query(point))
    }
    pub fn bench_source_current(&self,ticket:Ticket,tile:&PreparedTile)->bool{self.scene.as_deref().is_some_and(|s|tile.physics.as_ref().ok().and_then(Option::as_ref).is_some_and(|p|s.matches_source(ticket,p)))}
    pub fn bench_tickets(&self)->impl Iterator<Item=Ticket>+'_ {self.scene.as_deref().into_iter().flat_map(Scene::tickets)}
    pub fn bench_pose(&self,epoch:u64,b:&sop_world::native_benches::Bench)->Result<Option<([[f64;4];4],bool)>>{
        let Some(s)=&self.scene else{return Ok(None)};let Some(m)=s.bench_pose(epoch,b).map_err(|e|anyhow::anyhow!("bench current pose: {e:?}"))? else{return Ok(None)};Ok(Some((m,s.bench_detached(b).unwrap())))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn publish_benches(&mut self,epoch:u64,sources:&[sop_world::native_benches::LiveSource<'_>],wanted:&[Arc<sop_world::native_benches::Bench>],model:&sop_world::models::furniture_benches::PreparedBenches,cache:&Cache<PreparedTile>,scratch:Option<&TemporaryCpu>,publish:impl FnOnce())->Result<bool>{
        if !self.requested{publish();return Ok(true)}
        let(Some(s),Some(scope))=(&mut self.scene,&self._charge)else{return Ok(false)};
        if s.bench_plan_current(sources,wanted){publish();return Ok(true)}
        let scratch=scratch.context("bench actual cold construction credit absent")?;
        let work=crate::native_physics::benches::Work::prepare(cache,scope,scratch).map_err(|e|anyhow::anyhow!("bench same-cache work: {e:?}"))?;
        let p=match s.prepare_benches(epoch,sources,wanted,model,work){Ok(p)=>p,Err(crate::native_physics::Error::Funding)=>return Ok(false),Err(e)=>anyhow::bail!("complete bench transaction refused: {e:?}")};p.publish();publish();Ok(true)
    }
    pub fn board_capacity(&self)->usize {if !self.requested{0}else{self.scene.as_deref().map_or(0,|s|s.remaining_board_capacity()).min(sop_world::building_close::MAX_FRONTAGE_BOARDS)}}
    pub fn can_retire_board(&self,epoch:u64,board:&sop_world::building_close::Board,walker:Option<[f64;2]>)->Result<bool>{
        let Some(scene)=&self.scene else{return Ok(true);};scene.can_retire_board(epoch,board,walker).map_err(|e|anyhow::anyhow!("actual board support: {e:?}"))
    }
    pub fn board_pose(&self,epoch:u64,board:&sop_world::building_close::Board)->Result<Option<[[f64;4];4]>>{
        let Some(scene)=&self.scene else{return Ok(None);};scene.board_pose(epoch,board).map_err(|e|anyhow::anyhow!("actual board pose: {e:?}"))
    }
    pub fn bridge_landing(&mut self,actor:Option<sop_core::city_identity::CityActorId>,car:&mut Car,world:&mut impl sop_core::driving::bridge::World)->Result<f64>{
        self.scene.as_deref_mut().context("missing R2 bridge scene")?
            .r2_over_side(self.epoch,actor,car,world).map_err(|e|anyhow::anyhow!("occupied bridge readback: {e:?}"))
    }
    pub fn finish_splash(&mut self,actor:Option<sop_core::city_identity::CityActorId>,game:&mut sop_core::play::Game)->Result<bool>{
        self.scene.as_deref_mut().context("missing R2 bridge owner")?
            .finish_r2_splash(self.epoch,actor,&mut game.car,&mut game.car_support).map_err(|e|anyhow::anyhow!("R2 water recovery: {e:?}"))
    }
    pub fn take_loose_cues(&mut self,epoch:u64,rails_only:bool,emit:impl FnMut(crate::native_physics::loose_effects::Cue))->Result<()>{
        self.scene.as_deref_mut().context("missing R2 loose effects")?
            .take_loose_cues(epoch,rails_only,emit).map_err(|e|anyhow::anyhow!("R2 loose effects: {e:?}"))
    }
    pub fn take_foot_sweep(&mut self,epoch:u64,emit:impl FnMut(crate::native_physics::foot_bin::Strike))->Result<[f64;2]>{
        self.scene.as_deref_mut().context("missing R2 sweep owner")?
            .take_foot_sweep(epoch,emit).map_err(|e|anyhow::anyhow!("R2 foot sweep: {e:?}"))
    }
    pub fn kick_bins(&mut self,epoch:u64,walker:&sop_core::player::Walker,support:(Option<f64>,i32),
        emit:impl FnMut(crate::native_physics::foot_bin::Kick))->Result<()>{
        if let Some(scene)=&mut self.scene{
            scene.kick_bins_live(epoch,walker,support,emit).map_err(|e|anyhow::anyhow!("Source bin kick: {e:?}"))?;
        }
        Ok(())
    }
    pub fn kick_boards(&mut self,epoch:u64,walker:&sop_core::player::Walker,level:i32,active:bool)->Result<()>{
        if let Some(scene)=&mut self.scene{scene.kick_boards_live(epoch,walker,level,active).map_err(|e|anyhow::anyhow!("actual Source board foot contact: {e:?}"))?;}Ok(())
    }
    pub fn sample_tree_frame(&mut self, epoch: u64, seconds: f64) -> Result<()> {
        if let Some(scene) = &mut self.scene {
            scene.sample_tree_frame(epoch, seconds)
                .map_err(|e| anyhow::anyhow!("Source tree frame: {e:?}"))?;
        }
        Ok(())
    }
    pub fn with_tree_knocks(&mut self,epoch:u64,mut consume:impl FnMut(crate::native_physics::trunks::TreeKnock)->Result<()>)->Result<()> {
        if let Some(scene)=&mut self.scene{for hit in scene.take_tree_knocks(epoch).map_err(|e|anyhow::anyhow!("Source tree receipt: {e:?}"))?.into_iter().flatten(){consume(hit)?;}}Ok(())
    }
    pub fn with_shelter_shatters(&mut self,epoch:u64,mut consume:impl FnMut(u64,&crate::native_physics::shelters::Shatter)->Result<()>)->Result<()>{
        if let Some(scene)=&mut self.scene{let batch=scene.take_shelter_shatters(epoch).map_err(|e|anyhow::anyhow!("Source shelter receipt: {e:?}"))?;for hit in batch.records(){consume(batch.sequence().context("Source shelter sequence")?,hit)?;}}Ok(())
    }
    pub fn with_board_knocks(&mut self,epoch:u64,mut consume:impl FnMut(u64,&sop_world::building_close::Board,f64,f64,[f64;3],Option<sop_core::city_identity::CityActorId>)->Result<()>)->Result<()>{
        let Some(scene)=&mut self.scene else{return Ok(());};let batch=scene.take_board_knocks(epoch).map_err(|e|anyhow::anyhow!("Source board receipt: {e:?}"))?;
        let sequence=batch.sequence().context("Source board receipt sequence")?;
        for hit in batch.records(){let source=hit.source().context("Source board receipt lifetime")?;consume(sequence,&source,hit.speed,hit.mass,hit.point,hit.by)?;}Ok(())
    }
    pub fn step_keys(&self)->impl Iterator<Item=(Ticket,u32,u32,[u8;32])>+'_ {self.scene.as_deref().into_iter().flat_map(Scene::step_keys)}
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub(crate) fn scripted_sequence(&self)->Option<u64>{self.scene.as_deref().map(Scene::steps)}
    pub(crate) fn scripted_error(&self)->Option<&str>{self.error.as_deref()}
    pub(crate) fn scripted_resource_check(&self,original_present:bool)->std::result::Result<(),(&'static str,usize,usize)>{
        if !self.requested||!self.r2_requested{return Err(("physics.profile",0,1));}
        if self.r2_hold.is_some(){return Err(("physics.r2_unsupported_trunk",1,0));}
        let scene=self.scene.as_deref().ok_or(("physics.scene",0,1))?;
        let s=scene.status();if s.epoch!=self.epoch{return Err(("physics.scene_epoch",s.epoch as usize,self.epoch as usize));}
        let ready=self.ready()&&self.r2_consumer_wait.is_none();
        if scene.steps()==0&&!scene.r2_active(){scene.scripted_initial_foot_invariants()?;}
        else{scene.scripted_foot_invariants(original_present,ready)?;}
        let extra=scene.supplementary_shape_bytes();let expected=scene_reservation(true)+extra;
        let actual=self._charge.as_ref().map_or(0,|c|c.bytes())+extra;
        if actual!=expected{return Err(("physics.scene_reservation",actual,expected));}
        let map=self.map.as_ref().ok_or(("physics.map",0,1))?;
        let (_, aggregate) = record_invoice(map.cols as usize, map.rows as usize, true)
            .ok_or(("physics.aggregate_owner_records", usize::MAX, record_budget(true)))?;
        if aggregate>record_budget(true){return Err(("physics.aggregate_owner_records",aggregate,record_budget(true)));}
        Ok(())
    }
    pub fn expect_upgrade(&mut self, epoch: u64, ticket: Ticket) -> Result<()> {
        ensure!(
            epoch == self.epoch && self.before.is_none(),
            "R1 upgrade during foreign epoch/step"
        );
        self.scene
            .as_mut()
            .context("R1 upgrade Scene unavailable")?
            .expect(epoch, ticket)
            .map_err(|e| anyhow::anyhow!("R1 upgrade expectation: {e:?}"))?;
        self.ready = false;
        Ok(())
    }
    pub fn cancel_upgrade(&mut self, epoch: u64, ticket: Ticket) -> Result<()> {
        if epoch != self.epoch {
            return Ok(());
        }
        self.scene
            .as_mut()
            .context("R1 upgrade Scene unavailable")?
            .cancel_expected(epoch, ticket)
            .map_err(|e| anyhow::anyhow!("R1 upgrade cancellation: {e:?}"))
    }
    #[cfg(test)]
    pub fn check_upgrade_install(&self, epoch: u64, ticket: Ticket, cooked: &Cooked) -> Result<()> {
        ensure!(
            epoch == self.epoch && self.before.is_none(),
            "R1 foreign upgrade boundary"
        );
        self.scene
            .as_ref()
            .context("R1 upgrade Scene unavailable")?
            .can_install(epoch, ticket, cooked)
            .map_err(|e| {
                anyhow::anyhow!(
                    "R1 upgrade install {ticket:?}: {e:?}; live={:?}; candidate={:?}",
                    self.scene.as_deref().unwrap().status(),
                    cooked.stats()
                )
            })
    }
    fn check_staging_owner(
        &self,
        epoch: u64,
        backing: &sop_world::streaming::ReplacementBacking<'_, PreparedTile>,
        continuation:Option<(u64,u64)>,
    ) -> Result<()> {
        ensure!(epoch==self.epoch,"R1 foreign staged upgrade epoch");
        if let Some(scope)=continuation{
            ensure!(scope.0==epoch&&self.continuation_source_current(scope,backing.next().tile)?,"R1 continuation may only add a new current required Source");
        }else{ensure!(self.before.is_none(),"R1 foreign staged upgrade boundary");}
        ensure!(
            self._charge
                .as_ref()
                .is_some_and(|c| backing.same_cache_as(c)),
            "R1 foreign or released Scene staging credit"
        );
        Ok(())
    }
    pub(crate) fn continuation_source_current(&self,scope:(u64,u64),tile:TileId)->Result<bool>{
        ensure!(self.r2_requested&&scope.0==self.epoch,"R2 additive Source epoch");
        ensure!(self.required.iter().any(|d|d.tile==tile),"R2 additive Source is not current required demand");
        self.scene.as_deref().context("R2 additive Source Scene absent")?.r2_additive_source_current(scope,tile).map_err(|e|anyhow::anyhow!("R2 additive Source scope: {e:?}"))
    }
    pub(crate) fn staged_shape_supplement(&self,ticket:Ticket,cooked:&Cooked,
        backing:&sop_world::streaming::ReplacementBacking<'_,PreparedTile>,continuation:Option<(u64,u64)>)->Result<usize>{
        self.check_staging_owner(self.epoch,backing,continuation)?;
        ensure!(self.required.iter().any(|d|d.tile==ticket.tile),"supplementary shape credit requires actual Source demand");
        self.scene.as_deref().context("supplementary Scene absent")?.staged_shape_supplement(self.epoch,ticket,cooked,backing)
            .map_err(|e|anyhow::anyhow!("R1 exact supplementary shape preflight {ticket:?}: {e:?}"))
    }
    pub(crate) fn check_staged_upgrade(
        &self,
        epoch: u64,
        ticket: Ticket,
        cooked: &Cooked,
        backing: &sop_world::streaming::ReplacementBacking<'_, PreparedTile>,
        continuation:Option<(u64,u64)>,
        shape_credit:Option<&TemporaryCpu>,
    ) -> Result<()> {
        self.check_staging_owner(epoch, backing,continuation)?;
        ensure!(
            self.required.iter().any(|d| d.tile == ticket.tile),
            "R1 staged source is not current required demand"
        );
        self.scene
            .as_ref()
            .context("R1 staged Scene unavailable")?
            .can_install_staged_funded(epoch, ticket, cooked, backing,shape_credit)
            .map_err(|e| anyhow::anyhow!(
                "R1 staged upgrade install {ticket:?}: {e:?}; live={:?}; candidate={:?}; staging_remaining={}",
                self.scene.as_deref().unwrap().status(), cooked.stats(), backing.remaining_bytes()
            ))
    }
    pub(crate) fn prepare_staged_upgrade<'a>(
        &'a mut self,
        epoch: u64,
        ticket: Ticket,
        cooked: Cooked,
        backing: sop_world::streaming::ReplacementBacking<'a, PreparedTile>,
        continuation:Option<(u64,u64)>,
        shape_credit:Option<TemporaryCpu>,
    ) -> Result<crate::native_physics::PreparedInstall<'a>> {
        self.check_staged_upgrade(epoch, ticket, &cooked, &backing,continuation,shape_credit.as_ref())?;
        self.scene
            .as_mut()
            .unwrap()
            .prepare_install_staged_funded(epoch, ticket, cooked, backing,shape_credit)
            .map_err(|e| anyhow::anyhow!("R1 checked staged upgrade: {e:?}"))
    }
    #[allow(clippy::too_many_arguments,reason="Current Cache, staged backing, continuation and supplementary credit are independent authentic owners")]
    pub(crate) fn preparation_after_staged_upgrade(
        &self,
        cache: &Cache<PreparedTile>,
        ticket: Ticket,
        cooked: &Cooked,
        budget: sop_world::tile_job::physics_budget::WorkerBudget,
        backing: &sop_world::streaming::ReplacementBacking<'_, PreparedTile>,
        continuation:Option<(u64,u64)>,
        shape_credit:Option<&TemporaryCpu>,
    ) -> Result<usize> {
        self.check_staged_upgrade(self.epoch, ticket, cooked, backing,continuation,shape_credit)?;
        self.remaining_preparation(cache, ticket, budget)
    }
    /// Validate the candidate before excluding it from the CURRENT required
    /// work census. A completed final capture needs no hypothetical next full
    /// capture credit; sealed-but-uninstalled sources need their exact cook pin.
    /// Unknown/unsealed current demand still keeps the complete admitted recipe.
    #[cfg(test)]
    pub fn preparation_after_upgrade(
        &self,
        cache: &Cache<PreparedTile>,
        ticket: Ticket,
        cooked: &Cooked,
        budget: sop_world::tile_job::physics_budget::WorkerBudget,
    ) -> Result<usize> {
        self.check_upgrade_install(self.epoch, ticket, cooked)?;
        self.remaining_preparation(cache, ticket, budget)
    }
    fn remaining_preparation(
        &self,
        cache: &Cache<PreparedTile>,
        ticket: Ticket,
        budget: sop_world::tile_job::physics_budget::WorkerBudget,
    ) -> Result<usize> {
        let scene = self.scene.as_deref().context("R1 next phase Scene absent")?;
        let mut bytes = 0;
        for demand in &self.required {
            if demand.tile == ticket.tile {
                continue;
            }
            let Some(r) = cache.resident(demand.tile) else {
                bytes = bytes.max(budget.bytes());
                continue;
            };
            let Some(p) = &r.payload else {
                bytes = bytes.max(budget.bytes());
                continue;
            };
            let Some(source) = p
                .physics
                .as_ref()
                .map_err(|e| anyhow::anyhow!("R1 required tile {:?}: {e}", r.ticket.tile))?
                .as_ref()
            else {
                bytes = bytes.max(budget.bytes());
                continue;
            };
            source.check_world(&p.world.index, &p.world, r.ticket.tile, p.source_digest)?;
            if !scene.matches_source(r.ticket, source) {
                bytes = bytes.max(self.cook_worker_quote(p, source)?.bytes);
            }
        }
        Ok(bytes)
    }
    pub fn retire_unused(&mut self) -> Result<()> {
        if self.r2_requested {self.retire_unused_bounded::<{crate::native_physics::NATIVE_R2_SOURCE_CHUNKS}>()}else{self.retire_unused_bounded::<9>()}
    }
    fn retire_unused_bounded<const N:usize>(&mut self)->Result<()> {
        let Some(scene) = self.scene.as_deref_mut() else {
            return Ok(());
        };
        let mut stale = [None; N];
        let mut count = 0;
        for ticket in scene.tickets() {
            if !self.required.iter().any(|d| d.tile == ticket.tile) {
                ensure!(count < stale.len(), "R1 installed source count limit");
                stale[count] = Some(ticket);
                count += 1;
            }
        }
        for ticket in stale[..count].iter().flatten() {
            scene
                .retire(self.epoch, *ticket)
                .map_err(|e| anyhow::anyhow!("R1 unneeded collider retirement: {e:?}"))?;
        }
        Ok(())
    }
    pub fn capture_required(&self, tile: TileId) -> bool {
        self.requested && (Some(tile) == self.home || self.required.iter().any(|d| d.tile == tile))
    }
    pub fn awaiting_configuration(&self) -> bool {
        self.requested && self.scene.is_none()
    }
    /// CPU source/cook work only. Renderer/page holds and a not-yet-configured
    /// restore do not justify retaining the source worker's entire 384 MiB.
    pub fn needs_cpu_preparation(&self, cache: &Cache<PreparedTile>) -> bool {
        self.requested
            && self.scene.is_some()
            && self.error.is_none()
            && (self.pending.as_ref().is_some_and(|p| p.lookahead.is_none()) || !self.sources_ready(cache))
    }
    pub fn reset(&mut self) {
        self.reset_for_session(false);
    }
    pub fn reset_for_session(&mut self, startup: bool) {
        // A cancelled worker still occupies a real shared job slot until its
        // completion is acknowledged, even across a logical scene reset.
        let mut pending = self.pending.take();
        if let Some(p) = &pending {
            p.cancel.store(true, Ordering::Release);
        }
        if pending.as_ref().is_some_and(|p|p.finished.is_some()){pending=None;}
        let mut next = Self::new(self.requested);
        next.r2_requested=self.r2_requested;
        next.pending = pending;
        // The initial save is installed after graphics setup. At that
        // point only immutable collision geometry can exist, with no
        // bodies, contacts or old Scene. configure_at still checks the
        // exact map owner, and each use rechecks the ticket and Source.
        if startup && self.epoch == 0 && self.scene.is_none() && self.map_scope.is_some() {
            next.map_scope = self.map_scope.take();
            std::mem::swap(&mut next.reusable, &mut self.reusable);
            next.recipe_target = self.recipe_target;
            next.warmed = self.warmed;
        }
        *self = next;
    }
    pub fn configure(
        &mut self,
        epoch: u64,
        scope: Arc<MapScope>,
        model: Arc<PreparedBins>,
        car: &Car,
        role: LegacyHatchRole,
        cache: &Cache<PreparedTile>,
    ) -> Result<()> {
        self.configure_at(epoch,scope,model,[car.x,car.y],Some((car,role)),cache)
    }
    pub fn configure_without_original(&mut self,epoch:u64,scope:Arc<MapScope>,model:Arc<PreparedBins>,point:[f64;2],cache:&Cache<PreparedTile>)->Result<()>{
        ensure!(self.r2_requested,"no-car physics requires the actual R2 world");
        self.configure_at(epoch,scope,model,point,None,cache)
    }
    fn configure_at(&mut self,epoch:u64,scope:Arc<MapScope>,model:Arc<PreparedBins>,point:[f64;2],legacy:Option<(&Car,LegacyHatchRole)>,cache:&Cache<PreparedTile>)->Result<()>{
        if !self.requested {
            return Ok(());
        }
        ensure!(epoch > 0, "R1 invalid scene epoch");
        ensure!(
            scope.uses_cache(cache),
            "R1 shared map belongs to foreign cache"
        );
        let index = scope.index().clone();
        if self.epoch == epoch && self.scene.is_some() {
            ensure!(
                self.map.as_ref().is_some_and(|m| Arc::ptr_eq(m, &index))
                    && self
                        .map_scope
                        .as_ref()
                        .is_some_and(|m| Arc::ptr_eq(m, &scope))
                    && self.assets.as_ref().is_some_and(|a| a.owns(&model)),
                "R1 changed scene/source owner"
            );
            return Ok(());
        }
        let home = scope
            .coverage()
            .at(point)
            .context("actual physics support anchor outside map")?;
        let resident = cache
            .resident(home)
            .context("R1 actual Home is not resident")?;
        let tile = resident
            .payload
            .as_ref()
            .context("R1 actual Home World unavailable")?;
        // A genuine coarse Home can arrive before its Source capture. Create
        // only the prepaid, unsolved Scene now so its required Home demand can
        // select that capture. sources_ready stays false until the exact IR is
        // installed; an actual failed/foreign capture remains an error.
        if let Some(source) = tile.physics.as_ref()
            .map_err(|e| anyhow::anyhow!("R1 actual Home source: {e}"))?.as_ref() {
            source.check_world(&index, &tile.world, home, tile.source_digest)?;
        }
        let receipt = tile
            .bins
            .as_ref()
            .map_err(|e| anyhow::anyhow!("R1 actual Home bins: {e}"))?
            .as_ref()
            .context("R1 actual Home mapped bins absent")?;
        ensure!(
            receipt.owns(&tile.world, &scope._catalogue),
            "R1 actual Home catalogue owner differs"
        );
        ensure!(
            self.r2_requested || receipt.instances().len() <= crate::native_physics::BASE_PROP_CAPACITY,
            "R1 actual Home eligible bin count exceeds32"
        );
        // R1 owns its original full set. R2 can also start on a tile with
        // more catalogue entries than physical slots. Its first pre-solve
        // pass admits the complete reachable subset before time advances.
        let oversized_home = receipt.instances().len() > crate::native_physics::BASE_PROP_CAPACITY;
        let mut home_rows = Vec::new();
        if !oversized_home {
            home_rows.try_reserve_exact(receipt.instances().len())?;
            home_rows.extend(receipt.instances().iter().map(|r| r.row));
        }
        // All actual consumers preflight before replacing the old CPU owner.
        // The global map/Coverage are shared and separately charged. The actual
        // Scene pin grid and body/chunk/host records fit the declared mode reservation.
        let (records, total) = record_invoice(index.cols as usize, index.rows as usize, self.r2_requested)
            .context("R1 owner-record bound overflow")?;
        ensure!(records <= crate::native_physics::OWNER_RECORD_BYTES, "R1 owner-record reservation limit");
        let budget = record_budget(self.r2_requested);
        ensure!(total <= budget, "full local Scene/host/doorstep record reservation limit ({total} > {budget} bytes)");
        ensure!(scope.scene_reservation_bytes()==scene_reservation(self.r2_requested),"Scene mode requires its actual prepaid cache reservation before allocation");
        let Some(charge)=scope.scene_credit(cache)? else{self.ready=false;return Ok(());};
        let assets = Arc::new(bins::Assets::prepare(model)?);
        for item in receipt.instances() {
            bins::Seed::from_receipt(receipt.clone(), item.row, &assets)?;
        }
        let mut scene = cold_scene(
            epoch,
            index.clone(),
            assets.clone(),
            scene_limits(self.r2_requested),
            if self.r2_requested{crate::native_physics::SceneMemoryProfile::NativeFullCityCache49}else{crate::native_physics::SceneMemoryProfile::Shared},
        )
        .map_err(|e| anyhow::anyhow!("R1 scene: {e:?}"))?;
        scene.set_solve_timing(self.solve_timing);
        if self.r2_requested{scene.configure_r2_budget().map_err(|e|anyhow::anyhow!("R2 budget before owner allocation: {e:?}"))?;}
        if !self.r2_requested {let (car,role)=legacy.context("R1 requires its actual original body")?; scene
            .prepare_legacy_hatch(epoch, car, role)
            .map_err(|e| anyhow::anyhow!("R1 original Hatch: {e:?}"))?; }
        let nearby = NearbyTiles::new(64)?;
        let mut required = Vec::new();
        required.try_reserve_exact(64)?;
        let mut failed = Vec::new();
        failed.try_reserve_exact(64)?;
        let mut last_knocks = Vec::new();
        last_knocks.try_reserve_exact(32)?;
        // State owns one boxed Scene. Its payload is counted once by status;
        // the surrounding host/Box bookkeeping and retained heaps are separate.
        let actual_records = std::mem::size_of::<Self>()+SCENE_BOX_BYTES
            + scene.status().owned_bytes
            + assets.owned_bytes()
            + nearby.retained_bytes()
            + required.capacity() * std::mem::size_of::<Demand>()
            + failed.capacity() * std::mem::size_of::<Ticket>()
            + home_rows.capacity() * std::mem::size_of::<u32>()
            + last_knocks.capacity() * std::mem::size_of::<crate::native_physics::Knock>();
        ensure!(
            actual_records <= records,
            "R1 actual owner records exceed reserved category"
        );
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
        if self.pending.as_ref().is_some_and(|p|p.finished.is_some()){self.pending=None;}
        // Only the very first Scene on this exact pre-paid map can
        // inherit pre-cooked geometry. Each hit still checks the current
        // resident generation, the immutable Source and its cache loan.
        let first = self.scene.is_none() && self.map_scope.as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, &scope));
        if !first {
            self.reusable.fill_with(|| None);
            self.warmed = 0;
        }
        self.warm_attempts.fill(0);
        self.warm_near = 0;
        self.coverage = Some(scope.coverage().clone());
        self.map_scope = Some(scope);
        self.home = Some(home);
        self.home_rows = home_rows;
        self.streamed_bins = oversized_home;
        self.bin_support = None;
        self.landmark_required.fill(None);
        self.air_required.fill(None);
        self.lamp_required.fill(None); // Preserve requested post barriers until their new-Scene publication.
        self.scene = Some(scene);
        self.assets = Some(assets);
        self.map = Some(index);
        self._charge = Some(charge);
        self.nearby = Some(nearby);
        self.required = required;
        self.failed = failed;
        self.epoch = epoch;
        self.error = None;
        self.before = None;
        self.ready = false;
        self.knocks = 0;
        self.support_unready = false;
        self.last_knocks = last_knocks;
        self.clock = Default::default();
        self.add_demand(home)?;
        Ok(())
    }
    fn add_demand(&mut self, tile: TileId) -> Result<()> {
        if self.required.iter().any(|d| d.tile == tile) {
            return Ok(());
        }
        ensure!(self.required.len() < 64, "R1 support demand cap");
        self.required.push(Demand { cpu_required: false, gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        });
        Ok(())
    }
    pub fn refresh_demands(&mut self, hatch: [[f64; 4]; 4]) -> Result<()> {
        if !self.requested || self.scene.is_none() {
            return Ok(());
        }
        let p = [hatch[3][0], -hatch[3][2]];
        ensure!(
            p.iter().all(|v| v.is_finite()),
            "R1 Hatch support point invalid"
        );
        // A fresh actual host pose releases the page/support hold. An unrelated
        // CPU cook completion/synchronize must not release it during recovery.
        self.support_unready = false;
        self.required.clear();
        self.add_demand(self.home.context("R1 Home owner absent")?)?;
        let scene = self.scene.as_deref().unwrap();
        for d in scene.support_demands() {
            if !self.required.iter().any(|old| old.tile == d.tile) {
                ensure!(self.required.len() < 64, "R1 support demand cap");
                self.required.push(d);
            }
        }
        for tile in self.lamp_required.into_iter().flatten(){self.add_demand(tile)?;}
        let steps=self.step_required;
        for tile in steps.into_iter().flatten(){self.add_demand(tile)?;}
        for tile in self.landmark_required.into_iter().flatten(){self.add_demand(tile)?;}
        for tile in self.air_required.into_iter().flatten(){self.add_demand(tile)?;}
        for tile in self.police_required.into_iter().flatten(){self.add_police_demand(tile)?;}
        if let Some(tile)=self.bin_support {self.add_demand(tile)?;}
        self.coverage
            .as_ref()
            .unwrap()
            .around(p, 8., self.nearby.as_mut().unwrap())?;
        for &(_, tile) in self.nearby.as_ref().unwrap().entries() {
            if !self.required.iter().any(|d| d.tile == tile) {
                ensure!(self.required.len() < 64, "R1 support demand cap");
                self.required.push(Demand { cpu_required: false, gpu_requested: true,
                    tile,
                    priority: 0,
                    required: true,
                });
            }
        }
        Ok(())
    }
    pub fn demands(&self) -> &[Demand] {
        &self.required
    }
    // The worker has joined. No new dispatch or unrelated request may
    // reclaim this credit while publication waits for the same bytes.
    pub(crate) fn deferred_worker(&self) -> Option<&Arc<TemporaryCpu>> {
        let done = self.pending.as_ref()?.finished.as_ref()?;
        match &done._pin {
            CookPin::SharedWorker { _permit } => Some(_permit),
            _ => None,
        }
    }
    pub fn cooking_ahead(&self) -> bool {
        self.pending.as_ref().is_some_and(|p| p.lookahead.is_some())
    }
    pub fn pending_jobs(&self) -> usize {
        usize::from(self.pending.is_some())
    }
    /// Only a still-installed source may share the worker pair with an
    /// unmet vehicle support request. The direct planner skips that exact
    /// ticket, so the two cooks can never target the same resident.
    pub(crate) fn independent_support_cook(&self, cache: &Cache<PreparedTile>, old: Ticket) -> bool {
        // Refreshing the live anchor clears support_unready before worker
        // admission. The current unmet demand survives that pose refresh.
        if !self.r2_requested || self.pending.is_some() || self.error.is_some() || self.sources_ready(cache) {
            return false;
        }
        let Some(scene) = self.scene.as_deref() else { return false };
        cache.resident(old.tile)
            .filter(|r| r.ticket == old)
            .and_then(|r| r.payload.as_ref()?.physics.as_ref().ok()?.as_ref())
            .is_some_and(|source| scene.matches_source(old, source))
    }

    // Only a live, unmet collision demand should hold back installed scenery.
    pub(crate) fn missing_required_source(&self, cache: &Cache<PreparedTile>) -> bool {
        self.r2_requested && self.scene.as_deref().is_some_and(|s| s.steps() > 0)
            && self.error.is_none() && !self.sources_ready(cache)
    }
    fn sources_ready(&self, cache: &Cache<PreparedTile>) -> bool {
        let Some(scene) = &self.scene else {
            return false;
        };
        self.required.iter().all(|d| {
            cache
                .resident(d.tile)
                .and_then(|r| r.payload.as_ref().map(|p| (r.ticket, p)))
                .and_then(|(t, p)| {
                    p.physics
                        .as_ref()
                        .ok()
                        .and_then(Option::as_ref)
                        .map(|p| (t, p))
                })
                .is_some_and(|(t, p)| scene.matches_source(t, p))
        })
    }
    pub fn synchronize_anchor(&mut self, anchor: [[f64;4];4], cache: &Cache<PreparedTile>) -> Result<()> {
        self.refresh_demands(anchor)?;
        // Synchronization can install a deferred cook or add bins with new
        // pins. Only these transitions require a second pass over support.
        let deferred = self.pending.as_ref().is_some_and(|p| p.finished.is_some());
        let bins = self.scene.as_deref().map(|s| s.poses().len());
        let previous_support = self.bin_support;
        self.synchronize(cache)?;
        if self.r2_requested && self.ready() && (deferred || previous_support != self.bin_support
            || bins != self.scene.as_deref().map(|s| s.poses().len())) {
            self.refresh_demands(anchor)?;
            self.synchronize(cache)?;
        }
        Ok(())
    }
    pub fn synchronize(&mut self, cache: &Cache<PreparedTile>) -> Result<()> {
        if !self.requested || self.scene.is_none() {
            return Ok(());
        }
        self.reclaim_scene_credit()?;
        if let Some(done)=self.pending.as_mut().and_then(|p|p.finished.take()){self.finish_cook(cache,done)?;}
        if let Some(e) = &self.error {
            self.ready = false;
            anyhow::bail!("{e}");
        }
        if !self.streamed_bins && let Some(tile) = cache
            .resident(self.home.context("R1 Home owner absent")?)
            .and_then(|r| r.payload.as_ref().map(|p| (r.ticket, p)))
        {
            let (ticket, tile) = tile;
            if tile
                .physics
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .is_some_and(|p| self.scene.as_deref().unwrap().matches_source(ticket, p))
            {
                let receipt = tile
                    .bins
                    .as_ref()
                    .map_err(|e| anyhow::anyhow!("R1 bin receipt: {e}"))?
                    .as_ref()
                    .context("R1 mapped-bin catalogue unrequested")?;
                let assets = self.assets.as_ref().unwrap();
                for &row in &self.home_rows {
                    if !self
                        .scene
                        .as_ref()
                        .unwrap()
                        .poses()
                        .iter()
                        .any(|p| p.row == row)
                    {
                        let seed = bins::Seed::from_receipt(receipt.clone(), row, assets)?;
                        match self.scene
                            .as_mut()
                            .unwrap()
                            .add_bin(self.epoch, seed)
                        {
                            Ok(())=>{},
                            Err(crate::native_physics::Error::Support(tile))=>{
                                // The cooked Home is already installed. No bin
                                // body was inserted by the failed support check;
                                // retain that Source and request its real neighbor.
                                self.bin_support=Some(tile);
                                self.add_demand(tile)?;
                                self.ready=false;
                                return Ok(());
                            },
                            Err(e)=>anyhow::bail!("R1 bin admission: {e:?}"),
                        }
                    }
                }
            }
        }
        let poses = self.scene.as_deref().unwrap().poses();
        let complete = self.streamed_bins || self.home_rows.iter().all(|row| poses.iter().any(|p| p.row == *row));
        if complete { self.bin_support = None; }
        self.ready = complete && self.sources_ready(cache);
        Ok(())
    }
    /// One actual cook at a time; caller shares its pending count with existing
    /// coarse/wire jobs. The source pin remains charged through stale completion.
    #[cfg(test)]
    pub fn plan(&mut self, cache: &Cache<PreparedTile>, other_jobs: usize) -> Result<Option<Work>> {
        self.plan_with_worker_credit(cache,other_jobs,None)
    }
    #[cfg(test)]
    pub fn plan_with_worker_credit(&mut self,cache:&Cache<PreparedTile>,other_jobs:usize,credit:Option<&Arc<TemporaryCpu>>)->Result<Option<Work>> {
        self.plan_stream_cook(cache,other_jobs < 2,credit)
    }
    pub fn plan_stream_cook(&mut self,cache:&Cache<PreparedTile>,worker_available:bool,credit:Option<&Arc<TemporaryCpu>>)->Result<Option<Work>> {
        let cap = if worker_available { sop_world::tile_job::physics_budget::WORKER_BYTES } else { 0 };
        self.plan_cook_with_cap(cache, cap, credit, None)
    }

    pub fn plan_cook_with_cap(&mut self, cache: &Cache<PreparedTile>, mut cap: usize,
        credit: Option<&Arc<TemporaryCpu>>, companion: Option<([f64; 2], &dyn Fn() -> usize)>,
    ) -> Result<Option<Work>> {
        let can_dispatch = cap != 0 && self.pending.is_none()
            && !credit.is_some_and(|c|cache.owns_temporary_cpu(c)&&Arc::strong_count(c)>1);
        if !self.requested
            || self.scene.is_none()
            || self.pending.as_ref().is_some_and(|p| p.lookahead.is_none())
            || self.error.is_some()
            || (!can_dispatch && self.reusable.iter().all(Option::is_none))
        {
            return Ok(None);
        }
        for i in 0..self.required.len() {
            let Some(r) = cache.resident(self.required[i].tile) else {
                continue;
            };
            let Some(p) = &r.payload else {
                continue;
            };
            if self.failed.contains(&r.ticket) {
                continue;
            }
            let source = p
                .physics
                .as_ref()
                .map_err(|e| anyhow::anyhow!("R1 required tile {:?}: {e}", r.ticket.tile))?
                .as_ref();
            // The retained upgrade owner prepares this real resident without
            // deleting its usable old render/restore World. Step remains held.
            let Some(source) = source else {
                continue;
            };
            if self
                .scene
                .as_ref()
                .unwrap()
                .matches_source(r.ticket, source)
            {
                continue;
            }
            // A recipe owns only immutable shapes. Authenticate the exact
            // resident source and borrow it through synchronous publication.
            let retained = self.reusable.iter().position(|row| row.as_ref().is_some_and(|c|
                c.ticket == r.ticket && c.cooked.matches(source) && cache.owns_temporary_cpu(&c.loan)));
            if retained.is_none() && !can_dispatch {
                return Ok(None);
            }
            let (source_bytes, conversion_bytes, pin_bytes, limits) = if let Some(i) = retained {
                (0, 0, self.reusable[i].as_ref().unwrap().loan.bytes(), CookLimits::default())
            } else {
                let quote = self.cook_worker_quote(p, source)?;
                if quote.bytes > cap && let Some((point, refresh)) = companion
                    && self.release_optional_recipes(cache, point, quote.bytes - cap)
                {
                    cap = refresh();
                }
                if quote.bytes > cap {
                    tracing::debug!(target:"sop_native::residency", ticket=?r.ticket, cap, bytes=quote.bytes, headroom=cache.cpu_headroom(), "collision quote blocked");
                    return Ok(None);
                }
                (quote.source_bytes, quote.conversion_bytes, quote.bytes, quote.limits)
            };
            tracing::debug!(target:"sop_native::residency", ticket=?r.ticket, hit=retained.is_some(),
                pin_bytes, source_bytes, conversion_bytes, tile_bytes=p.cpu_budget_bytes,
                recipes=self.reusable.iter().flatten().count(), attempts=self.warm_attempts.iter().filter(|g| **g!=0).count(),
                requested=r.gpu_requested(), target_bytes=self.recipe_target,
                home=self.home==Some(r.ticket.tile), lamp=self.lamp_required.contains(&Some(r.ticket.tile)),
                step=self.step_required.contains(&Some(r.ticket.tile)), bin=self.bin_support==Some(r.ticket.tile),
                landmark=self.landmark_required.contains(&Some(r.ticket.tile)), police=self.police_required.contains(&Some(r.ticket.tile)),
                air=self.air_required.contains(&Some(r.ticket.tile)),
                actor=?self.scene.as_ref().and_then(|scene|scene.support_vehicles(r.ticket.tile).next()),
                scene=self.scene.as_ref().is_some_and(|scene|scene.support_demands().any(|d|d.tile==r.ticket.tile)),
                hatch=self.nearby.as_ref().is_some_and(|n|n.entries().iter().any(|(_,t)|*t==r.ticket.tile)),
                city_jobs=cache.counts().pending_jobs, headroom=cache.cpu_headroom(), "collision required");
            let pin=if retained.is_some() {
                None
            } else if let Some(credit)=credit.filter(|c|cache.owns_temporary_cpu(c)&&c.bytes()>=pin_bytes){
                // Reuse the already charged cook lane, including an escaping
                // Source/converted-input pin. Arc keeps it charged through
                // cancellation, stale completion and event destruction.
                Some(CookPin::SharedWorker{_permit:Arc::clone(credit)})
            }else if let Some(permit)=cache.reserve_temporary_cpu(pin_bytes){
                Some(CookPin::Fresh{_permit:permit})
            }else{return Ok(None);};
            self.sequence = self
                .sequence
                .checked_add(1)
                .context("R1 worker sequence exhausted")?;
            let key = Key {
                epoch: self.epoch,
                sequence: self.sequence,
                ticket: r.ticket,
            };
            self.scene
                .as_mut()
                .unwrap()
                .expect(self.epoch, r.ticket)
                .map_err(|e| anyhow::anyhow!("R1 ticket: {e:?}"))?;
            if let Some(i) = retained {
                let ready = *self.reusable[i].take().unwrap();
                let pin = CookPin::Retained { _permit: ready.loan };
                let done = Finished {
                    key, source: source.clone(),
                    result: Ok(ready.cooked.restore(source).context("R1 resident recipe source changed")?),
                    _pin: pin,
                    _scene_charge: Some(self._charge.as_ref().unwrap().clone()),
                    _map_scope: self.map_scope.as_ref().unwrap().clone(),
                };
                // The exact resident and source were checked above. A hit
                // needs no job or cancellation flag. Leave any unrelated
                // speculative cook in its own slot until its completion.
                if self.install_checked_cook(cache, done, None, credit.map(Arc::as_ref))? {
                    self.synchronize(cache)?;
                }
                return Ok(None);
            }
            let cancel = Arc::new(AtomicBool::new(false));
            // Cold construction is backed by the worker pin above. Actual
            // immutable retained capacities are checked at atomic Scene install;
            // remaining retained room is not a construction-scratch limit.
            self.pending = Some(Pending {
                lookahead: None,
                construction_bytes: pin_bytes - source_bytes - conversion_bytes,
                finished:None,
                key,
                cancel: cancel.clone(),
                source_bytes,
                conversion_bytes,
                scene_reservation_bytes:self._charge.as_ref().unwrap().bytes(),
            });
            return Ok(Some(Work {
                key,
                source: source.clone(),
                limits,
                conversion_bytes,
                cancel,
                _pin: pin.expect("cold dispatch holds a worker pin"),
                _scene_charge: Some(self._charge.as_ref().unwrap().clone()),
                _map_scope: self.map_scope.as_ref().unwrap().clone(),
            }));
        }
        Ok(None)
    }
    pub fn complete(&mut self, cache: &Cache<PreparedTile>, done: Finished) -> Result<bool> {
        let accepted=self.finish_cook(cache,done)?;
        if accepted{self.synchronize(cache)?;}Ok(accepted)
    }
    fn finish_cook(&mut self,cache:&Cache<PreparedTile>,done:Finished)->Result<bool>{
        if self.pending.as_ref().is_none_or(|p|p.key!=done.key){drop(done);self.reclaim_scene_credit()?;return Ok(false);}
        if let Some(player) = self.pending.as_ref().unwrap().lookahead {
            let pending = self.pending.take().unwrap();
            if done.key.epoch == self.epoch && !pending.cancel.load(Ordering::Acquire) {
                self.finish_lookahead(cache, done, player);
            } else {
                drop(done);
            }
            self.reclaim_scene_credit()?;
            return Ok(false);
        }
        let current=done.key.epoch==self.epoch&&!self.pending.as_ref().unwrap().cancel.load(Ordering::Acquire)
            &&self.required.iter().any(|d|d.tile==done.key.ticket.tile)
            &&cache.resident(done.key.ticket.tile).filter(|r|r.ticket==done.key.ticket).and_then(|r|r.payload.as_ref())
                .and_then(|p|p.physics.as_ref().ok()).and_then(Option::as_ref).is_some_and(|p|Arc::ptr_eq(p,&done.source));
        if !current{
            self.pending=None;
            if done.key.epoch==self.epoch&&self.scene.as_deref().is_some_and(|s|!s.tickets().any(|t|t==done.key.ticket)){
                self.scene.as_deref_mut().unwrap().cancel_expected(self.epoch,done.key.ticket).map_err(|e|anyhow::anyhow!("R1 discarded resident cook {:?}: {e:?}",done.key.ticket))?;
            }
            drop(done);self.reclaim_scene_credit()?;return Ok(false);
        }
        let worker = self.pending.take();
        self.install_checked_cook(cache, done, worker, None)
    }

    fn install_checked_cook(
        &mut self,
        cache: &Cache<PreparedTile>,
        mut done: Finished,
        worker: Option<Pending>,
        idle: Option<&TemporaryCpu>,
    ) -> Result<bool> {
        let result=done.result.as_ref().map_err(|e|anyhow::anyhow!("{e}"))
            .and_then(|c|self.scene.as_deref().unwrap().resident_shape_supplement(self.epoch,done.key.ticket,c,cache,self._charge.as_deref().unwrap())
                .map_err(|e|anyhow::anyhow!("R1 resident install {:?}: {e:?}; live={:?}; candidate={:?}",done.key.ticket,self.scene.as_deref().unwrap().status(),c.stats())));
        let credit=match result{
            Ok(0)=>None,
            Ok(bytes) => {
                if let Some(credit) = done._pin.shape_credit(cache, bytes)? {
                    Some(credit)
                } else {
                    tracing::debug!(target:"sop_native::residency", ticket=?done.key.ticket,
                        bytes, headroom=cache.cpu_headroom(), "collision shape credit");
                    // Only a shared worker pin can require asynchronous
                    // handoff. A retained hit owns its permit exclusively.
                    let mut worker = worker.context("R1 shared shape handoff without a worker")?;
                    worker.finished = Some(done);
                    self.pending = Some(worker);
                    self.ready = false;
                    return Ok(false);
                }
            }
            Err(e)=>{ensure!(self.failed.len()<64,"R1 failed receipt cap");self.failed.push(done.key.ticket);self.error=Some(format!("{e:#}"));self.ready=false;return Err(e);}
        };
        self.keep_recipe(cache, &done, idle);
        self.scene.as_deref_mut().unwrap().prepare_install_resident_funded(self.epoch,done.key.ticket,done.result.unwrap(),cache,self._charge.as_deref().unwrap(),credit)
            .map_err(|e|anyhow::anyhow!("R1 paid resident install {:?}: {e:?}",done.key.ticket))?.publish();
        if matches!(done._pin, CookPin::Retained { .. }) {
            self.reused = self.reused.saturating_add(1);
        }
        Ok(true)
    }
    pub fn worker_failed(&mut self, key: Key, message: String) {
        if self.pending.as_ref().is_some_and(|p| p.key == key) {
            self.pending = None;
            if key.epoch != self.epoch {
                return;
            }
            self.error = Some(message.chars().take(1024).collect());
            self.ready = false;
            self.clock.discard();
        }
    }
    fn clear_approach(&mut self, ticket: Ticket) {
        if let Some(i) = self.warm_attempts.iter().position(|g| *g == ticket.generation) {
            self.warm_attempts[i] = 0;
            self.warm_near &= !(1 << i);
        }
    }
    /// Move the existing box, including its loan, to the world disposal
    /// task. No live Scene object or handle crosses the thread boundary.
    pub(crate) fn detach_recipe(&mut self, ticket: Ticket) -> Option<Box<dyn Send>> {
        let slot = self.reusable.iter_mut()
            .find(|entry| entry.as_ref().is_some_and(|r| r.ticket == ticket))?;
        Some(slot.take()?)
    }
    pub fn retire(&mut self, ticket: Ticket) -> Result<()> {
        self.clear_approach(ticket);
        for entry in &mut self.reusable {
            if entry.as_ref().is_some_and(|c| c.ticket == ticket) {
                *entry = None;
            }
        }
        if let Some(p) = &self.pending
            && p.key.ticket == ticket
        {
            p.cancel.store(true, Ordering::Release);
        }
        if let Some(scene) = &mut self.scene {
            scene
                .retire(self.epoch, ticket)
                .map_err(|e| anyhow::anyhow!("R1 pinned-source retirement refused: {e:?}"))?;
        }
        self.failed.retain(|t| *t != ticket);
        // Streaming runs between synchronization and clock admission. Removing
        // an unrelated page cannot invalidate the checked R2 support set.
        // Scene::retire still refuses pins and the step checks fresh demands.
        if !self.r2_requested || self.required.iter().any(|d| d.tile == ticket.tile) {
            self.ready = false;
        }
        Ok(())
    }
    pub fn begin_fixed(
        &mut self,
        epoch: u64,
        dt: f64,
        car: &Car,
        role: LegacyHatchRole,
        hatch: [[f64; 4]; 4],
        cache: &Cache<PreparedTile>,
    ) -> Result<bool> {
        if !self.requested {
            return Ok(true);
        }
        if self.r2_requested{return self.begin_r2_anchor(epoch,dt,hatch,cache);}
        FixedClock::scripted(dt)?;
        ensure!(epoch == self.epoch, "R1 stale step epoch");
        self.before = None;
        self.refresh_demands(hatch)?;
        self.synchronize(cache)?;
        if !self.ready() {
            self.clock.discard();
            return Ok(false);
        }
        let proxy = HatchProxy::from_legacy_car(epoch, car, role, hatch, hatch)
            .map_err(|e| anyhow::anyhow!("R1 actual Hatch: {e:?}"))?;
        self.scene
            .as_mut()
            .unwrap()
            .prepare_step(epoch, Some(proxy))
            .map_err(|e| anyhow::anyhow!("R1 step support: {e:?}"))?;
        self.before = Some(hatch);
        Ok(true)
    }
    pub fn begin_r2_anchor(&mut self,epoch:u64,dt:f64,anchor:[[f64;4];4],cache:&Cache<PreparedTile>)->Result<bool>{
        FixedClock::scripted(dt)?;ensure!(self.r2_requested&&epoch==self.epoch,"R2 support-anchor epoch");
        self.before=None;
        self.synchronize_anchor(anchor, cache)?;
        self.begin_synchronized_r2(epoch, dt, anchor)
    }
    pub fn begin_synchronized_r2(&mut self,epoch:u64,dt:f64,anchor:[[f64;4];4])->Result<bool>{
        FixedClock::scripted(dt)?;
        ensure!(self.r2_requested&&epoch==self.epoch,"R2 support-anchor epoch");
        self.before=None;
        if !self.ready(){self.clock.discard();return Ok(false);}
        self.before=Some(anchor);Ok(true)
    }
    pub fn finish_fixed(
        &mut self,
        epoch: u64,
        dt: f64,
        car: &Car,
        role: LegacyHatchRole,
        hatch: [[f64; 4]; 4],
    ) -> Result<bool> {
        if !self.requested {
            return Ok(false);
        }
        if self.r2_requested{return self.finish_r2_anchor(epoch,dt,hatch);}
        FixedClock::scripted(dt)?;
        ensure!(epoch == self.epoch, "R1 stale contact epoch");
        let Some(before) = self.before.take() else {
            return Ok(false);
        };
        let proxy = HatchProxy::from_legacy_car(epoch, car, role, before, hatch)
            .map_err(|e| anyhow::anyhow!("R1 actual contact snapshot: {e:?}"))?;
        let scene = self.scene.as_deref_mut().context("R1 CPU owner absent")?;
        scene
            .prepare_step(epoch, Some(proxy))
            .map_err(|e| anyhow::anyhow!("R1 post-contact support: {e:?}"))?
            .run()
            .map_err(|e| anyhow::anyhow!("R1 fixed step: {e:?}"))?;
        self.knocks = self
            .knocks
            .checked_add(scene.knocks().len() as u64)
            .context("R1 knock sequence exhausted")?;
        if !scene.knocks().is_empty() {
            self.last_knocks.clear();
            self.last_knocks.extend_from_slice(scene.knocks());
        }
        self.refresh_demands(hatch)?;
        Ok(true)
    }
    pub fn finish_r2_anchor(&mut self,epoch:u64,dt:f64,anchor:[[f64;4];4])->Result<bool>{
        FixedClock::scripted(dt)?;ensure!(self.r2_requested&&epoch==self.epoch,"R2 contact-anchor epoch");
        let scene=self.scene.as_deref_mut().context("R2 CPU owner absent")?;
        // The Scene owns the solved receipt. A streamed Source consumer can
        // discard the pre-solve anchor while retaining its same-step tail.
        if !scene.r2_pending_contacts(){return Ok(false);}
        scene.acknowledge_r2(epoch).map_err(|e|anyhow::anyhow!("R2 contact receipt: {e:?}"))?;
        self.before=None;
        self.knocks=self.knocks.checked_add(scene.knocks().len() as u64).context("R2 knock sequence exhausted")?;
        if !scene.knocks().is_empty(){self.last_knocks.clear();self.last_knocks.extend_from_slice(scene.knocks());}
        self.refresh_demands(anchor)?;Ok(true)
    }
    pub fn with_render_poses<T>(
        &self,
        epoch: u64,
        f: impl FnOnce(&[RigidPose<'_>]) -> T,
    ) -> Result<T> {
        if !self.requested || self.scene.is_none() {
            return Ok(f(&[]));
        }
        ensure!(epoch == self.epoch, "R1 stale render epoch");
        self.scene
            .as_ref()
            .unwrap()
            .with_render_poses(f)
            .map_err(|e| anyhow::anyhow!("R1 render pose: {e:?}"))
    }
    pub(crate) fn motion_remainder(&self) -> Option<f64> {
        self.clock.motion_remainder()
    }
    pub(crate) fn presentation_midpoint(&self, epoch: u64, step: u64,
        id: Option<sop_core::city_identity::CityActorId>) -> Option<[[f64;4];4]> {
        if self.before.is_some() || !self.ready() || self.r2_consumer_wait.is_some() { return None; }
        self.scene.as_deref()?.r2_midpoint(epoch, step, id)
    }
    pub fn realtime_remainder_ms(&self) -> f64 {
        self.clock.remainder_s() * 1000.
    }
    pub fn pace_fifo(&mut self, enabled: bool) {
        self.clock.pace_fifo(self.r2_requested && enabled);
    }
    pub fn realtime_steps(&mut self, elapsed: f64, held: bool) -> Result<usize> {
        self.clock.realtime(elapsed, held)
    }
    pub fn discard_wall_debt(&mut self) {
        self.clock.discard();
        self.before = None;
    }
    /// Temporary actual support/page readiness, without replacing CPU owners.
    pub fn hold_support(&mut self) {
        self.support_unready = true;
        self.ready = false;
        self.discard_wall_debt();
    }
    pub fn discard_planned(&mut self, n: usize) {
        self.clock.discard_planned(n);
        self.before = None;
    }
    pub fn ready(&self) -> bool {
        !self.requested || (self.ready && !self.pole_wait && !self.lamp_wait && !self.sign_wait && !self.support_unready && (!self.benches_enabled||(!self.benches_wait&&self.scene.as_deref().is_some_and(Scene::benches_current))))
    }
    pub fn status(&self) -> serde_json::Value {
        let mut status=serde_json::json!({"requested":self.requested,"compiled":true,"profile":if self.r2_requested{"rapier_r2_original_hatch_kinematic_legacy_proxies"}else{"rapier_r1_mapped_bins_legacy_hatch_proxy"},"r2_requested":self.r2_requested,"r2_weather_supported":self.r2_weather_supported(),"r2_ready":!self.r2_requested||(self.ready()&&self.r2_hold.is_none()&&self.r2_consumer_wait.is_none()),"r2_unsupported_trunk":self.r2_hold,"r2_consumer_wait":self.r2_consumer_wait,"r2":self.scene.as_deref().map(Scene::r2_status),"trunks":self.scene.as_deref().map(Scene::r2_trunk_status),"doorsteps":self.scene.as_deref().map(Scene::step_status),"boards":self.scene.as_deref().map(Scene::board_status),"shelters":self.scene.as_deref().map(Scene::shelter_status),"benches":self.scene.as_deref().map(Scene::bench_status),"doorstep_preparation":serde_json::json!({"hold":self.step_wait,"required":self.step_required.iter().flatten().collect::<Vec<_>>()}),"epoch":self.epoch,"home":self.home,"home_rows":self.home_rows,"map_scope":self.map_scope.as_ref().map(|s|s.status()),"ready":self.ready(),"support_unready":self.support_unready,"preparing":self.pending.is_some(),"error":self.error,"required":self.required.iter().map(|d|d.tile).collect::<Vec<_>>(),"reservation_bytes":self._charge.as_ref().map_or(0,|c|c.bytes())+self.scene.as_deref().map_or(0,Scene::supplementary_shape_bytes),"owner_record_reservation_bytes":record_budget(self.r2_requested),"aggregate_owner_record_reservation_bytes":self.map.as_ref().and_then(|m|record_invoice(m.cols as usize,m.rows as usize,self.r2_requested)).map(|(_,total)|total),"shape_reservation_limit_bytes":self.scene.as_deref().map_or(shape_budget(self.r2_requested),|s|s.status().shape_limit_bytes),"shared_bin_model_bytes":self.assets.as_ref().map_or(0,|a|a.source_bytes()),"shared_model_counted_by":"NativeBinAssets","pending_source_pin_bytes":self.pending.as_ref().map_or(0,|p|p.source_bytes),"pending_conversion_pin_bytes":self.pending.as_ref().map_or(0,|p|p.conversion_bytes),"pending_cook_construction_reservation_bytes":self.pending.as_ref().map_or(0,|p|p.construction_bytes),"pending_prior_scene_reservation_bytes":self.pending.as_ref().map_or(0,|p|if p.key.epoch!=self.epoch {p.scene_reservation_bytes}else{0}),"knocks":self.knocks,"last_knocks":self.last_knocks,"frame_alpha":self.clock.alpha(),"discarded_wall_debt_s":self.clock.dropped(),"scene":self.scene.as_deref().map(Scene::status),"installed":self.scene.as_deref().map(|s|s.tickets().collect::<Vec<_>>()),"poses":self.scene.as_deref().map(Scene::poses)});
        status["reused_cooks"]=self.reused.into();
        status["warmed_cooks"]=self.warmed.into();
        status["retained_cooks"]=self.reusable.iter().flatten().count().into();
        status["retained_cook_bytes"]=self.reusable.iter().flatten().map(|v|v.loan.bytes()).sum::<usize>().into();
        status["memory_profile"]=serde_json::json!(if self.r2_requested{super::R2_MEMORY_PROFILE}else{"shared_r1"});
        status["wire_poles"]=self.scene.as_deref().map(Scene::wire_pole_status).into();
        status["traffic_sign_posts"]=self.scene.as_deref().map(Scene::sign_post_status).into();status["traffic_sign_posts_wait"]=self.sign_wait.into();status["lamp_posts"]=self.scene.as_deref().map(Scene::lamp_post_status).into();status["lamp_posts_wait"]=self.lamp_wait.into();
        status["wire_poles_wait"]=self.pole_wait.into();
        status["world_ready"]=self.ready.into();
        status["bench_wait"]=(self.benches_enabled && (self.benches_wait || !self.scene.as_deref().is_some_and(Scene::benches_current))).into();
        status["resident_cook_shape_credit_wait"]=serde_json::json!(self.pending.as_ref().is_some_and(|p|p.finished.is_some()));
        status["supplementary_shape_credit_bytes"]=serde_json::json!(self.scene.as_deref().map_or(0,Scene::supplementary_shape_bytes));
        status["landmark_source_homes"] = serde_json::json!(self.landmark_required.as_slice());
        // Report overlapping owners rather than assigning a missing tile to
        // whichever caller happened to insert its demand first.
        status["source_owners"] = serde_json::json!({
            "home": self.home,
            "body_or_step": self.scene.as_deref().map(|s| s.support_demands().map(|d| d.tile).collect::<Vec<_>>()),
            "lamp": self.lamp_required.iter().flatten().collect::<Vec<_>>(),
            "flight_or_board": self.step_required.iter().flatten().collect::<Vec<_>>(),
            "landmark": self.landmark_required.iter().flatten().collect::<Vec<_>>(),
            "air": self.air_required.iter().flatten().collect::<Vec<_>>(),
            "police": self.police_required.iter().flatten().collect::<Vec<_>>(),
            "bin": self.bin_support,
            "hatch": self.nearby.as_ref().map(|n| n.entries().iter().map(|(_, t)| t).collect::<Vec<_>>()),
        });
        if let Some(scene) = self.scene.as_deref() {
            for name in ["vehicle", "rail_or_air", "tree", "walker", "doorstep"] {
                status["source_owners"][name] = serde_json::json!(scene.support_owner_tiles(name));
            }
        }
        status["bin_support_wait"]=serde_json::to_value(self.bin_support).expect("serializable tile identifier");
        status
    }
}
