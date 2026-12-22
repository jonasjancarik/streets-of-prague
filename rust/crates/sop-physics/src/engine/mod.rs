//! R1 CPU owner. This leaf is not installed/default by declaring it.
//! Rapier owns detached-bin motion; the temporary Hatch proxy is kinematic.
//! Logical saves and GPU/device recovery do not serialize/recreate this owner.
pub mod actors;
mod backend;
mod bridge_opening;
mod heap;
mod footprint_bank;
mod furniture_sweep;
mod cook;
pub mod hatch;
mod bike;
pub mod ridden;
#[path="../native_r2_driver.rs"]
pub mod driver;
mod owned;
mod r2;
mod proxy_relevance;
mod sparse_contacts;
mod person_queries;
mod player_air;
#[cfg_attr(test,allow(unused_imports,reason="Standalone Scene carriers need not name the live aircraft effect token"))]
pub use r2::{PlayerAirCarContact,ParkedHandback};
pub mod trunks;
mod steps;
mod markets;
pub mod prop_impacts;
pub mod npc_prop_impacts;
mod tires;
mod wheel_damage;
mod raycast_vehicle;
#[allow(unused_imports)]
// Public CPU carrier error type also remains usable by independent cook callers.
pub use cook::{CookError, CookLimits, CookStats};
pub mod bins;
pub mod foot_bin;
pub mod loose_effects;
mod stream_bins;
pub mod boards;
pub mod wire_poles;
pub mod lamp_posts;
pub mod sign_posts;
pub mod benches;
pub mod shelters;
mod fences;
pub mod pins;
use backend::{Backend, Body};
use glam::{DMat4, DQuat, DVec3};
use sop_world::{
    MapIndex,
    bounded::World,
    native_bins::Catalogue,
    streaming::{Demand, Ticket, TileId},
};
use std::sync::Arc;

pub const DT: f64 = backend::DT;
/// Borrowed existing Cache/baseline owner for an actual private shape phase.
pub type ShapeFunding<'a>=Option<(&'a sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,&'a sop_world::streaming::TemporaryCpu)>;
// R2 reserves expanded solver contacts separately from shape storage.
pub const OWNER_RECORD_BYTES:usize=2*1024*1024;
pub const R2_OWNER_RECORD_BYTES:usize=21*1024*1024;
pub const R2_SHAPE_BYTES:usize=125*1024*1024;
pub const NATIVE_R2_SHAPE_BYTES:usize=192*1024*1024;
/// Exact supplementary Native ownership may repartition the existing single
/// Generated worker phase envelope; the host must still debit the same2GiB
/// Cache before admission. This is not startup capacity or Shared credit.
pub const NATIVE_R2_FUNDED_SHAPE_BYTES:usize=NATIVE_R2_SHAPE_BYTES+sop_world::tile_job::physics_budget::WorkerBudget::Generated.bytes();
/// Same finite Native page-owner ceiling; item room does not grant shape bytes.
pub const NATIVE_R2_SOURCE_CHUNKS:usize=49;
/// Original bin/board/bench bank and the three already admitted32-post families.
/// Cache49 can lend spare aggregate slots to the wider street furniture
/// catalogue. Bins and boards retain their existing shared bank.
pub const BASE_PROP_CAPACITY:usize=32;
pub const NATIVE_R2_PROP_CAPACITY:usize=BASE_PROP_CAPACITY+wire_poles::CAPACITY+lamp_posts::CAPACITY+sign_posts::CAPACITY;
/// A finite host memory contract, independent of solver/actor/source rules.
/// Scene::new always selects Shared; only an explicitly funded host opts in.
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
#[serde(rename_all="snake_case")]
pub enum SceneMemoryProfile { Shared, NativeFullCity, NativeFullCityCache49 }
impl SceneMemoryProfile {
    const fn chunk_limit(self)->usize{match self{Self::Shared=>64,Self::NativeFullCity=>9,Self::NativeFullCityCache49=>NATIVE_R2_SOURCE_CHUNKS}}
    const fn prop_limit(self)->usize{match self{Self::NativeFullCityCache49=>NATIVE_R2_PROP_CAPACITY,_=>BASE_PROP_CAPACITY}}
    const fn shape_limit(self)->usize{match self{Self::Shared=>R2_SHAPE_BYTES,Self::NativeFullCity|Self::NativeFullCityCache49=>NATIVE_R2_SHAPE_BYTES}}
}
/// Same shared32 props and baseline R1 proxy, independent of R2 actor cuboids.
fn base_shape_capacity_bytes(limits:Limits)->usize {(limits.props+1)*128}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    Epoch,
    ForeignMap,
    ForeignSource,
    StaleTicket,
    DuplicateProp,
    Invalid,
    Limit,
    /// A valid private shape intent could not debit its real Cache credit.
    Funding,
    Support(TileId),
    Outside([f64; 2]),
    Pinned(TileId),
    Backend,
    BackendAt(&'static str),
}
impl Error {
    fn at(self,phase:&'static str)->Self{if self==Self::Backend{Self::BackendAt(phase)}else{self}}
}
#[derive(Clone, Copy)]
pub struct Limits {
    pub chunks: usize,
    pub props: usize,
    pub colliders: usize,
    pub shape_bytes: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            chunks: 9,
            props: 32,
            colliders: 64,
            shape_bytes: 64 * 1024 * 1024,
        }
    }
}

/// Only the source cooker child may construct this receipt. Backend primitive
/// tests do not become an authenticated Prague receipt.
pub struct Cooked {
    panes:Vec<shelters::Cold>,
    world: Arc<World>,
    digest: [u8; 32],
    tile: TileId,
    colliders: Vec<rapier3d_f64::prelude::Collider>,
    /// Input/shape reservation, not a process-RSS or arbitrary scratch guarantee.
    shape_bytes: usize,
    stats: CookStats,
}
/// A worker checked every cook input for these two exact allocations.
/// No World or actor is retained. The receipt is consumed on publication.
#[cfg(not(target_arch = "wasm32"))]
pub struct UnchangedCook {
    old: std::sync::Weak<sop_world::physics_source::Prepared>,
    next: std::sync::Weak<sop_world::physics_source::Prepared>,
}

/// Uninstalled immutable shapes. Restore requires the exact source owner.
/// A different owner needs its own worker proof even on the same tile.
#[cfg(not(target_arch = "wasm32"))]
pub struct CachedCook {
    source: std::sync::Weak<sop_world::physics_source::Prepared>,
    panes: Vec<shelters::Cold>,
    digest: [u8; 32],
    tile: TileId,
    colliders: Vec<rapier3d_f64::prelude::Collider>,
    shape_bytes: usize,
    stats: CookStats,
}
/// Exclusive checked publication. No simulation or other Scene mutation can
/// invalidate map/ticket/shape preflight before this token is published.
pub struct PreparedInstall<'a> {
    scene: &'a mut Scene,
    ticket: Ticket,
    cooked: Cooked,
    old: Option<usize>,
    shape_credit: Option<sop_world::streaming::TemporaryCpu>,
    _backing: Option<sop_world::streaming::ReplacementBacking<'a, sop_world::tile_job::PreparedTile>>,
    _resident_cache:Option<&'a sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>>,
}
impl PreparedInstall<'_> {
    pub fn publish(mut self) {
        self.scene.retain_shape_credit(self.shape_credit.take());
        self.scene
            .commit_install(self.ticket, self.cooked, self.old);
        self.scene.trim_shape_credit();
    }
}
struct Chunk {
    fence_handle:Option<rapier3d_f64::prelude::ColliderHandle>,
    panes:Vec<shelters::Record>,
    ticket: Ticket,
    world: Arc<World>,
    digest: [u8; 32],
    colliders: Vec<rapier3d_f64::prelude::ColliderHandle>,
    bytes: usize,
}
enum PropSource {
    Sign(std::sync::Weak<sop_world::traffic_signs::post::Post>,Option<rapier3d_f64::prelude::SharedShape>),
    Bin(sop_world::native_bins::RigidSource),
    Board(std::sync::Weak<sop_world::building_close::Board>),
    Bench(std::sync::Weak<sop_world::native_benches::Bench>, sop_world::models::furniture_solids::Family),
    Pole(std::sync::Weak<sop_world::native_wire_poles::Pole>,Option<rapier3d_f64::prelude::SharedShape>),
    Lamp(std::sync::Weak<crate::native_lamp_post_source::Lamp>,Option<rapier3d_f64::prelude::SharedShape>),
}
struct Prop {
    row: Option<u32>,
    home: TileId,
    digest: [u8; 32],
    body: Body,
    detached: bool,
    heard_step: Option<u64>,
    spills: u8,
    // Source looseFurniture stores the level of the person or car that
    // dislodged the piece, including for a later spill on landing.
    spill_level: Option<i32>,
    pending_fixing: Option<(f64, backend::Contact)>,
    pending_fixing_by:Option<sop_core::city_identity::CityActorId>,
    source: PropSource,
}
impl Prop {
    fn tough(&self)->f64 {match self.source{PropSource::Bin(_)=>bins::TOUGH,PropSource::Board(_)=>boards::TOUGH,PropSource::Bench(_,family)=>family.policy().1,PropSource::Pole(..)=>wire_poles::TOUGH,PropSource::Lamp(..)=>lamp_posts::TOUGH,PropSource::Sign(ref w,_)=>w.upgrade().map_or(f64::MAX,|p|p.tough())}}
    fn mass(&self)->f64{match self.source{PropSource::Bin(_)=>bins::MASS,PropSource::Board(_)=>boards::MASS,PropSource::Bench(_,family)=>family.policy().0,PropSource::Pole(..)=>wire_poles::MASS,PropSource::Lamp(..)=>lamp_posts::MASS,PropSource::Sign(ref w,_)=>w.upgrade().map_or(60.,|p|p.mass())}}
    fn give(&self)->f64{match self.source{PropSource::Bin(_)=>bins::GIVE,PropSource::Board(_)=>boards::GIVE,PropSource::Bench(_,family)=>family.policy().2,PropSource::Pole(..)=>wire_poles::GIVE,PropSource::Lamp(..)=>lamp_posts::GIVE,PropSource::Sign(ref w,_)=>w.upgrade().map_or(0.,|p|p.give())}}
    fn furniture_family(&self) -> Option<sop_world::models::furniture_solids::Family> {
        if let PropSource::Bench(_, family) = self.source {Some(family)} else {None}
    }
    fn is_bench(&self)->bool{matches!(self.source,PropSource::Bench(..))}
    fn bin(&self)->Option<&sop_world::native_bins::RigidSource> {match &self.source {PropSource::Bin(b)=>Some(b),PropSource::Board(_)|PropSource::Bench(..)|PropSource::Pole(..)|PropSource::Lamp(..)|PropSource::Sign(..)=>None}}
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Pose {
    pub row: u32,
    pub model: [[f64; 4]; 4],
    pub detached: bool,
    pub sleeping: bool,
    pub linear_velocity: [f64; 3],
    pub angular_velocity: [f64; 3],
    pub proxy_contact: bool,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Knock {
    pub row: u32,
    pub speed: f64,
    pub point: [f64; 3],
    pub normal: [f64; 3],
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    /// Opt-in cumulative time in this Scene's sole Rapier pipeline. Excludes
    /// queries outside that pipeline, gameplay, readback and status construction.
    pub solve_timing_enabled: bool,
    pub solve_count: u64,
    pub solve_ms: f64,
    pub memory_profile:SceneMemoryProfile,
    pub shape_limit_bytes:usize,
    pub epoch: u64,
    pub steps: u64,
    pub chunks: usize,
    pub chunk_limit: usize,
    pub prop_limit: usize,
    pub furniture_pool: usize,
    pub props: usize,
    pub static_colliders: usize,
    pub static_collider_limit: usize,
    pub detached: usize,
    pub sleeping: usize,
    pub fault: bool,
    pub owned_bytes: usize,
    pub shape_reservation_bytes: usize,
    /// Rapier internal solver/BVH allocations need the separate allocator audit.
    pub backend_heap_bytes: Option<usize>,
}
#[derive(Clone, Copy)]
pub struct RigidPose {
    position: [f64; 3],
    rotation: [f64; 4],
}
impl RigidPose {
    pub fn from_matrix(model: [[f64; 4]; 4]) -> Result<Self, Error> {
        let m = DMat4::from_cols_array_2d(&model);
        if !m.is_finite()
            || m.x_axis.w != 0.
            || m.y_axis.w != 0.
            || m.z_axis.w != 0.
            || m.w_axis.w != 1.
            || m.determinant() <= 0.
        {
            return Err(Error::Invalid);
        }
        let (s, q, p) = m.to_scale_rotation_translation();
        if (s - DVec3::ONE).abs().max_element() > 1e-5 || (q.length_squared() - 1.).abs() > 1e-5 {
            return Err(Error::Invalid);
        }
        // Check the full linear part as well: decomposition alone accepts shear.
        let rigid = DMat4::from_rotation_translation(q.normalize(), p);
        if m.to_cols_array()
            .into_iter()
            .zip(rigid.to_cols_array())
            .any(|(a, b)| (a - b).abs() > 1e-5)
        {
            return Err(Error::Invalid);
        }
        Ok(Self {
            position: p.to_array(),
            rotation: q.normalize().to_array(),
        })
    }
    fn pair(self) -> ([f64; 3], [f64; 4]) {
        (self.position, self.rotation)
    }
}

/// Actual movement authority of the ORIGINAL Hatch, supplied by its native
/// body owner. NullControl is Source's parked/coasting path; it may release
/// Physical when planted. Neither role transfers movement authority to Rapier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum LegacyHatchRole {
    DrivenPhysical,
    NullControl,
}
/// Actual before/after common-car transforms and the actual legacy Hatch.
/// This proxy never writes Car state or acquires its movement authority.
pub struct HatchProxy {
    epoch: u64,
    from: RigidPose,
    to: RigidPose,
    half: [f64; 3],
    velocity: [f64; 3],
    angular: [f64; 3],
}
impl HatchProxy {
    fn closing_speed(&self, point: [f64; 3], normal: [f64; 3]) -> f64 {
        let at = DVec3::from_array(self.velocity)
            + DVec3::from_array(self.angular)
                .cross(DVec3::from_array(point) - DVec3::from_array(self.from.position));
        at.dot(DVec3::from_array(normal))
    }
    pub fn from_car(
        epoch: u64,
        car: &sop_core::driving::Car,
        from: [[f64; 4]; 4],
        to: [[f64; 4]; 4],
    ) -> Result<Self, Error> {
        Self::from_legacy_car(epoch, car, LegacyHatchRole::DrivenPhysical, from, to)
    }
    pub fn from_legacy_car(
        epoch: u64,
        car: &sop_core::driving::Car,
        role: LegacyHatchRole,
        from: [[f64; 4]; 4],
        to: [[f64; 4]; 4],
    ) -> Result<Self, Error> {
        if epoch == 0 {
            return Err(Error::Invalid);
        }
        let half = legacy_hatch_half(car, role)?;
        let mut from = RigidPose::from_matrix(from)?;
        let mut to = RigidPose::from_matrix(to)?;
        // Core dimensions describe a ground-based envelope. Its centre is half
        // the height above the genuine body origin, transformed with body tilt.
        for p in [&mut from, &mut to] {
            p.position = (DVec3::from_array(p.position)
                + DQuat::from_array(p.rotation) * DVec3::Y * half[1])
                .to_array();
        }
        let velocity =
            ((DVec3::from_array(to.position) - DVec3::from_array(from.position)) / DT).to_array();
        let mut delta =
            DQuat::from_array(to.rotation) * DQuat::from_array(from.rotation).conjugate();
        if delta.w < 0. {
            delta = -delta;
        }
        let angular = (delta.to_scaled_axis() / DT).to_array();
        if velocity.iter().chain(&angular).any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        Ok(Self {
            epoch,
            from,
            to,
            half,
            velocity,
            angular,
        })
    }
}
fn legacy_hatch_half(
    car: &sop_core::driving::Car,
    role: LegacyHatchRole,
) -> Result<[f64; 3], Error> {
    if car.logical_key() != "hatch"
        || (role == LegacyHatchRole::DrivenPhysical && car.physical.is_none())
        || sop_core::driving::body_contact::validate(car).is_err()
    {
        return Err(Error::Invalid);
    }
    let d = car.dimensions();
    let half = [d.length / 2., d.height / 2., d.width / 2.];
    if half.iter().any(|v| !v.is_finite() || *v <= 0. || *v > 5.) {
        return Err(Error::Invalid);
    }
    Ok(half)
}

pub struct Scene {
    memory_profile:SceneMemoryProfile,
    epoch: u64,
    map: Arc<MapIndex>,
    limits: Limits,
    backend: Backend,
    assets: Arc<bins::Assets>,
    catalogue: Option<Arc<Catalogue>>,
    expected: Vec<Ticket>,
    chunks: Vec<Chunk>,
    props: Vec<Prop>,
    proxy: Option<(Body, [f64; 3])>,
    r2_budget:bool,
    r2: Option<Box<r2::R2>>,
    player_air_hull: Option<Box<player_air::Hull>>,
    person_queries: Option<Box<person_queries::Queries>>,
    r2_ridden_footprints:[Option<(sop_core::city_identity::CityActorId,pins::Footprint)>;actors::CAPACITY],
    r2_primary_footprints:[Option<pins::Footprint>;2],
    r2_primary_id:Option<sop_core::city_identity::CityActorId>,
    r2_rail_footprints:[Option<pins::Footprint>;actors::PROXY_CAPACITY],
    r2_walker_support:Option<pins::Footprint>,
    trunks: Option<Box<trunks::Trunks>>,
    tree_frame_seconds: Option<f64>,
    markets:Vec<markets::Pitch>,
    doorsteps: Option<Box<steps::Steps>>,
    benches:Option<Box<benches::Bank>>,
    pins: pins::Pins,
    poses: Vec<Pose>,
    knocks: Vec<Knock>,
    board_events: boards::Batch,
    pole_events: wire_poles::Batch,
    lamp_events:lamp_posts::Batch,
    sign_events:sign_posts::Batch,
    shelter_events:shelters::Batch,
    fence_history:fences::History,
    steps: u64,
    fault: bool,
    // Last owner: all backend/collider fields above drop before their invoice.
    shape_credit:Option<sop_world::streaming::TemporaryCpu>,
}
impl Scene {
    /// Persistent item-dependent storage only. Source Worlds/IR and all shapes
    /// retain their separate real Cache/cook/Scene credits. Both pin buffers,
    /// expected tickets and current chunk headers are allocated before use.
    pub fn source_chunk_record_capacity_bytes(chunks:usize)->Result<usize,Error>{
        if chunks==0||chunks>64{return Err(Error::Limit);}
        chunks.checked_mul(std::mem::size_of::<Chunk>()+std::mem::size_of::<Ticket>()+2*std::mem::size_of::<TileId>()).ok_or(Error::Limit)
    }
    /// Canonical source identity only; no query, readiness promotion or pin.
    pub fn owns_index(&self,index:&Arc<MapIndex>)->bool{Arc::ptr_eq(&self.map,index)}
    fn record_limit(&self)->usize{if self.r2_budget{R2_OWNER_RECORD_BYTES}else{OWNER_RECORD_BYTES}}
    pub fn new(
        epoch: u64,
        map: Arc<MapIndex>,
        assets: Arc<bins::Assets>,
        limits: Limits,
    ) -> Result<Self, Error> {
        Self::new_with_memory_profile(epoch,map,assets,limits,SceneMemoryProfile::Shared)
    }
    pub fn memory_profile(&self)->SceneMemoryProfile{self.memory_profile}
    /// The caller reserves this profile's complete Scene share before entering.
    /// Counts, input ownership, shape receipts and all replacement guards stay
    /// under the same Scene. NativeCache49 also changes the finite item room;
    /// its host prepays the exact additional records before this allocation.
    pub fn new_with_memory_profile(epoch:u64,map:Arc<MapIndex>,assets:Arc<bins::Assets>,limits:Limits,memory_profile:SceneMemoryProfile)->Result<Self,Error>{
        let pins=Self::new_pins(epoch,&map,limits,memory_profile)?;
        Ok(Self {
            memory_profile,
            epoch,
            map,
            limits,
            backend: Backend::new(),
            assets,
            catalogue: None,
            expected: Vec::with_capacity(limits.chunks),
            chunks: Vec::with_capacity(limits.chunks),
            props: Vec::with_capacity(limits.props),
            proxy: None,
            r2_budget:false,
            r2: None,
            player_air_hull: None,
            person_queries: None,
            r2_ridden_footprints:[None;actors::CAPACITY],
            r2_primary_footprints:[None;2],
            r2_primary_id:None,
            r2_rail_footprints:[None;actors::PROXY_CAPACITY],
            r2_walker_support:None,
            trunks: None,
            tree_frame_seconds: None,
            markets:Vec::new(),
            doorsteps: None,
            benches:None,
            pins,
            poses: Vec::with_capacity(limits.props),
            knocks: Vec::with_capacity(limits.props),
            board_events: Default::default(),
            pole_events: Default::default(),
            lamp_events:Default::default(),sign_events:Default::default(),
            shelter_events:Default::default(),
            fence_history:Default::default(),
            steps: 0,
            fault: false,
            shape_credit:None,
        })
    }
    fn new_pins(epoch: u64, map: &Arc<MapIndex>, limits: Limits, memory_profile:SceneMemoryProfile) -> Result<pins::Pins, Error> {
        if epoch == 0 {
            return Err(Error::Epoch);
        }
        if limits.chunks == 0
            || limits.chunks > memory_profile.chunk_limit()
            || limits.props == 0
            || limits.props > memory_profile.prop_limit()
            || limits.colliders == 0
            || limits.colliders > 64
            || limits.shape_bytes == 0
            || limits.shape_bytes > memory_profile.shape_limit()
        {
            return Err(Error::Limit);
        }
        // Local actors, props and explicit support owners share the named
        // footprint envelope; distinct resident tile pins remain capped at64.
        pins::Pins::new(map.clone(), limits.chunks, limits.props + 5 + actors::PROXY_CAPACITY)
            .map_err(|_| Error::Limit)
    }
    /// Called from the host's actual bounded collision-job request, before work.
    pub fn expect(&mut self, epoch: u64, ticket: Ticket) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if ticket.generation == 0 {
            return Err(Error::StaleTicket);
        }
        if let Some(old) = self.expected.iter_mut().find(|t| t.tile == ticket.tile) {
            if ticket.generation < old.generation {
                return Err(Error::StaleTicket);
            }
            *old = ticket;
            return Ok(());
        }
        if self.expected.len() == self.limits.chunks {
            return Err(Error::Limit);
        }
        self.expected.push(ticket);
        Ok(())
    }
    pub fn cancel_expected(&mut self, epoch: u64, ticket: Ticket) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if self.chunks.iter().any(|c| c.ticket == ticket) {
            return Err(Error::Invalid);
        }
        self.expected.retain(|t| *t != ticket);
        self.trim_shape_credit();
        Ok(())
    }
    pub fn tickets(&self) -> impl Iterator<Item = Ticket> + '_ {
        self.chunks.iter().map(|c| c.ticket)
    }
    pub fn install(&mut self, epoch: u64, ticket: Ticket, cooked: Cooked) -> Result<(), Error> {
        self.prepare_install(epoch, ticket, cooked)?.publish();
        Ok(())
    }
    pub fn prepare_install(
        &mut self,
        epoch: u64,
        ticket: Ticket,
        cooked: Cooked,
    ) -> Result<PreparedInstall<'_>, Error> {
        let old = self.check_install(epoch, ticket, &cooked, None)?;
        let cooked=self.fence_history.restore(cooked)?;
        Ok(PreparedInstall {
            scene: self,
            ticket,
            cooked,
            old,
            shape_credit:None,
            _backing: None,
            _resident_cache:None,
        })
    }
    pub fn can_install(&self, epoch: u64, ticket: Ticket, cooked: &Cooked) -> Result<(), Error> {
        self.check_install(epoch, ticket, cooked, None).map(|_| ())
    }
    pub fn can_install_staged(
        &self,
        epoch: u64,
        ticket: Ticket,
        cooked: &Cooked,
        backing: &sop_world::streaming::ReplacementBacking<'_, sop_world::tile_job::PreparedTile>,
    ) -> Result<(), Error> {
        self.check_install(epoch, ticket, cooked, Some(backing))
            .map(|_| ())
    }
    pub fn prepare_install_staged<'a>(
        &'a mut self,
        epoch: u64,
        ticket: Ticket,
        cooked: Cooked,
        backing: sop_world::streaming::ReplacementBacking<'a, sop_world::tile_job::PreparedTile>,
    ) -> Result<PreparedInstall<'a>, Error> {
        let old = self.check_install(epoch, ticket, &cooked, Some(&backing))?;
        let cooked=self.fence_history.restore(cooked)?;
        Ok(PreparedInstall {
            scene: self,
            ticket,
            cooked,
            old,
            shape_credit:None,
            _backing: Some(backing),
            _resident_cache:None,
        })
    }
    /// An already published resident uses the ordinary install boundary, with
    /// old/candidate overlap intact. Only real same-Cache credit can fund it.
    pub fn resident_shape_supplement(&self,epoch:u64,ticket:Ticket,cooked:&Cooked,
        cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,scope:&sop_world::streaming::TemporaryCpu)->Result<usize,Error>{
        self.check_shape_scope(cache,scope)?;
        let source=cache.resident(ticket.tile).filter(|r|r.ticket==ticket).and_then(|r|r.payload.as_ref()).ok_or(Error::StaleTicket)?;
        if !Arc::ptr_eq(&source.world,&cooked.world)||source.source_digest!=cooked.digest{return Err(Error::ForeignSource);}
        let limit=if self.memory_profile==SceneMemoryProfile::NativeFullCityCache49{NATIVE_R2_FUNDED_SHAPE_BYTES}else{self.limits.shape_bytes};
        self.check_install_with_limit(epoch,ticket,cooked,None,limit)?;
        self.status().shape_reservation_bytes.checked_add(cooked.shape_bytes).map(|peak|peak.saturating_sub(self.limits.shape_bytes)).ok_or(Error::Limit)
    }
    pub fn prepare_install_resident_funded<'a>(&'a mut self,epoch:u64,ticket:Ticket,cooked:Cooked,
        cache:&'a sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,scope:&sop_world::streaming::TemporaryCpu,
        credit:Option<sop_world::streaming::TemporaryCpu>)->Result<PreparedInstall<'a>,Error>{
        let need=self.resident_shape_supplement(epoch,ticket,&cooked,cache,scope)?;
        if credit.as_ref().is_some_and(|c|!cache.owns_temporary_cpu(c)||!c.same_cache_as(scope)){return Err(Error::ForeignSource);}
        let extra=credit.as_ref().map_or(0,|c|c.bytes());
        if extra<need{return Err(Error::Funding);}
        let limit=self.limits.shape_bytes.checked_add(extra).filter(|b|*b<=if self.memory_profile==SceneMemoryProfile::NativeFullCityCache49{NATIVE_R2_FUNDED_SHAPE_BYTES}else{self.limits.shape_bytes}).ok_or(Error::Limit)?;
        let old=self.check_install_with_limit(epoch,ticket,&cooked,None,limit)?;
        let cooked=self.fence_history.restore(cooked)?;
        Ok(PreparedInstall{scene:self,ticket,cooked,old,shape_credit:credit,_backing:None,_resident_cache:Some(cache)})
    }
    /// Full original admission preflight with only an explicitly paid Native
    /// final-shape allowance. Foreign map/ticket/staging/body guards are shared.
    pub fn staged_shape_supplement(&self,epoch:u64,ticket:Ticket,cooked:&Cooked,
        backing:&sop_world::streaming::ReplacementBacking<'_,sop_world::tile_job::PreparedTile>)->Result<usize,Error>{
        if self.memory_profile!=SceneMemoryProfile::NativeFullCityCache49{return self.can_install_staged(epoch,ticket,cooked,backing).map(|_|0);}
        let old=self.check_install_with_limit(epoch,ticket,cooked,Some(backing),NATIVE_R2_FUNDED_SHAPE_BYTES)?;
        let removed=old.map_or(0,|i|self.chunks[i].bytes);
        self.status().shape_reservation_bytes.checked_sub(removed).and_then(|b|b.checked_add(cooked.shape_bytes))
            .map(|b|b.saturating_sub(self.limits.shape_bytes)).ok_or(Error::Limit)
    }
    pub fn can_install_staged_funded(&self,epoch:u64,ticket:Ticket,cooked:&Cooked,
        backing:&sop_world::streaming::ReplacementBacking<'_,sop_world::tile_job::PreparedTile>,credit:Option<&sop_world::streaming::TemporaryCpu>)->Result<(),Error>{
        if self.shape_credit.as_ref().is_some_and(|p|!backing.same_cache_as(p)){return Err(Error::ForeignSource);}
        let extra=credit.map_or(0,|c|c.bytes());
        if credit.is_some()&&(self.memory_profile!=SceneMemoryProfile::NativeFullCityCache49
            ||!backing.same_cache_as(credit.unwrap())
            ||self.shape_credit.as_ref().is_some_and(|old|!old.same_cache_as(credit.unwrap()))){return Err(Error::ForeignSource);}
        let limit=self.limits.shape_bytes.checked_add(extra).filter(|b|*b<=NATIVE_R2_FUNDED_SHAPE_BYTES).ok_or(Error::Limit)?;
        self.check_install_with_limit(epoch,ticket,cooked,Some(backing),limit).map(|_|())
    }
    pub fn prepare_install_staged_funded<'a>(&'a mut self,epoch:u64,ticket:Ticket,cooked:Cooked,
        backing:sop_world::streaming::ReplacementBacking<'a,sop_world::tile_job::PreparedTile>,credit:Option<sop_world::streaming::TemporaryCpu>)->Result<PreparedInstall<'a>,Error>{
        self.can_install_staged_funded(epoch,ticket,&cooked,&backing,credit.as_ref())?;
        let old=self.chunks.iter().position(|c|c.ticket.tile==ticket.tile);
        let cooked=self.fence_history.restore(cooked)?;
        Ok(PreparedInstall{scene:self,ticket,cooked,old,shape_credit:credit,_backing:Some(backing),_resident_cache:None})
    }
    /// Existing baseline and the Scene's own same-Cache supplement jointly
    /// fund live shapes. A work scope cannot refund or impersonate either one.
    fn check_shape_scope(&self,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,scope:&sop_world::streaming::TemporaryCpu)->Result<(),Error>{
        if !cache.owns_temporary_cpu(scope)||self.shape_credit.as_ref().is_some_and(|p|!cache.owns_temporary_cpu(p)||!p.same_cache_as(scope)){return Err(Error::ForeignSource);}
        if scope.bytes().checked_add(self.supplementary_shape_bytes()).is_none_or(|b|b<self.limits.shape_bytes+self.record_limit()){return Err(Error::Limit);}Ok(())
    }
    fn pending_shape_credit(&self,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,scope:&sop_world::streaming::TemporaryCpu,target:usize)->Result<Option<sop_world::streaming::TemporaryCpu>,Error>{
        self.check_shape_scope(cache,scope)?;
        if target<=self.limits.shape_bytes{return Ok(None);}
        if self.memory_profile!=SceneMemoryProfile::NativeFullCityCache49||self.limits.shape_bytes!=NATIVE_R2_SHAPE_BYTES+self.supplementary_shape_bytes()||target>NATIVE_R2_FUNDED_SHAPE_BYTES{return Err(Error::Limit);}
        cache.reserve_temporary_cpu(target-self.limits.shape_bytes).map(Some).ok_or(Error::Funding)
    }
    fn retain_shape_credit(&mut self,credit:Option<sop_world::streaming::TemporaryCpu>){
        if let Some(mut credit)=credit{
            if let Some(current)=self.shape_credit.as_mut(){let bytes=credit.bytes();credit.move_bytes_to(current,bytes).expect("checked same-Cache Scene shape credit");}else{self.shape_credit=Some(credit);}
            self.limits.shape_bytes=NATIVE_R2_SHAPE_BYTES+self.supplementary_shape_bytes();
        }
    }
    fn reserved_r2_shapes(&self)->usize{
        if self.r2.is_some()||self.memory_profile==SceneMemoryProfile::NativeFullCityCache49&&self.r2_budget{r2::SHAPE_CAPACITY_BYTES}else{0}
    }
    fn trim_shape_credit(&mut self){
        if self.shape_credit.is_none(){return;}
        let need=self.status().shape_reservation_bytes.saturating_sub(NATIVE_R2_SHAPE_BYTES);
        let credit=self.shape_credit.as_mut().unwrap();
        debug_assert!(need<=credit.bytes());
        credit.shrink_to(need).expect("only genuinely retired Scene shape bytes refunded");
        self.limits.shape_bytes=NATIVE_R2_SHAPE_BYTES+need;
        if need==0{self.shape_credit=None;}
    }
    fn check_install(
        &self,
        epoch: u64,
        ticket: Ticket,
        cooked: &Cooked,
        backing: Option<
            &sop_world::streaming::ReplacementBacking<'_, sop_world::tile_job::PreparedTile>,
        >,
    ) -> Result<Option<usize>, Error> {
        self.check_install_with_limit(epoch,ticket,cooked,backing,self.limits.shape_bytes)
    }
    fn check_install_with_limit(
        &self,
        epoch: u64,
        ticket: Ticket,
        cooked: &Cooked,
        backing: Option<
            &sop_world::streaming::ReplacementBacking<'_, sop_world::tile_job::PreparedTile>,
        >,
        shape_limit:usize,
    ) -> Result<Option<usize>, Error> {
        self.check_epoch(epoch)?;
        // A cold required Source upgrade has no Scene ticket yet: its old
        // cache page has no IR, and publication deliberately defers expect(next).
        // Its checked cache capability replaces ONLY that expectation preflight.
        if ticket.tile != cooked.tile || (backing.is_none() && !self.expected.contains(&ticket)) {
            return Err(Error::StaleTicket);
        }
        if !Arc::ptr_eq(&self.map, &cooked.world.index) {
            return Err(Error::ForeignMap);
        }
        if let Some(backing) = backing {
            let payload = backing.old_payload();
            if backing.next() != ticket || backing.old().tile != ticket.tile {
                return Err(Error::StaleTicket);
            }
            if payload.source_digest != cooked.digest
                || !Arc::ptr_eq(&payload.world.index, &self.map)
            {
                return Err(Error::ForeignSource);
            }
        }
        let old = self
            .chunks
            .iter()
            .position(|c| c.ticket.tile == ticket.tile);
        if let Some(i) = old
            && self.chunks[i].digest != cooked.digest
        {
            return Err(Error::ForeignSource);
        }
        if let Some(source)=&cooked.world.shelters{source.bind_scene(&cooked.world,self.epoch).map_err(|_|Error::ForeignSource)?;}
        if let Some(i)=old{match(&self.chunks[i].world.shelters,&cooked.world.shelters){(Some(old),Some(new))=>new.transfer_runtime(old).map_err(|_|Error::ForeignSource)?,(Some(_),None)=>return Err(Error::ForeignSource),_=>{}}}
        let panes=self.chunks.iter().enumerate().filter(|(i,_)|Some(*i)!=old).map(|(_,c)|c.panes.len()).sum::<usize>()+cooked.panes.len();
        if panes>shelters::CAPACITY{tracing::error!(target:"sop_physics::install",?ticket,panes,limit=shelters::CAPACITY,"Source install pane capacity refused");return Err(Error::Limit);}
        if let Some(i) = old
            && let Some(trunks) = &self.trunks
        {
            trunks.check_replace(self.chunks[i].ticket, &cooked.world)?;
        }
        if let Some(i) = old
            && let Some(steps) = &self.doorsteps
        {
            steps.check_replace(self.chunks[i].ticket, &cooked.world, cooked.digest)?;
        }
        if let Some(i)=old&&let Some(b)=&self.benches{b.check_replace(self.chunks[i].ticket,&cooked.world,cooked.digest)?;}
        if old.is_none() && self.chunks.len() == self.limits.chunks {
            tracing::error!(target:"sop_physics::install",?ticket,chunks=self.chunks.len(),limit=self.limits.chunks,"Source install chunk capacity refused");
            return Err(Error::Limit);
        }
        let colliders=self
            .chunks
            .iter()
            .map(|c| c.colliders.len())
            .sum::<usize>()
            .checked_add(self.market_count()+self.trunks.as_ref().map_or(0, |t| t.count())+self.benches.as_ref().map_or(0,|b|b.count()))
            .and_then(|n| n.checked_add(self.doorsteps.as_ref().map_or(0, |s| s.count())))
            .ok_or(Error::Limit)?
            .checked_add(cooked.colliders.len());
        if colliders.is_none_or(|n| n > self.limits.colliders) {
            tracing::error!(target:"sop_physics::install",?ticket,?colliders,candidate=cooked.colliders.len(),trunks=self.trunks.as_ref().map_or(0,|t|t.count()),benches=self.benches.as_ref().map_or(0,|b|b.count()),limit=self.limits.colliders,"Source install collider capacity refused");
            return Err(Error::Limit);
        }
        let staged_old = if let Some(backing) = backing {
            if backing.next() != ticket {
                return Err(Error::StaleTicket);
            }
            let needed = cooked.staging_floor().ok_or(Error::Limit)?;
            if needed > backing.remaining_bytes() {
                tracing::error!(target:"sop_physics::install",?ticket,needed,remaining=backing.remaining_bytes(),converted=cooked.stats.converted_input_bytes,"Source install staging capacity refused");
                return Err(Error::Limit);
            }
            if let Some(i) = old {
                let prior = &self.chunks[i];
                let payload = backing.old_payload();
                if prior.ticket != backing.old()
                    || !Arc::ptr_eq(&prior.world, &payload.world)
                    || prior.digest != payload.source_digest
                {
                    return Err(Error::ForeignSource);
                }
                prior.bytes
            } else {
                0
            }
        } else {
            0
        };
        // Unbacked installs retain old/new overlap. A checked staging token
        // covers the candidate through synchronous old-collider destruction;
        // the final published Scene invoice remains inside the SAME cap.
        let shape=self
            .chunks
            .iter()
            .map(|c| c.bytes)
            .sum::<usize>()
            .checked_add(self.trunks.as_ref().map_or(0, |t| t.bytes())+self.benches.as_ref().map_or(0,|b|b.bytes()))
            .and_then(|b| b.checked_add(self.doorsteps.as_ref().map_or(0, |s| s.bytes())))
            .ok_or(Error::Limit)?
            .checked_sub(staged_old)
            .and_then(|b| b.checked_add(cooked.shape_bytes))
            .and_then(|b| b.checked_add(base_shape_capacity_bytes(self.limits)))
            .and_then(|b| b.checked_add(self.wire_pole_future_shape_bytes()))
            .and_then(|b| b.checked_add(self.player_air_hull.as_ref().map_or(0,|h|h.bytes())))
            .and_then(|b| {
                b.checked_add(self.reserved_r2_shapes())
            });
        if shape.is_none_or(|b| b > shape_limit) {
            tracing::error!(target:"sop_physics::install",?ticket,?shape,shape_limit,staged_old,candidate=cooked.shape_bytes,"Source install shape capacity refused");
            return Err(Error::Limit);
        }
        Ok(old)
    }
    fn commit_install(&mut self, ticket: Ticket, mut cooked: Cooked, old: Option<usize>) {
        // Even an empty static recipe can refine the real Ground owner.
        self.backend.source_changed();
        if let Some(i)=old&&let Some(b)=self.benches.as_mut(){b.replace(self.chunks[i].ticket,ticket,&cooked.world);}
        if let Some(i)=old && let Some(trunks)=self.trunks.as_mut(){
            trunks.replace(self.chunks[i].ticket,ticket,&cooked.world,&mut self.backend);
        }
        if let Some(i)=old{for p in &mut self.markets{if p.ticket==self.chunks[i].ticket{p.ticket=ticket;}}}
        if let Some(i)=old && let Some(steps)=self.doorsteps.as_mut(){steps.replace(self.chunks[i].ticket,ticket);}
        let mut colliders = Vec::with_capacity(cooked.colliders.len());
        let mut panes=Vec::with_capacity(cooked.panes.len());
        for row in cooked.panes.iter().filter(|r|r.collider_index.is_none()){panes.push(shelters::Record{pane:row.pane,handle:None,keepers:None,whole_bytes:0,keeper_bytes:0});}
        for (index,collider) in cooked.colliders.into_iter().enumerate() {
            let record=cooked.panes.iter_mut().find(|r|r.collider_index==Some(index));
            let collider=if let Some(row)=&record&&cooked.world.shelters.as_ref().unwrap().panes()[row.pane as usize].broken(){
                let row=record.unwrap();cooked.shape_bytes-=row.whole_bytes;row.whole_bytes=0;
                let collider=row.keepers.take().map(|shape|rapier3d_f64::prelude::ColliderBuilder::new(shape).friction(0.7).restitution(0.25).build());
                if collider.is_none(){panes.push(shelters::Record{pane:row.pane,handle:None,keepers:None,whole_bytes:0,keeper_bytes:row.keeper_bytes});continue;}collider.unwrap()
            }else{collider};
            let handle = self.backend.insert_static(collider);
            if let Some(row)=cooked.panes.iter_mut().find(|r|r.collider_index==Some(index)){panes.push(shelters::Record{pane:row.pane,handle:Some(handle),keepers:row.keepers.take(),whole_bytes:row.whole_bytes,keeper_bytes:row.keeper_bytes});}
            if self.r2.is_some() {
                let aabb = self.backend.world.colliders[handle].compute_aabb();
                self.backend.world.broad_phase.set_aabb(
                    &self.backend.world.integration_parameters,
                    handle,
                    aabb,
                );
            }
            colliders.push(handle);
        }
        let next = Chunk {
            fence_handle:colliders.iter().copied().find(|&h|self.backend.world.colliders[h].user_data==fences::TAG),
            panes,
            ticket,
            world: cooked.world,
            digest: cooked.digest,
            colliders,
            bytes: cooked.shape_bytes,
        };
        if let Some(i) = old {
            let prior = std::mem::replace(&mut self.chunks[i], next);
            for c in prior.colliders {
                self.backend.remove_static(c);
            }
        } else {
            self.chunks.push(next);
        }
    }
    pub fn matches_source(
        &self,
        ticket: Ticket,
        source: &sop_world::physics_source::Prepared,
    ) -> bool {
        self.expected.contains(&ticket)
            && self.chunks.iter().any(|c| {
                c.ticket == ticket
                    && c.digest == source.source_digest()
                    && Arc::ptr_eq(&c.world, source.world())
            })
    }
    fn base_prop_count(&self) -> usize {
        self.props.iter().filter(|p| match p.source {
            PropSource::Pole(..) | PropSource::Lamp(..) | PropSource::Sign(..) => false,
            PropSource::Bench(..) | PropSource::Board(..) => self.limits.props <= BASE_PROP_CAPACITY,
            _ => true,
        }).count()
    }
    fn base_prop_capacity(&self)->usize{BASE_PROP_CAPACITY.min(self.limits.props)}
    /// Real allocated vectors; host prepays the Native-only delta before construction.
    pub fn prop_record_capacity_bytes(props:usize)->Result<usize,Error>{
        if props==0||props>NATIVE_R2_PROP_CAPACITY{return Err(Error::Limit);}
        Ok(props*(std::mem::size_of::<Prop>()+std::mem::size_of::<Pose>()+std::mem::size_of::<Knock>()))
    }
    pub fn add_bin(&mut self, epoch: u64, seed: bins::Seed) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if !Arc::ptr_eq(&self.map, seed.map()) {
            return Err(Error::ForeignMap);
        }
        if !sop_world::native_bins::valid_row_id(seed.row()) { return Err(Error::Limit); }
        if self.props.iter().any(|p| p.row == Some(seed.row())) {
            return Err(Error::DuplicateProp);
        }
        if self.props.len() == self.limits.props || self.base_prop_count() == self.base_prop_capacity() {
            return Err(Error::Limit);
        }
        let receipt = seed.receipt();
        if self
            .catalogue
            .as_ref()
            .is_some_and(|c| !Arc::ptr_eq(c, receipt.catalogue()))
        {
            return Err(Error::ForeignSource);
        }
        if !self
            .chunks
            .iter()
            .any(|c| Arc::ptr_eq(&c.world, receipt.world()) && c.digest == receipt.source_digest())
        {
            return Err(Error::Support(receipt.tile()));
        }
        let source = sop_world::native_bins::RigidSource::from_receipt(receipt, seed.row())
            .map_err(|_| Error::ForeignSource)?;
        self.prepare_pins(Some(seed.centre()), None)?;
        self.admit_bin(source,seed.centre(),seed.rotation());
        self.refresh_poses()
    }
    fn admit_bin(&mut self,source:sop_world::native_bins::RigidSource,centre:[f64;3],rotation:[f64;4]){
        let body = self.backend.insert_bin(self.assets.half(), centre, rotation);
        self.catalogue.get_or_insert_with(||source.catalogue().clone());
        self.props.push(Prop {
            row: Some(source.row()),
            home: source.home(),
            digest: source.source_digest(),
            body,
            detached: false,
            heard_step: None,
            spills: 0, spill_level: None,
            pending_fixing: None,
            pending_fixing_by:None,
            source:PropSource::Bin(source),
        });
    }
    pub fn catalogue(&self) -> Option<&Arc<Catalogue>> {
        self.catalogue.as_ref()
    }
    /// Same tick post-solve centre and velocity, read only. The bounded
    /// detachment/landing receipt decides whether a spill actually occurred.
    pub fn note_spill_level(&mut self, row: u32, level: i32) {
        if let Some(prop) = self.props.iter_mut().find(|p| p.row == Some(row) && p.detached) {
            prop.spill_level.get_or_insert(level);
        }
    }
    pub fn bin_spill_motion(&self, row:u32)->Option<([f64;2],[f64;2],Option<i32>)>{
        let p=self.props.iter().find(|p|p.row==Some(row)&&p.detached&&(matches!(p.source,PropSource::Bin(_))||p.furniture_family().is_some_and(|f| f.castors()||f.bottles())))?;
        let (x,_)=self.backend.pose(p.body);
        let v=self.backend.velocity(p.body);
        Some(([x[0],-x[2]],[v[0],-v[2]],p.spill_level))
    }
    pub fn prop_source(&self, row: u32) -> Option<(TileId, [u8; 32])> {
        self.props
            .iter()
            .find(|p| p.row == Some(row))
            .map(|p| (p.home, p.digest))
    }
    /// Cold registration, before gameplay admission. No body allocation occurs
    /// in Step::run or a render frame; a changed shape requires a new owner.
    pub fn prepare_hatch(&mut self, epoch: u64, car: &sop_core::driving::Car) -> Result<(), Error> {
        self.prepare_legacy_hatch(epoch, car, LegacyHatchRole::DrivenPhysical)
    }
    pub fn prepare_legacy_hatch(
        &mut self,
        epoch: u64,
        car: &sop_core::driving::Car,
        role: LegacyHatchRole,
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        let half = legacy_hatch_half(car, role)?;
        if let Some((_, old)) = self.proxy {
            if old != half {
                return Err(Error::ForeignSource);
            }
        } else {
            self.proxy = Some((self.backend.insert_hatch_proxy(half), half));
        }
        Ok(())
    }
    pub fn prepare_step(
        &mut self,
        epoch: u64,
        proxy: Option<HatchProxy>,
    ) -> Result<Step<'_>, Error> {
        self.check_epoch(epoch)?;
        self.validate_step_sources()?;
        if self.r2.is_some() {
            return Err(Error::ForeignSource);
        }
        if self.fault {
            return Err(Error::Backend);
        }
        if self.steps == u64::MAX {
            return Err(Error::Limit);
        }
        if proxy
            .as_ref()
            .is_some_and(|p| p.epoch != epoch || self.proxy.is_none_or(|(_, h)| h != p.half))
        {
            return Err(Error::ForeignSource);
        }
        self.prepare_pins(None, proxy.as_ref())?;
        Ok(Step { scene: self, proxy })
    }
    fn prepare_pins(
        &mut self,
        extra: Option<[f64; 3]>,
        proxy: Option<&HatchProxy>,
    ) -> Result<(), Error> {
        self.prepare_pins_with_footprint(extra, proxy, None)
    }
    fn prepare_pins_with_footprint(
        &mut self,
        extra: Option<[f64; 3]>,
        proxy: Option<&HatchProxy>,
        physical: Option<pins::Footprint>,
    ) -> Result<(), Error> {
        self.prepare_pins_pair(extra,proxy,physical,None)
    }
    fn prepare_pins_pair(&mut self,extra:Option<[f64;3]>,proxy:Option<&HatchProxy>,
        physical:Option<pins::Footprint>,second:Option<pins::Footprint>)->Result<(),Error>{
        let radius = DVec3::from_array(self.assets.half()).length() + 1.;
        let props = self.props.iter().map(|p| {
            let (c, _) = self.backend.pose(p.body);
            let v = self.backend.velocity(p.body);
            let radius=p.bin().map_or_else(||match &p.source {PropSource::Board(w)=>w.upgrade().map_or(radius,|b|DVec3::from_array(b.half()).length()+1.),PropSource::Bench(w,_)=>w.upgrade().map_or(radius,|b|DVec3::from_array(b.half()).length()+1.),PropSource::Pole(w,_)=>w.upgrade().map_or(radius,|b|if p.detached{DVec3::from_array(b.half()).length()+1.}else{sop_world::tram_wires::POLE_R+1.}),PropSource::Lamp(w,_)=>w.upgrade().map_or(radius,|b|if p.detached{DVec3::from_array(b.half()).length()+1.}else{crate::native_lamp_post_source::RADIUS+1.}),PropSource::Sign(w,_)=>w.upgrade().map_or(radius,|b|DVec3::from_array(b.half()).length()+1.),_=>radius},|_|radius);
            let x = c[0];
            let y = -c[2];
            pins::Footprint {
                bounds: [
                    x - radius - v[0].abs() * DT,
                    y - radius - v[2].abs() * DT,
                    x + radius + v[0].abs() * DT,
                    y + radius + v[2].abs() * DT,
                ],
            }
        });
        let car = proxy.map(|p| {
            let a = p.from.position;
            let b = p.to.position;
            let r = DVec3::from_array(p.half).length() + 1.;
            pins::Footprint {
                bounds: [
                    a[0].min(b[0]) - r,
                    (-a[2]).min(-b[2]) - r,
                    a[0].max(b[0]) + r,
                    (-a[2]).max(-b[2]) + r,
                ],
            }
        });
        let extra = extra.map(|c| pins::Footprint {
            bounds: [c[0] - radius, -c[2] - radius, c[0] + radius, -c[2] + radius],
        });
        // The R1 car proxy and R2 planted return point are mutually
        // exclusive. Keep the existing five explicit footprint inputs.
        let shore=self.r2.as_ref().and_then(|r|r.shore_pin());
        if car.is_some() && shore.is_some(){return Err(Error::ForeignSource);}
        let car=car.or(shore);
        let trunks=self.trunks.iter().flat_map(|t|t.pins(&self.map));
        self.pins
            .prepare(&self.map, props.chain(extra).chain(car).chain(physical).chain(second).chain(trunks).chain(self.r2_ridden_footprints.iter().map_while(Option::as_ref).map(|(_,f)|*f)).chain(self.r2_rail_footprints.iter().map_while(Option::as_ref).copied()).chain(self.r2_walker_support))
            .map_err(|e| match e {
                pins::Error::ForeignMap => Error::ForeignMap,
                pins::Error::Limit => Error::Limit,
                pins::Error::Outside(p) => Error::Outside(p),
                _ => Error::Invalid,
            })?;
        for demand in self.pins.demands() {
            if !self
                .chunks
                .iter()
                .any(|c| c.ticket.tile == demand.tile && self.expected.contains(&c.ticket))
            {
                return Err(Error::Support(demand.tile));
            }
        }
        Ok(())
    }
    fn footprint_hits(&self, tile: TileId, f: &pins::Footprint) -> bool {
        let [x, y, u, v] = f.bounds;
        let Some(a) = self.pins.at([x, y]) else { return false };
        let Some(b) = self.pins.at([u, v]) else { return false };
        (a.0..=b.0).contains(&tile.0) && (a.1..=b.1).contains(&tile.1)
    }
    /// Diagnostic view of the actual swept vehicle bounds used by the last query.
    pub fn support_vehicles(&self, tile: TileId)
        -> impl Iterator<Item = sop_core::city_identity::CityActorId> + '_
    {
        self.r2_ridden_footprints.iter().flatten().filter_map(move |(id, f)|
            self.footprint_hits(tile, f).then_some(*id))
    }
    /// Overlapping physical owners of the current Source demand. Diagnostics
    /// only, never used to release or synthesize a collision page.
    pub fn support_owner_tiles(&self, owner: &str) -> Vec<TileId> {
        if owner == "doorstep" {
            return self.doorsteps.iter().flat_map(|s| s.demands()).map(|d| d.tile).collect();
        }
        self.pins.demands().filter_map(|d| {
            let hits = |f: &pins::Footprint| self.footprint_hits(d.tile, f);
            let owns = match owner {
                "vehicle" => self.support_vehicles(d.tile).next().is_some(),
                "rail_or_air" => self.r2_rail_footprints.iter().flatten().any(hits),
                "tree" => self.trunks.iter().flat_map(|t| t.pins(&self.map)).any(|f| hits(&f)),
                "walker" => self.r2_walker_support.as_ref().is_some_and(hits),
                _ => false,
            };
            owns.then_some(d.tile)
        }).collect()
    }
    pub fn support_demands(&self) -> impl Iterator<Item = Demand> + '_ {
        self.pins.demands().chain(self.doorsteps.iter().flat_map(|s|s.demands()))
    }
    pub fn retire(&mut self, epoch: u64, ticket: Ticket) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if self.pins.requires(ticket.tile)||self.doorsteps.as_ref().is_some_and(|s|s.requires(ticket.tile)) {
            return Err(Error::Pinned(ticket.tile));
        }
        if let Some(i) = self.chunks.iter().position(|c| c.ticket == ticket) {
            self.backend.source_changed();
            let c = self.chunks.swap_remove(i);
            for h in c.colliders {
                self.backend.remove_static(h);
            }
        }
        self.markets.retain(|p|{if p.ticket!=ticket{return true} for h in p.handles.into_iter().flatten(){self.backend.remove_static(h);}false});
        if let Some(b)=self.benches.as_mut(){b.retire(ticket,&mut self.backend);}
        if let Some(t)=self.trunks.as_mut(){t.retire_prepared(ticket);}
        self.expected.retain(|t| *t != ticket);
        self.trim_shape_credit();
        Ok(())
    }
    /// Tile worker row identities only. Read the current fixing directly,
    /// including foot kicks since the last presentation snapshot.
    pub fn detached_furniture_rows(&self,epoch:u64)->Result<impl Iterator<Item=u32> + '_,Error> {
        self.check_epoch(epoch)?;
        Ok(self.props.iter().filter(|p| p.detached && (p.is_bench() || p.bin().is_some()))
            .filter_map(|p|p.row))
    }
    pub fn poses(&self) -> &[Pose] {
        &self.poses
    }
    /// Stack-bounded borrowed producer proofs, with no self-reference, frame
    /// allocation or Arc clone. The whole packet validates before the consumer.
    pub fn with_render_poses<T>(
        &self,
        consume: impl FnOnce(&[sop_world::native_bins::RigidPose<'_>]) -> T,
    ) -> Result<T, Error> {
        let mut bins=self.props.iter().filter(|p|p.bin().is_some());
        if self.props.len()>self.limits.props || self.poses.len()>BASE_PROP_CAPACITY || bins.clone().count()!=self.poses.len() {return Err(Error::Backend);}
        let Some(first)=bins.next() else{return Ok(consume(&[]));};
        let first=first.bin().ok_or(Error::ForeignSource)?.pose(self.poses[0].model).map_err(|_|Error::Backend)?;
        let mut output=[first;32];
        for ((p,pose),slot) in self.props.iter().filter(|p|p.bin().is_some()).zip(&self.poses).zip(&mut output) {
            *slot=p.bin().ok_or(Error::ForeignSource)?.pose(pose.model).map_err(|_|Error::Backend)?;
        }
        Ok(consume(&output[..self.poses.len()]))
    }

    pub fn knocks(&self) -> &[Knock] {
        &self.knocks
    }
    pub fn steps(&self) -> u64 {
        self.steps
    }
    pub fn supplementary_shape_bytes(&self)->usize{self.shape_credit.as_ref().map_or(0,|p|p.bytes())}
    /// Diagnostic only; ordinary play and every new Scene start with timing off.
    pub fn set_solve_timing(&mut self,enabled:bool){self.backend.set_solve_timing(enabled);}
    fn static_colliders(&self) -> usize {
        self.market_count()+self.chunks.iter().map(|c| c.colliders.len()).sum::<usize>()
            + self.trunks.as_ref().map_or(0, |t| t.count())
            + self.doorsteps.as_ref().map_or(0, |s| s.count())
            + self.benches.as_ref().map_or(0, |b| b.count())
    }
    pub fn status(&self) -> Status {
        let owned_bytes = if self.r2.is_some() {
            r2::records_capacity_bytes(self.limits)
        } else {
            0
        } + std::mem::size_of::<Self>()
            + self.markets.capacity()*std::mem::size_of::<markets::Pitch>()
            + self.pins.owned_bytes()
            - std::mem::size_of::<pins::Pins>()
            + self.expected.capacity() * std::mem::size_of::<Ticket>()
            + self.chunks.capacity() * std::mem::size_of::<Chunk>()
            + self.props.capacity() * std::mem::size_of::<Prop>()
            + self.poses.capacity() * std::mem::size_of::<Pose>()
            + self.knocks.capacity() * std::mem::size_of::<Knock>()
            + std::mem::size_of::<boards::Batch>() // escaping drained receipt table; live table is in Self
            + std::mem::size_of::<shelters::Batch>()
            + std::mem::size_of::<wire_poles::Batch>()
            + std::mem::size_of::<lamp_posts::Batch>()
            + std::mem::size_of::<sign_posts::Batch>()
            + self.trunks.as_ref().map_or(0,|_|trunks::Trunks::records_bytes())
            + self.doorsteps.as_ref().map_or(0,|_|steps::Steps::records_bytes())
            + self.benches.as_ref().map_or(0,|b|b.records_bytes())
            + self
                .chunks
                .iter()
                .map(|c| {
                    c.colliders.capacity()*std::mem::size_of::<rapier3d_f64::prelude::ColliderHandle>()+c.panes.capacity()*std::mem::size_of::<shelters::Record>()
                })
                .sum::<usize>();
        let (solve_timing_enabled,solve_count,solve_ms)=self.backend.solve_timing();
        Status {
            solve_timing_enabled,solve_count,solve_ms,
            memory_profile:self.memory_profile,
            shape_limit_bytes:self.limits.shape_bytes,
            epoch: self.epoch,
            steps: self.steps,
            chunks: self.chunks.len(),
            chunk_limit:self.limits.chunks,
            prop_limit:self.limits.props,
            furniture_pool:self.limits.props,
            props: self.props.len(),
            static_colliders: self.static_colliders(),
            static_collider_limit: self.limits.colliders,
            detached: self.props.iter().filter(|p| p.detached).count(),
            sleeping: self
                .props
                .iter()
                .filter(|p| p.detached && self.backend.sleeping(p.body))
                .count(),
            fault: self.fault,
            owned_bytes,
            shape_reservation_bytes: self.wire_pole_future_shape_bytes() + self.chunks.iter().map(|c| c.bytes).sum::<usize>()
                + self.player_air_hull.as_ref().map_or(0,|h|h.bytes())
                + base_shape_capacity_bytes(self.limits)
                + self.trunks.as_ref().map_or(0,|t|t.bytes())
                + self.doorsteps.as_ref().map_or(0,|s|s.bytes())
                + self.benches.as_ref().map_or(0,|b|b.bytes())
                + self.reserved_r2_shapes(),
            backend_heap_bytes: None,
        }
    }
    fn check_epoch(&self, epoch: u64) -> Result<(), Error> {
        if epoch == self.epoch {
            Ok(())
        } else {
            Err(Error::Epoch)
        }
    }
    fn refresh_poses(&mut self) -> Result<(), Error> {
        self.poses.clear();
        for p in &self.props {
            if p.bin().is_none(){continue;}
            let Some(row)=p.row else {continue;};
            let (c, q) = self.backend.pose(p.body);
            self.poses.push(Pose {
                row,
                model: self.assets.model_pose(c, q).map_err(|_| Error::Backend)?,
                detached: p.detached,
                sleeping: self.backend.sleeping(p.body),
                linear_velocity: self.backend.velocity(p.body),
                angular_velocity: self.backend.angular_velocity(p.body),
                proxy_contact: self
                    .r2_body()
                    .or_else(|| self.proxy.map(|(p, _)| p))
                    .is_some_and(|proxy| self.backend.contact(proxy, p.body).is_some()),
            });
        }
        Ok(())
    }
}

/// Exclusive borrow prevents a collider install/retirement or a second call
/// between admission and the one fixed physics step. Dropping it does not step.
pub struct Step<'a> {
    scene: &'a mut Scene,
    proxy: Option<HatchProxy>,
}
impl Step<'_> {
    pub fn run(self) -> Result<(), Error> {
        let s = self.scene;
        s.knocks.clear();
        if let Some(p) = self.proxy {
            let handle = s.proxy.ok_or(Error::ForeignSource)?.0;
            s.backend.proxy(handle, p.from.pair(), p.to.pair());
            for prop in &mut s.props {
                if !prop.detached
                    && let Some(contact) = s
                        .backend
                        .standing_contact(handle, prop.body)
                        .map_err(|_| Error::Backend)?
                {
                    let speed = p.closing_speed(contact.point, contact.normal);
                    if speed>prop.tough() {
                        s.backend.detach(prop.body);
                        s.backend.car_spin(prop,speed)?;
                        prop.detached = true;
                        prop.heard_step=Some(s.steps+1);
                        if let Some(row)=prop.row {s.knocks.push(Knock {row,speed,point:contact.point,normal:contact.normal});}
                        else {boards::emit(&mut s.board_events,prop,speed*0.5,12.,contact.point,None)?;}
                    }
                }
            }
        } else if let Some((h, _)) = s.proxy {
            s.backend.disable_proxy(h);
        }
        benches::castor_grip(&mut s.backend,&s.props);
        s.backend.step();
        s.steps = s.steps.checked_add(1).ok_or(Error::Limit)?;
        if !s.backend.finite() {
            s.fault = true;
            return Err(Error::Backend);
        }
        s.refresh_poses()
    }
}

#[cfg(test)]
mod bus_service_tests;
#[cfg(test)]
mod tests {
    use super::*;
    include!("receipt_tests.rs");
    fn scene() -> Scene {
        let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"physics-owner-fixture","built":"primitive","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
        let assets = Arc::new(
            bins::Assets::prepare(Arc::new(
                sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
            ))
            .unwrap(),
        );
        Scene::new(1, index, assets, Limits::default()).unwrap()
    }
    #[test]
    fn shared_landmark_support_includes_sleeping_and_swept_colliders() {
        use rapier3d_f64::prelude::{ColliderBuilder, RigidBodyBuilder, Vector};
        let mut scene = scene();
        let body = scene.backend.world.insert(
            RigidBodyBuilder::dynamic().translation(Vector::new(10., 2., -10.)),
            ColliderBuilder::ball(0.5).mass(1.),
        ).0;
        scene.backend.world.bodies[body].sleep();
        let bounds = [10., 11.75, 8.5, 14.].map(|x| [[x, 1., -11.], [x + 0.1, 3., -9.]]);
        let map = scene.map.clone();
        let check = |scene: &Scene, expected: [bool; 4]| {
            let mut rows = bounds.map(|b| (b, true));
            scene.mark_landmark_support(1, &map, &mut rows).unwrap();
            assert_eq!(rows.map(|(_, hit)| hit), expected);
            for (bounds, (_, answer)) in bounds.into_iter().zip(rows) {
                assert_eq!(answer, scene.landmark_supported(1, &map, bounds, None).unwrap());
            }
        };
        check(&scene, [true, false, true, false]);
        scene.backend.world.bodies[body].set_linvel(Vector::new(60., 0., 0.), true);
        check(&scene, [true, true, true, false]);
        let mut rows = bounds.map(|b| (b, false));
        assert!(scene.mark_landmark_support(2, &map, &mut rows).is_err());
        rows[0].0[1][0] = f64::NAN;
        assert!(scene.mark_landmark_support(1, &map, &mut rows).is_err());
    }
    #[test]
    fn epochs_tickets_and_admitted_step_have_one_owner() {
        let mut scene = scene();
        let ticket = Ticket {
            tile: TileId(0, 0),
            generation: 2,
        };
        assert_eq!(scene.expect(2, ticket), Err(Error::Epoch));
        assert!(scene.expected.is_empty());
        scene.expect(1, ticket).unwrap();
        assert_eq!(
            scene.expect(
                1,
                Ticket {
                    generation: 1,
                    ..ticket
                }
            ),
            Err(Error::StaleTicket)
        );
        assert_eq!(scene.expected, [ticket]);
        assert!(matches!(scene.prepare_step(2, None), Err(Error::Epoch)));
        {
            let _unstepped = scene.prepare_step(1, None).unwrap();
        }
        assert_eq!(scene.steps(), 0);
        scene.prepare_step(1, None).unwrap().run().unwrap();
        assert_eq!(scene.steps(), 1);
        assert_eq!(scene.status().backend_heap_bytes, None);
    }
    #[test]
    fn explicit_proxy_refuses_nonphysical_and_nonrigid_inputs() {
        let mut car = sop_core::driving::Car::new(0., 0., 0.);
        car.physical = None;
        let model = DMat4::IDENTITY.to_cols_array_2d();
        assert!(matches!(
            HatchProxy::from_car(1, &car, model, model),
            Err(Error::Invalid)
        ));
        assert!(
            HatchProxy::from_legacy_car(1, &car, LegacyHatchRole::NullControl, model, model)
                .is_ok()
        );
        assert!(matches!(
            HatchProxy::from_legacy_car(1, &car, LegacyHatchRole::DrivenPhysical, model, model),
            Err(Error::Invalid)
        ));
        let foreign = sop_core::driving::Car::from_profile(
            sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Sedan, None).unwrap(),
            0.,
            0.,
            0.,
        )
        .unwrap();
        assert!(
            HatchProxy::from_legacy_car(1, &foreign, LegacyHatchRole::NullControl, model, model)
                .is_err()
        );
        let mut shear = DMat4::IDENTITY;
        shear.x_axis.y = 0.1;
        assert!(matches!(
            RigidPose::from_matrix(shear.to_cols_array_2d()),
            Err(Error::Invalid)
        ));
        let m = DMat4::from_rotation_translation(
            DQuat::from_rotation_y(0.7),
            DVec3::new(34000., 100., -26000.),
        );
        let pose = RigidPose::from_matrix(m.to_cols_array_2d()).unwrap();
        assert_eq!(pose.position, m.w_axis.truncate().to_array());
    }
    #[test]
    fn proxy_impact_uses_the_contact_point_including_rotation() {
        let rigid = RigidPose {
            position: [0., 0., 0.],
            rotation: [0., 0., 0., 1.],
        };
        let proxy = HatchProxy {
            epoch: 1,
            from: rigid,
            to: rigid,
            half: [1.; 3],
            velocity: [2., 0., 0.],
            angular: [0., 1., 0.],
        };
        assert_eq!(proxy.closing_speed([0., 0., 1.], [1., 0., 0.]), 3.);
        assert!(bins::detaches(
            proxy.closing_speed([0., 0., 1.], [1., 0., 0.])
        ));
        assert!(!bins::detaches(
            proxy.closing_speed([0., 0., 0.], [1., 0., 0.])
        ));
    }
}
