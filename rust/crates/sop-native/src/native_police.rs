//! Actual Source police owners. The shared car mover/contact passes retain
//! sole motion authority; this module owns policy, leases and ordinary inputs.
use crate::{
    native_crowd::NativeCrowd,
    native_motion::{self, HostBodies},
    native_police_assets::Assets,
    native_police_routes,
    native_traffic::NativeTraffic,
    navigation::Navigation,
};
use sop_core::{
    arrest::Officer as Actor,
    city_identity::{ActorLease, CityActorId, CityIds},
    driving::{Car, Controls},
    network::{DriveGraphIdentity, GraphMemory, NetworkError, Point},
    play::{Ground, native_car},
    police::{self, Crime, CrimeResult, Follower, FootState, Target, Wanted, Way},
    presentation::{self, Transform},
    support::Support,
    traffic::{CityVehicle, SpawnCandidate, SpawnKind, SpawnOutcome, SpawnSampler},
    vehicle::RoadConditions,
};
use sop_world::{models::avatar::AvatarController, streaming::Coverage};
use std::sync::Arc;

#[path = "native_police_bodies.rs"]
mod bodies;
pub use bodies::Bodies;
#[path = "native_police_people.rs"]
mod people;
#[allow(
    unused_imports,
    reason = "Actual external person owner also serves focused path-imported carriers"
)]
pub use people::ContactOwner;
#[cfg(feature="rapier-physics")]
#[path="native_police_rigid_effects.rs"]
pub(crate) mod rigid_effects;
#[path="native_police_support.rs"]
pub(crate) mod sight;
use sight::{clear,sight_support};
#[path = "native_police_contacts.rs"]
mod contacts;
#[allow(
    unused_imports,
    reason = "Actual inline contact owner also serves focused path-imported carriers"
)]
pub use contacts::PairInput;
#[path = "native_police_arrest.rs"]
pub mod arrest;
#[allow(clippy::duplicate_mod,dead_code,reason="Actual police ceilings also derive the local same-Scene contact envelope")]
#[path="native_contact_capacity.rs"]
mod contact_capacity;
pub const MAX_CARS: usize = contact_capacity::POLICE_CARS;
const _:()=assert!(sop_render::minimap::MAX_DOTS>contact_capacity::CITY_CAR_BODIES);
pub const MAX_OFFICERS: usize = contact_capacity::OFFICERS;
pub const MAX_SUPPORTED_STARS: u8 = 3;
#[path="native_police_air.rs"]
pub(crate) mod air;
#[path="native_police_response.rs"]mod response;
#[path="native_police_source_capacity.rs"]mod source_capacity;
#[path="native_police_birth.rs"]mod birth;
#[cfg(feature="rapier-physics")]
#[path="native_police_source_birth.rs"]pub(crate) mod source_birth_clearance;
#[path="native_police_take_choice.rs"]mod take_choice;
pub use take_choice::TakeChoice;
#[path="native_police_target.rs"]mod target;
pub use target::target_body;
struct AirPrefix{epoch:u32,stamp:u64,dt:f64,target:Target,policy:police::Step,guns:police::GunDifficulty}
struct CarPrefix{epoch:u32,stamp:u64,dt:f64,target:Target,policy:police::Step,guns:police::GunDifficulty,conditions:RoadConditions,index:usize,prepared:bool,target_height:f64,shot:Option<(CityActorId,police::Shot)>}
#[derive(Clone,Copy,PartialEq,Eq)]
enum EarlyStage{Patrol,Wanted,Enlist,Send,Spawn,Trim}
#[derive(Clone, Copy)]
struct Dispatch {
    seconds: f64,
    // At most one placement batch can yield to streaming. An outstanding
    // response then regains the usual mandatory support path.
    deferred: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum StreetSearch {
    RetryLater,
    PreferReady,
    Wait,
}
type UnreadyChaser = (sop_core::traffic::PoliceConstructor, Option<Point>);
impl StreetSearch {
    fn stop_on_missing(self, first: &mut Option<UnreadyChaser>, proposal: UnreadyChaser) -> bool {
        if self != Self::RetryLater { first.get_or_insert(proposal); }
        self == Self::Wait
    }
}
impl Dispatch {
    fn new(seconds: f64) -> Self {
        Self { seconds, deferred: false }
    }
    fn due(&mut self, dt: f64) -> bool {
        self.seconds -= dt;
        if self.seconds >= 0. {
            return false;
        }
        self.seconds = 1.5;
        true
    }

    fn search(self, retained: bool) -> StreetSearch {
        if retained { StreetSearch::Wait }
        else if self.deferred { StreetSearch::PreferReady }
        else { StreetSearch::RetryLater }
    }
}
#[test]
fn chaser_retry_retains_only_the_first_unready_constructor() {
    let graph = sop_core::network::DriveGraph::default();
    let proposal = |x| {
        let placed = sop_core::police::roadblock::Placed { point: [x, 3.], heading: 0. };
        let car = sop_core::traffic::PoliceConstructor::at_roadblock(&graph, placed, &mut || 0.2).unwrap();
        (car, Some([x, 4.]))
    };
    let mut first = None;
    assert!(!StreetSearch::RetryLater.stop_on_missing(&mut first, proposal(1.)));
    assert!(first.is_none());
    for x in 2..=30 {
        assert!(!StreetSearch::PreferReady.stop_on_missing(&mut first, proposal(x as f64)));
    }
    let pending = first.take().unwrap();
    assert_eq!(pending.0.car().x, 2.);
    assert_eq!(pending.1, Some([2., 4.]));
    assert!(StreetSearch::Wait.stop_on_missing(&mut first, pending));
    assert_eq!(first.unwrap().0.car().x, 2.);
}
#[test]
fn chaser_placement_retries_once_without_restarting_an_existing_dispatch() {
    let mut timer = Dispatch::new(0.01);
    assert!(!timer.due(0.01));
    assert!(timer.due(1. / 60.));
    assert_eq!(timer.search(false), StreetSearch::RetryLater);
    assert_eq!(timer.search(true), StreetSearch::Wait);
    timer.deferred = true;
    assert_eq!(timer.seconds, 1.5);
    for _ in 0..48 {
        assert!(!timer.due(1. / 32.));
    }
    assert!(timer.due(1. / 60.));
    assert_eq!(timer.search(false), StreetSearch::PreferReady);
    assert_eq!(timer.search(true), StreetSearch::Wait);
}
struct EarlyPrefix{epoch:u32,stamp:u64,dt:f64,target:Target,guns:police::GunDifficulty,conditions:RoadConditions,stage:EarlyStage,policy:Option<police::Step>,chasing:usize,want:usize}
struct OfficerPrefix{epoch:u32,stamp:u64,dt:f64,target:Target,policy:police::Step,guns:police::GunDifficulty,index:usize,target_key:Option<native_motion::Key>,shot:Option<(CityActorId,police::Shot)>}
#[derive(Clone,Copy)]
pub enum Effect{Busted{person:CityActorId,tackled:bool},Shot{person:CityActorId,shot:police::Shot},CarShot{car:CityActorId,shot:police::Shot}}
/// Real renderer/aggregate-capacity proof. No public bool can admit an officer.
pub trait Pictures {
    fn preflight(&self, assets: &Assets, additional_people: usize) -> Result<(), NetworkError>;
    fn air(&self,_assets:&Assets,_capacity:usize)->bool{false}
    /// Only the actual funded full-Source picture/Scene adapter can opt in.
    /// Historical Native sixteen/eight callers retain their existing contract.
    fn source_room(&self,_assets:&Assets,_ids:&CityIds)->Result<(),NetworkError>{Err(NetworkError::Invalid("full Source Police picture admission unavailable"))}
}
/// Actual map visibility and complete local collision coverage. A missing
/// rectangle must refuse, never turn a missing collision cell into empty space.
/// Actual pending sole-solve receipt, separate from the retained Source generation.
#[derive(Clone,Copy)]
pub struct BirthFrame{epoch:u32,sequence:u64}
impl BirthFrame{pub(crate) fn scope(self)->(u64,u64){(u64::from(self.epoch),self.sequence)}pub(crate) fn marker(self)->(u32,u64){(self.epoch,self.sequence)}}
pub trait Environment {
    type World: Ground;
    fn birth_frame(&self,_source:(u32,u64))->Result<BirthFrame,NetworkError>{Err(NetworkError::Invalid("full Source Police sealed birth frame unavailable"))}
    fn world(&self) -> &Self::World;
    fn air_height(&self,_point:Point)->Result<Option<f64>,NetworkError>{Ok(None)}
    /// Full-mode births query the SAME sealed sole-solve Scene and all actual
    /// swept peers. None requests real geometry; false is genuine occupancy.
    /// Historical Native admission never calls this default Missing result.
    fn source_birth<H:HostBodies>(&self,car:&Car,_support:&Support,_id:Option<CityActorId>,_scope:(u32,u64),_peers:BirthPeers<'_,H>)->Result<BirthReady,NetworkError>{Ok(BirthReady::Missing([car.x,car.y]))}
    fn track_near(&self,_point:Point,_radius:f64)->Result<Option<bool>,NetworkError>{Ok(None)}
    fn offscreen(&self, point: Point) -> bool;
    fn foot_scope(&self, from: Point, to: Point) -> Result<(), NetworkError>;
    fn red_against(&self, point: Point, heading: f64, far: f64) -> Result<bool, NetworkError>;
}
#[cfg_attr(not(target_arch="wasm32"),allow(dead_code,reason="Historical Native mode does not admit post-solve Source births; the full browser sealed Scene provider constructs all outcomes"))]
pub enum BirthReady{Missing(Point),Blocked,Ready}
#[cfg_attr(not(target_arch="wasm32"),allow(dead_code,reason="Borrowed full-source birth capability; historical Native mode retains its existing admission and does not inspect these browser peers"))]
pub struct BirthPeers<'a,H:HostBodies>{pub traffic:&'a NativeTraffic,pub motion:&'a native_motion::NativeMotion,pub bodies:&'a H,pub police:&'a [Chase],pub staged:&'a [Option<&'a CityVehicle>]}
pub struct Frame<'a, E: Environment, H: HostBodies> {
    pub epoch:u32,
    pub guns:police::GunDifficulty,
    pub mass:&'a mut dyn FnMut(police::roadblock::MassEffect,&Car)->Result<(),NetworkError>,
    pub retirement:Option<&'a crate::native_traffic::SourceRetirement<'a>>,
    pub environment: &'a E,
    pub bodies: &'a mut H,
    pub navigation: &'a Navigation,
    pub coverage: &'a Coverage,
    pub crowd: &'a mut NativeCrowd,
    pub target: Target,
    pub dt: f64,
    pub stamp: u64,
    pub dim: f64,
    pub conditions: RoadConditions,
    /// Actual other owners' still-required ejection/person capacity.
    pub protected_ids: usize,
}
pub struct Chase {
    pub pit: police::PitPolicy,
    pub vehicle: CityVehicle,
    #[cfg(feature="rapier-physics")]
    pub(crate) r2_controls:contact_capacity::PoliceControls,
    pub follower: Follower,
    path: Option<Way>,
    look: Option<police::Look>,
    pub block:Option<police::roadblock::Key>,
    cut:Option<Point>,
    side:Option<f64>,
    reload:Option<f64>,
    pub crew: bool,
    pub calm: bool,
    pub wrecked: bool,
    passing: bool,
    block_loose: bool,
    pub halt: bool,
    pub held: bool,
    /// Full-mode constructor pose awaits the next actual supported sole solve.
    /// No external-motion receipt is manufactured for its birth frame.
    source_birth:Option<(u32,u64)>,
    pub transform: Transform,
}
impl Chase {
    /// police.ts chasing is narrower than lit. A stationary block still
    /// occupies the street but does not ask Traffic to yield to a pursuit.
    pub(crate) fn chasing(&self) -> bool {
        !self.calm && !self.wrecked && self.block.is_none()
    }
    pub fn driven(&self) -> bool {
        !self.block_loose && self.vehicle.car.service_driven(self.wrecked)
    }
}
pub struct Officer {
    lease: ActorLease,
    pub actor: Actor,
    pub state: FootState,
    pub support: Support,
    pub car: CityActorId,
    pub held: bool,
    pub controller: AvatarController,
    #[cfg(feature="rapier-physics")]
    pub(crate) r2_bounds: Option<Box<r2_bounds::Cache>>,
}
#[cfg(feature="rapier-physics")]
#[path="native_police_r2_bounds.rs"]
pub(crate) mod r2_bounds;
impl Officer {
    pub fn id(&self) -> CityActorId {
        self.lease.id()
    }
    pub fn avatar_id(&self) -> u64 {
        self.state.snapshot(&self.actor).ordinal
    }
    pub fn role(&self) -> usize {
        (self.avatar_id() % 2) as usize
    }
}
struct Crew {
    car: CityActorId,
    lease: ActorLease,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    Patrol {
        car: CityActorId,
    },
    Enlisted {
        car: CityActorId,
    },
    OfficerOut {
        car: CityActorId,
        person: CityActorId,
    },
    OfficerReturned {
        car: CityActorId,
        person: CityActorId,
    },
    Busted {
        person: CityActorId,
        tackled: bool,
    },
    Shot { person:CityActorId, shot:police::Shot },
    CarShot { car:CityActorId, shot:police::Shot },
    Retired {
        car: CityActorId,
    },
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Notice {
    pub sequence: u64,
    pub stamp: Option<u64>,
    pub crime: Option<Crime>,
    pub result: Option<CrimeResult>,
    pub point: Point,
    pub heat: f64,
}
pub struct State {
    response_stars:u8,
    pub(crate) tracers:police::Tracers,
    pub(crate) air:Option<Box<air::State>>,
    air_credit:Option<AirPrefix>,
    officer_credit:Option<OfficerPrefix>,
    air_random:u32,
    response_credit:Option<response::Prefix>,
    block:Option<police::roadblock::Block>,
    block_t:f64,block_serial:u32,cut_t:f64,
    response_demand:Option<Point>,
    response_wait:Option<&'static str>,
    notice: Option<Notice>,
    notice_sequence: u64,
    owner: DriveGraphIdentity,
    traffic_owner: Arc<()>,
    motion_owner: native_motion::ReturnOwner,
    ids: CityIds,
    assets: Arc<Assets>,
    pub wanted: Wanted,
    routes: native_police_routes::State,
    cars: Vec<Chase>,
    pub(crate) retired_logical: Vec<crate::native_player_vehicle::Retired>,
    officers: Vec<Officer>,
    #[cfg(feature="rapier-physics")]
    pub(crate) r2_people: crate::native_crowd::rigid_contacts::Frame,
    #[cfg(feature="rapier-physics")]
    pub(crate) r2_retired:[Option<native_motion::Key>;2],
    #[cfg(feature="rapier-physics")]
    r2_movers:contact_capacity::PoliceMoverStamp,
    crew: Vec<Crew>,
    controllers: [Vec<AvatarController>; 2],
    pending: Option<SpawnCandidate>,
    pending_chaser: Option<(sop_core::traffic::PoliceConstructor, usize)>,
    spawn_t: f64,
    send_t: Option<Dispatch>,
    search: police::Search,
    ordinal: u64,
    last_stamp: Option<u64>,
    arresting: bool,
    events: Vec<Event>,
    fault: Option<NetworkError>,
    hold: Option<NetworkError>,
    target: Option<Target>,
    _memory: GraphMemory,
    // Drop cars/officers/controllers before their optional full-Source storage
    // permits. None preserves the historical Native sixteen/eight contract.
    source_storage:Option<Box<source_capacity::Storage>>,
}
fn sample(random: &mut impl FnMut() -> f64) -> Result<f64, NetworkError> {
    let n = random();
    if n.is_finite() && (0. ..1.).contains(&n) {
        Ok(n)
    } else {
        Err(NetworkError::Invalid("police shared random"))
    }
}
// Missing navigation uses the existing no-route steering path and replan
// timer. Keep limits, invalid owners, ground and contact failures strict.
fn optional_way<T>(result: Result<Option<T>, NetworkError>) -> Result<Option<T>, NetworkError> {
    match result {
        Err(NetworkError::Invalid("police street receipts unavailable" | "police path receipts unavailable")) => Ok(None),
        other => other,
    }
}
#[test]
fn unavailable_route_can_retry_without_swallowing_contact_or_budget_errors() {
    assert_eq!(optional_way::<u8>(Err(NetworkError::Invalid("police path receipts unavailable"))).unwrap(), None);
    assert_eq!(optional_way(Ok(Some(7))).unwrap(), Some(7));
    assert!(optional_way::<u8>(Err(NetworkError::Invalid("PIT collision support unavailable"))).is_err());
    assert!(optional_way::<u8>(Err(NetworkError::Limit("police path"))).is_err());
}
fn unavailable(error: NetworkError) -> bool {
    matches!(
        error,
        NetworkError::Invalid(
            "police street receipts unavailable"
                | "police path receipts unavailable"
                | "police candidate receipts unavailable"
                | "police sight support unavailable"
                | "actual police signal gathering unavailable"
                | "PIT collision support unavailable"
        )
    )
}
fn motion_error(e: native_car::Error) -> NetworkError {
    match e {
        native_car::Error::Unready => NetworkError::Invalid("police body support unavailable"),
        _ => NetworkError::Invalid("police native car step"),
    }
}
fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn blocked(world: &impl Ground, point: Point) -> Result<bool, NetworkError> {
    for [x, y] in sop_core::police::foot_samples(point) {
        if world.outside_coverage(x, y) { return Ok(true); }
        if !world.ready(x, y) {
            return Err(NetworkError::Invalid(
                "officer collision support unavailable",
            ));
        }
        if world.grid_at(x, y) != 0 {
            return Ok(true);
        }
    }
    Ok(false)
}
fn body_at(
    traffic: &NativeTraffic,
    point: Point,
    r: f64,
    skip: Option<CityActorId>,
) -> Result<bool, NetworkError> {
    let mut hit = false;
    traffic.frozen_body_circles(point, r + 3., &mut |key, o| {
        if !matches!(key,crate::native_traffic::BodyKey::City(id) if Some(id)==skip) {
            hit |= distance([o.x, o.y], point) < o.r + r;
        }
        Ok(())
    })?;
    Ok(hit)
}
fn source_car_referenced(crew:&[Crew],officers:&[Officer],id:CityActorId)->bool{officers.iter().any(|o|o.car==id)||crew.iter().any(|c|c.car==id)}
impl State {
    pub(crate) fn with_r2_response(mut self,enabled:bool)->Self{self.response_stars=if cfg!(feature="rapier-physics")&&enabled{MAX_SUPPORTED_STARS}else{2};self}
    /// Full original owner ceiling, independent of global ID namespace size.
    /// Policy/routes/air own their existing separate Graph permits. Controllers
    /// move between these two pools and the same eight Officer records.
    pub(crate) fn owner_capacity_bytes() -> usize {
        #[cfg(feature = "rapier-physics")]
        let skin = MAX_OFFICERS * (std::mem::size_of::<r2_bounds::Cache>() + 2 * std::mem::size_of::<usize>());
        #[cfg(not(feature = "rapier-physics"))]
        let skin = 0;
        std::mem::size_of::<Self>()
            + 2 * MAX_OFFICERS * sop_world::models::avatar::PreparedAvatar::CONTROLLER_BYTES
            + MAX_CARS * std::mem::size_of::<Chase>()
            + MAX_OFFICERS * (std::mem::size_of::<Officer>() + std::mem::size_of::<Crew>())
            + 1024 * (std::mem::size_of::<Event>() + std::mem::size_of::<crate::native_player_vehicle::Retired>())
            + skin
    }
    pub fn new(nav:&Navigation,traffic:&NativeTraffic,motion:&native_motion::NativeMotion,assets:Arc<Assets>,heat:f64)->Result<Self,NetworkError>{
        Self::new_inner(nav,traffic,motion,assets,heat,&mut None,false,None)
    }
    /// Sole Wanted transfer: every failure leaves the supplied owner in place.
    /// The full source adapter must already own its models/Scene/primary room;
    /// the seed belongs to Helicopters' independent Math.random stream.
    #[cfg_attr(not(target_arch="wasm32"),allow(dead_code,reason="Full Source browser host uses this constructor; historical Native opt-in awaits whole five-star qualification"))]
    pub fn new_source(nav:&Navigation,traffic:&NativeTraffic,motion:&native_motion::NativeMotion,assets:Arc<Assets>,supplied:&mut Option<Wanted>,air_seed:u32,pictures:&impl Pictures)->Result<Self,NetworkError>{
        if !cfg!(feature="rapier-physics"){return Err(NetworkError::Invalid("full Source Police requires actual Physical Scene capability"));}
        pictures.source_room(&assets,traffic.police_ids())?;
        let heat=supplied.as_ref().ok_or(NetworkError::Invalid("sole Source Wanted owner absent"))?.heat();
        Self::new_inner(nav,traffic,motion,assets,heat,supplied,true,Some(air_seed))
    }
    #[allow(clippy::too_many_arguments,reason="Historical and funded full-Source construction share one allocation/owner implementation")]
    fn new_inner(nav:&Navigation,traffic:&NativeTraffic,motion:&native_motion::NativeMotion,assets:Arc<Assets>,heat:f64,supplied:&mut Option<Wanted>,full:bool,air_seed:Option<u32>)->Result<Self,NetworkError>{
        // Reserve the entire bounded owner/presentation staging BEFORE making
        // any controller or actor allocation. Individual actual avatar bytes
        // are checked too; no per-step heap growth is permitted.
        let ids = traffic.police_ids().clone();
        let source_storage=if full{Some(source_capacity::Storage::new(nav.drive.budget(),ids.capacity())?)}else{None};
        // Historical events keep their original prepaid bank. Full Source
        // grows its actual event obligations under Storage before any event,
        // so a replaced buffer can release its own old credit exactly.
        let event_capacity=if full{0}else{1024};
        let retired_capacity=if full{0}else{1024};
        let ceiling = if full{std::mem::size_of::<Self>()+retired_capacity*std::mem::size_of::<crate::native_player_vehicle::Retired>()+event_capacity*std::mem::size_of::<Event>()}else{Self::owner_capacity_bytes()};
        if ceiling > 16 * 1024 * 1024 {
            return Err(NetworkError::Limit("police role controller preallocation"));
        }
        let memory = nav.drive.budget().reserve_memory(ceiling)?;
        // Either Source ordinal may be the next actual officer. Reserve both
        // role pools before any future crew lease; total logical officers stays8.
        let initial_officers=if full{0}else{MAX_OFFICERS};
        let initial_cars=if full{0}else{MAX_CARS};
        let mut controllers = [Vec::with_capacity(initial_officers), Vec::with_capacity(initial_officers)];
        for (role, pool) in controllers.iter_mut().enumerate() {
            for _ in 0..initial_officers {
                pool.push(assets.role(role).civilian_controller(0, 0)
                    .map_err(|_| NetworkError::Invalid("actual police uniform controller"))?);
            }
        }
        let bytes = controllers
            .iter()
            .flatten()
            .map(AvatarController::retained_bytes)
            .sum::<usize>()
            + std::mem::size_of::<Self>()
            + initial_cars * std::mem::size_of::<Chase>()
            + initial_officers * (std::mem::size_of::<Officer>() + std::mem::size_of::<Crew>())
            + event_capacity*std::mem::size_of::<Event>()+retired_capacity*std::mem::size_of::<crate::native_player_vehicle::Retired>();
        if bytes > ceiling {
            return Err(NetworkError::Limit("police retained owner bytes"));
        }
        // Complete every fallible allocation before moving the sole supplied
        // Wanted. On refusal the caller receives its unchanged owner back.
        let routes=native_police_routes::State::new(nav)?;
        let search=if full{police::Search::new_source(nav.drive.budget())?}else{police::Search::new(nav.drive.budget())?};
        let wanted=match supplied.take(){Some(w)=>w,None=>Wanted::new(nav.drive.budget(),heat)?};
        Ok(Self {
            response_stars:if full{5}else{2},
            tracers:Default::default(),
            response_credit:None,block:None,block_t:4.,block_serial:0,cut_t:0.,response_demand:None,response_wait:None,
            air:None,air_credit:None,officer_credit:None,
            air_random:air_seed.unwrap_or_else(||std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0x9e3779b9,|d|d.subsec_nanos().wrapping_add(0x9e3779b9))).max(1),
            notice: None,
            notice_sequence: 0,
            owner: nav.drive.identity(),
            traffic_owner: traffic.police_owner().clone(),
            motion_owner: motion.source_owner(),
            ids,
            assets,
            wanted,
            routes,
            cars: Vec::with_capacity(initial_cars),
            retired_logical: Vec::with_capacity(retired_capacity),
            officers: Vec::with_capacity(initial_officers),
            #[cfg(feature="rapier-physics")]
            r2_people: Default::default(),
            #[cfg(feature="rapier-physics")]
            r2_retired:[None;2],
            #[cfg(feature="rapier-physics")]
            r2_movers:None,
            crew: Vec::with_capacity(initial_officers),
            controllers,
            pending: None,
            pending_chaser: None,
            spawn_t: 0.,
            send_t: None,
            search,
            ordinal: 0,
            last_stamp: None,
            arresting: false,
            events: Vec::with_capacity(event_capacity),
            fault: None,
            hold: None,
            target: None,
            _memory: memory,
            source_storage,
        })
    }
    pub(crate) fn last_notice(&self)->Option<Notice>{self.notice}
    pub fn status(&self, traffic: &NativeTraffic) -> serde_json::Value {
        #[allow(unused_mut,reason="Actual R2 diagnostics are appended only in the opt-in build")]
        let mut status=serde_json::json!({"profile":if self.response_stars==3{"native_known_three_star_police"}else{"native_known_two_star_police"},"max_supported_stars":self.response_stars,"last_notice":self.notice,"routing":self.routes.status(),"heat":self.wanted.heat(),"stars":self.wanted.stars(),"seen":self.wanted.seen(),"known":self.wanted.known(),"headed":self.wanted.headed(),"lose":self.wanted.lose(),"speed_limit":self.wanted.speed_limit(),"reports":self.wanted.reports(),"arresting":self.arresting,"stamp":self.last_stamp,"fault":self.fault().map(|e|format!("{e:?}")),"hold":self.hold().map(|e|format!("{e:?}")),"patrols":traffic.agents().iter().map(|a|a.vehicle()).filter_map(|v|v.police_body_key().map(|key|serde_json::json!({"id":v.id(),"key":key,"x":v.car.x,"y":v.car.y,"h":v.car.h,"speed":v.car.speed(),"damage":v.car.damage,"level":v.support.level,"gz":v.support.height,"entry_geometry":v.car.interaction_geometry}))).collect::<Vec<_>>(),"cars":self.cars.iter().map(|c|serde_json::json!({"id":c.vehicle.id(),"key":c.vehicle.police_body_key(),"x":c.vehicle.car.x,"y":c.vehicle.car.y,"h":c.vehicle.car.h,"speed":c.vehicle.car.speed(),"damage":c.vehicle.car.damage,"level":c.vehicle.support.level,"gz":c.vehicle.support.height,"crew":c.crew,"calm":c.calm,"wrecked":c.wrecked,"halt":c.halt,"held":c.held,"follower":c.follower,"pit":c.pit,"block":c.block,"cut":c.cut,"effective_mass":c.vehicle.car.mass(),"entry_geometry":c.vehicle.car.interaction_geometry})).collect::<Vec<_>>(),"officers":self.officers.iter().map(|o|{let mut status=serde_json::json!({"id":o.id(),"car":o.car,"point":o.actor.point,"h":o.actor.heading,"velocity":o.actor.velocity,"led":o.actor.led,"animation":o.actor.animation,"out":o.state.out,"down":o.state.down,"back":o.state.back,"door":o.state.door,"grip":o.state.grip(),"diving":o.state.diving(),"held":o.held,"post":o.state.post(),"level":o.support.level,"gz":o.support.height,"look":{"hex":[0x1f3a68,0x1a2438,0xe3b99a,0x15233f],"sleeves":true}});status["avatar_id"]=o.avatar_id().into();status["uniform_role"]=o.role().into();status}).collect::<Vec<_>>(),"reserved_officers":self.crew.len(),"actor_obligations":self.actor_obligations(),"officer_capacity":MAX_OFFICERS,"car_capacity":MAX_CARS,"events":self.events,"missing":["four_plus_star_response","car_shooting","developer_pistol_compatibility","R2_external_police"]});
        if self.response_stars<3{status["missing"].as_array_mut().unwrap().extend(["three_plus_star_response","armed_police","helicopters","roadblocks","cutoff_multi_car"].map(serde_json::Value::from));}
        status["owner_reservation_bytes"] = Self::owner_capacity_bytes().into();
        status["controller_quotes"]=serde_json::json!(self.assets.roles().map(|a|a.controller_quote().ok()));
        if let Some(source)=&self.source_storage{
            status["profile"]="source_police_full_primary_capacity".into();
            status["car_capacity"]=self.car_capacity().into();status["officer_capacity"]=self.officer_capacity().into();
            status["owner_reservation_bytes"]=(self._memory.bytes()+source.paid_bytes()).into();
            status["missing"].as_array_mut().unwrap().retain(|v|v!="four_plus_star_response"&&v!="car_shooting");
        }
        status["response_setup"]=serde_json::json!({"pending":self.response_credit.is_some(),"wait":self.response_wait,"demand":self.response_demand,"block_in":self.block_t,"cutoff_in":self.cut_t,"block":self.block.as_ref().map(|b|serde_json::json!({"key":b.key(),"spot":b.spot,"elapsed":b.elapsed,"cars":b.ids().collect::<Vec<_>>()}))});
        if let Some(timer) = self.send_t.filter(|s| s.deferred) {
            status["response_setup"]["placement_retry_s"] = timer.seconds.into();
        }
        status["tracers"]=serde_json::json!({"active":self.tracers.len(),"pictures":self.tracers.pictures().collect::<Vec<_>>()});
        status["officer_callback"]=self.officer_credit.as_ref().map(|p|serde_json::json!({"epoch":p.epoch,"stamp":p.stamp,"index":p.index,"target_car":p.target_key.map(|k|format!("{k:?}")),"shot":p.shot.map(|(person,shot)|serde_json::json!({"person":person,"shot":shot}))})).unwrap_or(serde_json::Value::Null);
        #[cfg(feature="rapier-physics")]
        {status["r2_motion"]=self.r2_movers.map(|(owner,sequence,ids)|serde_json::json!({"owner":owner,"sequence":sequence,"ids":ids,"next_controls":self.cars.iter().map(|c|serde_json::json!({"id":c.vehicle.id(),"controls":c.r2_controls,"legacy_solver":c.vehicle.car.physical.is_some()})).collect::<Vec<_>>()})).unwrap_or(serde_json::Value::Null);status["r2_contacts"]=serde_json::json!({"witness":self.r2_people.status(),"pending_retirements":self.r2_retired,"skin_source_vertex_limit":16384,"skin_actor_limit":MAX_OFFICERS,"skin":self.officers.iter().filter_map(|o|o.r2_bounds.as_ref().map(|b|serde_json::json!({"id":o.id(),"scans":b.scans,"vertices":b.vertices}))).collect::<Vec<_>>()});if self.r2_people_prepared(){status["missing"].as_array_mut().unwrap().retain(|v|v!="R2_external_police");}}
        #[cfg(feature="rapier-physics")]
        if let Some(source)=&self.source_storage{
            status["r2_motion"]=source.mover_stamp.map(|(owner,sequence)|serde_json::json!({"owner":owner,"sequence":sequence,"ids":source.movers,"next_controls":self.cars.iter().map(|c|serde_json::json!({"id":c.vehicle.id(),"controls":c.r2_controls,"legacy_solver":c.vehicle.car.physical.is_some()})).collect::<Vec<_>>()})).unwrap_or(serde_json::Value::Null);
            status["r2_contacts"]["witness"]=source.people.status();status["r2_contacts"]["skin_actor_limit"]=self.officer_capacity().into();
            if source.people.prepared(){status["missing"].as_array_mut().unwrap().retain(|v|v!="R2_external_police");}
        }
        status
    }
    /// Existing Source retirement event, retained through the contact phase.
    pub(crate) fn retired_before_contacts(&self, id: CityActorId) -> bool {
        self.events
            .iter()
            .any(|e| matches!(e,Event::Retired{car} if *car==id))
    }
    #[cfg(feature="rapier-physics")]
    #[cfg(target_arch="wasm32")]
    pub(crate) fn install_source_r2_movers(&mut self,epoch:u64,sequence:u64,selected:&impl Fn(CityActorId)->bool)->Result<(),NetworkError>{
        let source=self.source_storage.as_mut().ok_or(NetworkError::Invalid("full Source Police actual mover owner"))?;
        if epoch==0||sequence==0{return Err(NetworkError::Invalid("Police actual sole solve stamp"));}
        source.mover_stage.clear();
        for chase in &mut self.cars{
            let id=chase.vehicle.id();
            if let Some(m)=chase.vehicle.car.external_motion{
                if !selected(id)||m.owner!=epoch||m.sequence!=sequence||m.wheel_count!=4||!m.valid_wheels(){return Err(NetworkError::Invalid("Police actual selected body/readback"));}
                if source.mover_stage.len()==source.mover_stage.capacity(){return Err(NetworkError::Limit("Police actual funded mover room"));}
                source.mover_stage.push(id);chase.transform=Transform{origin:chase.vehicle.car.origin,axes:chase.vehicle.car.axes};
            }else if selected(id){return Err(NetworkError::Invalid("Police selected body missing actual readback"));}
        }
        std::mem::swap(&mut source.movers,&mut source.mover_stage);source.mover_stamp=Some((epoch,sequence));Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn install_r2_movers(
        &mut self,
        epoch: u64,
        sequence: u64,
        ids: impl Iterator<Item = CityActorId>,
    ) -> Result<(), NetworkError> {
        if epoch == 0 || sequence == 0 {
            return Err(NetworkError::Invalid("police R2 motion stamp"));
        }
        let mut historical = [None; MAX_CARS];
        let source=self.source_storage.as_mut();
        let keys:&mut [Option<CityActorId>]=&mut historical;
        // Full Source movers are staged in the already paid same-primary bank;
        // an invalid/readback-missing seal leaves the previous receipt intact.
        let mut source=source;
        if let Some(storage)=source.as_deref_mut(){storage.mover_stage.clear();}
        // A Police chassis can belong to ordinary Traffic/parking or the
        // player. Only this policy owner's live cars enter its mover receipt.
        let owned_cars = &self.cars;
        for (count,id) in ids.filter(|id| owned_cars.iter().any(|c| c.vehicle.id() == *id)).enumerate() {
            if let Some(storage)=source.as_deref_mut(){
                if count==storage.mover_stage.capacity()||storage.mover_stage.contains(&id){return Err(NetworkError::Limit("actual Source Police mover set"));}
                storage.mover_stage.push(id);
            }else{
                if count==keys.len()||keys[..count].contains(&Some(id)){return Err(NetworkError::Limit("actual local police R2 full-ID set"));}
                keys[count]=Some(id);
            }
        }
        for c in &mut self.cars {
            if let Some(m) = c.vehicle.car.external_motion {
                if !(source.as_deref().map_or_else(||keys.contains(&Some(c.vehicle.id())),|s|s.mover_stage.contains(&c.vehicle.id())))
                    || m.owner != epoch
                    || m.sequence != sequence
                    || m.wheel_count != 4
                    || !m.valid_wheels()
                {
                    return Err(NetworkError::Invalid("police R2 actual readback"));
                }
                c.transform = Transform {
                    origin: c.vehicle.car.origin,
                    axes: c.vehicle.car.axes,
                };
            }
        }
        if let Some(storage)=source{
            std::mem::swap(&mut storage.movers,&mut storage.mover_stage);
            storage.mover_stamp=Some((epoch,sequence));
            return Ok(());
        }
        self.r2_movers = Some((epoch, sequence, historical));
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn r2_people_status(&self)->serde_json::Value{self.source_storage.as_ref().map_or_else(||self.r2_people.status(),|s|s.people.status())}
    #[cfg(feature="rapier-physics")]
    pub(crate) fn r2_people_prepared(&self)->bool{self.source_storage.as_ref().map_or_else(||self.r2_people.prepared(),|s|s.people.prepared())}
    #[cfg(feature="rapier-physics")]
    pub(crate) fn r2_person_contains(&self,id:CityActorId)->bool{self.source_storage.as_ref().map_or_else(||self.r2_people.contains(id),|s|s.people.contains(id))}
    #[cfg(feature="rapier-physics")]
    pub(crate) fn r2_person_retired(&mut self,id:CityActorId){if let Some(s)=&mut self.source_storage{s.people.retired(id)}else{self.r2_people.retired(id)}}
    #[cfg(feature="rapier-physics")]
    pub(crate) fn r2_person_consume(&mut self,stamp:(u64,u64),id:CityActorId,live:bool)->Result<crate::native_crowd::rigid_contacts::Outcome,NetworkError>{if let Some(s)=&mut self.source_storage{s.people.consume(stamp,id,live)}else{self.r2_people.consume(stamp,id,live)}}
    #[cfg(feature="rapier-physics")]
    pub(crate) fn begin_r2_people(&mut self,stamp:(u64,u64),selected:&impl Fn(CityActorId)->bool)->Result<(),NetworkError>{
        let mut people=self.officers.iter().map(Officer::id).filter(|id|selected(*id));
        if let Some(source)=&mut self.source_storage{
            let ids=std::array::from_fn(|_|people.next());
            if people.next().is_some(){return Err(NetworkError::Limit("Source Police actual primary witness"));}
            source.people.begin(stamp,ids)
        }else{
            let ids=std::array::from_fn(|_|people.next());
            if people.next().is_some(){return Err(NetworkError::Limit("historical Police officer witness"));}
            self.r2_people.begin(stamp,ids)
        }
    }
    pub fn cars(&self) -> &[Chase] {
        &self.cars
    }
    pub fn traffic_people(
        &self,
        base: &[crate::native_traffic::PersonObstacle],
        out: &mut Vec<crate::native_traffic::PersonObstacle>,
    ) -> Result<(), NetworkError> {
        if base.len() > sop_core::crowd::population::PEOPLE*sop_core::crowd::population::MAX_FACTOR+sop_core::crowd::population::EXTRA_PICTURES || out.capacity() < base.len() + self.officers.len() {
            return Err(NetworkError::Limit("actual civilian/officer snapshot"));
        }
        for (i, o) in self.officers.iter().enumerate() {
            if base.iter().any(|p| p.id == o.id())
                || self.officers[..i].iter().any(|p| p.id() == o.id())
            {
                return Err(NetworkError::Invalid(
                    "duplicate actual civilian/officer identity",
                ));
            }
        }
        out.clear();
        out.extend_from_slice(base);
        for o in &self.officers {
            out.push(crate::native_traffic::PersonObstacle {
                id: o.id(),
                x: o.actor.point[0],
                y: o.actor.point[1],
                height: o.support.height,
                vx: if o.held { 0. } else { o.actor.velocity[0] },
                vy: if o.held { 0. } else { o.actor.velocity[1] },
            });
        }
        Ok(())
    }
    pub fn can_rebind_source_epoch(&self,old:u32,next:u32)->bool{old.checked_add(1)==Some(next)&&self.car_credit().is_none()&&self.early_credit().is_none()&&self.source_storage.as_ref().is_none_or(|s|s.staged_patrol.is_none()&&s.staged_block.is_none())&&self.cars.iter().all(|c|c.source_birth.is_none())&&self.block.as_ref().is_none_or(|b|b.can_rebind_epoch(old,next))&&self.cars.iter().all(|c|c.block.is_none_or(|k|k.epoch==old))&&self.air.as_ref().is_none_or(|a|a.can_rebind_epoch(old,next))}
    pub fn rebind_source_epoch(&mut self,old:u32,next:u32)->Result<(),NetworkError>{if !self.can_rebind_source_epoch(old,next){return Err(NetworkError::Invalid("stopped Police block lifecycle"));}
        if let Some(b)=&mut self.block{b.rebind_epoch(old,next)?;}for c in &mut self.cars{if let Some(k)=&mut c.block{if k.epoch!=old{return Err(NetworkError::Invalid("stopped Police block member epoch"));}k.epoch=next;}}if let Some(a)=&mut self.air{a.rebind_epoch(old,next)?;}Ok(())}
    pub fn cars_mut(&mut self) -> &mut [Chase] {
        &mut self.cars
    }
    pub fn officers_mut(&mut self) -> &mut [Officer] {
        &mut self.officers
    }
    // Source cannon LOS and Rapier contacts read the same actual officer slice.
    pub fn contact_officers(&self) -> &[Officer] { &self.officers }
    pub fn fault(&self) -> Option<NetworkError> {
        self.fault
    }
    pub fn hold(&self) -> Option<NetworkError> {
        self.hold
    }
    pub fn assets(&self) -> &Arc<Assets> {
        &self.assets
    }
    pub(crate) fn medical_routes(&mut self)->&mut native_police_routes::State{&mut self.routes}
    pub fn actor_obligations(&self) -> usize {
        self.crew.len() + self.officers.len()
    }
    pub fn forgive(&mut self) -> Result<(), NetworkError> {
        self.wanted.forgive();
        self.search.update([0.; 2], None, 0., false)?;
        for car in &mut self.cars {
            car.calm = true;
        }
        Ok(())
    }
    pub(crate) fn preflight_arrival(&self) -> Result<(), NetworkError> {
        // Source teleportTo releases these actual owners outside update(),
        // before the next finite-body census. Preserve their full-ID retirement
        // receipts until that census, just as ordinary finish_cars does.
        if self.cars.len()
            > self.event_capacity().saturating_sub(self.events.len())
        {
            return Err(NetworkError::Limit("police arrival retirement events"));
        }
        Ok(())
    }
    pub fn reset_for_arrival(&mut self) -> Result<(), NetworkError> {
        self.reset_for_arrival_with(|_| Ok(()))
    }
    pub(crate) fn reset_for_arrival_with(&mut self, mut retire: impl FnMut(CityVehicle) -> Result<(), NetworkError>) -> Result<(), NetworkError> {
        self.preflight_arrival()?;
        for mut o in self.officers.drain(..) {
            let role = o.role();
            #[cfg(feature="rapier-physics")]
            if let Some(source)=&mut self.source_storage{source.people.retired(o.id());}else{self.r2_people.retired(o.id());}
            o.controller
                .release(&self.assets.role(role).source)
                .map_err(|_| NetworkError::Invalid("police reset figure"))?;
            self.controllers[role].push(o.controller);
        }
        self.crew.clear();
        for i in 0..self.cars.len() {
            self.emit(Event::Retired {
                car: self.cars[i].vehicle.id(),
            })?;
        }
        for chase in self.cars.drain(..) { retire(chase.vehicle)?; }
        self.pending = None;
        self.pending_chaser = None;
        if let Some(source)=&mut self.source_storage{source.car_prefix=None;source.early_prefix=None;source.staged_patrol=None;source.staged_block=None;}
        self.air=None;self.air_credit=None;self.officer_credit=None;self.response_credit=None;self.block=None;self.response_demand=None;self.response_wait=None;
        self.send_t = None;
        self.wanted.reset_scene();
        self.search.update([0.; 2], None, 0., false)?;
        Ok(())
    }
    pub(crate) fn references_source_car(&self,id:CityActorId)->bool{source_car_referenced(&self.crew,&self.officers,id)}
    pub fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle> {
        self.cars
            .iter()
            .find(|c| c.vehicle.id() == id)
            .map(|c| &c.vehicle)
    }
    pub fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle> {
        self.cars
            .iter_mut()
            .find(|c| c.vehicle.id() == id)
            .map(|c| &mut c.vehicle)
    }
    /// Source Police.take removes only this chase authority. The City lease,
    /// current finite body and transient roadblock mass remain the same object.
    pub fn take_player_chase(&mut self,id:CityActorId,traffic:&NativeTraffic,environment:&impl Environment)->Result<Option<CityVehicle>,NetworkError>{
        let Some(index)=self.cars.iter().position(|c|c.vehicle.id()==id) else{return Ok(None)};
        self.preflight_player_take(&self.cars[index].vehicle,environment)?;
        let mut chase=self.cars.remove(index);
        if let Err(error)=self.get_out_mode(&mut chase.vehicle,traffic,environment,None,true){self.cars.insert(index,chase);return Err(error);}
        Ok(Some(chase.vehicle))
    }
    /// Completes the genuine crew callback before sealing first-theft identity.
    /// No retirement notification is emitted for an ownership transfer.
    pub fn finish_player_take(&mut self,vehicle:&mut CityVehicle,traffic:&NativeTraffic,environment:&impl Environment)->Result<bool,NetworkError>{
        if !vehicle.has_city_owner(&self.ids)||vehicle.police_body_key().is_none(){return Err(NetworkError::Invalid("actual Police.take body"));}
        self.get_out_mode(vehicle,traffic,environment,None,true)?;
        vehicle.finish_source_police_take()
    }
    fn capacity(
        &mut self,
        pictures: &impl Pictures,
        protected: usize,
        car_id: bool,
    ) -> Result<(), NetworkError> {
        self.reserve_source_room(1)?;
        if protected > 1024
            || self.controllers.iter().any(|p|p.len() <= self.crew.len())
            || self.crew.len() + self.officers.len() >= self.officer_capacity()
            || self.cars.len() >= self.car_capacity()
            || self.ids.available() < protected + 1 + usize::from(car_id)
        {
            return Err(NetworkError::Limit("police actual actor obligations"));
        }
        pictures.preflight(&self.assets, 1)
    }
    fn event_capacity(&self)->usize{if self.full_source(){self.events.capacity()}else{1024}}
    fn car_capacity(&self)->usize{self.source_storage.as_ref().map_or(MAX_CARS,|s|s.primary())}
    pub fn full_source(&self)->bool{self.source_storage.is_some()}
    /// Existing full-Source Scene room is the SAME authenticated primary pool.
    /// Historical callers retain16; this is classification, not new capacity.
    #[cfg(feature="rapier-physics")]
    pub fn r2_car_admission_limit(&self,id:CityActorId)->Result<usize,NetworkError>{
        let Some(source)=&self.source_storage else{return Ok(MAX_CARS);};
        if source.primary()!=contact_capacity::CITY_CAR_BODIES||self.ids.capacity()!=source.primary()||!self.ids.contains(id)||!self.ids.is_live(id){
            return Err(NetworkError::Invalid("full Source Police actual primary admission"));
        }
        Ok(source.primary())
    }
    fn officer_capacity(&self)->usize{self.source_storage.as_ref().map_or(MAX_OFFICERS,|s|s.primary())}
    fn reserve_source_room(&mut self,additional:usize)->Result<(),NetworkError>{
        self.reserve_source_counts(additional,additional)
    }
    fn reserve_source_counts(&mut self,cars:usize,people:usize)->Result<(),NetworkError>{
        let Some(storage)=&mut self.source_storage else{return Ok(());};
        let budget=storage.budget.clone();
        storage.reserve(&budget,&mut self.cars,&mut self.officers,&mut self.crew,&mut self.controllers,&mut self.events,cars,people)?;
        storage.controllers(&budget,&mut self.controllers,self.crew.len()+people,&self.assets)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn reserve_retirement_room(&mut self,additional:usize)->Result<(),NetworkError>{
        if let Some(storage)=&mut self.source_storage{storage.retirements(&mut self.retired_logical,additional)?;}
        else if self.retired_logical.len().checked_add(additional).is_none_or(|n|n>self.retired_logical.capacity()){
            return Err(NetworkError::Limit("actual retired rental table"));
        }Ok(())
    }
    fn reserve_crew(&mut self, car: CityActorId) -> Result<(), NetworkError> {
        if self.crew.iter().any(|c| c.car == car) || self.officers.iter().any(|o| o.car == car) {
            return Err(NetworkError::Invalid("duplicate police crew owner"));
        }
        let lease = self.ids.allocate()?;
        self.crew.push(Crew {
            car,
            lease,
        });
        Ok(())
    }
    fn notice(
        &mut self,
        crime: Option<Crime>,
        result: Option<CrimeResult>,
        point: Point,
    ) -> Result<(), NetworkError> {
        self.notice_sequence = self
            .notice_sequence
            .checked_add(1)
            .ok_or(NetworkError::Limit("police notice sequence"))?;
        self.notice = Some(Notice {
            sequence: self.notice_sequence,
            stamp: self.last_stamp,
            crime,
            result,
            point,
            heat: self.wanted.heat(),
        });
        Ok(())
    }
    fn emit(&mut self, event: Event) -> Result<(), NetworkError> {
        if self.events.len() == self.event_capacity() {
            return Err(NetworkError::Limit("police events"));
        }
        self.events.push(event);
        Ok(())
    }
    /// A patrol can change policy owner after this tick's Rapier readback.
    /// Preflight both paid receipts before moving the unchanged vehicle.
    fn take_patrol(&mut self, traffic:&mut NativeTraffic, id:CityActorId)->Result<CityVehicle,NetworkError>{
        #[cfg(feature="rapier-physics")]
        if let Some(m)=traffic.vehicle(id).and_then(|v|v.car.external_motion){
            let stamp=(m.owner,m.sequence);
            if m.wheel_count!=4 || !m.valid_wheels() || !traffic.owns_mover(id,stamp){
                return Err(NetworkError::Invalid("patrol Traffic mover receipt"));
            }
            if let Some(source)=&mut self.source_storage {
                if source.mover_stamp!=Some(stamp)||source.movers.contains(&id){
                    return Err(NetworkError::Invalid("patrol Police mover receipt"));
                }
                if source.movers.len()>=source.movers.capacity(){
                    return Err(NetworkError::Limit("patrol Police mover room"));
                }
                let vehicle=traffic.enlist_police(id).ok_or(NetworkError::Invalid("police patrol transfer"))?;
                source.movers.push(id);
                return Ok(vehicle);
            }
            let (epoch,seq,keys)=self.r2_movers.as_mut().ok_or(NetworkError::Invalid("local Police mover receipt"))?;
            if (*epoch,*seq)!=stamp||keys.contains(&Some(id)){
                return Err(NetworkError::Invalid("local patrol mover receipt"));
            }
            let slot=keys.iter_mut().find(|k|k.is_none()).ok_or(NetworkError::Limit("local patrol mover room"))?;
            let vehicle=traffic.enlist_police(id).ok_or(NetworkError::Invalid("police patrol transfer"))?;
            *slot=Some(id);
            return Ok(vehicle);
        }
        traffic.enlist_police(id).ok_or(NetworkError::Invalid("police patrol transfer"))
    }

    // Source snapshots eligible patrols before spawning, then takes as many
    // nearby units as the active response requires before considering dispatch.
    fn enlist_patrols(&mut self, traffic: &mut NativeTraffic, world: &impl Ground,
        goal: Point, mut eligible: usize, mut chasing: usize, want: usize,
    ) -> Result<usize, NetworkError> {
        while chasing < want {
            // Source patrol insertion order, without sorting or allocating.
            let selected = traffic
                .agents()
                .iter()
                .take(eligible)
                .map(|a| a.vehicle())
                .find(|v| {
                    v.police_body_key().is_some()
                        && distance([v.car.x, v.car.y], goal) <= 250.
                })
                .map(|v| v.id());
            if let Some(id) = selected {
                let v = traffic.vehicle(id).unwrap();
                let pose =
                    presentation::car_transform(&v.car, &v.support, world)
                        .map_err(|_| NetworkError::Invalid("police enlist support"))?;
                self.reserve_source_counts(1,0)?;
                if self.cars.len() >= self.car_capacity() {
                    return Err(NetworkError::Limit("police chase table"));
                }
                if self.events.len() >= self.event_capacity() {
                    return Err(NetworkError::Limit("police enlist event capacity"));
                }
                let vehicle = self.take_patrol(traffic,id)?;
                self.cars.push(Chase {
                    pit: Default::default(),
                    vehicle,
                    #[cfg(feature="rapier-physics")]
                    r2_controls:Some(Controls::default()),
                    follower: Default::default(),
                    path: None,
                    look: None,
            block:None,cut:None,side:None,reload:None,
                    crew: true,
                    calm: false,
                    wrecked: false,
                    passing: false,
                    block_loose: false,
                    halt: false,
                    held: false,source_birth:traffic.police_birth_scope(id).map(|(epoch,seq)|(epoch as u32,seq)),
                    transform: pose,
                });
                self.emit(Event::Enlisted { car: id })?;
                chasing += 1;
                // detach removes in insertion order. Exclude the new tail
                // patrol even after multiple removals from the old prefix.
                eligible -= 1;
            } else {
                break;
            }
        }
        Ok(chasing)
    }

    fn enlist(&mut self, vehicle: CityVehicle, world: &impl Ground) -> Result<(), NetworkError> {
        self.reserve_source_counts(1,0)?;
        if self.cars.len() >= self.car_capacity()
            || vehicle.police_body_key().is_none()
            || self.vehicle(vehicle.id()).is_some()
        {
            return Err(NetworkError::Invalid("police enlist actual owner"));
        }
        let transform = presentation::car_transform(&vehicle.car, &vehicle.support, world)
            .map_err(|_| NetworkError::Invalid("police retained body transform"))?;
        let car = vehicle.id();
        self.cars.push(Chase {
            pit: Default::default(),
            vehicle,
            #[cfg(feature="rapier-physics")]
            r2_controls:Some(Controls::default()),
            follower: Follower::default(),
            path: None,
            look: None,
            block:None,cut:None,side:None,reload:None,
            crew: true,
            calm: false,
            wrecked: false,
            passing: false,
            block_loose: false,
            halt: false,
            held: false,source_birth:None,
            transform,
        });
        self.emit(Event::Enlisted { car })
    }
    /// Exactly Police.getOut: the actual car/lease remains in its current
    /// owner, while its pre-admitted future officer becomes a real actor.
    pub fn get_out(
        &mut self,
        car: &mut CityVehicle,
        traffic: &NativeTraffic,
        environment: &impl Environment,
        away: Option<Point>,
    ) -> Result<(), NetworkError> {
        self.get_out_mode(car,traffic,environment,away,false)
    }
    fn get_out_mode(
        &mut self,
        car: &mut CityVehicle,
        traffic: &NativeTraffic,
        environment: &impl Environment,
        away: Option<Point>,
        source_take:bool,
    ) -> Result<(), NetworkError> {
        if !car.has_city_owner(&self.ids) {
            return Err(NetworkError::Invalid("foreign police car actor namespace"));
        }
        let Some(at) = self.crew.iter().position(|c| c.car == car.id()) else {
            return Ok(());
        };
        if !source_take&&(car.car.rollover().is_some()||car.car.overturned()) {
            return Ok(());
        }
        if self.officers.len() >= self.officer_capacity()
            || self.events.len() == self.event_capacity()
            || self.ordinal == u64::MAX
        {
            return Err(NetworkError::Limit("police officer publication"));
        }
        let c = &car.car;
        let heading = c.h;
        let left = [-c.h.sin(), c.h.cos()];
        let side = if away.is_some_and(|p| (c.x - p[0]) * left[0] + (c.y - p[1]) * left[1] < 0.) {
            -1.
        } else {
            1.
        };
        let arm = c.dimensions().width / 2. + 0.7;
        let first = [c.x + side * left[0] * arm, c.y + side * left[1] * arm];
        let other = [c.x - side * left[0] * arm, c.y - side * left[1] * arm];
        // Both actual sides are certified before selecting/opening a door.
        for p in [first, other] {
            if !environment.world().ready(p[0], p[1]) {
                return Err(NetworkError::Invalid("police doorway support unavailable"));
            }
        }
        let flip = environment.world().grid_at(first[0], first[1]) != 0
            || body_at(traffic, first, 0.4, Some(car.id()))?;
        let point = if flip { other } else { first };
        let door = if (side > 0.) != flip { 1 } else { 2 };
        let mut support = car.support.clone();
        let level = car
            .support
            .level
            .ok_or(NetworkError::Invalid("police car actual level"))?;
        let height = car
            .support
            .height
            .ok_or(NetworkError::Invalid("police car actual height"))?;
        support.restore_surface(point[0], point[1], level, height);
        if support.height.is_none_or(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("police officer actual support"));
        }
        let role = (self.ordinal % 2) as usize;
        let policy = FootState::new(self.ordinal, door)?;
        let controller = self.controllers[role].pop()
            .ok_or(NetworkError::Limit("police actual role figure"))?;
        let crew = self.crew.remove(at);
        car.car.open_door(door, true);
        self.ordinal += 1;
        let person = crew.lease.id();
        self.officers.push(Officer {
            lease: crew.lease,
            actor: Actor {
                point,
                heading,
                velocity: [0.; 2],
                led: false,
                animation: Default::default(),
            },
            state: policy,
            support,
            car: car.id(),
            held: false,
            controller,
            #[cfg(feature="rapier-physics")]
            r2_bounds: None,
        });
        self.emit(Event::OfficerOut {
            car: car.id(),
            person,
        })
    }
    fn get_out_owned(
        &mut self,
        index: usize,
        traffic: &NativeTraffic,
        environment: &impl Environment,
    ) -> Result<(), NetworkError> {
        // Drop the table's mutable body borrow before entering the actor owner.
        // Reinsertion happens on BOTH success and partial-error fault paths.
        let mut chase = self.cars.remove(index);
        let result = self.get_out(&mut chase.vehicle, traffic, environment, None);
        if result.is_ok() && !self.crew.iter().any(|c| c.car == chase.vehicle.id()) {
            chase.crew = false;
            chase.follower.reverse = 0.;
        }
        self.cars.insert(index, chase);
        result
    }
    fn patrol<E: Environment, H: HostBodies>(
        &mut self,
        frame: &Frame<'_, E, H>,
        traffic: &mut NativeTraffic,
        motion:&native_motion::NativeMotion,
        pictures: &impl Pictures,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        if self.full_source()&&self.source_storage.as_ref().is_some_and(|s|s.staged_patrol.is_some()){
            return self.finish_source_patrol(frame,traffic,motion);
        }
        let count = traffic
            .agents()
            .iter()
            .filter(|a| a.vehicle().police_body_key().is_some())
            .count();
        if !self.full_source()||self.pending.is_none(){self.spawn_t -= frame.dt;}
        if self.pending.is_none() && (count >= 1 || self.spawn_t >= 0.) {
            return Ok(());
        }
        if let Err(error) = self.capacity(pictures, frame.protected_ids, true) {
            self.hold = Some(error);
            return Ok(());
        }
        if self.pending.is_none() {
            // A complete actual receipt set is obtained before the Source
            // timer/selection boundary. No missing graph becomes empty roads.
            let edges =
                match self
                    .routes
                    .edges(frame.navigation, frame.coverage, frame.target.point, 320.)
                {
                    Ok(edges) => edges,
                    Err(NetworkError::Invalid("police candidate receipts unavailable")) => {
                        self.spawn_t = 2.;
                        return Ok(());
                    }
                    Err(error) => return Err(error),
                };
            let sampler = SpawnSampler::new(
                &frame.navigation.drive,
                edges,
                SpawnKind::Explicit("police".into()),
            )?;
            self.spawn_t = 2.;
            self.pending = traffic.prepare_police_patrol(
                &frame.navigation.drive,
                &sampler,
                random,
                &mut |p, _, _| {
                    let d = distance(p, frame.target.point);
                    d > 80. && d < 320. && frame.environment.offscreen(p)
                },
            )?;
        }
        let Some(candidate) = self.pending.take() else {
            return Ok(());
        };
        let p = candidate.edge().path().at(candidate.station());
        if frame.environment.world().outside_coverage(p.x, p.y) {
            self.hold = None;
            self.response_demand = None;
            return Ok(());
        }
        // No vehicle or lease yet. Retry ordinary patrol selection on its
        // existing timer when this offscreen street has not loaded.
        if !frame.environment.world().ready(p.x, p.y)
            || !traffic.rail_start_allowed(&candidate, frame.environment.world())?
        {
            self.hold = None;
            self.response_demand = None;
            return Ok(());
        }
        if self.full_source(){
            return self.stage_source_patrol(frame,traffic,motion,pictures,candidate,random);
        }
        let outcome = traffic.admit_police_patrol(
            &frame.navigation.drive,
            candidate,
            &mut || pictures.preflight(&self.assets, 1).is_ok(),
            random,
        )?;
        match outcome {
            SpawnOutcome::Spawned(car) => {
                let vehicle = traffic
                    .vehicle_mut(car)
                    .ok_or(NetworkError::Invalid("police patrol lease missing"))?;
                vehicle
                    .support
                    .track(frame.environment.world(), vehicle.car.x, vehicle.car.y);
                if vehicle.support.height.is_none_or(|v| !v.is_finite()) {
                    return Err(NetworkError::Invalid("police patrol support"));
                }
                if sample(random)? < 0.15 {
                    vehicle
                        .car
                        .armour_police()
                        .map_err(|_| NetworkError::Invalid("police patrol ram"))?;
                }
                self.reserve_crew(car)?;
                self.emit(Event::Patrol { car })?;
            }
            SpawnOutcome::Blocked { candidate, .. } => self.pending = Some(candidate),
            SpawnOutcome::Empty => {}
        }
        Ok(())
    }
    pub(crate) fn strict_sight_required(&self) -> bool {
        self.arresting || self.wanted.stars() > 0 || !self.cars.is_empty()
            || !self.officers.is_empty() || self.air_pending()
    }
    /// Read-only certificate for the next ordinary sight phase. The bounded
    /// finite mover/other-contact/witness envelope covers BOTH
    /// endpoints: actual current to next Source query segment cannot escape it.
    /// No Wanted timer, random draw, spawn or car control changes here.
    pub fn sight_support(
        &self,
        traffic: &NativeTraffic,
        world: &impl Ground,
        coverage: &Coverage,
        target: Point,
        crowd: &NativeCrowd,
    ) -> Result<Option<Point>, NetworkError> {
        if target.into_iter().any(|v| !v.is_finite()) {
            return Err(NetworkError::Invalid("police sight target"));
        }
        let mut verified = [None; 32];
        let mut check =
            |point: Point, at: Point| sight_support(world, coverage, point, at, &mut verified);
        for v in traffic
            .agents()
            .iter()
            .map(|a| a.vehicle())
            .filter(|v| v.police_body_key().is_some())
            .chain(self.cars.iter().filter(|c| !c.wrecked).map(|c| &c.vehicle))
        {
            if let Some(point) = check([v.car.x, v.car.y], target)? {
                return Ok(Some(point));
            }
        }
        if let Some(candidate) = &self.pending {
            let p = candidate.edge().path().at(candidate.station());
            if let Some(point) = check([p.x, p.y], target)? {
                return Ok(Some(point));
            }
        }
        for o in self.officers.iter().filter(|o| o.state.down <= 0.) {
            if let Some(point) = check(o.actor.point, target)? {
                return Ok(Some(point));
            }
        }
        // A genuine controlled-car contact can report at the OTHER chassis or
        // officer centre. Include ordinary civilian witnesses before that
        // future crime, not only Wanted's current player-target sight query.
        for (_, p, _) in crowd.contact_people() {
            let at = [p.x, p.y];
            if distance(at, target) < 75.
                && let Some(point) = check(at, target)?
            {
                return Ok(Some(point));
            }
        }
        for v in traffic
            .agents()
            .iter()
            .map(|a| a.vehicle())
            .filter(|v| v.police_body_key().is_none())
        {
            let at = [v.car.x, v.car.y];
            if distance(at, target) < 75.
                && let Some(point) = check(at, target)?
            {
                return Ok(Some(point));
            }
        }
        if let Some(goal) = self.wanted.known() {
            for c in self.cars.iter().filter(|c| !c.wrecked) {
                if let Some(point) = check([c.vehicle.car.x, c.vehicle.car.y], goal)? {
                    return Ok(Some(point));
                }
            }
        }
        Ok(None)
    }
    /// Once at the shared Source police phase: after loose movement, before
    /// Traffic's new frozen snapshot. A fault is fused; partial effects never
    /// retry. Missing prerequisites are reported by preflight before this call.
    pub fn update<E: Environment, H: HostBodies>(
        &mut self,
        mut frame: Frame<'_, E, H>,
        traffic: &mut NativeTraffic,
        motion: &mut native_motion::NativeMotion,
        pictures: &impl Pictures,
        random: &mut impl FnMut() -> f64,
        on_busted: &mut impl FnMut(
            &mut Self,
            &mut H,
            &mut NativeCrowd,
            &mut NativeTraffic,
            &mut native_motion::NativeMotion,
            Effect,
            &mut dyn FnMut() -> f64,
        ) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        if !self.motion_owner.same(motion)
            || motion.source_frame_stamp() != Some(frame.stamp)
            || !Arc::ptr_eq(&self.traffic_owner, traffic.police_owner())
            || !frame.navigation.drive.owns_identity(&self.owner)
            || !frame.dt.is_finite()
            || !(0. ..=0.05).contains(&frame.dt)
            || !frame.dim.is_finite()
            || self.last_stamp.is_some_and(|s| frame.stamp <= s)&&!self.air_credit.as_ref().is_some_and(|p|p.stamp==frame.stamp)&&!self.response_credit.as_ref().is_some_and(|p|p.stamp==frame.stamp)&&!self.officer_credit.as_ref().is_some_and(|p|p.stamp==frame.stamp)&&!self.car_credit().is_some_and(|p|p.stamp==frame.stamp)&&!self.early_credit().is_some_and(|p|p.stamp==frame.stamp)
        {
            return Err(NetworkError::Invalid("police actual frame owner/stamp"));
        }
        frame.target.validate()?;
        if self.early_credit().is_some(){return self.update_inner(&mut frame,traffic,motion,pictures,random,on_busted);}
        if let Some(prefix)=self.car_credit(){let policy=prefix.policy;return self.finish_cars_and_air(&mut frame,traffic,motion,pictures,policy,random,on_busted);}
        if self.officer_credit.is_some(){return self.step_officers(&mut frame,traffic,motion,self.officer_credit.as_ref().unwrap().policy,random,on_busted);}
        if self.response_credit.is_some(){return self.finish_response(&mut frame,traffic,motion,pictures,random,on_busted);}
        if let Some(prefix)=&self.air_credit{
            if prefix.epoch!=frame.epoch||prefix.stamp!=frame.stamp||prefix.dt!=frame.dt||prefix.target.point!=frame.target.point||prefix.target.velocity!=frame.target.velocity{return Err(NetworkError::Invalid("police air retained prefix owner"));}
            let policy=prefix.policy;frame.guns=prefix.guns;return self.finish_air_and_officers(&mut frame,traffic,motion,pictures,policy,random,on_busted);
        }
        if self.strict_sight_required() && let Some(point)=self.sight_support(traffic, frame.environment.world(), frame.coverage, frame.target.point, frame.crowd)? {
            if self.full_source(){self.response_demand=Some(point);}
            self.hold=Some(NetworkError::Invalid("police sight support unavailable"));
            return Ok(());
        }
        self.target = Some(frame.target);
        self.events.clear();
        #[cfg(feature="rapier-physics")]
        for c in &mut self.cars{c.r2_controls=Some(Controls{handbrake:true,..Default::default()});}
        self.hold = None;
        if frame.dt == 0. {
            return Ok(());
        }
        // Preparation errors are a truthful no-mutation hold. This does not
        // change the player's World/Clock or a mission deadline.
        if let Err(error) = self.routes.ensure(frame.navigation, frame.coverage) {
            self.hold = Some(error);
            return Ok(());
        }
        self.reserve_source_room(0)?;
        let frame_events=if self.full_source(){2*self.cars.len()+2*self.officers.len()}else{2*MAX_CARS+2*MAX_OFFICERS};
        if self.events.capacity() - self.events.len() < frame_events {
            return Err(NetworkError::Limit("police frame event capacity"));
        }
        self.last_stamp = Some(frame.stamp);
        let result = self.update_inner(&mut frame, traffic, motion, pictures, random, on_busted);
        if let Err(error) = result {
            self.fault = Some(error)
        }
        result
    }
    fn update_inner<E: Environment, H: HostBodies>(
        &mut self,
        frame: &mut Frame<'_, E, H>,
        traffic: &mut NativeTraffic,
        motion: &mut native_motion::NativeMotion,
        pictures: &impl Pictures,
        random: &mut impl FnMut() -> f64,
        on_busted: &mut impl FnMut(
            &mut Self,
            &mut H,
            &mut NativeCrowd,
            &mut NativeTraffic,
            &mut native_motion::NativeMotion,
            Effect,
            &mut dyn FnMut() -> f64,
        ) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        let full=self.full_source();
        let mut early=self.source_storage.as_mut().and_then(|s|s.early_prefix.take()).unwrap_or(EarlyPrefix{epoch:frame.epoch,stamp:frame.stamp,dt:frame.dt,target:frame.target,guns:frame.guns,conditions:frame.conditions,stage:EarlyStage::Patrol,policy:None,chasing:0,want:0});
        if early.epoch!=frame.epoch||early.stamp!=frame.stamp||early.dt!=frame.dt{return Err(NetworkError::Invalid("Police retained early Source frame"));}
        frame.target=early.target;frame.guns=early.guns;frame.conditions=early.conditions;
        self.target = Some(frame.target);
        // Source police.ts snapshots patrols before spawning. Traffic only
        // appends here, so keep the old prefix for enlistment. Sight still
        // sees the live list. A held patrol has not published yet, and a
        // resumed chaser spawn has already completed enlistment.
        let before_patrol_spawn = traffic.agents().len();
        if early.stage==EarlyStage::Patrol{
        // A civilian recycle can remove a patrol. Its UNUSED future officer
        // obligation is released, never promoted into a person or re-rolled.
        let mut i = 0;
        while i < self.crew.len() {
            let id = self.crew[i].car;
            if traffic.vehicle(id).is_none()
                && self.vehicle(id).is_none()
                && motion.vehicle(id).is_none()
            {
                self.crew.remove(i);
            } else {
                i += 1
            }
        }
        self.patrol(frame, traffic,motion,pictures, random)?;
        if full&&self.hold.is_some(){self.source_storage.as_mut().unwrap().early_prefix=Some(early);return Ok(());}
        early.stage=EarlyStage::Wanted;
        }
        let policy=if let Some(policy)=early.policy{policy}else{
        let previous_seen = self.wanted.seen();
        let policy = {
            let mut eyes = Eyes {
                environment: frame.environment,
                traffic,
                crowd: frame.crowd,
                cars: &self.cars,
                officers: &self.officers,
                air:self.air.as_deref(),
                routes: &mut self.routes,
                nav: frame.navigation,
                coverage: frame.coverage,
                seen: previous_seen,
                dim: frame.dim,
            };
            self.wanted
                .update(frame.dt, frame.target, &mut eyes, random)?
        };
        if policy.speeding_noticed {
            self.notice(None, None, frame.target.point)?;
        }
        self.search.update(
            self.wanted.known().unwrap_or(frame.target.point),
            self.wanted.headed(),
            frame.dt,
            !self.wanted.seen() && self.wanted.heat() > 0.,
        )?;
        if self.wanted.stars() > self.response_stars {
            return Err(NetworkError::Invalid(
                "police response exceeds the actual backend admission",
            ));
        }
        early.policy=Some(policy);early.stage=EarlyStage::Enlist;policy
        };
        let response = police::response(self.wanted.stars())?;
        let want = response.chasers;
        let mut chasing=early.chasing;
        if early.stage==EarlyStage::Enlist{
        chasing = self.cars.iter().filter(|c| c.chasing()).count();
        chasing = self.enlist_patrols(traffic, frame.environment.world(), policy.goal.point,
            before_patrol_spawn, chasing, want)?;
        for p in &mut self.cars {
            if chasing >= want || self.wanted.heat() <= 0. { break; }
            if p.calm && !p.wrecked && p.block.is_none() && p.crew
                && distance([p.vehicle.car.x,p.vehicle.car.y],policy.goal.point) <= 250. {
                p.calm = false;
                p.path = None;
                p.follower.replan = 0.;
                chasing += 1;
            }
        }
        early.chasing=chasing;early.want=want;early.stage=EarlyStage::Send;
        }
        let want=early.want;
        if early.stage==EarlyStage::Send{
        if chasing < want {
            match self.send_t {
                None => self.send_t = Some(Dispatch::new(response.send * (1. + sample(random)?))),
                Some(mut timer) => {
                    if timer.due(frame.dt) {
                        self.send_t = Some(timer);
                        if full{early.stage=EarlyStage::Spawn;}else{
                        if self.spawn_chaser(frame,traffic,motion,pictures,policy.goal.point,random)? {
                            self.send_t = None
                        } else if self.hold.is_some() {
                            self.send_t = Some(Dispatch::new(-1.));
                        }
                        }
                    } else {
                        self.send_t = Some(timer)
                    }
                }
            }
        } else {
            self.send_t = None
        }
        if early.stage==EarlyStage::Send{early.stage=EarlyStage::Trim;}
        }
        if early.stage==EarlyStage::Spawn{
            if self.spawn_chaser(frame,traffic,motion,pictures,policy.goal.point,random)?{self.send_t=None;}
            else if self.hold.is_some(){self.source_storage.as_mut().unwrap().early_prefix=Some(early);return Ok(());}
        }
        for _ in want..chasing{
            let mut selected=None;let mut far=f64::NEG_INFINITY;
            for (i,c) in self.cars.iter().enumerate(){if c.chasing(){let distance=distance([c.vehicle.car.x,c.vehicle.car.y],policy.goal.point);if distance>far{far=distance;selected=Some(i);}}}
            if let Some(index)=selected{self.cars[index].calm=true;}
        }
        self.response_credit=Some(response::Prefix::new(frame.epoch,frame.stamp,frame.dt,frame.target,policy,frame.guns,frame.conditions));
        self.finish_response(frame,traffic,motion,pictures,random,on_busted)
    }
    #[allow(clippy::too_many_arguments)]
    fn finish_cars_and_air<E:Environment,H:HostBodies>(&mut self,frame:&mut Frame<'_,E,H>,traffic:&mut NativeTraffic,motion:&mut native_motion::NativeMotion,pictures:&impl Pictures,policy:police::Step,random:&mut impl FnMut()->f64,on_busted:&mut impl FnMut(&mut Self,&mut H,&mut NativeCrowd,&mut NativeTraffic,&mut native_motion::NativeMotion,Effect,&mut dyn FnMut()->f64)->Result<(),NetworkError>)->Result<(),NetworkError>{
        let full=self.full_source();
        let mut credit=if let Some(credit)=self.source_storage.as_mut().and_then(|s|s.car_prefix.take()){credit}else{CarPrefix{
            epoch:frame.epoch,stamp:frame.stamp,dt:frame.dt,target:frame.target,policy,guns:frame.guns,conditions:frame.conditions,index:0,prepared:false,shot:None,
            target_height:if full&&frame.target.in_car{frame.bodies.body(frame.bodies.controlled_key()).ok_or(NetworkError::Invalid("Source car shot actual target body"))?.car.dimensions().height}else{0.},
        }};
        if credit.epoch!=frame.epoch||credit.stamp!=frame.stamp||credit.dt!=frame.dt{
            if let Some(source)=&mut self.source_storage{source.car_prefix=Some(credit);}
            return Err(NetworkError::Invalid("Source retained car response frame"));
        }
        frame.target=credit.target;frame.guns=credit.guns;frame.conditions=credit.conditions;let policy=credit.policy;
        self.hold=None;
        while credit.index<self.cars.len(){
            if let Some((car,shot))=credit.shot{
                match on_busted(self,frame.bodies,frame.crowd,traffic,motion,Effect::CarShot{car,shot},random){
                    Err(NetworkError::Invalid("police shot recovery source pending"))=>{
                        self.hold=Some(NetworkError::Invalid("police shot recovery source pending"));
                        self.source_storage.as_mut().ok_or(NetworkError::Invalid("Source car shot retained owner"))?.car_prefix=Some(credit);return Ok(());
                    }
                    result=>result?,
                }
                credit.shot=None;credit.prepared=false;credit.index+=1;continue;
            }
            let index=credit.index;
            if !credit.prepared{
            let mut goal = policy.goal;
            if self.search.active() && self.cars[index].chasing() {
                let mut historical = [[0.; 2]; MAX_CARS];
                let others:&mut [Point]=if let Some(source)=&mut self.source_storage{source.points.resize(self.cars.len(),[0.;2]);&mut source.points}else{&mut historical};
                let mut used = 0;
                let mut first = true;
                let own = [
                    self.cars[index].vehicle.car.x,
                    self.cars[index].vehicle.car.y,
                ];
                let known = self.wanted.known().unwrap_or(frame.target.point);
                for (j, c) in self.cars.iter().enumerate() {
                    if j == index || !c.chasing() {
                        continue;
                    }
                    if let Some(l) = c.look.as_ref().filter(|l| self.search.same(l)) {
                        others[used] = l.point;
                        used += 1;
                        if !l.corner() {
                            first = false
                        }
                    } else if distance([c.vehicle.car.x, c.vehicle.car.y], known)
                        < distance(own, known)
                    {
                        first = false
                    }
                }
                let out = self.routes.lookout(
                    frame.navigation,
                    frame.coverage,
                    &mut self.search,
                    &mut self.cars[index].look,
                    own,
                    frame.dt,
                    first,
                    &others[..used],
                    frame.target.level,
                    random,
                )?;
                goal.point = out.point;
                if out.replan {
                    self.cars[index].follower.replan = 0.;
                }
            }
            let car = &self.cars[index].vehicle.car;
            let behind = !goal.in_car && (self.wanted.seen() || self.wanted.heat() <= 0.)
                && distance([car.x,car.y],goal.point) < 60.
                && self.cars.iter().enumerate().any(|(i,q)| {
                    let other = &q.vehicle.car;
                    let (dx,dy) = (other.x-car.x,other.y-car.y);
                    i != index && other.speed() < 2. && dx.hypot(dy) < 9.
                        && dx*car.h.cos()+dy*car.h.sin() > 0.
                });
            let other_pit = self.cars.iter().enumerate()
                .any(|(i, c)| i != index && c.pit.active());
            let mut historical=[[0.;2];MAX_CARS];
            let other_cars:&mut [Point]=if let Some(source)=&mut self.source_storage{source.points.resize(self.cars.len(),[0.;2]);&mut source.points}else{&mut historical};
            let mut other_count=0;
            for (i,c) in self.cars.iter().enumerate(){if i!=index&&!c.wrecked{other_cars[other_count]=[c.vehicle.car.x,c.vehicle.car.y];other_count+=1;}}
            let c = &mut self.cars[index];
            if c.crew && c.vehicle.car.door.is_some() {
                for n in 1..=4 { c.vehicle.car.open_door(n,false); }
            }
            c.wrecked |= c.vehicle.car.damage > 90. || c.vehicle.car.rollover().is_some() || c.vehicle.car.overturned();
            if !native_car::ready(&c.vehicle.car, frame.environment.world(), frame.dt) {
                c.held = true;
                credit.index+=1;continue;
            }
            c.held = c.source_birth.is_some();
            let controls = if c.wrecked {
                None
            } else if c.block.is_some() {
                // Source keeps a displaced block loose even after it stops.
                c.block_loose |= c.vehicle.car.speed() > 1.5;
                Some(Controls{handbrake:true,..Default::default()})
            } else if c.calm {
                Some(Controls {
                    throttle: if c.vehicle.car.forward() > 0.3 {
                        -1.
                    } else {
                        0.
                    },
                    ..Default::default()
                })
            } else {
                match chase_controls(
                    c,
                    &mut self.routes,
                    frame,
                    goal,
                    self.wanted.seen(),
                    self.wanted.heat(),
                    self.wanted.stars(),
                    behind,
                    other_pit,
                    &other_cars[..other_count],
                    traffic,
                    random,
                ) {
                    Ok(controls) => Some(controls),
                    Err(error) if unavailable(error) => {
                        c.held = true;
                        self.hold = Some(error);
                        credit.index+=1;continue;
                    }
                    Err(error) => return Err(error),
                }
            };
            let controls = if !c.wrecked && (!c.crew || c.vehicle.car.door.is_some()) {
                c.follower.reverse = 0.;
                c.follower.stuck = 0.;
                Some(Controls { handbrake: true, ..Default::default() })
            } else { controls };
            #[cfg(feature="rapier-physics")]
            let finite=if let Some(m)=c.vehicle.car.external_motion {
                if m.wheel_count!=4||!m.valid_wheels()||if let Some(source)=&self.source_storage{source.mover_stamp!=Some((m.owner,m.sequence))||!source.movers.contains(&c.vehicle.id())}else{self.r2_movers.as_ref().is_none_or(|(epoch,seq,keys)|*epoch!=m.owner||*seq!=m.sequence||!keys.contains(&Some(c.vehicle.id())))} {return Err(NetworkError::Invalid("police sole finite mover"));}
                true
            }else{false};
            #[cfg(not(feature="rapier-physics"))]
            let finite=false;
            #[cfg(feature="rapier-physics")]
            {c.r2_controls=controls;}
            if finite||c.source_birth.is_some() {c.vehicle.support.track(frame.environment.world(),c.vehicle.car.x,c.vehicle.car.y);}else{
            native_car::advance_on(
                &mut c.vehicle.car,
                &mut c.vehicle.support,
                frame.environment.world(),
                controls,
                frame.dt,
                frame.conditions,
                Default::default(),
            )
            .map_err(motion_error)?;
            }
            c.transform = presentation::car_transform(
                &c.vehicle.car,
                &c.vehicle.support,
                frame.environment.world(),
            )
            .map_err(|_| NetworkError::Invalid("police car actual transform"))?;
            let own_level = c
                .vehicle
                .support
                .height
                .is_some_and(|h| (h - frame.target.z).abs() < 3.);
            let dist = distance([c.vehicle.car.x, c.vehicle.car.y], frame.target.point);
            let there = !frame.target.in_car
                && dist < 60.
                && c.path
                    .as_ref()
                    .is_some_and(|p| p.line().length() - c.follower.station < 8.);
            let out = c.crew
                && self.wanted.seen()
                && !frame.target.air
                && own_level
                && c.vehicle.car.speed() < 1.
                && (if frame.target.in_car {
                    frame.target.speed < 2. && dist < 14.
                } else {
                    (dist < 24. && !c.passing) || behind || there
                });
            let halted = c.halt && c.vehicle.car.speed() < 1.;
            if halted {
                c.halt = false;
            }
            if out || (halted && c.crew && c.vehicle.car.rollover().is_none()&&!c.vehicle.car.overturned()) {
                self.get_out_owned(index, traffic, frame.environment)?;
            }
                credit.prepared=true;
            }
            if full{
                let c=&mut self.cars[index];
                if c.chasing(){
                    let point=[c.vehicle.car.x,c.vehicle.car.y];
                    let from=c.vehicle.support.height.ok_or(NetworkError::Invalid("Source car shot current support"))?;
                    let result=police::car_shot(&mut c.reload,police::CarShotFrame{
                        shot:police::ShotFrame{from:[point[0],point[1],from+c.vehicle.car.dimensions().height+0.1],to:[frame.target.point[0],frame.target.point[1],frame.target.z+if frame.target.in_car{credit.target_height*0.7}else{1.1}],speed:frame.target.speed,stars:self.wanted.stars(),armed_on_foot:frame.target.armed && !frame.target.in_car,difficulty:frame.guns},
                        dt:frame.dt,crew:c.crew && (frame.target.in_car || frame.target.armed),hunting:!self.wanted.seen()&&self.wanted.heat()>0.,target_air:frame.target.air,same_level:(from-frame.target.z).abs()<3.,arresting:self.arresting,
                    },&mut||clear(frame.environment.world(),point,frame.target.point),random);
                    match result{
                        Err(error)if unavailable(error)=>{
                            self.response_demand=Some([(point[0]+frame.target.point[0])*0.5,(point[1]+frame.target.point[1])*0.5]);self.hold=Some(error);
                            self.source_storage.as_mut().ok_or(NetworkError::Invalid("Source car shot readiness owner"))?.car_prefix=Some(credit);return Ok(());
                        }
                        Err(error)=>return Err(error),
                        Ok(Some(shot))=>{
                            let car=c.vehicle.id();self.emit(Event::CarShot{car,shot})?;
                            credit.shot=Some((car,shot));continue;
                        }
                        Ok(None)=>{},
                    }
                }
            }
            credit.prepared=false;credit.index+=1;
        }
        self.finish_cars(frame,traffic,random)?;
        self.air_credit=Some(AirPrefix{epoch:frame.epoch,stamp:frame.stamp,dt:frame.dt,target:frame.target,policy,guns:frame.guns});
        self.finish_air_and_officers(frame,traffic,motion,pictures,policy,random,on_busted)
    }
    #[allow(clippy::too_many_arguments)]
    fn finish_air_and_officers<E:Environment,H:HostBodies>(
        &mut self,frame:&mut Frame<'_,E,H>,traffic:&mut NativeTraffic,
        motion:&mut native_motion::NativeMotion,pictures:&impl Pictures,
        policy:police::Step,random:&mut impl FnMut()->f64,
        effects:&mut impl FnMut(&mut Self,&mut H,&mut NativeCrowd,&mut NativeTraffic,
            &mut native_motion::NativeMotion,Effect,&mut dyn FnMut()->f64)->Result<(),NetworkError>,
    )->Result<(),NetworkError>{
        let wanted=police::air::watching_for_stars(self.wanted.stars())?;
        if wanted>0&&self.air.is_none(){
            match air::State::new(frame.epoch,frame.navigation.drive.budget()){
                Ok(air)=>self.air=Some(Box::new(air)),
                Err(NetworkError::Limit(_))=>{self.hold=Some(NetworkError::Limit("police air retained owner credit"));return Ok(());},
                Err(error)=>return Err(error),
            }
        }
        if let Some(air)=&mut self.air{
            let r=&mut self.air_random;
            let complete=air.advance(frame.epoch,frame.stamp,frame.dt,self.search.air_target(policy.goal),wanted,
                &mut||{*r^=*r<<13;*r^=*r>>17;*r^=*r<<5;f64::from(*r)/4294967296.},
                &mut|point|frame.environment.air_height(point),&mut|capacity|pictures.air(&self.assets,capacity))?;
            if !complete{self.hold=Some(NetworkError::Invalid("police air actual surface or picture pending"));return Ok(());}
        }
        self.air_credit=None;self.hold=None;
        self.step_officers(frame,traffic,motion,policy,random,effects)
    }
    pub(crate) fn air(&self)->Option<&air::State>{self.air.as_deref()}
    pub(crate) fn response_demand(&self)->Option<Point>{self.response_demand}
    pub(crate) fn shot_readiness(&mut self,point:Option<Point>){self.response_demand=point;}
    pub(crate) fn air_mut(&mut self)->Option<&mut air::State>{self.air.as_deref_mut()}
    fn early_credit(&self)->Option<&EarlyPrefix>{self.source_storage.as_ref().and_then(|s|s.early_prefix.as_ref())}
    fn car_credit(&self)->Option<&CarPrefix>{self.source_storage.as_ref().and_then(|s|s.car_prefix.as_ref())}
    pub(crate) fn pending_operation(&self) -> &'static str {
        if let Some(p) = self.early_credit() {
            return match p.stage {
                EarlyStage::Patrol => "actual_police_patrol",
                EarlyStage::Wanted => "actual_police_wanted",
                EarlyStage::Enlist => "actual_police_enlist",
                EarlyStage::Send => "actual_police_send",
                EarlyStage::Spawn => "actual_police_spawn",
                EarlyStage::Trim => "actual_police_trim",
            };
        }
        if let Some(p) = self.car_credit() {
            return if p.shot.is_some() { "actual_police_car_shot" } else { "actual_police_car" };
        }
        if let Some(p) = &self.officer_credit {
            return if p.shot.is_some() { "actual_police_officer_shot" } else { "actual_police_officer" };
        }
        if self.response_credit.is_some() { "actual_police_response" } else { "actual_police_air" }
    }
    pub(crate) fn air_pending(&self)->bool{self.air_credit.is_some()||self.response_credit.is_some()||self.officer_credit.is_some()||self.car_credit().is_some()||self.early_credit().is_some()}
    pub(crate) fn air_credit_matches(&self,epoch:u32,dt:f64)->bool{self.air_credit.as_ref().is_some_and(|p|p.epoch==epoch&&p.dt==dt)||self.response_credit.as_ref().is_some_and(|p|p.epoch==epoch&&p.dt==dt)||self.officer_credit.as_ref().is_some_and(|p|p.epoch==epoch&&p.dt==dt)||self.car_credit().is_some_and(|p|p.epoch==epoch&&p.dt==dt)||self.early_credit().is_some_and(|p|p.epoch==epoch&&p.dt==dt)}
    pub(crate) fn air_frame_target(&self)->Option<Target>{self.response_credit.as_ref().map(|p|p.target).or_else(||self.air_credit.as_ref().map(|p|p.target)).or_else(||self.officer_credit.as_ref().map(|p|p.target)).or_else(||self.car_credit().map(|p|p.target)).or_else(||self.early_credit().map(|p|p.target))}
    fn spawn_chaser<E: Environment, H: HostBodies>(
        &mut self,
        frame: &Frame<'_, E, H>,
        traffic:&NativeTraffic,
        motion:&native_motion::NativeMotion,
        pictures: &impl Pictures,
        at: Point,
        random: &mut impl FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        if let Err(error) = self.capacity(pictures, frame.protected_ids, true) {
            self.hold = Some(error);
            return Ok(false);
        }
        let edges = match self
            .routes
            .edges(frame.navigation, frame.coverage, at, 300.)
        {
            Ok(edges) => edges,
            Err(error) if unavailable(error) => {
                self.hold = Some(error);
                return Ok(false);
            }
            Err(error) => return Err(error),
        };
        // Search all 30 streets before stalling a pursuit. The first batch
        // can yield to the normal 1.5 s timer. On the next batch retain the
        // first unready proposal while looking for an already supported one.
        // No actor, physical owner, crew or event exists until adoption.
        let search = if cfg!(all(feature = "rapier-physics", not(target_arch = "wasm32")))
            && self.full_source() && self.hold.is_none()
        {
            self.send_t.map_or(StreetSearch::Wait, |t| t.search(self.pending_chaser.is_some()))
        } else {
            StreetSearch::Wait
        };
        let mut fallback = None;
        let mut remaining = self.pending_chaser.as_ref().map_or(30, |(_, n)| *n);
        'street: while remaining > 0 || self.pending_chaser.is_some() {
            let candidate = if let Some((candidate, _)) = self.pending_chaser.take() {
                candidate
            } else {
                remaining -= 1;
                if edges.is_empty() {
                    break;
                }
                let e = &edges[(sample(random)? * edges.len() as f64) as usize];
                if e.raw().bridge || e.raw().tunnel || e.path().length() < 12. {
                    continue;
                }
                let station = sample(random)? * e.path().length();
                let p = e.path().at(station);
                let d = distance([p.x, p.y], at);
                if !(140. ..=300.).contains(&d) || !frame.environment.offscreen([p.x, p.y]) {
                    continue;
                }
                match sop_core::traffic::PoliceConstructor::on_source_edge(
                    &frame.navigation.drive, e, station, random,
                ) {
                    Ok(candidate) => candidate,
                    // A second proposal must fit alongside the first one.
                    Err(NetworkError::Limit("retained graph budget")) if fallback.is_some() => break,
                    Err(error) => return Err(error),
                }
            };
            // Check the actual samples in Source order. An unloaded cell
            // never qualifies as free space. A retained choice must retry
            // that exact site and may not advance the timer or the RNG.
            let mut missing_ground = false;
            for [x, y] in candidate.car().world_samples() {
                if frame.environment.world().outside_coverage(x, y) {
                    continue 'street;
                }
                if !frame.environment.world().ready(x, y) {
                    missing_ground = true;
                    break;
                }
                if frame.environment.world().grid_at(x, y) != 0 {
                    continue 'street;
                }
            }
            let mut support = Support::default();
            let mut missing_peer = None;
            if !missing_ground {
                support.track(frame.environment.world(), candidate.car().x, candidate.car().y);
                if self.full_source() {
                    let peers = BirthPeers { traffic, motion, bodies: &*frame.bodies, police: &self.cars, staged: &[] };
                    match frame.environment.source_birth(candidate.car(), &support, None, (frame.epoch,frame.stamp), peers)? {
                        BirthReady::Missing(point) => missing_peer = Some(point),
                        BirthReady::Blocked if search == StreetSearch::PreferReady => continue,
                        BirthReady::Blocked => {
                            self.hold = None;
                            self.response_demand = None;
                            return Ok(false);
                        }
                        BirthReady::Ready => {}
                    }
                }
            }
            if missing_ground || missing_peer.is_some() {
                if search == StreetSearch::RetryLater {
                    self.send_t.as_mut().unwrap().deferred = true;
                }
                if search.stop_on_missing(&mut fallback, (candidate, missing_peer)) { break; }
                continue;
            }
            drop(fallback);
            let physical_birth = if self.full_source() {
                Some(frame.environment.birth_frame((frame.epoch,frame.stamp))?.marker())
            } else { None };
            let mut vehicle = candidate.adopt(&frame.navigation.drive, &self.ids, support)?;
            if sample(random)? < police::response(self.wanted.stars())?.ram {
                vehicle
                    .car
                    .armour_police()
                    .map_err(|_| NetworkError::Invalid("police chase ram"))?;
            }
            self.reserve_crew(vehicle.id())?;
            self.enlist(vehicle, frame.environment.world())?;
            if self.full_source(){let c=self.cars.last_mut().unwrap();c.source_birth=physical_birth;c.held=true;}
            return Ok(true);
        }
        if let Some((candidate, missing_peer)) = fallback {
            self.pending_chaser = Some((candidate, remaining));
            self.hold = Some(NetworkError::Invalid(if let Some(p) = missing_peer {
                self.response_demand = Some(p);
                "Police actual sealed birth geometry pending"
            } else {
                "police spawn collision support unavailable"
            }));
        }
        Ok(false)
    }
    // Police finishes after readback but before Traffic consumes this tick.
    // Transfer the same receipt and lease together, even on a failed adoption.
    fn return_patrol(
        &mut self,
        i: usize,
        traffic: &mut NativeTraffic,
        graph: &sop_core::network::DriveGraph,
        edge: Arc<sop_core::network::DriveEdge>,
        station: f64,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        #[cfg(feature = "rapier-physics")]
        let slot = if let Some(m) = self.cars[i].vehicle.car.external_motion {
            let stamp = (m.owner, m.sequence);
            let id = self.cars[i].vehicle.id();
            let current = if let Some(source) = &self.source_storage {
                source.movers.iter().position(|k| *k == id).filter(|_| source.mover_stamp == Some(stamp))
            } else {
                self.r2_movers.as_ref().and_then(|(epoch, seq, keys)| {
                    keys.iter().position(|k| *k == Some(id)).filter(|_| (*epoch, *seq) == stamp)
                })
            };
            Some(current.ok_or(NetworkError::Invalid("returning patrol Police receipt"))?)
        } else {
            None
        };
        let c = self.cars.remove(i);
        if let Err(error) = traffic.rejoin_police(graph, c.vehicle, edge, station, random) {
            self.cars.insert(i, Chase { vehicle: error.vehicle, ..c });
            return Err(error.error);
        }
        #[cfg(feature = "rapier-physics")]
        if let Some(slot) = slot {
            if let Some(source) = &mut self.source_storage {
                source.movers.remove(slot);
            } else if let Some((_, _, keys)) = &mut self.r2_movers {
                keys[slot] = None;
            }
        }
        Ok(())
    }
    fn finish_cars<E: Environment, H: HostBodies>(
        &mut self,
        frame: &Frame<'_, E, H>,
        traffic: &mut NativeTraffic,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let mut i = 0;
        while i < self.cars.len() {
            let c = &self.cars[i];
            let id = c.vehicle.id();
            let waiting = self.officers.iter().any(|o| o.car == id);
            let d = distance([c.vehicle.car.x, c.vehicle.car.y], frame.target.point);
            let gone = !waiting
                && frame
                    .environment
                    .offscreen([c.vehicle.car.x, c.vehicle.car.y])
                && d > if c.calm || c.wrecked { 120. } else { 450. };
            if gone {
                let c = self.cars.remove(i);
                self.emit(Event::Retired {
                    car: c.vehicle.id(),
                })?;
                if let Some(retirement)=frame.retirement{
                    let driven=c.driven();
                    (retirement.borrow_mut())(c.vehicle,driven)?;
                }
                continue;
            }
            if c.calm && !c.wrecked && !waiting && c.crew && c.vehicle.car.door.is_none() && c.vehicle.car.forward().abs() < 0.5 {
                let mut best = None;
                for e in self.routes.edges(
                    frame.navigation,
                    frame.coverage,
                    [c.vehicle.car.x, c.vehicle.car.y],
                    15.,
                )? {
                    let q = sop_core::network::project(
                        e.path(),
                        c.vehicle.car.x,
                        c.vehicle.car.y,
                        0.,
                        e.path().length(),
                    );
                    let score = q.d + 8. * (1. - (c.vehicle.car.h - e.path().at(q.s).ang).cos());
                    if q.d <= 12. && best.as_ref().is_none_or(|(_, _, old)| score < *old) {
                        best = Some((e, q.s, score));
                    }
                }
                if let Some((edge, station, _)) = best {
                    self.return_patrol(i, traffic, &frame.navigation.drive, edge, station, random)?;
                    continue;
                }
            }
            i += 1;
        }
        Ok(())
    }
    fn step_officers<E: Environment, H: HostBodies>(
        &mut self,
        frame: &mut Frame<'_, E, H>,
        traffic: &mut NativeTraffic,
        motion: &mut native_motion::NativeMotion,
        policy: police::Step,
        random: &mut impl FnMut() -> f64,
        on_busted: &mut impl FnMut(
            &mut Self,
            &mut H,
            &mut NativeCrowd,
            &mut NativeTraffic,
            &mut native_motion::NativeMotion,
            Effect,
            &mut dyn FnMut() -> f64,
        ) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        let mut credit = self.officer_credit.take().unwrap_or(OfficerPrefix {
            epoch: frame.epoch,
            stamp: frame.stamp,
            dt: frame.dt,
            target: frame.target,
            policy,
            guns: frame.guns,
            index: 0,
            target_key: frame.target.in_car.then(|| frame.bodies.controlled_key()),
            shot: None,
        });
        if credit.epoch != frame.epoch || credit.stamp != frame.stamp || credit.dt != frame.dt {
            self.officer_credit = Some(credit);
            return Err(NetworkError::Invalid("Source officer retained frame"));
        }
        frame.target = credit.target;
        frame.guns = credit.guns;
        self.hold = None;
        let mut i = credit.index;
        if let Some((person, shot)) = credit.shot {
            match on_busted(
                self,
                frame.bodies,
                frame.crowd,
                traffic,
                motion,
                Effect::Shot { person, shot },
                random,
            ) {
                Err(NetworkError::Invalid("police shot recovery source pending")) => {
                    self.hold = Some(NetworkError::Invalid("police shot recovery source pending"));
                    self.officer_credit = Some(credit);
                    return Ok(());
                }
                result => result?,
            }
            credit.shot = None;
            i += 1;
        }
        while i < self.officers.len() {
            let mut historical = [None; MAX_OFFICERS];
            let snapshots:&mut [Option<police::OtherOfficer>]=if let Some(source)=&mut self.source_storage{source.snapshots.resize(self.officers.len(),None);&mut source.snapshots}else{&mut historical};
            for (to, o) in snapshots.iter_mut().zip(&self.officers) {
                *to = Some(o.state.snapshot(&o.actor));
            }
            let o = &mut self.officers[i];
            if o.actor.led {
                if frame
                    .environment
                    .world()
                    .ready(o.actor.point[0], o.actor.point[1])
                {
                    o.support.track(
                        frame.environment.world(),
                        o.actor.point[0],
                        o.actor.point[1],
                    );
                }
                i += 1;
                continue;
            }
            let own_ride = self
                .cars
                .iter()
                .any(|c| c.vehicle.id() == o.car && !c.wrecked);
            let own = self
                .cars
                .iter()
                .find(|c| c.vehicle.id() == o.car)
                .map(|c| &c.vehicle.car)
                .or_else(|| traffic.vehicle(o.car).map(|v|&v.car))
                .or_else(|| motion.vehicle(o.car).map(|v|&v.car))
                .or_else(||frame.bodies.body(native_motion::Key::City(o.car)).map(|b|b.car))
                .ok_or(NetworkError::Invalid("officer actual retained car"))?;
            // The complete Source foot-search rectangle is required before
            // timers, random choices or axis movement can change this actor.
            let goal = if o.state.back {
                if own_ride{[own.x,own.y]}else{[2.*o.actor.point[0]-frame.target.point[0],2.*o.actor.point[1]-frame.target.point[1]]}
            } else if let Some(post) = o.state.post().filter(|_| {
                distance(o.actor.point, policy.goal.point) > 30. || frame.target.speed > 2.
            }) {
                post
            } else {
                policy.goal.point
            };
            if let Err(error) = frame.environment.foot_scope(o.actor.point, goal) {
                o.held = true;
                self.hold = Some(error);
                i += 1;
                continue;
            }
            o.held = false;
            // The Source target keeps its actual Car reference through a
            // synchronous wasted/exit callback. Control may now belong to a
            // different role; resolve the retained SAME full key instead.
            let target_car = credit.target_key.and_then(|key| {
                frame.bodies.body(key).map(|body| body.car).or_else(|| {
                    if let native_motion::Key::City(id) = key {
                        traffic
                            .vehicle(id)
                            .or_else(|| motion.vehicle(id))
                            .or_else(|| {
                                self.cars
                                    .iter()
                                    .find(|c| c.vehicle.id() == id)
                                    .map(|c| &c.vehicle)
                            })
                            .map(|vehicle| &vehicle.car)
                    } else {
                        None
                    }
                })
            });
            if frame.target.in_car && target_car.is_none() {
                return Err(NetworkError::Invalid("officer actual controlled body"));
            }
            let height = o
                .support
                .height
                .ok_or(NetworkError::Invalid("officer real support height"))?;
            let mut scene = FootScene {
                environment: frame.environment,
                traffic,
                snapshots,
            };
            let outcome = police::walk_officer_armed(
                &mut o.state,
                &mut o.actor,
                frame.navigation.drive.budget(),
                police::FootFrame {
                    me: frame.target,
                    goal: policy.goal.point,
                    live: self.wanted.seen(),
                    target_car,
                    own_car: own,
                    own_key: o.car,
                    own_ride,
                    height,
                    heat: self.wanted.heat(),
                    moved: policy.moved,
                    arresting: self.arresting,
                },
                frame.dt,
                &mut scene,
                random,
                Some(frame.guns),
            )?;
            o.support.track(
                frame.environment.world(),
                o.actor.point[0],
                o.actor.point[1],
            );
            if o.support.height.is_none_or(|h| !h.is_finite()) {
                return Err(NetworkError::Invalid("officer moved support"));
            }
            let id = o.id();
            let car = o.car;
            let door = o.state.door;
            if let Some(tackled) = outcome.busted {
                self.emit(Event::Busted {
                    person: id,
                    tackled,
                })?;
                // No live actor/car borrow crosses the synchronous Source
                // callback. Missions, kept-body and arrest receipts happen
                // BEFORE any later officer consumes the shared RNG.
                on_busted(
                    self,
                    frame.bodies,
                    frame.crowd,
                    traffic,
                    motion,
                    Effect::Busted {
                        person: id,
                        tackled,
                    },
                    random,
                )?;
            }
            if let Some(shot) = outcome.shot {
                self.emit(Event::Shot { person: id, shot })?;
                credit.index = i;
                credit.shot = Some((id, shot));
                match on_busted(
                    self,
                    frame.bodies,
                    frame.crowd,
                    traffic,
                    motion,
                    Effect::Shot { person: id, shot },
                    random,
                ) {
                    Err(NetworkError::Invalid("police shot recovery source pending")) => {
                        self.hold =
                            Some(NetworkError::Invalid("police shot recovery source pending"));
                        self.officer_credit = Some(credit);
                        return Ok(());
                    }
                    result => result?,
                }
                credit.shot = None;
            }
            if outcome.returned {
                let c = self
                    .cars
                    .iter_mut()
                    .find(|c| c.vehicle.id() == car)
                    .ok_or(NetworkError::Invalid("officer return chase owner"))?;
                c.crew = true;
                c.vehicle.car.open_door(door, false);
                let mut officer = self.officers.remove(i);
                let role = officer.role();
                officer
                    .controller
                    .release(&self.assets.role(role).source)
                    .map_err(|_| NetworkError::Invalid("police returning figure"))?;
                #[cfg(feature = "rapier-physics")]
                self.r2_person_retired(officer.id());
                self.controllers[role].push(officer.controller);
                self.crew.push(Crew {
                    car,
                    lease: officer.lease,
                });
                self.emit(Event::OfficerReturned { car, person: id })?;
                continue;
            }
            if outcome.gone {
                let mut officer = self.officers.remove(i);
                let role = officer.role();
                #[cfg(feature = "rapier-physics")]
                self.r2_person_retired(officer.id());
                officer
                    .controller
                    .release(&self.assets.role(role).source)
                    .map_err(|_| NetworkError::Invalid("officer actual figure release"))?;
                self.controllers[role].push(officer.controller);
                continue;
            }
            i += 1;
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn report<E: Environment>(
        &mut self,
        kind: Crime,
        at: Point,
        environment: &E,
        traffic: &NativeTraffic,
        crowd: &NativeCrowd,
        nav: &Navigation,
        coverage: &Coverage,
        dim: f64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<CrimeResult, NetworkError> {
        let target = self.target.ok_or(NetworkError::Invalid(
            "police actual observer frame unavailable",
        ))?;
        let seen = self.wanted.seen();
        let mut eyes = Eyes {
            environment,
            traffic,
            crowd,
            cars: &self.cars,
            officers: &self.officers,
            air:self.air.as_deref(),
            routes: &mut self.routes,
            nav,
            coverage,
            seen,
            dim,
        };
        if self.notice_sequence == u64::MAX {
            return Err(NetworkError::Limit("police notice sequence"));
        }
        let result = self
            .wanted
            .crime(kind, at, target.z, target.level, &mut eyes, random)?;
        self.notice(Some(kind), Some(result), at)?;
        Ok(result)
    }
    /// Pure preflight before an actual pair mutates either body. It certifies
    /// both real doorway points and the privately reserved future person.
    /// Exact existing crew doorway readiness, before any Police.take effects.
    pub fn player_take_support(&self,vehicle:&CityVehicle,world:&impl Ground)->Result<Option<Point>,NetworkError>{
        if !vehicle.has_city_owner(&self.ids)||vehicle.police_body_key().is_none(){return Err(NetworkError::Invalid("actual Police.take body"));}
        if !self.crew.iter().any(|c|c.car==vehicle.id()){return Ok(None);}
        let car=&vehicle.car;let d=car.dimensions().width/2.+0.7;let q=[-car.h.sin()*d,car.h.cos()*d];
        Ok([[car.x+q[0],car.y+q[1]],[car.x-q[0],car.y-q[1]]].into_iter().find(|p|!world.ready(p[0],p[1])))
    }
    pub fn preflight_player_take(&self,vehicle:&CityVehicle,environment:&impl Environment)->Result<(),NetworkError>{
        if !vehicle.has_city_owner(&self.ids)||vehicle.police_body_key().is_none(){return Err(NetworkError::Invalid("actual Police.take body"));}
        self.preflight_crew_exit(vehicle.id(),&vehicle.car,environment,true)
    }
    pub fn preflight_hit_cop(
        &self,
        id: CityActorId,
        car: &Car,
        environment: &impl Environment,
    ) -> Result<(), NetworkError> {
        self.preflight_crew_exit(id,car,environment,false)
    }
    fn preflight_crew_exit(
        &self,
        id: CityActorId,
        car: &Car,
        environment: &impl Environment,
        source_take:bool,
    ) -> Result<(), NetworkError> {
        if !self.crew.iter().any(|c| c.car == id) || (!source_take&&(car.rollover().is_some() || car.overturned())) {
            return Ok(());
        }
        if self.officers.len() >= self.officer_capacity()
            || self.controllers[(self.ordinal%2)as usize].is_empty()
            || self.events.len() + 2 > self.events.capacity()
            || self.ordinal == u64::MAX
        {
            return Err(NetworkError::Limit("police contact officer obligations"));
        }
        let offset = car.dimensions().width / 2. + 0.7;
        let left = [-car.h.sin() * offset, car.h.cos() * offset];
        for p in [
            [car.x + left[0], car.y + left[1]],
            [car.x - left[0], car.y - left[1]],
        ] {
            if !environment.world().ready(p[0], p[1]) {
                return Err(NetworkError::Invalid("police doorway support unavailable"));
            }
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn crime<E: Environment>(
        &mut self,
        kind: Crime,
        at: Point,
        cop: Option<CityActorId>,
        environment: &E,
        traffic: &mut NativeTraffic,
        motion: &mut native_motion::NativeMotion,
        crowd: &NativeCrowd,
        nav: &Navigation,
        coverage: &Coverage,
        dim: f64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<CrimeResult, NetworkError> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        let result = (|| {
            if kind == Crime::HitCop
                && let Some(id) = cop
                && self.crew.iter().any(|c| c.car == id)
            {
                if let Some(v) = traffic.vehicle(id) {
                    self.preflight_hit_cop(id, &v.car, environment)?;
                    if v.car.rollover().is_none()&&!v.car.overturned() {
                        self.reserve_source_counts(1,0)?;
                        if self.cars.len() >= self.car_capacity() {
                            return Err(NetworkError::Limit("police crime chase capacity"));
                        }
                        presentation::car_transform(&v.car, &v.support, environment.world())
                            .map_err(|_| NetworkError::Invalid("police crime body support"))?;
                        let vehicle = self.take_patrol(traffic,id)?;
                        self.enlist(vehicle, environment.world())?;
                    }
                }
                if let Some(index) = self.cars.iter().position(|c| c.vehicle.id() == id) {
                    if self.cars[index].vehicle.car.rollover().is_none()&&!self.cars[index].vehicle.car.overturned() {
                        if self.cars[index].vehicle.car.speed() > 1. {
                            self.cars[index].halt = true;
                        } else {
                            self.get_out_owned(index, traffic, environment)?;
                        }
                    }
                } else if let Some(v) = motion.vehicle_mut(id) {
                    // A high-closing Source release has ALREADY made this car
                    // loose. It stays there; no invented Police.enlist occurs.
                    self.preflight_hit_cop(id, &v.car, environment)?;
                    self.get_out(v, traffic, environment, None)?;
                }
            }
            self.report(
                kind,
                at,
                environment,
                traffic,
                crowd,
                nav,
                coverage,
                dim,
                random,
            )
        })();
        if let Err(error) = result {
            self.fault = Some(error)
        }
        result
    }
}

struct FootScene<'a, E: Environment> {
    environment: &'a E,
    traffic: &'a NativeTraffic,
    snapshots: &'a [Option<police::OtherOfficer>],
}
impl<E: Environment> police::FootScene for FootScene<'_, E> {
    fn blocked(&mut self, at: Point) -> Result<bool, NetworkError> {
        blocked(self.environment.world(), at)
    }
    fn clear(&mut self, a: Point, b: Point) -> Result<bool, NetworkError> {
        clear(self.environment.world(), a, b)
    }
    fn body_at(
        &mut self,
        at: Point,
        r: f64,
        skip: Option<CityActorId>,
    ) -> Result<bool, NetworkError> {
        body_at(self.traffic, at, r, skip)
    }
    fn officers(&self, visit: &mut dyn FnMut(police::OtherOfficer)) {
        for o in self.snapshots.iter().flatten() {
            visit(*o)
        }
    }
    fn offscreen(&self, at: Point) -> bool {
        self.environment.offscreen(at)
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "Real Source chase policy, actual controlled body and shared frozen obstacle phase remain explicit"
)]
fn chase_controls<E: Environment, H: HostBodies>(
    chase: &mut Chase,
    routes: &mut native_police_routes::State,
    frame: &Frame<'_, E, H>,
    goal: Target,
    seen: bool,
    heat: f64,
    stars: u8,
    behind: bool,
    other_pit: bool,
    other_cars:&[Point],
    traffic: &NativeTraffic,
    random: &mut impl FnMut() -> f64,
) -> Result<Controls, NetworkError> {
    let c = &chase.vehicle.car;
    let point = [c.x, c.y];
    let dist = distance(point, goal.point);
    let level = chase
        .vehicle
        .support
        .height
        .is_some_and(|h| (h - goal.z).abs() < 3.);
    let hunting = !seen && heat > 0.;
    let drives = goal.in_car || hunting;
    let [vx,vy] = goal.velocity;
    let (dx,dy) = (point[0]-goal.point[0],point[1]-goal.point[1]);
    let (ahead,side) = if goal.speed > 3. {
        ((dx*vx+dy*vy)/goal.speed,(dx*vy-dy*vx)/goal.speed)
    } else { (0.,0.) };
    let same_way = c.forward()*c.h.cos()*vx + c.forward()*c.h.sin()*vy > 0.;
    chase.passing = !drives && goal.speed > 3. && if chase.passing {
        ahead < 5. && ahead > -40.
    } else { ahead < -4. && same_way };
    let passing = chase.passing;
    let driver = police::Driver {
        point,
        heading: c.h,
        forward_speed: c.forward(),
    };
    let pit = if !hunting && goal.in_car && dist < 40. && level {
        let target = frame.bodies.body(frame.bodies.controlled_key())
            .ok_or(NetworkError::Invalid("PIT actual controlled body"))?.car;
        let key = chase.vehicle.id();
        chase.pit.update(
            stars, c, target, goal.speed, other_pit, frame.dt,
            &mut |p| {
                if frame.environment.world().outside_coverage(p[0], p[1]) { return Ok(true); }
                if !frame.environment.world().ready(p[0], p[1]) {
                    return Err(NetworkError::Invalid("PIT collision support unavailable"));
                }
                // Source pitting uses the unlevelled grid and the same frozen
                // cars/trams/pieces obstacle phase as its ordinary bodyAt.
                Ok(frame.environment.world().grid_at(p[0], p[1]) != 0
                    || body_at(traffic, p, 0.8, Some(key))?)
            }, random,
        )?
    } else {
        chase.pit.clear();
        None
    };
    let mut aim = if let Some(pit) = pit {
        pit
    } else if !hunting
        && goal.in_car
        && dist < 40.
        && level
        && sight::visible(frame.environment.world(), point, goal.point)?
    {
        let t = 0.8f64.min(dist / 25.);
        let mut aim=police::Aim{point:[goal.point[0]+goal.velocity[0]*t,goal.point[1]+goal.velocity[1]*t],speed:12f64.max(goal.speed+6.)};
        let d=distance(aim.point,point).max(1.);let u=[(aim.point[0]-point[0])/d,(aim.point[1]-point[1])/d];
        let block=other_cars.iter().find(|p|{let v=[p[0]-point[0],p[1]-point[1]];let along=v[0]*u[0]+v[1]*u[1];along>2.&&along<dist-2.&&(v[0]*u[1]-v[1]*u[0]).abs()<2.6});
        if let Some(block)=block {
            let heading=if goal.speed>2.{goal.velocity[1].atan2(goal.velocity[0])}else{u[1].atan2(u[0])};let n=[-heading.sin(),heading.cos()];
            let side=if let Some(side)=chase.side{side}else{let offset=(point[0]-block[0])*n[0]+(point[1]-block[1])*n[1];let side=if offset!=0.{offset.signum()}else if sample(random)?<0.5{-1.}else{1.};chase.side=Some(side);side};
            aim.point[0]+=n[0]*side*3.;aim.point[1]+=n[1]*side*3.;aim.speed+=3.;
        }else{chase.side=None;}
        aim
    } else {
        chase.follower.replan -= frame.dt;
        if chase
            .path
            .as_ref()
            .is_some_and(|p| !p.valid(&frame.navigation.drive, &frame.navigation.walk))
        {
            chase.path = None;
            chase.follower.replan = 0.;
        }
        if chase.crew
            && (chase.follower.replan < 0.
                || ((drives || passing)
                    && chase.cut.is_none()
                    && chase
                        .path
                        .as_ref()
                        .is_some_and(|p| chase.follower.station > p.line().length() - if passing {10.} else {6.})))
        {
            let to = if chase.cut.is_some() {
                chase.cut
            } else if goal.in_car {
                None
            } else {
                let k = if hunting { 0. } else if passing { 3. } else { (dist/15.).clamp(0.5,2.5) };
                routes.roadside(frame.navigation, frame.coverage,
                    [goal.point[0]+vx*k,goal.point[1]+vy*k], goal.level)?
            };
            chase.path = optional_way(routes.route(
                frame.navigation,
                frame.coverage,
                point,
                to.unwrap_or(goal.point),
                [
                    chase
                        .vehicle
                        .support
                        .level
                        .ok_or(NetworkError::Invalid("police actual car level"))?,
                    goal.level,
                ],
            ))?;
            chase.follower.station = 0.;
            chase.follower.replan = 1.2 + sample(random)? * 0.8;
        }
        let mut aim = if let Some(path) = &chase.path {
            let mut aim = police::along(
                driver,
                &mut chase.follower,
                path.line(),
                path.foot(),
                if chase.cut.is_some() {27.} else if hunting { 13. } else { 24. },
                14.,
            )?;
            if let Some(cut)=chase.cut {aim.speed=aim.speed.min(((distance(point,cut)-8.)*0.8).clamp(0.,27.));}
            if !drives {
                aim.speed = aim.speed.min(
                    ((path.line().length() - chase.follower.station - 4.) * 0.9).clamp(0., 24.),
                );
            }
            if passing && ahead > -16. {
                let (ux,uy) = (vx/goal.speed,vy/goal.speed);
                let k = if side > 0.3 { 1. } else { -1. };
                let across = (aim.point[0]-goal.point[0])*uy-(aim.point[1]-goal.point[1])*ux;
                if across*k < 3. {
                    aim.point[0] += uy*k*(3.-across*k);
                    aim.point[1] -= ux*k*(3.-across*k);
                }
            }
            aim
        } else {
            police::Aim {
                point: goal.point,
                speed: 8.,
            }
        };
        if passing {
            aim.speed = aim.speed.max((goal.speed+6.).min(24.));
        } else if !drives && seen && dist < 24. && level {
            aim.speed = 0.;
        } else if !drives {
            aim.speed = aim.speed.min(if dist < 12. {
                0.
            } else {
                ((dist - 10.) * 0.8).clamp(3., 24.)
            });
        }
        aim
    };
    if behind || !chase.crew || chase.halt {
        aim.speed = 0.;
    }
    if !chase.crew {
        chase.follower.reverse = 0.;
    }
    if !chase.calm && frame.environment.red_against(point, c.h, 22.)? {
        aim.speed = aim.speed.min(5.);
    }
    let mut controls = police::pedals(driver, &mut chase.follower, aim, frame.dt)?;
    controls.handbrake = aim.speed == 0. && c.forward().abs() < 3.;
    Ok(controls)
}

struct Eyes<'a, E: Environment> {
    environment: &'a E,
    traffic: &'a NativeTraffic,
    crowd: &'a NativeCrowd,
    cars: &'a [Chase],
    officers: &'a [Officer],
    air:Option<&'a air::State>,
    routes: &'a mut native_police_routes::State,
    nav: &'a Navigation,
    coverage: &'a Coverage,
    seen: bool,
    dim: f64,
}
impl<E: Environment> Eyes<'_, E> {
    #[allow(
        clippy::too_many_arguments,
        reason = "Source eye pose/heading/support and target support remain explicit independent inputs"
    )]
    fn eye(
        &self,
        point: Point,
        heading: Option<f64>,
        height: f64,
        level: i32,
        at: Point,
        z: f64,
        to_level: i32,
        reach: f64,
    ) -> Result<bool, NetworkError> {
        if level.signum() != to_level.signum() && (height - z).abs() >= 3. {
            return Ok(false);
        }
        let d = distance(point, at);
        if d < 8. {
            return Ok(true);
        }
        let far = if heading.is_some_and(|h| {
            !self.seen && (at[0] - point[0]) * h.cos() + (at[1] - point[1]) * h.sin() < -0.3 * d
        }) {
            reach.min(30.)
        } else {
            reach
        };
        Ok(d < far && sight::visible(self.environment.world(), point, at)?)
    }
}
impl<E: Environment> police::Observations for Eyes<'_, E> {
    fn sees(&mut self, at: Point, far: f64, z: f64, level: i32) -> Result<bool, NetworkError> {
        if self.air.is_some_and(|air|air.sees(at)){return Ok(true);}
        let reach = far * (1. - 0.55 * self.dim.clamp(0., 1.));
        for v in self
            .traffic
            .agents()
            .iter()
            .map(|a| a.vehicle())
            .filter(|v| v.police_body_key().is_some())
            .chain(self.cars.iter().filter(|c| !c.wrecked).map(|c| &c.vehicle))
        {
            let h = v
                .support
                .height
                .ok_or(NetworkError::Invalid("police eye support"))?;
            if self.eye(
                [v.car.x, v.car.y],
                Some(v.car.h),
                h,
                v.support.level.unwrap_or(0),
                at,
                z,
                level,
                reach,
            )? {
                return Ok(true);
            }
        }
        for o in self.officers.iter().filter(|o| o.state.down <= 0.) {
            if self.eye(
                o.actor.point,
                None,
                o.support
                    .height
                    .ok_or(NetworkError::Invalid("officer eye support"))?,
                o.support.level.unwrap_or(0),
                at,
                z,
                level,
                reach,
            )? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn witnesses(&mut self, crime: Crime, at: Point) -> Result<usize, NetworkError> {
        let hear = crime.heard();
        let radius = if hear { 120. } else { 35. };
        let mut count = 0;
        // main.ts onlookers includes knocked-down victims and evicted
        // drivers. The existing report delay gives them time to recover.
        for (_, p, _) in self.crowd.contact_people() {
            if distance([p.x, p.y], at) < radius
                && (hear || sight::visible(self.environment.world(), [p.x, p.y], at)?)
            {
                count += 1;
                if count == 9 {
                    return Ok(count);
                }
            }
        }
        for v in self
            .traffic
            .agents()
            .iter()
            .map(|a| a.vehicle())
            .filter(|v| v.police_body_key().is_none())
        {
            let p = [v.car.x, v.car.y];
            if distance(p, at) < radius && (hear || sight::visible(self.environment.world(), p, at)?) {
                count += 1;
                if count == 9 {
                    return Ok(count);
                }
            }
        }
        Ok(count)
    }
    fn speed_limit(&mut self, at: Point) -> Result<f64, NetworkError> {
        self.routes.speed_limit(self.nav, self.coverage, at)
    }
}

#[path="native_inspector.rs"]
pub mod inspector;


#[cfg(all(test, feature="rapier-physics"))]
#[path = "native_patrol_tests.rs"]
mod patrol_tests;

#[cfg(test)]
mod arrival_retirement_tests {
    use super::*;

    #[test]
    fn source_police_crew_retirement_is_paid_without_fire_and_keeps_real_lease_until_release(){
        use sop_world::streaming::{Budget,Cache};
        let graph=sop_core::network::DriveGraph::default();let ids=CityIds::new(graph.budget(),4).unwrap();
        let constructor=sop_core::traffic::PoliceConstructor::at_roadblock(&graph,police::roadblock::Placed{point:[-4575.99,2042.18],heading:0.},&mut||0.25).unwrap();
        let mut support=Support::default();support.level=Some(0);support.height=Some(12.5);
        let mut vehicle=constructor.adopt(&graph,&ids,support).unwrap();vehicle.car.damage=63.;let id=vehicle.id();
        let mut crew=vec![Crew{car:id,lease:ids.allocate().unwrap()}];assert!(source_car_referenced(&crew,&[],id));
        let quote=crate::native_fire_sources::Sources::capacity_bytes(ids.capacity());
        let tiny=Cache::new(Budget{tiles:1,jobs:1,cpu_bytes:quote-1,gpu_bytes:1}).unwrap();
        let mut state=crate::native_fire_main::State::default();
        assert!(!state.prepare_semantic_owner(2,&graph,&ids,&tiny).unwrap());assert!(state.sources.is_none());assert!(ids.is_live(id));assert_eq!(vehicle.car.damage,63.);assert_eq!(tiny.counts().cpu_bytes,0);
        let cache=Cache::new(Budget{tiles:1,jobs:1,cpu_bytes:quote*3,gpu_bytes:1}).unwrap();
        assert!(state.prepare_semantic_owner(2,&graph,&ids,&cache).unwrap());
        assert!(state.owner.is_none()&&state.assets.is_none()&&state.fires.is_none()&&state.particles.is_none(),"semantic storage must not activate Fire content");
        let paid=cache.counts().cpu_bytes;assert!(paid>=quote);assert!(state.prepare_semantic_owner(2,&graph,&ids,&cache).unwrap());assert_eq!(cache.counts().cpu_bytes,paid,"same-Cache/GPU refresh preserves the existing owner");
        let prepared=state.sources.as_ref().map(|s|std::ptr::from_ref(&**s));
        state.replace_scene_with_prepared_source(2,prepared);
        assert_eq!(cache.counts().cpu_bytes,paid,"the actual post-install effect reset must keep only this prepared owner");
        assert!(state.sources.is_some());state.rebind_presentation(3).unwrap();
        assert!(state.prepare_semantic_owner(3,&graph,&ids,&cache).unwrap());
        let source=state.sources.as_mut().unwrap();source.preflight_retire_actual(id).unwrap();
        source.retire_source(vehicle,None,source_car_referenced(&crew,&[],id),false).unwrap();
        assert!(ids.is_live(id));assert_eq!(source.retained_body(id).unwrap().0.damage,63.);assert_eq!(source.retained_body(id).unwrap().1.height,Some(12.5));
        source.prune_source_retired(None,|key|matches!(key,sop_core::fire::Key::City(k)if source_car_referenced(&crew,&[],k))).unwrap();assert!(ids.is_live(id));
        crew.clear();source.prune_source_retired(None,|key|matches!(key,sop_core::fire::Key::City(k)if source_car_referenced(&crew,&[],k))).unwrap();assert!(!ids.is_live(id));
        drop(state);assert_eq!(cache.counts().cpu_bytes,0);
        let next=ids.allocate().unwrap();assert_eq!(next.id().slot(),id.slot());assert_ne!(next.id().generation(),id.generation());
    }
    #[test]
    fn actual_full_source_storage_keeps_transient_officers_and_refunds_return_room(){
        struct Pavement;
        impl Ground for Pavement{fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}}
        impl Environment for Pavement{
            type World=Self;fn world(&self)->&Self{self}
            fn offscreen(&self,_:Point)->bool{false}
            fn foot_scope(&self,_:Point,_:Point)->Result<(),NetworkError>{Ok(())}
            fn red_against(&self,_:Point,_:f64,_:f64)->Result<bool,NetworkError>{Ok(false)}
        }
        let runtime=tokio::runtime::Runtime::new().unwrap();
        let public=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let assets=runtime.block_on(Assets::prepare(&crate::assets::Assets::new(public.to_str().unwrap()).unwrap())).unwrap();
        let nav=Navigation::default();
        let ids=CityIds::new(nav.drive.budget(),1024).unwrap();
        let traffic=NativeTraffic::new(&nav.drive,ids.clone(),Default::default()).unwrap();
        let motion=native_motion::NativeMotion::with_graph(Default::default(),nav.drive.budget()).unwrap();
        let baseline=nav.drive.budget().usage().bytes;
        let mut wanted=Some(Wanted::new(nav.drive.budget(),16.).unwrap());
        // This CPU storage case uses the private common constructor. Public
        // admission still requires real funded Renderer/Scene/map receipts;
        // this is not a GPU, five-star policy or map-route qualification.
        let mut state=State::new_inner(&nav,&traffic,&motion,assets,16.,&mut wanted,true,Some(123)).unwrap();
        assert!(wanted.is_none());assert_eq!(state.response_stars,5);
        assert!(!state.source_births_pending());

        #[cfg(feature="rapier-physics")]
        {
            // Actual failing state: two live ordinary Police-class chassis,
            // no policy-owned pursuit car. Neither consumes its mover room.
            let first=ids.allocate().unwrap();let second=ids.allocate().unwrap();
            state.install_r2_movers(2,954,[first.id(),second.id()].into_iter()).unwrap();
            let storage=state.source_storage.as_ref().unwrap();
            assert!(storage.movers.is_empty());assert_eq!(storage.mover_stamp,Some((2,954)));
            assert!(ids.is_live(first.id())&&ids.is_live(second.id()));
        }

        #[cfg(not(target_arch="wasm32"))]{
        assert_eq!(state.retired_logical.capacity(),0,"absent full-Source retirement bodies have no cold payload");
        state.reserve_retirement_room(1).unwrap();assert_eq!(state.retired_logical.capacity(),1);
        let room=state.retired_logical.capacity();let paid=nav.drive.budget().usage().bytes;
        let hold=nav.drive.budget().reserve_memory(nav.drive.budget().limits().bytes-paid).unwrap();
        assert_eq!(state.reserve_retirement_room(2),Err(NetworkError::Limit("retained graph budget")));
        assert_eq!(state.retired_logical.capacity(),room);assert!(state.retired_logical.is_empty());drop(hold);
        }
        // Same actual two uniform assets/role pools, under the captured first
        // frame's remaining Graph envelope. No actor, event or ordinal exists yet.
        {
            let storage=state.source_storage.as_mut().unwrap();let budget=storage.budget.clone();
            storage.reserve(&budget,&mut state.cars,&mut state.officers,&mut state.crew,&mut state.controllers,&mut state.events,1,1).unwrap();
            let quotes=state.assets.roles().map(|a|a.controller_quote().unwrap());
            let headers=std::mem::size_of::<Vec<sop_core::network::GraphMemory>>()+2*std::mem::size_of::<sop_core::network::GraphMemory>();
            let heaps=quotes.map(|q|q.construction_bytes-std::mem::size_of::<AvatarController>());
            let paid=budget.usage().bytes;let storage_bytes=storage.paid_bytes();
            let hold=budget.reserve_memory(budget.limits().bytes-paid-headers-heaps[0]).unwrap();
            let held=budget.usage().bytes;
            assert_eq!(storage.controllers(&budget,&mut state.controllers,1,&state.assets),Err(NetworkError::Limit("retained graph budget")));
            assert_eq!(state.controllers.each_ref().map(Vec::len),[0,0]);assert_eq!(storage.paid_bytes(),storage_bytes);
            assert_eq!(budget.usage().bytes,held,"both staged role loans and their metadata refund on refusal");
            assert_eq!(state.ordinal,0);assert_eq!(ids.active(),0);drop(hold);
            let before=budget.usage().bytes;storage.controllers(&budget,&mut state.controllers,1,&state.assets).unwrap();
            assert_eq!(state.controllers.each_ref().map(Vec::len),[1,1]);
            assert_eq!(budget.usage().bytes-before,heaps.iter().sum::<usize>());
            assert!(headers+heaps.iter().sum::<usize>()<237_307,"both guaranteed real role constructors must fit captured first-step headroom");
            for(role,pool)in state.controllers.iter().enumerate(){assert_eq!(pool[0].retained_bytes(),quotes[role].retained_bytes);}
            println!("actual Police controller quotes={quotes:?}, first-role transaction={}B (captured room237307)",headers+heaps.iter().sum::<usize>());
        }
        for n in 0..17{
            state.reserve_source_room(1).unwrap();
            let constructor=sop_core::traffic::PoliceConstructor::at_roadblock(&nav.drive,police::roadblock::Placed{point:[0.,n as f64*12.],heading:0.},&mut||0.25).unwrap();
            let mut support=Support::default();support.track(&Pavement,0.,n as f64*12.);
            let vehicle=constructor.adopt(&nav.drive,&ids,support).unwrap();let id=vehicle.id();
            state.reserve_crew(id).unwrap();state.enlist(vehicle,&Pavement).unwrap();
            state.get_out_owned(state.cars.len()-1,&traffic,&Pavement).unwrap();
        }
        assert_eq!((state.cars.len(),state.officers.len(),ids.active()),(17,17,34));
        {
            let mut game=sop_core::play::Game::default();
            let mut player=crate::native_player_vehicle::NativePlayerVehicle::default();
            let mut base=player.bodies(&mut game);
            let hosted=Bodies::new(&mut base,&mut state).unwrap();
            for i in 0..hosted.external_count(){
                let key=hosted.external_key(i).unwrap();
                assert!(hosted.body(key).is_some() && hosted.road_peer_owned(key,&ids));
            }
            let foreign=CityIds::new(nav.drive.budget(),1024).unwrap();
            #[cfg(feature="rapier-physics")]
            {
                // Match the genuine generation advance from the two ordinary
                // chassis leases above before testing equal bits across cities.
                let first=foreign.allocate().unwrap();let second=foreign.allocate().unwrap();
                // Same scope exit as the ordinary pair: second drops before first.
                assert!(foreign.is_live(first.id())&&foreign.is_live(second.id()));
            }
            let lease=foreign.allocate().unwrap();
            assert_eq!(lease.id(),hosted.external_key(0).and_then(|k|match k{native_motion::Key::City(id)=>Some(id),_=>None}).unwrap());
            assert!(!hosted.road_peer_owned(native_motion::Key::City(lease.id()),&foreign),"hosted responders authenticate their actual lease, never equal bits from another city");
        }

        #[cfg(feature="rapier-physics")]{
            // Same actual leased car, exercising the release consumer's held
            // scope; this private CPU case does not certify a Scene birth.
            struct Missing;
            impl Ground for Missing{fn height(&self,_:f64,_:f64)->f64{panic!("missing support must not fabricate a floor")}fn solid(&self,_:f64,_:f64)->bool{false}fn ready(&self,_:f64,_:f64)->bool{false}}
            let first=&mut state.cars[0];let id=first.vehicle.id();let pose=(first.vehicle.car.x,first.vehicle.car.y,first.vehicle.car.h,first.vehicle.car.damage);
            first.source_birth=Some((1,7));first.held=true;
            assert!(state.source_births_pending());
            assert!(state.release_source_births(&Pavement,2,8).is_err());
            assert!(state.release_source_births(&Pavement,1,7).is_err());
            assert_eq!(state.release_source_births(&Missing,1,8).unwrap(),Some([pose.0,pose.1]));
            assert!(state.source_births_pending()&&state.cars[0].held);
            assert_eq!(state.release_source_births(&Pavement,1,8).unwrap(),None);
            assert!(!state.source_births_pending()&&!state.cars[0].held);
            assert_eq!(state.cars[0].vehicle.id(),id);assert_eq!((state.cars[0].vehicle.car.x,state.cars[0].vehicle.car.y,state.cars[0].vehicle.car.h,state.cars[0].vehicle.car.damage),pose);
            let cars:Vec<_>=state.cars.iter().map(|c|c.vehicle.id()).collect();
            for &id in &cars{assert_eq!(state.r2_car_admission_limit(id).unwrap(),1024);}
            let historical=State::new(&nav,&traffic,&motion,state.assets.clone(),0.).unwrap();
            assert_eq!(historical.r2_car_admission_limit(cars[0]).unwrap(),16,"historical mode stays bounded");drop(historical);
            let foreign=CityIds::new(nav.drive.budget(),1024).unwrap();
            {
                // Match both generation and LIFO slot order of the ordinary pair.
                let first=foreign.allocate().unwrap();let second=foreign.allocate().unwrap();
                assert!(foreign.is_live(first.id())&&foreign.is_live(second.id()));
            }
            let foreign_lease=foreign.allocate().unwrap();
            // Bare keys resolve the actual local namespace; issuer identity
            // belongs to the lease/provider witness, never these equal bits.
            assert_eq!(foreign_lease.id(),cars[0]);assert!(!ids.owns(&foreign_lease));
            assert_eq!(state.r2_car_admission_limit(foreign_lease.id()).unwrap(),1024);
            drop(foreign_lease);drop(foreign);
            let old=ids.allocate().unwrap();let stale=old.id();drop(old);
            assert!(state.r2_car_admission_limit(stale).is_err());
            let mut support=None;
            let mut plan = crate::native_ridden_host::Plan::default();
            plan.prepare(Some(&traffic),Some(&motion),Some(&state),None,None,cars.iter().copied(),None,None,[[0.,0.]],[None;2],&Pavement,&mut support,|_|Ok(false)).unwrap();
            assert_eq!(plan.ids().collect::<Vec<_>>(),cars,"the complete actual17-car Source insertion order must reach the finite plan");
            assert!(support.is_none());
            // With no primary and no retained lease, a prop sweep alone
            // must select its actual owner and preserve the controller.
            let first = &state.cars[0].vehicle.car;
            plan.prepare(
                Some(&traffic), Some(&motion), Some(&state), None, None,
                std::iter::empty(), None, None, [], [None; 2], &Pavement, &mut support,
                |probe| Ok(std::ptr::eq(probe.car(), first)),
            ).unwrap();
            assert!(plan.values.iter().flatten().any(|row| row.id == cars[0]
                && matches!(row.intent, Some(crate::native_ridden_host::Intent::Police(_)))));
            assert!(support.is_none());
        }
        let people:Vec<_>=state.officers.iter().map(Officer::id).collect();
        assert!(people.iter().all(|id|ids.is_live(*id)));
        let capacities=state.controllers.each_ref().map(Vec::capacity);
        #[cfg(feature="rapier-physics")]{state.begin_r2_people((1,1),&|_|true).unwrap();assert!(people.iter().all(|id|state.r2_person_contains(*id)));}
        state.reset_for_arrival().unwrap();
        assert_eq!(state.controllers.each_ref().map(Vec::capacity),capacities,"returning the real controllers cannot allocate an unpaid pool");
        assert_eq!((state.officers.len(),state.cars.len(),ids.active()),(0,0,0));
        #[cfg(feature="rapier-physics")]for id in people{assert_eq!(state.r2_person_consume((1,1),id,false).unwrap(),crate::native_crowd::rigid_contacts::Outcome::RetiredBeforeEffects);}
        drop(state);assert_eq!(nav.drive.budget().usage().bytes,baseline,"actual controller/vector/lease credits refund together");
    }

    #[test]
    fn actual_police_arrival_retires_the_same_full_id_before_releasing_its_lease() {
        struct Pavement;
        impl Ground for Pavement {
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
        }
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let assets = runtime
            .block_on(Assets::prepare(
                &crate::assets::Assets::new(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../../public")
                        .to_str()
                        .unwrap(),
                )
                .unwrap(),
            ))
            .unwrap();
        let mut nav = Navigation::default();
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
        let _roads = nav
            .drive
            .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
            .unwrap();
        let ids = CityIds::new(nav.drive.budget(), 1024).unwrap();
        // Match the real failed retained Police1:41; preceding City leases are
        // kept live, never changed into fake Traffic actors or moved bodies.
        let preceding: Vec<_> = (0..41).map(|_| ids.allocate().unwrap()).collect();
        let traffic = NativeTraffic::new(&nav.drive, ids.clone(), Default::default()).unwrap();
        let motion = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
        let mut state = State::new(&nav, &traffic, &motion, assets, 1.).unwrap();
        let edge = nav
            .drive
            .edges()
            .iter()
            .find(|e| e.path().length() > 12. && !e.raw().bridge && !e.raw().tunnel)
            .unwrap();
        let chosen =
            sop_core::traffic::PoliceConstructor::on_source_edge(&nav.drive, edge, 1., &mut || 0.9)
                .unwrap();
        let mut support = Support::default();
        support.track(&Pavement, chosen.car().x, chosen.car().y);
        let vehicle = chosen.adopt(&nav.drive, &ids, support).unwrap();
        let id = vehicle.id();
        assert_eq!((id.generation(), id.slot()), (1, 41));
        state.enlist(vehicle, &Pavement).unwrap();
        let mut game = sop_core::play::Game::default();
        let key = native_motion::Key::City(id);
        for (calm, wrecked, block, emergency) in [
            (false, false, true, false), (true, false, false, false),
            (false, true, false, false), (false, false, false, true),
        ] {
            let car = &mut state.cars[0];
            car.calm = calm;
            car.wrecked = wrecked;
            car.block = block.then_some(police::roadblock::Key { epoch: 1, serial: 1 });
            let host = Bodies::new(&mut game, &mut state).unwrap();
            assert_eq!(host.external_emergency(key), emergency);
            assert_eq!(host.crowd_responder_key(0), Some(key));
            assert_eq!(host.external_key(0), Some(key));
            assert!(host.body(key).is_some());
        }
        assert!(!state.retired_before_contacts(id));
        // Capacity refusal must not drop a chassis or create a retirement.
        while state.events.len() < state.events.capacity() {
            state.events.push(Event::Enlisted { car: id });
        }
        assert!(state.reset_for_arrival().is_err());
        assert!(state.vehicle(id).is_some());
        assert!(ids.is_live(id));
        state.events.clear();
        state.reset_for_arrival().unwrap();
        assert!(state.vehicle(id).is_none());
        assert!(!ids.is_live(id));
        assert!(
            state.retired_before_contacts(id),
            "same predicate used by Plan's retained-owner census"
        );
        assert_eq!(
            state
                .events
                .iter()
                .filter(|e| matches!(e,Event::Retired{car}if *car==id))
                .count(),
            1
        );
        state.reset_for_arrival().unwrap();
        assert_eq!(
            state
                .events
                .iter()
                .filter(|e| matches!(e,Event::Retired{car}if *car==id))
                .count(),
            1,
            "arrival retry cannot emit twice"
        );
        let reused = ids.allocate().unwrap();
        assert_eq!(reused.id().slot(), id.slot());
        assert_ne!(reused.id(), id);
        assert!(!state.retired_before_contacts(reused.id()));
        assert!(
            ids.is_live(preceding[0].id()),
            "unrelated Bike1:0 owner remains untouched"
        );
        eprintln!(
            "actual Source Police {:?} arrival retirement retained once; reused {:?} refused",
            id,
            reused.id()
        );
    }
    #[test]
    fn actual_shot_choice_waits_then_resumes_remaining_officers_once() {
        struct Pavement;
        impl Ground for Pavement {
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
        }
        impl Environment for Pavement {
            type World = Self;
            fn world(&self) -> &Self {
                self
            }
            fn offscreen(&self, _: Point) -> bool {
                false
            }
            fn foot_scope(&self, _: Point, _: Point) -> Result<(), NetworkError> {
                Ok(())
            }
            fn red_against(&self, _: Point, _: f64, _: f64) -> Result<bool, NetworkError> {
                Ok(false)
            }
        }
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let public = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let assets = runtime
            .block_on(Assets::prepare(
                &crate::assets::Assets::new(public.to_str().unwrap()).unwrap(),
            ))
            .unwrap();
        let nav = Navigation::default();
        let ids = CityIds::new(nav.drive.budget(), 1024).unwrap();
        let mut traffic = NativeTraffic::new(&nav.drive, ids.clone(), Default::default()).unwrap();
        let mut motion = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
        let mut state = State::new(&nav, &traffic, &motion, assets, 9.).unwrap();
        for y in [0., 3.] {
            let constructor = sop_core::traffic::PoliceConstructor::at_roadblock(
                &nav.drive,
                police::roadblock::Placed {
                    point: [0., y],
                    heading: 0.,
                },
                &mut || 0.25,
            )
            .unwrap();
            let mut support = Support::default();
            support.track(&Pavement, 0., y);
            let vehicle = constructor.adopt(&nav.drive, &ids, support).unwrap();
            let id = vehicle.id();
            state.reserve_crew(id).unwrap();
            state.enlist(vehicle, &Pavement).unwrap();
            state
                .get_out_owned(state.cars.len() - 1, &traffic, &Pavement)
                .unwrap();
        }
        assert_eq!(state.officers.len(), 2);
        let first = state.officers[0].id();
        let second = state.officers[1].id();
        assert_ne!(first, second);
        let data = std::env::var_os("SOP_NATIVE_DATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| public.join("data/praha_now"));
        let index =
            sop_world::MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap();
        let coverage = Coverage::new(&index);
        let mut game = sop_core::play::Game::default();
        let mut crowd = NativeCrowd::new(&nav.walk, ids, 1).unwrap();
        game.driving = true;
        game.car.x = 12.;
        game.car.y = 0.;
        game.car.vx = 3.;
        let target = Target {
            point: [12., 0.],
            z: 0.,
            level: 0,
            velocity: [3., 0.],
            speed: 3.,
            in_car: true,
            air: false,
            riding: false,
            armed:false, duty: false,
        };
        let policy = police::Step {
            stars_before: 3,
            seen: true,
            goal: target,
            moved: 0.,
            speeding_noticed: false,
            star_lost: false,
            delivered_reports: 0,
        };
        let draws = std::cell::Cell::new(0usize);
        let mut random = || {
            draws.set(draws.get() + 1);
            0.25
        };
        let mut sealed = None;
        let mut completed = Vec::new();
        let mut stamp = 0;
        while sealed.is_none() {
            stamp += 1;
            assert!(stamp < 180);
            let mut frame = Frame {
                epoch: 1,
                guns: Default::default(),
                mass: &mut |proof, car| {
                    if proof.authenticates(car) {
                        Ok(())
                    } else {
                        Err(NetworkError::Invalid("test Source mass identity"))
                    }
                },
                retirement: None,
                environment: &Pavement,
                bodies: &mut game,
                navigation: &nav,
                coverage: &coverage,
                crowd: &mut crowd,
                target,
                dt: 1. / 60.,
                stamp,
                dim: 0.,
                conditions: Default::default(),
                protected_ids: 0,
            };
            state
                .step_officers(
                    &mut frame,
                    &mut traffic,
                    &mut motion,
                    policy,
                    &mut random,
                    &mut |_, _, _, _, _, effect, _| {
                        let Effect::Shot { person, shot } = effect else {
                            panic!("unexpected arrest");
                        };
                        assert_eq!(person, first);
                        sealed = Some((shot, draws.get()));
                        Err(NetworkError::Invalid("police shot recovery source pending"))
                    },
                )
                .unwrap();
        }
        assert!(state.air_pending());
        let first_policy = format!("{:?}", state.officers[0].state);
        let mut frame = Frame {
            epoch: 1,
            guns: Default::default(),
            mass: &mut |proof, car| {
                if proof.authenticates(car) {
                    Ok(())
                } else {
                    Err(NetworkError::Invalid("test Source mass identity"))
                }
            },
            retirement: None,
            environment: &Pavement,
            bodies: &mut game,
            navigation: &nav,
            coverage: &coverage,
            crowd: &mut crowd,
            target,
            dt: 1. / 60.,
            stamp,
            dim: 0.,
            conditions: Default::default(),
            protected_ids: 0,
        };
        state
            .step_officers(
                &mut frame,
                &mut traffic,
                &mut motion,
                policy,
                &mut random,
                &mut |_, _, _, _, _, effect, _| {
                    let Effect::Shot { person, shot } = effect else {
                        panic!("unexpected arrest");
                    };
                    if person == first {
                        assert_eq!(draws.get(), sealed.unwrap().1);
                        assert_eq!(
                            serde_json::to_value(shot).unwrap(),
                            serde_json::to_value(sealed.unwrap().0).unwrap()
                        );
                    }
                    completed.push(person);
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(completed, [first, second]);
        assert!(!state.air_pending());
        assert_eq!(format!("{:?}", state.officers[0].state), first_policy);
        assert_eq!(
            state
                .events
                .iter()
                .filter(|e| matches!(e, Event::Shot { .. }))
                .count(),
            2
        );
    }

}
