//! Source traffic admission. Live movement is gated until ordinary inputs land.
use crate::{
    city_identity::{ActorLease, CityActorId, CityIds},
    driving::{Car, CourierColour, VehicleKind},
    network::*,
    routing::*,
    support::Support,
    vehicle::FourWheelClass,
};
use std::{borrow::Cow, sync::Arc};
mod controller;
pub mod rail_crossing;
mod bus;
pub mod taxi;
mod lorry;
pub use controller::{MotionIntent, QueueObservation, SpeedDecision};
pub use controller::{
    CarKey, CarMode, ControllerInputs, ControllerLimits, Emergency, ExternalCar, Obstacle,
    ObstacleBuffer, ObstacleKind, SignalAhead, SignalProvider, TrafficEvent,
};
#[derive(Clone, Copy, Debug)]
pub struct TrafficLimits {
    pub agents: usize,
    pub bytes: usize,
}
impl Default for TrafficLimits {
    fn default() -> Self {
        Self {
            agents: 1024,
            bytes: 16 * 1024 * 1024,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpawnKind {
    Ordinary,
    Explicit(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionGate {
    UnsupportedProfile,
    BodySelectionUnavailable,
    BodyNotReady,
    ActorCapacity,
    AgentCapacity,
}
/// A complete exact vehicle/box request, before source constructor RNG. Hosts
/// must ready both frame and rider plus collision/ejection resources.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleNeed {
    pub kind: VehicleKind,
    pub courier: Option<CourierColour>,
}
#[derive(Debug)]
pub enum SpawnOutcome {
    Empty,
    Spawned(CityActorId),
    Blocked {
        candidate: SpawnCandidate,
        gate: AdmissionGate,
    },
}
#[derive(Debug)]
pub struct SpawnSampler {
    identity: std::sync::Arc<()>,
    edges: Vec<Arc<DriveEdge>>,
    weights: Vec<f64>,
    total: f64,
    kind: SpawnKind,
    _allocation: OwnedAllocation,
}
impl SpawnSampler {
    pub fn new(
        g: &DriveGraph,
        edges: Vec<Arc<DriveEdge>>,
        kind: SpawnKind,
    ) -> Result<Self, NetworkError> {
        if edges.len() > g.budget().limits().candidates {
            return Err(NetworkError::Limit("traffic spawn candidates"));
        }
        if edges.iter().any(|e| !g.owns_edge(e)) {
            return Err(NetworkError::Invalid("foreign spawn edge"));
        }
        if let SpawnKind::Explicit(kind) = &kind
            && !BODIES.iter().any(|b| b.kind == kind)
        {
            return Err(NetworkError::Invalid("unknown traffic type"));
        }
        let allocation = g.budget().reserve_owned(
            0,
            edges
                .capacity()
                .checked_mul(8)
                .and_then(|n| n.checked_add(edges.len().checked_mul(16)?))
                .and_then(|n| n.checked_add(512))
                .ok_or(NetworkError::Limit("traffic sampler bytes"))?,
        )?;
        let weights: Vec<_> = edges
            .iter()
            .map(|e| {
                e.path().length()
                    * if kind == SpawnKind::Ordinary {
                        road_weight(&e.raw().hw)
                    } else {
                        1.
                    }
            })
            .collect();
        let total = weights.iter().fold(0., |a, b| a + b);
        if !total.is_finite() {
            return Err(NetworkError::Invalid("traffic spawn weight"));
        }
        Ok(Self {
            identity: std::sync::Arc::new(()),
            edges,
            weights,
            total,
            kind,
            _allocation: allocation,
        })
    }
    pub fn edges(&self) -> &[Arc<DriveEdge>] {
        &self.edges
    }
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }
    pub fn total(&self) -> f64 {
        self.total
    }
    pub fn kind(&self) -> &SpawnKind {
        &self.kind
    }
    fn pick(&self, r: &mut dyn FnMut() -> f64) -> Result<Option<Arc<DriveEdge>>, NetworkError> {
        let Some(first) = self.edges.first() else {
            return Ok(None);
        };
        let mut x = sample(r)? * self.total;
        for (e, w) in self.edges.iter().zip(&self.weights) {
            x -= w;
            if x < 0. {
                return Ok(Some(e.clone()));
            }
        }
        Ok(Some(first.clone())) // exact source zero/rounding fallback
    }
}
fn spawn_dimensions(kind: &str) -> Result<[f64; 2], NetworkError> {
    use crate::two_wheel::{Kind, profile};
    let cycle = match kind {
        "bike" => profile(Kind::Bike),
        "moto" => profile(Kind::Moto),
        _ => {
            return crate::vehicle::saved_body_dimensions(kind)
                .ok_or(NetworkError::Invalid("spawn dimensions"));
        }
    };
    Ok([cycle.spec().length, cycle.spec().width])
}

fn spawn_length(kind: &str) -> Result<f64, NetworkError> {
    Ok(spawn_dimensions(kind)?[0])
}

struct Body {
    kind: &'static str,
    traffic: f64,
    class: Option<FourWheelClass>,
    paints: &'static [&'static str],
    fixed_paint: Option<&'static str>,
    variants: &'static [(&'static str, f64)],
}
include!("traffic_catalog.rs");
include!("traffic_cycle_catalog.rs");
/// Source Car constructor selection. Restores use this same weighted catalogue
/// and session stream, even when requested paint overrides its first draw.
pub fn source_constructor_profile(class: FourWheelClass,r:&mut dyn FnMut()->f64)->Result<(crate::vehicle::Profile,&'static str),NetworkError>{
    if !(class.ordinary()||class.heavy_road()){return Err(NetworkError::Invalid("unsupported ordinary constructor"));}
    let body=BODIES.iter().find(|b|b.kind==class.body_key()).ok_or(NetworkError::Invalid("missing ordinary constructor"))?;
    constructor_profile(body,r)
}
/// Genuine bare Bike/Moto Car constructor. Parking and startup consumers must
/// keep its paint draw even if subsequent Source placement rejects the body.
/// This constructs no rider, City ID, controller or movement authority.
pub fn source_cycle_constructor(kind:crate::two_wheel::Kind,point:[f64;2],heading:f64,random:&mut dyn FnMut()->f64)->Result<(Car,&'static str),NetworkError>{
    if !point.into_iter().chain([heading]).all(f64::is_finite){return Err(NetworkError::Invalid("Source cycle constructor pose"));}
    let paint=source_cycle_paint(kind,random)?;
    let car=Car::from_two_wheel(kind,point[0],point[1],heading).ok_or(NetworkError::Invalid("Source cycle constructor body"))?;
    Ok((car,paint))
}
/// Source Car consumes the same draw with or without a saved colour override.
pub fn source_cycle_paint(kind: crate::two_wheel::Kind, random: &mut dyn FnMut() -> f64)
    -> Result<&'static str, NetworkError> {
    let palette = match kind {
        crate::two_wheel::Kind::Bike => BIKE_PAINT,
        crate::two_wheel::Kind::Moto => MOTO_PAINT,
    };
    Ok(palette[(sample(random)? * palette.len() as f64).floor() as usize])
}
fn constructor_profile(
    body: &Body,
    r: &mut dyn FnMut() -> f64,
) -> Result<(crate::vehicle::Profile, &'static str), NetworkError> {
    if body.kind == "police" {
        return Err(NetworkError::Invalid(
            "police paint/body selection not admitted",
        ));
    }
    let class = body
        .class
        .ok_or(NetworkError::Invalid("unsupported traffic constructor"))?;
    let paint_roll=sample(r)?;
    let paint=if body.paints.is_empty(){body.fixed_paint.ok_or(NetworkError::Invalid("missing constructor palette"))?}else{body.paints[(paint_roll*body.paints.len() as f64).floor() as usize]};
    let variant = if body.variants.is_empty() {
        None
    } else {
        let mut x = sample(r)? * body.variants.iter().fold(0., |a, b| a + b.1);
        Some(
            body.variants
                .iter()
                .find(|v| {
                    if v.1 > 0. {
                        x -= v.1;
                        x < 0.
                    } else {
                        false
                    }
                })
                .unwrap_or(&body.variants[0])
                .0,
        )
    };
    let profile = crate::vehicle::profile(class, variant)
        .ok_or(NetworkError::Invalid("unready source traffic variant"))?;
    Ok((profile, body.fixed_paint.unwrap_or(paint)))
}
fn sample(r: &mut dyn FnMut() -> f64) -> Result<f64, NetworkError> {
    let n = r();
    if n.is_finite() && (0. ..1.).contains(&n) {
        Ok(n)
    } else {
        Err(NetworkError::Invalid("traffic random sample"))
    }
}
fn random_type(r: &mut dyn FnMut() -> f64) -> Result<&'static str, NetworkError> {
    let total = BODIES.iter().fold(0., |a, b| a + b.traffic);
    let mut x = sample(r)? * total;
    for b in BODIES {
        x -= b.traffic;
        if x < 0. {
            return Ok(b.kind);
        }
    }
    Ok("sedan")
}
pub fn lorry_road(e: &DriveEdge) -> bool {
    if matches!(e.raw().hw.as_str(), "motorway" | "motorway_link") {
        return true;
    }
    if !matches!(
        e.raw().hw.as_str(),
        "trunk" | "trunk_link" | "primary" | "primary_link"
    ) {
        return false;
    }
    let p = e.path().at(e.path().length() / 2.);
    crate::interaction::distance(p.x + 3205., p.y - 3097.) > 6500.
}
/// One actual Source spawn attempt; no constructor or city lease is cloned.
pub struct SpawnCursor {
    owner: crate::network::DriveGraphIdentity,
    sampler: std::sync::Arc<()>,
    attempts:u8,
    before_first_update:bool,
    pending:Option<(Arc<DriveEdge>,f64,&'static str,bool)>,
    finished:bool,
}
impl SpawnCursor {
    /// A sampled ground query, before courier and constructor draws. This
    /// read-only receipt cannot be used to admit or resample the candidate.
    pub fn ground_probe(&self) -> Option<(&DriveEdge, f64, &'static str)> {
        self.pending.as_ref().map(|(edge, station, kind, _)| (edge.as_ref(), *station, *kind))
    }
    pub fn new(g:&DriveGraph,sampler:&SpawnSampler)->Self {
        Self{owner:g.identity(),sampler:sampler.identity.clone(),attempts:0,pending:None,finished:false,before_first_update:false}
    }
    pub fn initial(g:&DriveGraph, sampler:&SpawnSampler)->Self {
        Self { before_first_update:true, ..Self::new(g,sampler) }
    }
}
pub enum SpawnProgress {Ready(SpawnCandidate),Waiting(Point),Empty}
#[derive(Debug)]
pub struct SpawnCandidate {
    route: Box<Route>,
    edge: Arc<DriveEdge>,
    station: f64,
    kind: &'static str,
    ordinary: bool,
    courier: Option<&'static str>,
    _allocation: OwnedAllocation,
}
impl SpawnCandidate {
    pub fn edge(&self) -> &Arc<DriveEdge> {
        &self.edge
    }
    pub fn station(&self) -> f64 {
        self.station
    }
    pub fn kind(&self) -> &str {
        self.kind
    }
    pub fn courier(&self) -> Option<&str> {
        self.courier
    }
    pub fn can_start_near_rails(
        &self,
        world: &impl crate::play::Ground,
        bodies: &[Obstacle],
        courses: &[rail_crossing::left_turn::Course],
    ) -> Result<bool, NetworkError> {
        rail_crossing::passage::can_start(&self.route, self.kind, world, bodies, courses)
    }
    pub fn ordinary(&self) -> bool {
        self.ordinary
    }
}
// Vacancy is provenance, not inferred from loose mode or absent cycle Look.
// Generic detach stays unknown. Only the completed, checked ordinary contact
// release can seal the source's driverless loose-car transition.
#[derive(Clone, Copy, Debug, Default)]
enum CabinProvenance {
    #[default]
    Unknown,
    RestoredPlayer,
    SourcePlaced,
    SourceParkedReturned{epoch:u64,sequence:u64},
    SourcePavementDriverReturned{epoch:u64,sequence:u64},
    SourcePavementDriver,
    ContactReleasePending,
    CrashedDriver,
    SourceSharedBike,
    SourceStartupBike,
    SourceStreetCycle,
    BusDriverPending,
    SourceBusDriverReleased,
    AmbulanceCrewAboard,
    SourceAmbulanceCrewReleased,
    FireCrewAboard,
    SourceFireCrewReleased,
    /// Police.take has released this actual crew and recorded its first theft.
    /// Kept with the linear car owner through entry/cancel/return, never saved.
    SourcePoliceTaken,
    RefuseDriverPending,
    SourceRefuseDriverReleased,
    OrdinaryDriverPending,
    SourceOrdinaryDriverReleased,
}
#[path = "traffic/ordinary_takeover.rs"]
mod ordinary_takeover;
pub use ordinary_takeover::{OrdinaryDriver, OrdinaryDriverReturn};
#[path="traffic/refuse.rs"]
mod refuse;
mod refuse_constructor;
pub use refuse_constructor::{RefuseConstruction,RefusePublishError,StagedRefuse};
mod police_constructor;
pub use police_constructor::{PoliceConstruction,PolicePublishError,StagedPolice};
pub use refuse::{RefuseCart,RefuseDriver,RefuseFrame};
#[path = "traffic/bus_takeover.rs"]
mod bus_takeover;
#[path = "traffic/ambulance_factory.rs"]
mod ambulance_factory;
pub use ambulance_factory::{AmbulanceConstructor,AmbulanceCrew};
#[path = "traffic/fire_factory.rs"]
mod fire_factory;
pub use fire_factory::{FireConstructor,FireCrew};
pub use bus_takeover::BusDriver;
#[path = "traffic/contact_release.rs"]
mod contact_release;
#[path = "traffic/player_factory.rs"]
mod player_factory;
#[path = "traffic/source_loose.rs"]
mod source_loose;
pub mod developer;
pub mod street_cycles;
mod pavement;
pub use pavement::{PavementRun,PavementAdoption,PavementReturn};
mod parked;
pub use parked::{ParkedCar,ParkedActivation,ParkedRejection};
pub use source_loose::SourceLooseReservation;
#[path = "traffic/shared_bike_factory.rs"]
mod shared_bike_factory;
#[path = "traffic/startup_bike_factory.rs"]
mod startup_bike_factory;
pub use startup_bike_factory::StartupBike;
#[path = "traffic/police_factory.rs"]
mod police_factory;
pub use police_factory::{PoliceConstructor,PoliceReturnError,RoadblockConstructors,source_police_profile};
pub use shared_bike_factory::StockAdoptionError;

/// One body and one lease. Host release/loose transfer moves this value intact.
#[derive(Debug)]
pub struct CityVehicle {
    identity: ActorLease,
    pub car: Car,
    pub support: Support,
    paint: Cow<'static, str>,
    cabin: CabinProvenance,
    _allocation: OwnedAllocation,
}
/// Linear ownership envelope while the SAME body is controlled elsewhere.
/// No constructor/Clone exists: splitting preserves the real actor lease,
/// source paint and retained budget charge until join or actual retirement.
#[derive(Debug)]
pub struct CityVehicleOwner {
    identity: ActorLease,
    paint: Cow<'static, str>,
    kind: VehicleKind,
    cabin: CabinProvenance,
    allocation: OwnedAllocation,
}
impl CityVehicleOwner {
    /// Authenticate the hosted car's existing Source append ordinal through its real lease issuer.
    pub fn source_loose_scope(&self)->Result<crate::city_identity::SourceLooseScope,NetworkError>{self.identity.owner().source_loose_scope()}
    pub fn has_road_peer_owner(&self,primary:&CityIds)->bool{self.identity.road_peer_owned(primary)}
    pub fn source_police_taken(&self)->bool{matches!(self.cabin,CabinProvenance::SourcePoliceTaken)}
    pub fn id(&self) -> CityActorId {
        self.identity.id()
    }
    pub fn paint(&self) -> &str {
        &self.paint
    }
    pub fn kind(&self) -> VehicleKind {
        self.kind
    }
    /// Rejoin the owned body/support without allocating or changing identity.
    pub fn join(self, car: Car, support: Support) -> CityVehicle {
        CityVehicle {
            identity: self.identity,
            car,
            support,
            paint: self.paint,
            cabin: self.cabin,
            _allocation: self.allocation,
        }
    }
}
impl CityVehicle {
    pub fn source_loose_scope(&self)->Result<crate::city_identity::SourceLooseScope,NetworkError>{self.identity.owner().source_loose_scope()}
    /// Successful Source loose publication, retaining a genuine existing
    /// membership through parked activation/handback and GetIn cancellation.
    pub fn publish_source_loose(&mut self)->Result<(),NetworkError>{
        let ids=self.identity.owner();
        if self.car.source_loose().is_member(){
            ids.source_loose_scope()?.position(self.car.source_loose())?;
            Ok(())
        }else{self.car.append_source_loose(ids)}
    }
    /// Genuine same-issuer tile-car lease; survives take/return without manufacturing another owner.
    pub fn source_parked_origin(&self)->bool{self.identity.parked_origin()}
    /// Last completed same-lease logical handback, retained through reactivation.
    /// This is provenance, not permission to move or import a body. Current
    /// Scene/readback/issuer guards still authenticate every physical consumer.
    pub fn source_parked_handback(&self)->Option<(u64,u64)>{
        if !self.source_parked_origin(){return None;}
        match self.cabin{
            CabinProvenance::SourceParkedReturned{epoch,sequence}|CabinProvenance::SourcePavementDriverReturned{epoch,sequence}=>Some((epoch,sequence)),
            _=>None,
        }
    }
    /// Only a same-lease settled handback records this suspended R2 readback.
    pub fn pavement_driver(&self)->bool{matches!(self.cabin,CabinProvenance::SourcePavementDriver|CabinProvenance::SourcePavementDriverReturned{..})}
    pub fn pavement_import(&self,epoch:u64,sequence:u64)->bool{matches!(self.cabin,CabinProvenance::SourcePavementDriverReturned{..})&&self.source_parked_readback(epoch,sequence)}
    pub fn source_parked_readback(&self,epoch:u64,sequence:u64)->bool{
        self.source_parked_origin()&&matches!(self.cabin,CabinProvenance::SourceParkedReturned{epoch:e,sequence:s}|CabinProvenance::SourcePavementDriverReturned{epoch:e,sequence:s} if e==epoch&&s<=sequence&&self.car.external_motion.is_some_and(|m|m.owner==e&&m.sequence==s&&m.sleeping&&m.valid_wheels()&&m.linear_velocity==[0.;3]&&m.angular_velocity==[0.;3]))
    }
    pub fn has_city_owner(&self,ids:&CityIds)->bool{ids.owns(&self.identity)}
    /// Read-only collision-peer union; constructor admission stays pool-specific.
    pub fn has_road_peer_owner(&self,primary:&CityIds)->bool{self.identity.road_peer_owned(primary)}
    /// Only relevant in the Traffic roster. A chase car can rejoin after
    /// the current solve with its Source suspension and motion still live.
    pub fn patrol_import_pending(&self) -> bool {
        self.car.physical.is_some() && self.police_body_key().is_some()
    }
    /// Called only for a Traffic agent. The collection truck starts with
    /// a sealed physical birth, even when its route runs off camera. Keep
    /// that obligation through working stops and passenger-area changes.
    pub fn requires_traffic_body(&self) -> bool {
        self.car.bin_round || self.patrol_import_pending()
    }
    pub fn police_body_key(&self) -> Option<crate::police::BodyKey> {
        Self::police_body_key_for(&self.car,self.paint())
    }
    pub fn supported_police_body(car:&Car)->bool{
        car.four_wheel().is_some_and(|c|c.class==FourWheelClass::Police&&c.variant.is_none())&&crate::vehicle::matches_car(car)&&car.courier.is_none()
    }
    pub fn police_body_key_for(car:&Car,paint:&str)->Option<crate::police::BodyKey>{
        if !Self::supported_police_body(car){return None;}
        let c = car.four_wheel()?;
        if c.class != FourWheelClass::Police || c.variant.is_some() {
            return None;
        }
        let livery = match (c.body_style, paint) {
            (crate::vehicle::BodyStyle::Default, "#c9ced2") => crate::police::Livery::Silver,
            (crate::vehicle::BodyStyle::PoliceCity, "#e9ebe7") => crate::police::Livery::City,
            _ => return None,
        };
        Some(crate::police::BodyKey {
            livery,
            ram: car.damage_state()?.ram(),
        })
    }
    pub fn source_police_taken(&self)->bool{matches!(self.cabin,CabinProvenance::SourcePoliceTaken)}
    /// Called only after the actual Police owner has published getOut. No
    /// generic detach/unknown cabin can manufacture this Source transition.
    pub fn finish_source_police_take(&mut self)->Result<bool,NetworkError>{
        if self.police_body_key().is_none(){return Err(NetworkError::Invalid("Source police take body"));}
        let first=!self.source_police_taken();self.cabin=CabinProvenance::SourcePoliceTaken;Ok(first)
    }
    /// Cold restore adoption, not traffic spawning or a readiness receipt.
    /// Decode/qualify the complete source descriptor and real resources first;
    /// only actual adoption creates a city lease. Source saves omit dynamics.
    pub fn from_restored_cycle(
        budget: &GraphBudget,
        ids: &CityIds,
        car: Car,
        support: Support,
        paint: &str,
    ) -> Result<Self, NetworkError> {
        Self::validate_restored_cycle(&car, &support, paint)?;
        // Same conservative source body charge as traffic, plus a bounded cold
        // paint allocation. All validation above precedes budget/ID mutation.
        let allocation = budget.reserve_owned(0, 8192 + 64)?;
        let mut owned_paint = String::new();
        owned_paint
            .try_reserve_exact(paint.len())
            .map_err(|_| NetworkError::Limit("restored cycle paint allocation"))?;
        if owned_paint.capacity() > 64 {
            return Err(NetworkError::Limit("restored cycle paint capacity"));
        }
        owned_paint.push_str(paint);
        let identity = ids.allocate()?;
        Ok(Self {
            identity,
            car,
            support,
            paint: Cow::Owned(owned_paint),
            cabin: CabinProvenance::Unknown,
            _allocation: allocation,
        })
    }
    /// Pure worker-side admission validation; no budget/lease/resource mutation.
    /// This does not certify native model, ground or save-runtime readiness.
    pub fn validate_restored_cycle(
        car: &Car,
        support: &Support,
        paint: &str,
    ) -> Result<(), NetworkError> {
        let fresh = car.two_wheel().is_some_and(|s| {
            s.wheels.is_none()
                && s.fell.is_none()
                && s.tipped.is_none()
                && s.last_h.is_none()
                && s.lean == 0.
                && !s.pedaling
        });
        if !fresh
            || crate::driving::body_contact::validate(car).is_err()
            || car.physical.is_some()
            || car.rider.is_some()
            || car.rider_seed.is_some()
            || car.cycle_animation().is_some()
            || car.tree_escape.is_some()
            || [
                car.vx,
                car.vy,
                car.w,
                car.spin,
                car.skid_front,
                car.skid_back,
            ]
            .into_iter()
            .any(|v| v != 0.)
            || support.height.is_some_and(|h| !h.is_finite())
            || support.overboard.is_some()
        {
            return Err(NetworkError::Invalid("restored cycle body/support"));
        }
        if paint.len() != 7
            || paint.as_bytes()[0] != b'#'
            || !paint.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            return Err(NetworkError::Invalid("unsupported restored cycle paint"));
        }
        Ok(())
    }
    pub fn into_parts(self) -> (Car, Support, CityVehicleOwner) {
        let kind = self.car.kind();
        (
            self.car,
            self.support,
            CityVehicleOwner {
                identity: self.identity,
                paint: self.paint,
                kind,
                cabin: self.cabin,
                allocation: self._allocation,
            },
        )
    }
    pub fn id(&self) -> CityActorId {
        self.identity.id()
    }
    pub fn paint(&self) -> &str {
        &self.paint
    }
    pub fn collision_radius(&self) -> f64 {
        self.car.collision_radius()
    }
    pub fn collision_offsets(&self) -> impl Iterator<Item = f64> {
        self.car.collision_offsets()
    }
}
#[derive(Clone,Copy,Debug)]
struct Kerb {off:f64,left:f64,merge:f64}
#[derive(Debug)]
pub struct Agent {
    vehicle: CityVehicle,
    route: Route,
    speed: f64,
    cruise: f64,
    stuck: f64,
    jam: f64,
    ignore: f64,
    off: f64,
    off_v: Option<f64>,
    notice: Option<f64>,
    controller: controller::AgentController,
    kerb:Option<Kerb>,
    bus:Option<crate::buses::Run>,
    hired:bool,
    refuse:Option<refuse::Collection>,
    police_birth_step:bool,
}
impl Agent {
    /// Source addBus queries the selected lane point until the first traffic
    /// update. This point is for constructor spacing only. The physical body
    /// always starts at its true centre, 0.42 wheelbases ahead.
    pub fn spawn_spacing_point(&self, before_first_update: bool) -> [f64; 2] {
        if before_first_update && self.bus.is_some() {
            let p = self.route.head().path().at(self.route.station());
            [p.x, p.y]
        } else {
            [self.vehicle.car.x, self.vehicle.car.y]
        }
    }
    pub fn bus(&self)->Option<&crate::buses::Run>{self.bus.as_ref()}
    pub fn hired(&self)->bool{self.hired}
    pub fn on_pavement(&self)->bool{self.kerb.is_some()}
    pub fn vehicle(&self) -> &CityVehicle {
        &self.vehicle
    }
    pub fn route(&self) -> &Route {
        &self.route
    }
    pub fn speed(&self) -> f64 {
        self.speed
    }
    pub fn cruise(&self) -> f64 {
        self.cruise
    }
    pub fn source_state(&self) -> AgentState {
        AgentState {
            speed: self.speed,
            cruise: self.cruise,
            stuck: self.stuck,
            jam: self.jam,
            ignore: self.ignore,
            off: self.off,
            off_v: self.off_v,
            notice: self.notice,
        }
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct AgentState {
    pub speed: f64,
    pub cruise: f64,
    pub stuck: f64,
    pub jam: f64,
    pub ignore: f64,
    pub off: f64,
    pub off_v: Option<f64>,
    pub notice: Option<f64>,
}
#[derive(Debug)]
pub struct Traffic {
    owner:DriveGraphIdentity,
    ids: CityIds,
    agents: Vec<Agent>,
    limits: TrafficLimits,
    controller: Option<controller::Scratch>,
    _allocation: OwnedAllocation,
}
impl Traffic {

    pub fn new(g: &DriveGraph, ids: CityIds, limits: TrafficLimits) -> Result<Self, NetworkError> {
        let bytes = limits
            .agents
            .checked_mul(std::mem::size_of::<Agent>())
            .and_then(|n| n.checked_add(512))
            .filter(|n| *n <= limits.bytes)
            .ok_or(NetworkError::Limit("traffic agent bytes"))?;
        let allocation = g.budget().reserve_owned(0, bytes)?;
        Ok(Self {
            owner:g.identity(),
            ids,
            agents: Vec::with_capacity(limits.agents),
            limits,
            controller: None,
            _allocation: allocation,
        })
    }
    pub fn owns_graph(&self,g:&DriveGraph)->bool {g.owns_identity(&self.owner)}
    /// Borrow the same owned cars, without a temporary list, replacement lease
    /// or independent movement path (used by source render-clock refresh).
    pub fn vehicles_mut(&mut self) -> impl Iterator<Item = &mut CityVehicle> {
        self.agents.iter_mut().map(|a| &mut a.vehicle)
    }
    pub fn agents(&self) -> &[Agent] {
        &self.agents
    }
    /// Live source Car reference; changing body state never replaces its lease,
    /// route/controller, or stable insertion order.
    pub fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle> {
        self.agents
            .iter_mut()
            .find(|a| a.vehicle.id() == id)
            .map(|a| &mut a.vehicle)
    }
    pub fn detach(&mut self, id: CityActorId) -> Option<CityVehicle> {
        let i = self.agents.iter().position(|a| a.vehicle.id() == id)?;
        let mut agent = self.agents.remove(i);
        agent.vehicle.support.grounded = false;
        agent.vehicle.support.road_level = None;
        // Generic retirement/manual release never certifies a source vacancy.
        agent.vehicle.cabin = CabinProvenance::Unknown;
        Some(agent.vehicle)
    }
    /// Existing synchronous Source callers use the same retained selection loop.
    pub fn prepare_candidate(&self,g:&DriveGraph,sampler:&SpawnSampler,r:&mut dyn FnMut()->f64,avoid:&mut impl FnMut(Point,&DriveEdge,f64)->bool)->Result<Option<SpawnCandidate>,NetworkError>{
        let mut cursor=SpawnCursor::new(g,sampler);
        match self.advance_candidate(g,sampler,&mut cursor,r,&mut |p,e,s|Ok(Some(avoid(p,e,s))))? {
            SpawnProgress::Ready(candidate)=>Ok(Some(candidate)),
            SpawnProgress::Empty=>Ok(None),
            SpawnProgress::Waiting(_)=>Err(NetworkError::Invalid("synchronous Source spawn unexpectedly held")),
        }
    }
    /// Pause exactly before Source avoid classification. The selected edge,
    /// station and consumed RNG prefix remain opaque until actual Ground is ready.
    pub fn advance_candidate(&self,g:&DriveGraph,sampler:&SpawnSampler,cursor:&mut SpawnCursor,r:&mut dyn FnMut()->f64,avoid:&mut impl FnMut(Point,&DriveEdge,f64)->Result<Option<bool>,NetworkError>)->Result<SpawnProgress,NetworkError>{
        self.advance_candidate_if(g, sampler, cursor, r, avoid, |_, _| Ok(true))
    }
    /// Reject an unsafe route within this sampler's existing attempt budget.
    /// No identity or appearance draws have been issued at this point.
    pub fn advance_candidate_if(
        &self,
        g: &DriveGraph,
        sampler: &SpawnSampler,
        cursor: &mut SpawnCursor,
        r: &mut dyn FnMut() -> f64,
        avoid: &mut impl FnMut(Point, &DriveEdge, f64) -> Result<Option<bool>, NetworkError>,
        can_start: impl Fn(&Route, &str) -> Result<bool, NetworkError>,
    ) -> Result<SpawnProgress, NetworkError> {
        if cursor.finished||!g.owns_identity(&cursor.owner)||!std::sync::Arc::ptr_eq(&sampler.identity,&cursor.sampler){return Err(NetworkError::Invalid("retained Source spawn cursor owner"));}
        // Both sealed collections were admitted atomically under one owner.
        // Their first handle proves that owner without rescanning each pass.
        if sampler.edges.first().is_some_and(|e| !g.owns_edge(e))
            || self
                .agents
                .first()
                .is_some_and(|a| !g.owns_edge(a.route.head()))
        {
            return Err(NetworkError::Invalid("foreign traffic graph"));
        }
        while cursor.attempts < 40 || cursor.pending.is_some() {
            let (edge, station, kind, ordinary) = if let Some(probe) = cursor.pending.take() {
                probe
            } else {
            cursor.attempts += 1;
            let Some(edge) = sampler.pick(r)? else {
                cursor.finished = true;
                return Ok(SpawnProgress::Empty);
            };
            if edge.path().length() < 12. {
                continue;
            }
            let ordinary = sampler.kind == SpawnKind::Ordinary;

            let mut kind = match &sampler.kind {
                SpawnKind::Ordinary => random_type(r)?,
                SpawnKind::Explicit(k) => BODIES.iter().find(|b| b.kind == k).unwrap().kind,
            };
            if ordinary
                && lorry_road(&edge)
                && sample(r)?
                    < if edge.raw().hw.starts_with("motorway") {
                        0.15
                    } else {
                        0.05
                    }
            {
                kind = if sample(r)? < 0.6 { "artic" } else { "truck" };
            }
            let mut last = edge.path().length() - 4.;
            if edge.raw().oneway && edge.twin().is_some() {
                // Pick the birth point before the stop line and allow
                // for the initial speed. The route draw comes later.
                let main = matches!(kind, "bus" | "minibus");
                let end = g.outgoing(&edge.raw().v).iter().filter_map(|exit| {
                    divided_approach_end(&edge, exit, junction_trim(&edge, exit, main))
                }).reduce(f64::min);
                if let Some(end) = end {
                    last = last.min(end - spawn_length(kind)? * 0.5
                        - (edge.speed() * 0.6).powi(2) / 6. - 1.);
                    if last < 4. { continue; }
                }
            } else if wide_approach(&edge) {
                // A shortened through approach merges directly into the
                // divided street. Don't put a new driver past that merge.
                let main = matches!(kind, "bus" | "minibus");
                for exit in g.outgoing(&edge.raw().v).iter().filter(|e| e.raw().oneway && e.twin().is_some()) {
                    let trim = junction_trim(&edge, exit, main);
                    let (end, split) = junction_stations(&edge, exit, main, 0.);
                    if split > trim && end < edge.path().length() - trim {
                        last = last.min(end - spawn_length(kind)? * 0.5);
                    }
                }
                if last < 4. { continue; }
            }
            // A rigid lorry cannot start its turn when its nose is already
            // across the junction. At a forced sharp turn keep the whole
            // body on the approach. Long vehicles use a rear route cursor,
            // up to a quarter of the body length behind the centre.
            if matches!(kind, "garbage" | "truck" | "artic")
                && let [exit] = g.outgoing(&edge.raw().v)
                && edge.twin() != Some(exit.serial())
            {
                let (end, start) = junction_stations(&edge, exit, false, 0.);
                let angle = turn_of(edge.path().at(end).ang, exit.path().at(start).ang).abs();
                if (1.1..2.6).contains(&angle) {
                    last = last.min(end - spawn_length(kind)? * 0.75);
                    if last < 4. { continue; }
                }
            }
            let station = 4. + sample(r)? * (last - 4.);
            (edge, station, kind, ordinary)
            };
            let bus = matches!(kind,"bus"|"minibus");
            // A cruising patrol has no assigned destination. Give it
            // the same lane and turnaround choices as other drivers.
            // Police admission and dispatched routes stay separate.
            let roaming = ordinary || kind == "police";
            if (roaming || kind == "garbage")
                && (!edge.allows_ordinary(bus) || !bus && g.turns_on_rails(&edge))
            {
                continue;
            }
            let lorry = matches!(kind,"truck"|"artic");
            let p = edge.path().at(station);
            let Some(allowed) = avoid([p.x,p.y], &edge, station)? else {
                cursor.pending = Some((edge,station,kind,ordinary));
                return Ok(SpawnProgress::Waiting([p.x,p.y]));
            };
            if !allowed {
                continue;
            }
            if self.agents.iter().any(|a| {
                let [x, y] = a.spawn_spacing_point(cursor.before_first_update);
                crate::interaction::distance(x - p.x, y - p.y)
                    < if bus {
                        20.
                    } else if lorry {
                        24.
                    } else {
                        12.
                    }
            }) {
                continue;
            }
            if edge.meets() && station<edge.path().length(){continue;}
            let route=if lorry {
                lorry::new_route(g,edge.clone(),station,r)?
            } else if kind == "garbage" && !ordinary {
                refuse::new_route(g, edge.clone(), station, r)?
            } else if roaming && !bus {
                Route::cruising(g, edge.clone(), station, r, crate::vehicle::traffic_turn_radius(kind))?
            } else {
                Route::new(g,edge.clone(),station,&mut RouteChoice{random:r,pick:None},
                    RouteOptions{main:bus,lean:roaming},SearchLimits::default())?
            };
            let length = spawn_length(kind)?;
            let speed=edge.speed()*0.6;
            if controller::narrow::ahead(&route,length).first().is_some_and(|p|p.at-length/2.-1.<speed*speed/6.+4.){continue;}
            if !can_start(&route, kind)? { continue; }
            let box_on = ordinary
                && !lorry
                && if kind == "bike" {
                    sample(r)? < 0.5
                } else {
                    kind == "moto" && sample(r)? < 0.35
                };
            let courier = if box_on {
                Some(COURIER_BOXES[(sample(r)? * COURIER_BOXES.len() as f64).floor() as usize])
            } else {
                None
            };
            let allocation = g.budget().reserve_owned(0, 512+size_of::<Route>())?;
            cursor.finished = true;
            return Ok(SpawnProgress::Ready(SpawnCandidate {
                route:Box::new(route),
                edge,
                station,
                kind,
                ordinary,
                courier,
                _allocation: allocation,
            }));
        }
        cursor.finished = true;
        Ok(SpawnProgress::Empty)
    }
    /// Admission resumes exactly before source Car's paint/refit draws. Failed
    /// readiness/capacity consumes neither constructor RNG nor an identity slot.
    pub fn admit(
        &mut self,
        g: &DriveGraph,
        candidate: SpawnCandidate,
        body_ready: &mut impl FnMut(FourWheelClass) -> bool,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<SpawnOutcome, NetworkError> {
        self.admit_inner(
            g,
            candidate,
            &mut |need| match need.kind {
                VehicleKind::FourWheel(c) => body_ready(c),
                VehicleKind::TwoWheel(_) => false,
            },
            r,
            None,
            false,
        )
    }
    /// Additive source two-wheel admission. Existing admit/spawn deliberately
    /// remain four-wheel-only. A blocked candidate consumes no constructor RNG.
    pub fn admit_vehicle(
        &mut self,
        g: &DriveGraph,
        candidate: SpawnCandidate,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        r: &mut dyn FnMut() -> f64,
        wardrobe: crate::crowd::Wardrobe,
    ) -> Result<SpawnOutcome, NetworkError> {
        if ![wardrobe.cold, wardrobe.warm]
            .into_iter()
            .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
        {
            return Err(NetworkError::Invalid("traffic wardrobe"));
        }
        self.admit_inner(g, candidate, ready, r, Some(wardrobe), false)
    }
    /// Explicit source Police.spawn consumer. The callback certifies BOTH
    /// liveries and RAM body variants before the constructor consumes paint RNG.
    /// Ordinary admission remains closed to police.
    pub fn admit_police(
        &mut self,
        g: &DriveGraph,
        candidate: SpawnCandidate,
        ready: &mut impl FnMut() -> bool,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<SpawnOutcome, NetworkError> {
        if candidate.kind != "police" {
            return Err(NetworkError::Invalid("non-police explicit admission"));
        }
        self.admit_inner(g, candidate, &mut |_| ready(), r, None, true)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Private common admission preserves the existing constructor and RNG path"
    )]
    fn admit_inner(
        &mut self,
        g: &DriveGraph,
        candidate: SpawnCandidate,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        r: &mut dyn FnMut() -> f64,
        wardrobe: Option<crate::crowd::Wardrobe>,
        police: bool,
    ) -> Result<SpawnOutcome, NetworkError> {
        if !g.owns_edge(&candidate.edge)
            || self
                .agents
                .first()
                .is_some_and(|a| !g.owns_edge(a.route.head()))
        {
            return Err(NetworkError::Invalid("foreign traffic graph"));
        }
        let body = BODIES.iter().find(|b| b.kind == candidate.kind).unwrap();
        if body.kind == "police" && !police {
            return Ok(SpawnOutcome::Blocked {
                candidate,
                gate: AdmissionGate::BodySelectionUnavailable,
            });
        }
        let kind = body.class.map(VehicleKind::FourWheel).or_else(|| {
            wardrobe.and(match body.kind {
                "bike" => Some(VehicleKind::TwoWheel(crate::two_wheel::Kind::Bike)),
                "moto" => Some(VehicleKind::TwoWheel(crate::two_wheel::Kind::Moto)),
                _ => None,
            })
        });
        let Some(kind) = kind else {
            return Ok(SpawnOutcome::Blocked {
                candidate,
                gate: AdmissionGate::UnsupportedProfile,
            });
        };
        let gate = if self.agents.len() >= self.limits.agents {
            Some(AdmissionGate::AgentCapacity)
        } else if self.ids.available() == 0 {
            Some(AdmissionGate::ActorCapacity)
        } else if !ready(VehicleNeed {
            kind,
            courier: candidate.courier.and_then(CourierColour::parse),
        }) {
            Some(AdmissionGate::BodyNotReady)
        } else {
            None
        };
        if let Some(gate) = gate {
            return Ok(SpawnOutcome::Blocked { candidate, gate });
        }
        let allocation = g.budget().reserve_owned(0, 8192)?;
        let identity = self.ids.allocate()?;
        let p = candidate.edge.path().at(candidate.station);
        let (car, paint) = match kind {
            VehicleKind::FourWheel(_) => {
                let (profile, paint) = if body.kind == "police" {
                    let livery = if sample(r)? < 0.65 {
                        crate::police::Livery::Silver
                    } else {
                        crate::police::Livery::City
                    };
                    (
                        crate::vehicle::profile_with_style(
                            FourWheelClass::Police,
                            livery.style(),
                            None,
                        )
                        .ok_or(NetworkError::Invalid("actual police profile"))?,
                        livery.paint(),
                    )
                } else {
                    constructor_profile(body, r)?
                };
                (Car::from_profile(profile, p.x, p.y, p.ang), paint)
            }
            VehicleKind::TwoWheel(k) => {
                let paints = if k == crate::two_wheel::Kind::Bike {
                    BIKE_PAINT
                } else {
                    MOTO_PAINT
                };
                let paint = paints[(sample(r)? * paints.len() as f64).floor() as usize];
                (Car::from_two_wheel(k, p.x, p.y, p.ang), paint)
            }
        };
        let mut car = car.ok_or(NetworkError::Invalid("traffic car profile"))?;
        if matches!(kind, VehicleKind::TwoWheel(_)) {
            let mut draws = [0.; 5];
            for v in &mut draws {
                *v = sample(r)?;
            }
            let mut look = crate::crowd::look_from_samples(draws, wardrobe.unwrap());
            car.courier = candidate.courier.and_then(CourierColour::parse).map(Into::into);
            if let Some(colour) = car.courier {
                look.hex[0] = colour.hex();
                look.hex[1] = 0x23272e;
                look.sleeves = true;
            }
            car.rider = Some(look);
        }
        let mut support = Support::default();
        support.hint = Some(road_hint(&candidate.edge, candidate.station));
        let route=*candidate.route;
        // A junction can trim more than the four metres left by the spawn
        // sampler. The selected station then already lies on the connector.
        // Publish its real route point before any snapshot or first velocity
        // difference, without advancing the cursor or choosing another turn.
        if route.station() > route.legs()[0].end() {
            let point = route.lookahead(0.).p;
            car.x = point.x;
            car.y = point.y;
            car.origin[0] = point.x;
            car.origin[1] = point.y;
        }
        controller::initialise_heavy_centre(&mut car, &route);
        let cruise = 0.95 + sample(r)? * 0.25;
        let speed = candidate.edge.speed() * 0.6;
        let vehicle = CityVehicle {
            identity,
            car,
            support,
            paint: Cow::Borrowed(paint),
            cabin: CabinProvenance::Unknown,
            _allocation: allocation,
        };
        let id = vehicle.id();
        self.agents.push(Agent {
            vehicle,
            route,
            speed,
            cruise,
            stuck: 0.,
            jam: 0.,
            ignore: 0.,
            off: 0.,
            off_v: None,
            notice: None,
            controller: Default::default(),
            kerb:None,
            bus:None,hired:false,refuse:None,police_birth_step:false,
        });
        Ok(SpawnOutcome::Spawned(id))
    }
    pub fn spawn(
        &mut self,
        g: &DriveGraph,
        sampler: &SpawnSampler,
        r: &mut dyn FnMut() -> f64,
        avoid: &mut impl FnMut(Point, &DriveEdge, f64) -> bool,
        body_ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<SpawnOutcome, NetworkError> {
        let Some(candidate) = self.prepare_candidate(g, sampler, r, avoid)? else {
            return Ok(SpawnOutcome::Empty);
        };
        self.admit(g, candidate, body_ready, r)
    }
    /// Host admission remains separate from CPU source controller qualification.
    /// There is no live empty-near provider installed by this core module.
    pub fn movement_gate(&self) -> &'static str {
        "native obstacle/signal/emergency providers not yet qualified"
    }
}
pub fn road_load(t: f64) -> Option<f64> {
    if !t.is_finite() || t < 0. {
        return None;
    }
    let day = (t / 86400.).floor() % 7.;
    let h = ((t % 86400.) / 3600. + 23.5) % 24.;
    let row = if day == 5. {
        &SATURDAY
    } else if day == 6. {
        &SUNDAY
    } else {
        &WEEKDAY
    };
    let i = h.floor() as usize;
    let f = h - i as f64;
    Some(row[i] * (1. - f) + row[(i + 1) % 24] * f)
}
pub fn traffic_wanted(t: f64) -> Option<u32> {
    road_load(t).map(|n| (10. + 36. * n.sqrt() + 0.5).floor() as u32)
}
#[cfg(test)]
mod tests;
#[cfg(test)]
mod refuse_tests;
