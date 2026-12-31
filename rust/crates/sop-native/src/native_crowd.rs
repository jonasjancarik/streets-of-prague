//! First ordinary native civilians. Source Crowd math consumes honest current
//! NativeKnown collision/Support, not an invented complete source grid/fences.
//! CPU leases/appearance survive pause and renderer/device recreation.
use crate::{
    native_motion::NativeMotion,
    native_traffic::{BodyKey, NativeTraffic, PersonObstacle},
};
use serde::Serialize;
use sop_core::{
    city_identity::{CityActorId, CityIds},
    crowd::{self, Appearance, Crowd, Environment, Person, PlayerFoot, Threat, Wardrobe},
    driving::{
        Car,
        cycle::{bags, ejection},
    },
    interaction::distance,
    network::{NetworkError, WalkGraph},
    play::{Game, Ground, View},
    player::AnimationState,
    presentation::Transform,
    support::{EdgeHint, Support},
};
#[allow(
    dead_code,
    reason = "Real mission provider is additive until Root installs its live host"
)]
#[path = "native_crowd/mission.rs"]
pub(crate) mod mission;
#[allow(dead_code, reason = "Paid Metro arrival consumer is installed in the following checkpoint")]
#[path = "native_crowd/arrival.rs"]
pub(crate) mod arrival;
#[path = "native_crowd/waiting.rs"]
pub(crate) mod waiting;
#[allow(dead_code,reason="Actual late Fire callback consumer is integrated by its feature owner") ]
#[path="native_crowd/source_birth.rs"]
mod source_birth;
#[allow(unused_imports,reason="Shared late Source callback contract for the complete Fire consumer") ]
pub(crate) use source_birth::{SourceBirth,SourceBirthKey,SourceBirthKind};
#[path="native_crowd/population.rs"]
mod population;
#[path="native_crowd/tours.rs"]
mod tours;
#[path="native_crowd/markets.rs"]
mod markets;
#[path="native_crowd/shared_admission.rs"]
mod shared_admission;
#[path="native_crowd/medical.rs"]
#[allow(dead_code,reason="Whole ambulance owner wiring is in progress in this feature tree")]
mod medical;
#[path="native_crowd/fire_effects.rs"]
mod fire_effects;
#[path="native_crowd/police_shot.rs"]
mod police_shot;
#[cfg(feature="rapier-physics")]
#[path="native_crowd/rigid_contacts.rs"]
pub(crate) mod rigid_contacts;
#[cfg(feature="rapier-physics")]
#[path="native_crowd/rider_reservation.rs"]
pub(crate) mod rider_reservation;
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Pose {
    pub id: CityActorId,
    pub revision: crowd::PoseRevision,
    pub appearance: Appearance,
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub height: f64,
    pub level: Option<i32>,
    pub state: crowd::State,
    pub pace: f64,
    pub animation: AnimationState,
    pub texting: Option<bool>,
    pub then: Option<[f64; 2]>,
    pub hurt: Option<f64>,
    pub grave: bool,
    pub rider_seed: Option<u64>,
    pub transform: Transform,
    pub held: bool,
}
#[derive(Clone, Copy)]
struct Velocity {
    vx: f64,
    vy: f64,
}
/// The browser and standalone crowd simulations have no tram service.
/// Borrow the live warnings and paths only when the host runs one.
pub(crate) trait TramView {
    fn rail_bodies(&self, visit: &mut crowd::RailBodyVisitor<'_>);
    fn rail_doors(&self) -> Option<([sop_core::trams::Part; 6], u8)>;
    fn rail_paths(&self, visit: &mut dyn FnMut([sop_core::trams::Part; 4], f64));
}
#[derive(Clone, Copy)]
struct HostVelocities<'a> {
    trams: Option<&'a dyn TramView>,
    turn_pull: Option<&'a crowd::TurnPull<'a>>,
    original: Option<[f64; 2]>,
    city: Option<(CityActorId, [f64; 2])>,
    original_threat: Option<Threat>,
    returning: Option<(usize, Threat)>,
    external_count: usize,
    external: &'a ExternalVelocity<'a>,
}
fn bicycle(car:&sop_core::driving::Car)->bool{
    matches!(car.kind(),sop_core::driving::VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike))
}
type ExternalVelocity<'a> =
    dyn Fn(usize) -> Result<(CityActorId, Threat), NetworkError> + 'a;
struct NativeEnvironment<'a, G> {
    ground: &'a G,
    traffic: Option<&'a NativeTraffic>,
    velocities: Option<&'a std::collections::HashMap<CityActorId,Velocity>>,
    foreground: Option<[f64; 2]>,
}
impl<G: Ground> Environment for NativeEnvironment<'_, G> {
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        self.ground.tram_track(x, y, level)
    }
    fn rail_level(&self,x:f64,y:f64)->Option<i32> {self.ground.tram_level(x,y)}
    fn signals(&self) -> Option<(&sop_core::signals::Catalogue, f64)> {
        self.traffic?.pedestrian_signals()
    }
    fn cell(&self, x: f64, y: f64) -> Result<u8, NetworkError> {
        if ![x, y]
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= 600_000.)
        {
            return Err(NetworkError::Invalid("native crowd query"));
        }
        // Source absent tile is solid. The standing fence probe follows separately.
        Ok(self.ground.grid_at(x, y))
    }
    fn fence(&self, x: f64, y: f64, r: f64, up: f64) -> Result<bool, NetworkError> {
        self.ground.crowd_fence(x, y, r, up, &|_,_| true)
    }
    fn road(&self, x: f64, y: f64) -> Result<Option<bool>, NetworkError> {
        if ![x, y]
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= 600_000.)
        {
            return Err(NetworkError::Invalid("native crowd road query"));
        }
        Ok(self.ground.road_at(x, y))
    }
    fn obstacles(
        &self,
        x: f64,
        y: f64,
        r: f64,
        visit: &mut dyn FnMut(crowd::Obstruction),
    ) -> Result<(), NetworkError> {
        let traffic = self.traffic.ok_or(NetworkError::Invalid(
            "crowd cars queried before traffic snapshot",
        ))?;
        traffic.frozen_walk_obstacles([x, y], r, &mut |body, circle, parked| {
            let [vx, vy] = match body {
                None => [circle.vx,circle.vy],
                Some(BodyKey::Foreground) => self
                    .foreground
                    .ok_or(NetworkError::Invalid("crowd retired original snapshot"))?,
                Some(BodyKey::City(id)) => {
                    // A promotion since the snapshot wins. Otherwise the
                    // parked circle already authenticated its full-ID row.
                    if let Some(v) = self.velocities.and_then(|values| values.get(&id)) {
                        [v.vx, v.vy]
                    } else if let Some(velocity) = parked {
                        velocity
                    } else {
                        traffic.parked_velocity(id)?.ok_or(NetworkError::Invalid("missing live crowd car reference"))?
                    }
                }
            };
            visit(crowd::Obstruction {
                x: circle.x,
                y: circle.y,
                height: circle.z,
                radius: circle.r,
                vx,
                vy,
                kind: match circle.kind {
                    sop_core::traffic::ObstacleKind::Car => crowd::ObstructionKind::Car,
                    sop_core::traffic::ObstacleKind::Piece => crowd::ObstructionKind::Piece,
                    sop_core::traffic::ObstacleKind::Tram => crowd::ObstructionKind::Tram,
                    _ => crowd::ObstructionKind::Other,
                },
            });
            Ok(())
        })
    }
}
/// The street with the metro stairs in it, which the map does not know.
struct Walled<'a, E> {
    trams: Option<&'a dyn TramView>,
    street: E,
    stairs: &'a [Stairs],
}
impl<E: Environment> Environment for Walled<'_, E> {
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        self.street.tram_track(x, y, level)
    }
    fn rail_bodies(&self, visit: &mut crowd::RailBodyVisitor<'_>) {
        if let Some(trams) = self.trams {
            trams.rail_bodies(visit);
        }
    }
    fn rail_doors(&self) -> Option<([sop_core::trams::Part; 6], u8)> {
        self.trams?.rail_doors()
    }
    fn rail_paths(&self, visit: &mut dyn FnMut([sop_core::trams::Part; 4], f64)) {
        if let Some(trams) = self.trams {
            trams.rail_paths(visit);
        }
    }
    fn rail_level(&self,x:f64,y:f64)->Option<i32> {self.street.rail_level(x,y)}
    fn signals(&self) -> Option<(&sop_core::signals::Catalogue, f64)> {
        self.street.signals()
    }
    fn cell(&self, x: f64, y: f64) -> Result<u8, NetworkError> {
        if self.stairs.iter().any(|s| s.solid(x, y)) { return Ok(1); }
        self.street.cell(x, y)
    }
    fn fence(&self, x: f64, y: f64, r: f64, up: f64) -> Result<bool, NetworkError> {
        self.street.fence(x, y, r, up)
    }
    fn road(&self, x: f64, y: f64) -> Result<Option<bool>, NetworkError> {
        self.street.road(x, y)
    }
    fn obstacles(&self, x: f64, y: f64, r: f64, visit: &mut dyn FnMut(crowd::Obstruction)) -> Result<(), NetworkError> {
        self.street.obstacles(x, y, r, visit)?;
        for s in self.stairs.iter().filter(|s| (s.at[0] - x).hypot(s.at[1] - y) < s.long + s.half + s.thick + r) {
            for [a, b] in s.posts().filter(|p| (p[0] - x).hypot(p[1] - y) < r) {
                visit(crowd::Obstruction { x: a, y: b, height: None, radius: s.thick * 0.5, vx: 0., vy: 0., kind: crowd::ObstructionKind::Piece });
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Receipt {
    pub updated: bool,
    pub held: usize,
    pub work: usize,
}
/// Exact borrowed source providers for one synchronous throwRider execution.
#[allow(
    dead_code,
    reason = "Actual cycle contact path is additive until main installs its consumers"
)]
pub(crate) struct EjectionInput<'a> {
    pub graph: &'a WalkGraph,
    pub owner: &'a mut ejection::ThrowRider,
    pub bags: &'a mut bags::Bags,
    pub wardrobe: Wardrobe,
    pub random: &'a mut dyn FnMut() -> f64,
    pub ready: &'a mut dyn FnMut(&Person) -> bool,
}
#[allow(dead_code, reason = "Each owner consumes its subset of the same pure capacity constants")]
mod civilian_capacity { include!("native_civilian_capacity.rs"); }
#[cfg(feature="rapier-physics")]
pub use civilian_capacity::CONTACT_QUERIES;
pub use civilian_capacity::{BASE_PEOPLE, TRAM_PEOPLE, FIRE_DRIVER_PEOPLE, MAX_CIVILIANS};
/// Storage for the actual enabled lifetime owners; ordinary admission stays eight.
#[allow(dead_code, reason = "Whole Fire Main consumer is integrated with this bounded companion")]
pub const fn local_capacity(trams: bool, fire: bool) -> usize {
    if fire { MAX_CIVILIANS } else if trams { BASE_PEOPLE + TRAM_PEOPLE } else { BASE_PEOPLE }
}
/// A flight of stairs leading under the pavement: its top step, the way down and its size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stairs {
    pub at: [f64; 2],
    pub down: [f64; 2],
    pub half: f64,
    pub long: f64,
    pub slope: f64,
    /// The walls on its sides and behind it, and how far they reach before the top step.
    pub thick: f64,
    pub lip: f64,
    /// Sides of the escalators, across from the middle; what there is not is NaN.
    pub rails: [f64; 6],
}
impl Stairs {
    /// Out of the stairs, and across them.
    fn local(&self, x: f64, y: f64) -> [f64; 2] {
        let [x, y] = [x - self.at[0], y - self.at[1]];
        [-x * self.down[0] - y * self.down[1], x * self.down[1] - y * self.down[0]]
    }
    /// Whether a person cannot stand here for the walls. The open end lets them in.
    fn solid(&self, x: f64, y: f64) -> bool {
        const BODY: f64 = 0.2;
        let [out, across] = self.local(x, y);
        let wide = across.abs();
        if out < -self.long - self.thick - BODY || out > 1. + BODY || wide > self.half + self.thick + BODY { return false; }
        let wall = out < self.lip + BODY && (out < -self.long + BODY || wide > self.half - BODY);
        wall || out > -self.long && self.rails.iter().any(|v| (across - v).abs() < 0.1 + BODY)
    }
    /// Points along the walls, for people to choose a way past them in time.
    fn posts(&self) -> impl Iterator<Item = [f64; 2]> + '_ {
        let (side, back) = (self.half + self.thick * 0.5, -self.long - self.thick * 0.5);
        let n = (self.lip - back).ceil() as usize;
        let m = (side * 2.).ceil() as usize;
        let sides = (0..=n).flat_map(move |i| { let x = back + (self.lip - back) * i as f64 / n as f64; [[x, -side], [x, side]] });
        sides.chain((1..m).map(move |i| [back, side * (2. * i as f64 / m as f64 - 1.)])).map(|[out, across]| {
            let [a, b] = self.down;
            [self.at[0] - out * a + across * b, self.at[1] - out * b - across * a]
        })
    }
    /// How far below the pavement a step lies here.
    fn under(&self, x: f64, y: f64) -> f64 {
        let [x, y] = [x - self.at[0], y - self.at[1]];
        let along = x * self.down[0] + y * self.down[1];
        let aside = (y * self.down[0] - x * self.down[1]).abs();
        if along > 0. && along < self.long && aside < self.half { along * self.slope } else { 0. }
    }
}
pub struct NativeCrowd {
    #[cfg(feature="rapier-physics")]
    riders: Option<rider_reservation::Reservation>,
    #[cfg(feature="rapier-physics")]
    rider_requests:Vec<Option<rider_reservation::Request>>,
    #[cfg(feature="rapier-physics")]
    pub(crate) rigid_contacts:rigid_contacts::RevisionFrame<CONTACT_QUERIES>,
    core: Crowd,
    ids: CityIds,
    revision: Option<u64>,
    limit: usize,
    capacity: usize,
    ambient_actors: Vec<CityActorId>,
    poses: Vec<Pose>,
    /// Metro stairs near the player: whoever walks over one is drawn going down it.
    pub(crate) stairs: Vec<Stairs>,
    next: Vec<Pose>,
    people: Vec<PersonObstacle>,
    people_dirty: bool,
    velocities: std::collections::HashMap<CityActorId,Velocity>,
    threats: Vec<Threat>,
    held: Vec<bool>,
    indices: Vec<u32>,
    indexed_len: usize,
    // A complete refresh publishes in simulation order. Retirement preserves
    // picture order but swap-removes from Core. Missing support can omit rows.
    // Use the independent index in either of those cases.
    pose_indices: Vec<u32>,
    picture_in_order: bool,
    fault: Option<NetworkError>,
    steps: u64,
    last_traffic: Option<u64>,
    prepared: bool,
    mission_owner: std::sync::Arc<()>,
    mission_serial: u64,
    mission: Option<mission::Reservation>,
    pending_mission: Option<u64>,
    ambient_pending: Option<crowd::ParkedPerson>,
    waiting_spawn: Option<waiting::Spawn>,
    tram_spawn:Option<tram::Spawn>,
    _tram_memory:sop_core::network::GraphMemory,
    driver_reserved: bool,
    driver_pictures: Vec<bus_driver::Picture>,
    tram_driver_reserved: bool,
    tram_reserved: usize,
    tram_wave:Option<sop_core::city_identity::ActorCapacity>,
    base_capacity: usize,
    callback_capacity: usize,
    source_population: Option<population::State>,
    pub(crate) street_cycles: StreetCycles,
    source_coverage:Option<std::sync::Weak<sop_world::streaming::Coverage>>,
    markets:Option<Box<markets::Markets>>,
    tours:Option<Box<crowd::tours::Tours>>,
    tours_snapshot:Option<Box<tours::Snapshot>>,
    tours_map:Option<std::sync::Weak<sop_world::MapIndex>>,
    tours_needed:Option<[[f64;2];2]>,
    source_birth_marker:std::sync::Arc<std::sync::atomic::AtomicU64>,
    source_birth_serial:u64,
    shared_people:Vec<Option<(CityActorId,shared_admission::Role)>>,
    shared_admission:shared_admission::Snapshot,
}
impl NativeCrowd {
    pub(crate) fn set_source_coverage(&mut self,coverage:&std::sync::Arc<sop_world::streaming::Coverage>,map:&std::sync::Arc<sop_world::MapIndex>)->Result<(),NetworkError>{
        if self.source_population.is_none()||self.source_coverage.is_some()||!coverage.matches_index(map){return Err(NetworkError::Invalid("Source Crowd map coverage ownership"));}
        self.source_coverage=Some(std::sync::Arc::downgrade(coverage));Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn source_point_absent(&self,point:[f64;2])->bool {
        point.into_iter().all(f64::is_finite) && self.source_coverage.as_ref().and_then(std::sync::Weak::upgrade).is_some_and(|c|c.at(point).is_none())
    }
    fn source_coverage(&self)->Result<Option<std::sync::Arc<sop_world::streaming::Coverage>>,NetworkError>{
        self.source_coverage.as_ref().map(|w|w.upgrade().ok_or(NetworkError::Invalid("Source Crowd coverage retired"))).transpose()
    }
    pub(crate) fn capacity(&self)->usize {self.capacity}
    fn r2_ejection_count(&self)->usize{
        #[cfg(feature="rapier-physics")]
        {self.riders.as_ref().map_or(0,|r|r.remaining())}
        #[cfg(not(feature="rapier-physics"))]
        {0}
    }
    fn r2_ejection_bytes(&self)->usize{
        #[cfg(feature="rapier-physics")]
        {std::mem::size_of::<Option<rider_reservation::Reservation>>()+self.rider_requests.capacity()*std::mem::size_of::<Option<rider_reservation::Request>>()}
        #[cfg(not(feature="rapier-physics"))]
        {0}
    }
    pub fn new(graph: &WalkGraph, ids: CityIds, limit: usize) -> Result<Self, NetworkError> {
        Self::new_with_capacity(graph, ids, limit, limit)
    }
    /// Ambient target and reserved source ejection slots are independent. The
    /// bounded preview defaults to ambient1/capacity8 in the actual host.
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its first-person cohort"
    )]
    pub fn new_with_capacity(
        graph: &WalkGraph,
        ids: CityIds,
        ambient: usize,
        capacity: usize,
    ) -> Result<Self, NetworkError> {
        Self::new_configured(graph, ids, ambient, capacity, None)
    }
    pub(crate) fn new_source(graph: &WalkGraph, ids: CityIds, callbacks: usize, settings: crowd::population::Settings) -> Result<Self, NetworkError> {
        let people_ids = ids.crowd_pool().ok_or(NetworkError::Invalid("Source Crowd identity pool absent"))?;
        if people_ids.capacity() != settings.capacity() {
            return Err(NetworkError::Invalid("Source Crowd room/identity pool"));
        }
        Self::new_configured(graph, people_ids, settings.constructor_count(), callbacks, Some(settings))
    }
    fn new_configured(graph: &WalkGraph, ids: CityIds, ambient: usize, callback_capacity: usize,
        settings: Option<crowd::population::Settings>) -> Result<Self, NetworkError> {
        let capacity = settings.map_or(callback_capacity, |s| s.capacity());
        if callback_capacity == 0 || callback_capacity > MAX_CIVILIANS
            || settings.is_none() && ambient > callback_capacity.min(8) {
            return Err(NetworkError::Limit("native crowd capacity"));
        }
        let limit = ambient;
        // Full wrapper owns these vectors; Core/path caches own separate permits.
        // Prepay capacities before allocations, including the original preview.
        let records = std::mem::size_of::<Self>() + 64
            + capacity * (2 * std::mem::size_of::<Pose>() + std::mem::size_of::<PersonObstacle>() + std::mem::size_of::<bool>())
            + capacity * std::mem::size_of::<bus_driver::Picture>()
            + capacity * std::mem::size_of::<Option<(CityActorId,shared_admission::Role)>>()
            + ambient * std::mem::size_of::<CityActorId>()
            + 2048 * (std::mem::size_of::<(CityActorId,Velocity)>()+1)+32
            + 1025 * std::mem::size_of::<Threat>()
            + ids.address_end() * 2 * std::mem::size_of::<u32>();
        #[cfg(feature="rapier-physics")]
        let records=records+1024*std::mem::size_of::<Option<rider_reservation::Request>>();
        let tram_memory = graph.budget().reserve_memory(records)?;
        let indices = vec![u32::MAX; ids.address_end()];
        let pose_indices = vec![u32::MAX; indices.len()];
        let mut velocities=std::collections::HashMap::new();velocities.try_reserve(1024).map_err(|_|NetworkError::Limit("crowd full-ID velocity reserve"))?;
        if velocities.capacity()>2048{return Err(NetworkError::Limit("crowd full-ID velocity capacity"));}
        let limits = if settings.is_some() {
            crowd::Limits::streamed(graph, capacity)
        } else {
            crowd::Limits { people: capacity, ..Default::default() }
        };
        let mut core = Crowd::new(graph, limits)?;
        if let Some(s)=settings { core.set_source_room(s.constructor_count())?; }
        Ok(Self {
            #[cfg(feature="rapier-physics")]
            riders:None,
            #[cfg(feature="rapier-physics")]
            rider_requests:Vec::with_capacity(1024),
            core,
            ids,
            #[cfg(feature="rapier-physics")]
            rigid_contacts:Default::default(),
            revision: None,
            limit,
            source_birth_marker:std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),source_birth_serial:0,
            capacity,base_capacity:callback_capacity.min(8),callback_capacity,source_population:settings.map(population::State::new),street_cycles:Default::default(),source_coverage:None,markets:None,tours:None,tours_snapshot:None,tours_map:None,tours_needed:None,tram_driver_reserved:false,tram_reserved:0,tram_wave:None,
            ambient_actors: Vec::with_capacity(limit),
            poses: Vec::with_capacity(capacity),
            stairs: Vec::new(),
            next: Vec::with_capacity(capacity),
            people: Vec::with_capacity(capacity),
            people_dirty: false,
            velocities,
            threats: Vec::with_capacity(1025),
            held: vec![false; capacity],
            indices,
            indexed_len: 0,
            pose_indices,
            picture_in_order: true,
            fault: None,
            steps: 0,
            last_traffic: None,
            prepared: false,
            mission_owner: std::sync::Arc::new(()),
            mission_serial: 0,
            mission: None,
            pending_mission: None,
            ambient_pending: None,
            waiting_spawn: None,
            driver_pictures: Vec::with_capacity(capacity),
            driver_reserved: false,tram_spawn:None,_tram_memory:tram_memory,
            shared_people:Vec::with_capacity(capacity),shared_admission:Default::default(),
        })
    }
    pub fn future_actor_obligations(&self)->usize{usize::from(self.source_birth_kind().is_some())+usize::from(self.driver_reserved)+self.waiting_future()+self.tram_reserved+self.mission.as_ref().map_or(0,|r|r.future_count())+usize::from(self.core.pending().is_some())+usize::from(self.ambient_pending.is_some())}
    pub fn spare_ejections(&self) -> usize {
        if self.fault().is_some() || self.core.pending().is_some() {
            return 0;
        }
        let ambient = if self.source_population.is_some() { 0 }
            else { self.limit.saturating_sub(self.ambient_actors.len()) };
        self.ordinary_available()
            .saturating_sub(self.mission.as_ref().map_or(0, |r| r.future_count()))
            .saturating_sub(self.r2_ejection_count())
            .min(self.ids.available())
            .saturating_sub(ambient)
            .saturating_sub(usize::from(self.driver_reserved&&!self.tram_driver_reserved))
            .saturating_sub(usize::from(self.source_birth_kind()==Some(SourceBirthKind::Base)))
    }
    #[allow(dead_code, reason = "Additive cycle contact host API")]
    pub(crate) fn preflight_cycle_ejection(&self, graph: &WalkGraph) -> Result<(), NetworkError> {
        if let Some(e) = self.fault() {
            return Err(e);
        }
        if self.spare_ejections() == 0 {
            return Err(NetworkError::Limit("reserved native ejection slots"));
        }
        self.core.preflight_spawn_at(graph, &self.ids)
    }
    #[allow(dead_code, reason = "Additive cycle contact host API")]
    pub(crate) fn throw_cycle_rider(
        &mut self,
        world: &impl Ground,
        car: &mut Car,
        velocity: [f64; 2],
        hurt: u8,
        input: &mut EjectionInput<'_>,
    ) -> Result<Option<ejection::Ejected>, ejection::Error> {
        let env = NativeEnvironment {
            ground: world,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        let mut height = |x, y| {
            if !world.ready(x, y) {
                return Err(bags::Error::Unready);
            }
            let z = world.height(x, y);
            if z.is_finite() {
                Ok(z)
            } else {
                Err(bags::Error::Invalid)
            }
        };
        let mut context = ejection::Context {
            graph: input.graph,
            env: &env,
            ids: &self.ids,
            crowd: &mut self.core,
            bags: input.bags,
            wardrobe: input.wardrobe,
            random: input.random,
            ready: input.ready,
            height: &mut height,
        };
        let result = input.owner.run(car, velocity, hurt, &mut context);
        if result.is_err() && input.owner.fault().is_some() {
            self.fault = Some(NetworkError::Invalid("native rider ejection failed"));
        }
        if let Ok(Some(out)) = result {
            self.index_ejected_person(out.person)?;
        }
        result
    }
    /// Explicit source owner retirement; no invented distance/population policy.
    #[allow(
        dead_code,
        reason = "Source actor retirement is driven by actual later consumers"
    )]
    pub fn retire(&mut self, id: CityActorId) -> bool {
        let Some(i) = self.core.people().iter().position(|p| p.id() == id) else {
            return false;
        };
        let last = self.core.people().len() - 1;
        let held = self.held[last];
        if !self.core.retire(id) {
            return false;
        }
        #[cfg(feature="rapier-physics")]
        self.rigid_contacts.retired(id);
        self.mission_retired(id);
        self.held[i] = held;
        self.held[last] = false;
        self.ambient_actors.retain(|p| *p != id);
        for entry in &mut self.shared_people{if entry.is_some_and(|(key,_)|key==id){*entry=None;}}
        // Core swap-removes, the published picture preserves encounter order.
        self.indices[id.slot() as usize] = u32::MAX;
        if let Some(moved) = self.core.people().get(i) {
            self.indices[moved.id().slot() as usize] = i as u32;
        }
        self.indexed_len = self.indexed_len.min(last);
        self.poses.retain(|p| p.id != id);
        self.index_picture();
        self.next.clear();
        self.people_dirty = true;
        self.sync_indices();
        self.prepared = false;
        true
    }
    pub fn pending(&self) -> Option<&Person> {
        self.core.pending().or_else(||self.ambient_pending.as_ref().map(|p|p.person())).or_else(||self.waiting_pending()).or_else(||self.tram_pending()).or_else(|| {
            self.mission
                .as_ref()
                .and_then(|r| r.parked.as_ref())
                .map(|p| p.person())
        })
    }
    pub fn poses(&self) -> &[Pose] {
        &self.poses
    }
    /// Full-city Traffic gathers kerb-aware obstacles after Cannon. Only a
    /// consumer that did not gather needs the default road-walker snapshot.
    pub fn pre_traffic(&mut self) -> &[PersonObstacle] {
        if self.people_dirty {
            self.rebuild_people_where(|p| p.state != crowd::State::Walk || p.edge.side() == 0.);
        }
        &self.people
    }
    /// Individual terrain holds affect the SAME upcoming Traffic snapshot.
    /// No pose/controller advance or RNG occurs here.
    pub fn prepare_frame(&mut self, ground: &impl Ground) -> Result<(), NetworkError> {
        if let Some(e) = self.fault() {
            return Err(e);
        }
        if self.prepared {
            return Ok(());
        }
        let result = (|| {
            let coverage=self.source_coverage()?;
            let mut floors = FloorPass::new(ground, coverage.as_deref());
            self.held.fill(false);
            for (i, a) in self.core.people_mut().iter_mut().enumerate() {
                if let Some(s) = floors.sample(a.person())? {
                    *a.support_mut() = s
                } else {
                    self.held[i] = true;
                    if coverage.as_ref().is_some_and(|c|c.at([a.person().x,a.person().y]).is_none()) { a.support_mut().height=None;a.support_mut().level=None; }
                }
            }
            self.sync_indices();
            self.people_dirty = true;
            self.prepared = true;
            Ok(())
        })();
        if let Err(e) = result {
            self.fault = Some(e)
        }
        result
    }
    pub fn fault(&self) -> Option<NetworkError> {
        self.fault.or(self.core.fault())
    }
    pub fn step_sequence(&self) -> u64 {
        self.steps
    }
    pub fn retained_bytes(&self) -> usize {
        self.core.retained_bytes()
            + self.markets.as_deref().map_or(0,markets::Markets::bytes)
            + self.tours.as_deref().map_or(0,crowd::tours::Tours::retained_bytes)
            + self.tours_snapshot.as_deref().map_or(0,tours::Snapshot::retained_bytes)
            +std::mem::size_of_val(&self.shared_people)+std::mem::size_of_val(&self.shared_admission)
            + self.shared_people.capacity() * std::mem::size_of::<Option<(CityActorId,shared_admission::Role)>>()
            + std::mem::size_of_val(&self.ambient_pending)
            + usize::from(self.ambient_pending.is_some()) * (std::mem::size_of::<crowd::ParkedPerson>() + 64)
            + 64
            + std::mem::size_of::<mission::Reservation>()
            + self.r2_ejection_bytes()
            + (self.poses.capacity() + self.next.capacity()) * std::mem::size_of::<Pose>()
            + self.people.capacity() * std::mem::size_of::<PersonObstacle>()
            + (self.velocities.capacity()*8).div_ceil(7).next_power_of_two()*(std::mem::size_of::<(CityActorId,Velocity)>()+1)+32
            + self.threats.capacity() * std::mem::size_of::<Threat>()
            + self.ambient_actors.capacity() * std::mem::size_of::<CityActorId>()
            + self.held.capacity() * std::mem::size_of::<bool>()
            + self.driver_picture_bytes()
            + (self.indices.capacity() + self.pose_indices.capacity()) * std::mem::size_of::<u32>()
    }
    pub fn sync_graph(&mut self, graph: &WalkGraph, revision: u64) -> Result<(), NetworkError> {
        if let Some(e) = self.fault() {
            return Err(e);
        }
        if self.revision != Some(revision) {
            self.core.sync_graph(graph)?;
            self.revision = Some(revision)
        }
        Ok(())
    }
    /// Real loaded WalkGraph nearest/add path, not a preselected fake coordinate.
    /// Host streams toward pending().x/y and resolves its exact authored assets.
    pub fn prepare_first(
        &mut self,
        graph: &WalkGraph,
        ground: &impl Ground,
        near: [f64; 2],
        wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        if self.source_population.is_some() { return Ok(false); }
        if self.pending_mission.is_some() || self.tram_reserved>0 {
            return Ok(false);
        }
        if let Some(e) = self.fault() {
            return Err(e);
        }
        if self.ambient_pending.is_some() && self.core.pending().is_none() {
            self.core.restore_parked(&mut self.ambient_pending)?;
        }
        if self.pending().is_some() {
            return Ok(true);
        }
        if self.ordinary_available()==0 || self.ambient_actors.len() >= self.limit
            || graph.edges().is_empty()
            || !ground.ready(near[0], near[1])
        {
            return Ok(false);
        }
        let env = NativeEnvironment {
            ground,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        let Some(spot) = self.core.nearest(&env, near[0], near[1])? else {
            return Ok(false);
        };
        self.core.prepare_at(graph, &env, spot, wardrobe, random)?;
        Ok(true)
    }
    pub fn admit(
        &mut self,
        ground: &impl Ground,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<Option<CityActorId>, NetworkError> {
        if self.pending_mission.is_some() {
            return Ok(None);
        }
        if let Some(e) = self.fault() {
            return Err(e);
        }
        let Some(p) = self.core.pending() else {
            return Ok(None);
        };
        let Some(support) = source_support(ground, p, self.source_coverage()?.as_deref())? else {
            return Ok(None);
        };
        let id = self.core.admit(&self.ids, ready)?;
        if let Some(id) = id {
            self.ambient_actors.push(id);
            let a = self
                .core
                .people_mut()
                .iter_mut()
                .find(|a| a.id() == id)
                .ok_or(NetworkError::Invalid("admitted crowd owner"))?;
            *a.support_mut() = support;
            self.refresh(ground)?;
        }
        Ok(id)
    }
    /// Called after actual Traffic receipt.updated and before both body passes.
    /// Pause/held Traffic receipts do not call this; false updated is also safe.
    #[allow(clippy::too_many_arguments, dead_code)] // Standalone controller harness.
    pub fn update(
        &mut self,
        graph: &WalkGraph,
        ground: &impl Ground,
        game: &Game,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        dt: f64,
        updated: bool,
        figure_size: f64,
        eye_gait_active: bool,
        random: &mut dyn FnMut() -> f64,
        seen: &mut dyn FnMut(f64, f64) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.update_impl(
            graph,
            ground,
            game,
            traffic,
            motion,
            dt,
            updated,
            figure_size,
            eye_gait_active,
            random,
            seen,
            false,
            None,
        )
    }
    /// Complete source caller defers visual extraction until after person bump.
    #[allow(clippy::too_many_arguments)]
    #[allow(
        dead_code,
        reason = "Legacy Game wrapper remains used by focused source regressions"
    )]
    pub fn update_before_contacts(
        &mut self,
        graph: &WalkGraph,
        ground: &impl Ground,
        game: &Game,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        dt: f64,
        updated: bool,
        figure_size: f64,
        eye_gait_active: bool,
        random: &mut dyn FnMut() -> f64,
        seen: &mut dyn FnMut(f64, f64) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.update_impl(
            graph,
            ground,
            game,
            traffic,
            motion,
            dt,
            updated,
            figure_size,
            eye_gait_active,
            random,
            seen,
            true,
            None,
        )
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn update_owned_before_contacts(
        &mut self,
        graph: &WalkGraph,
        turn_pull: Option<&crowd::TurnPull<'_>>,
        trams: Option<&dyn TramView>,
        ground: &impl Ground,
        host: &impl crate::native_motion::HostBodies,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        dt: f64,
        updated: bool,
        figure_size: f64,
        eye_gait_active: bool,
        random: &mut dyn FnMut() -> f64,
        seen: &mut dyn FnMut(f64, f64) -> bool,
    ) -> Result<Receipt, NetworkError> {
        // Source taken() can remove the original while Game keeps inert storage.
        // Only actual HostBodies contribute velocity/threats; a missing required
        // CURRENT body is still an invalid driving/boarding state.
        if (host.game().driving || host.game().boarding.active())
            && host.body(host.controlled_key()).is_none()
        {
            return Err(NetworkError::Invalid("crowd controlled body absent"));
        }
        let original = host
            .body(crate::native_motion::Key::Foreground)
            .map(|b| b.car);
        let city = if let crate::native_motion::Key::City(id) = host.controlled_key() {
            let c = host
                .body(crate::native_motion::Key::City(id))
                .ok_or(NetworkError::Invalid("crowd controlled body"))?
                .car;
            Some((id, [c.vx, c.vy]))
        } else {
            None
        };
        let original_threat = original
            .filter(|car| {
                !bicycle(car) && !host.controls(crate::native_motion::Key::Foreground)
                    && distance(car.vx, car.vy) > 5.
            })
            .map(|car| Threat {
                x: car.x,
                y: car.y,
                vx: car.vx,
                vy: car.vy,
            });
        // The frozen Traffic picture also contains responder-owned bodies.
        // Borrow their SAME current full identities/velocities, without a new
        // car table or treating an absent owner as a stationary obstacle.
        let external = |index| {
            let key = host.crowd_responder_key(index)
                .ok_or(NetworkError::Invalid("crowd external body key"))?;
            let crate::native_motion::Key::City(id) = key else {
                return Err(NetworkError::Invalid("crowd external city identity"));
            };
            let body = host.body(key)
                .ok_or(NetworkError::Invalid("crowd external body absent"))?;
            Ok((id, Threat{x:body.car.x,y:body.car.y,vx:body.car.vx,vy:body.car.vy}))
        };
        self.update_impl(
            graph,
            ground,
            host.game(),
            traffic,
            motion,
            dt,
            updated,
            figure_size,
            eye_gait_active&&host.player_air().is_none(),
            random,
            seen,
            true,
            Some(HostVelocities {
                trams,
                turn_pull,
                original: original.map(|car| [car.vx, car.vy]),
                city,
                original_threat,
                returning: city.and_then(|(id, [vx,vy])| {
                    let key=crate::native_motion::Key::City(id);
                    let index=host.borrowed_loose_index(key)?;
                    let c=host.body(key)?.car;
                    (!bicycle(c)).then_some((index,Threat{x:c.x,y:c.y,vx,vy}))
                }),
                external_count: host.external_count(),
                external: &external,
            }),
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn update_impl(
        &mut self,
        graph: &WalkGraph,
        ground: &impl Ground,
        game: &Game,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        dt: f64,
        updated: bool,
        figure_size: f64,
        eye_gait_active: bool,
        random: &mut dyn FnMut() -> f64,
        seen: &mut dyn FnMut(f64, f64) -> bool,
        defer_pose: bool,
        host: Option<HostVelocities<'_>>,
    ) -> Result<Receipt, NetworkError> {
        if let Some(e) = self.fault() {
            return Err(e);
        }
        if !updated || game.paused || dt == 0. {
            self.prepared = false;
            return Ok(Receipt::default());
        }
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(NetworkError::Invalid("native crowd dt"));
        }
        let sequence = traffic.step_sequence();
        if sequence == 0 || self.last_traffic == Some(sequence) {
            return Err(NetworkError::Invalid("native crowd traffic phase/replay"));
        }
        let result = (|| {
            self.prepare_frame(ground)?;
            self.prepared = false;
            self.velocities.clear();
            self.threats.clear();
            if game.driving && !bicycle(&game.car) {
                self.threats.push(Threat {
                    x: game.car.x,
                    y: game.car.y,
                    vx: game.car.vx,
                    vy: game.car.vy,
                })
            }
            for a in traffic.agents() {
                let v = a.vehicle();
                self.velocity(v.id(), v.car.vx, v.car.vy)?;
            }
            // Source main.ts tests the actual loose movers, then police,
            // fire and ambulance bodies. Traffic supplies obstruction
            // velocities but does not independently enter threatList.
            let mut returning=host.and_then(|h|h.returning);
            for (index,a) in motion.loose().iter().enumerate() {
                if let Some((_,t))=returning.take_if(|(at,_)|*at==index) {
                    self.moving_threat(t)?;
                }
                let v = a.vehicle();
                self.velocity(v.id(), v.car.vx, v.car.vy)?;
                if !bicycle(&v.car) {self.moving_threat(Threat{x:v.car.x,y:v.car.y,vx:v.car.vx,vy:v.car.vy})?;}
            }
            if let Some((_,t))=returning { self.moving_threat(t)?; }
            if let Some(h) = host {
                if h.external_count > 1024 {
                    return Err(NetworkError::Limit("crowd external body slots"));
                }
                if let Some(t)=h.original_threat { self.moving_threat(t)?; }
                for index in 0..h.external_count {
                    let (id,t) = (h.external)(index)?;
                    self.velocity(id, t.vx, t.vy)?;
                    self.moving_threat(t)?;
                }
                if let Some((id, v)) = h.city {
                    self.velocity(id, v[0], v[1])?;
                }
            }
            let env = Walled { trams:host.and_then(|h|h.trams), stairs: &self.stairs, street: NativeEnvironment {
                ground,
                traffic: Some(traffic),
                velocities: Some(&self.velocities),
                foreground: host.map_or_else(|| Some([game.car.vx, game.car.vy]), |h| h.original),
            } };
            let player = walking_player(game, eye_gait_active);
            // Both the controller and door clock borrow the same frozen
            // holds. No admission or retirement can run inside this update.
            let held = &self.held;
            let indices = &self.indices;
            let mut update = |rng: &mut dyn FnMut() -> f64,
                              ready: &mut dyn FnMut(&crowd::Civilian) -> bool| {
                self.core.update_with_tours(
                    graph,
                    host.and_then(|h|h.turn_pull),
                    &env,
                    dt,
                    &self.threats,
                    player,
                    figure_size,
                    rng,
                    ready,
                    seen,
                    self.tours.as_deref_mut(),
                )
            };
            let mut ready = |p: &crowd::Civilian| !held[indices[p.id().slot() as usize] as usize];
            if tracing::enabled!(target: "sop_native::people_choices", tracing::Level::TRACE) {
                // Core calls ready once before each actor. Offsets into the actual
                // draw stream separate held actors from different branch lengths.
                let offset = std::cell::Cell::new(0usize);
                let mut actors = Vec::new();
                let mut draws = Vec::new();
                update(&mut || {
                    let value = random();
                    draws.push(value.to_bits());
                    offset.set(draws.len());
                    value
                }, &mut |p| {
                    let admitted = ready(p);
                    actors.push((p.id().slot(), p.id().generation(), admitted, offset.get()));
                    admitted
                })?;
                tracing::trace!(target: "sop_native::people_choices", step=self.steps,
                    revision=?self.revision, ?actors, ?draws, "crowd update");
            } else {
                update(random, &mut ready)?;
            }
            self.advance_driver_pictures(dt);
            if !defer_pose {
                self.refresh(ground)?;
            }
            self.steps = self
                .steps
                .checked_add(1)
                .ok_or(NetworkError::Limit("native crowd sequence"))?;
            self.last_traffic = Some(sequence);
            Ok(Receipt {
                updated: true,
                held: self.held[..self.core.people().len()].iter().filter(|v| **v).count(),
                work: self.core.last_work(),
            })
        })();
        if let Err(e) = result {
            self.fault = Some(e)
        }
        result
    }
    fn moving_threat(&mut self, t: Threat) -> Result<(),NetworkError> {
        if distance(t.vx,t.vy)>5. {
            if self.threats.len()==1025 { return Err(NetworkError::Limit("crowd threats")); }
            self.threats.push(t);
        }
        Ok(())
    }
    fn velocity(&mut self, id: CityActorId, vx: f64, vy: f64) -> Result<(), NetworkError> {
        if ![vx, vy].into_iter().all(f64::is_finite) {
            return Err(NetworkError::Invalid("crowd live velocity"));
        }
        if self.velocities.len()==1024{return Err(NetworkError::Limit("crowd active car memberships"));}
        let std::collections::hash_map::Entry::Vacant(slot) = self.velocities.entry(id) else {
            return Err(NetworkError::Invalid("duplicate live crowd car owner"));
        };
        slot.insert(Velocity { vx, vy });
        Ok(())
    }
    /// Genuine Core serial, never render slot/City identity used as umbrella seed.
    pub(crate) fn umbrella_serial(&self,id:CityActorId)->Option<u64>{self.contact_person(id).map(|(p,_)|p.serial)}
    pub(crate) fn umbrella_capacity(&self)->usize{self.capacity}
    pub(crate) fn contact_revision(&self,id:CityActorId)->Option<crowd::PoseRevision>{let i=*self.indices.get(id.slot() as usize)? as usize;self.core.people().get(i).filter(|p|p.id()==id).map(|p|p.pose_revision())}
    pub(crate) fn contact_people(&self) -> impl ExactSizeIterator<Item = (CityActorId, &Person, bool)> {
        self.core
            .people()
            .iter()
            .enumerate()
            .map(|(i, a)| (a.id(), a.person(), self.held[i]))
    }
    /// Contact effects change motion, never roster membership. Validate the
    /// live row against the full identity index before the first effect.
    pub(crate) fn contact_row(&self, row: usize) -> Option<(CityActorId, &Person, bool)> {
        let actor = self.core.people().get(row)?;
        let id = actor.id();
        if *self.indices.get(id.slot() as usize)? as usize != row {
            return None;
        }
        Some((id, actor.person(), self.held[row]))
    }
    /// External owners must not claim any generation of an occupied slot.
    pub(crate) fn owns_contact_slot(&self, slot: u32) -> bool {
        let people = self.core.people();
        self.indices.get(slot as usize).and_then(|&i| people.get(i as usize))
            .is_some_and(|a| a.id().slot() == slot)
            || people[self.indexed_len..].iter().any(|a| a.id().slot() == slot)
    }
    /// Retry the one pre-solve query without replaying a movement, a
    /// spawn choice or the wider roster. Resolve the generation again.
    #[cfg(feature="rapier-physics")]
    pub(crate) fn retry_contact_floor(&mut self, id: CityActorId, point: [f64;2], world: &impl Ground) -> Result<bool,NetworkError> {
        let coverage = self.source_coverage()?;
        let (p, _) = self.contact_person(id).ok_or(NetworkError::Invalid("retained pedestrian identity"))?;
        if [p.x,p.y] != point { return Err(NetworkError::Invalid("retained pedestrian position")); }
        let Some(floor) = source_support(world,p,coverage.as_deref())? else { return Ok(false); };
        let row = self.indices[id.slot() as usize] as usize;
        *self.core.people_mut()[row].support_mut() = floor;
        self.held[row] = false;
        self.people_dirty = true;
        Ok(true)
    }
    pub(crate) fn contact_person(&self, id: CityActorId) -> Option<(&Person, bool)> {
        let i = *self.indices.get(id.slot() as usize)? as usize;
        let actor = self.core.people().get(i).filter(|p| p.id() == id)?;
        Some((actor.person(), self.held[i]))
    }
    // Ejection appends to the core crowd before the same tick's person
    // contacts. Both admission paths must publish the full ID immediately.
    fn index_ejected_person(&mut self, id: CityActorId) -> Result<(), ejection::Error> {
        let i = self.core.people().iter().position(|p| p.id() == id)
            .ok_or(ejection::Error::Invalid)?;
        self.held[i] = false;
        self.indices[id.slot() as usize] = i as u32;
        self.prepared = false;
        Ok(())
    }
    fn index_picture(&mut self) {
        self.picture_in_order = false;
        // Vacant entries need no clearing. Every lookup checks the full
        // generation against the current published slice before use.
        for (row, pose) in self.poses.iter().enumerate() {
            self.pose_indices[pose.id.slot() as usize] = row as u32;
        }
    }
    fn pose_row(&self, id: CityActorId) -> usize {
        let rows = if self.picture_in_order { &self.indices } else { &self.pose_indices };
        rows[id.slot() as usize] as usize
    }
    fn sync_indices(&mut self) {
        // Admission appends or repurposes an existing lease in place. Only
        // retire() can move another row, and it repairs that slot directly.
        let people = self.core.people();
        for (i, person) in people.iter().enumerate().skip(self.indexed_len) {
            self.indices[person.id().slot() as usize] = i as u32;
        }
        self.indexed_len = people.len();
        debug_assert!(people.iter().enumerate().all(|(i, a)| self.indices[a.id().slot() as usize] as usize == i));
        self.retain_driver_pictures();
    }
    pub(crate) fn leap_contact(
        &mut self,
        id: CityActorId,
        normal: [f64; 2],
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        self.core.leap(id, normal, random)
    }
    pub(crate) fn push_contact(
        &mut self,
        id: CityActorId,
        point: [f64; 2],
    ) -> Result<(), NetworkError> {
        self.core.push_contact(id, point)
    }
    /// Height is sampled only for ready actors; held actors retain their actual
    /// prior support/transform. This never creates a solver or substitute floor.
    pub fn refresh(&mut self, ground: &impl Ground) -> Result<(), NetworkError> {
        if let Some(e) = self.fault() {
            return Err(e);
        }
        let result = self.refresh_inner(ground);
        if result.is_ok() && self.steps%30==0 && tracing::enabled!(target:"sop_native::people_floors",tracing::Level::TRACE) {
            let poses:Vec<_>=self.poses.iter().map(|p|(p.id.slot(),p.id.generation(),p.x.to_bits(),p.y.to_bits(),p.height.to_bits(),p.level,p.held)).collect();
            tracing::trace!(target:"sop_native::people_floors",step=self.steps,?poses,"floor snapshot");
        }
        if let Err(e) = result {
            self.fault = Some(e)
        }
        result
    }
    fn refresh_inner(&mut self, ground: &impl Ground) -> Result<(), NetworkError> {
        let coverage=self.source_coverage()?;
        let mut floors = FloorPass::new(ground, coverage.as_deref());
        self.next.clear();
        let clock = self.core.walking_time();
        let old_rows = if self.picture_in_order { &self.indices } else { &self.pose_indices };
        for (i, a) in self.core.people_mut().iter_mut().enumerate() {
            let sampled = if self.held[i] {
                None
            } else {
                floors.sample(a.person())?
            };
            if let Some(s) = sampled {
                *a.support_mut() = s
            } else {
                self.held[i] = true;
                if coverage.as_ref().is_some_and(|c|c.at([a.person().x,a.person().y]).is_none()) { a.support_mut().height=None;a.support_mut().level=None; }
            }
            let p = a.person();
            let pose = if self.held[i] {
                let id = a.id();
                let old = self.poses.get(old_rows[id.slot() as usize] as usize)
                    .filter(|p| p.id == id);
                if coverage.is_some() && (p.support.height.is_none() || coverage.as_ref().unwrap().at([p.x,p.y]).is_none() || old.is_none_or(|o|o.x!=p.x||o.y!=p.y)) { continue; }
                let mut pose = *old.ok_or(NetworkError::Invalid("held crowd pose unavailable"))?;
                pose.held = true;
                pose
            } else {
                let height = p
                    .support
                    .height
                    .filter(|v| v.is_finite())
                    .ok_or(NetworkError::Invalid("crowd floor"))?;
                let (sin, cos) = p.heading.sin_cos();
                Pose {
                    id: a.id(),
                    revision: a.pose_revision(),
                    appearance: p.appearance,
                    x: p.x,
                    y: p.y,
                    h: p.heading,
                    height,
                    level: p.support.level,
                    state: p.state,
                    pace: p.pace,
                    animation: p.animation,
                    texting: p.texting(clock),
                    then: p.then,
                    hurt: p.hurt,
                    grave: p.grave,
                    rider_seed: p.rider_seed,
                    transform: Transform {
                        origin: [p.x, p.y, height + p.z - self.stairs.iter().map(|s| s.under(p.x, p.y)).fold(0., f64::max)],
                        axes: [[cos, sin, 0.], [-sin, cos, 0.], [0., 0., 1.]],
                    },
                    held: false,
                }
            };
            self.next.push(pose);
        }
        std::mem::swap(&mut self.poses, &mut self.next);
        self.sync_indices();
        self.picture_in_order = self.poses.len() == self.core.people().len();
        if !self.picture_in_order {
            self.index_picture();
        }
        self.people_dirty = true;
        Ok(())
    }
    fn rebuild_people_where(&mut self, include: impl Fn(&Person) -> bool) {
        self.people.clear();
        self.people_dirty = false;
        for (i, actor) in self.core.people().iter().enumerate() {
            let p = actor.person();
            if self.source_coverage.is_some() && p.support.height.is_none() { continue; }
            if !include(p) { continue; }
            let held = self.held[i];
            self.people.push(PersonObstacle {
                id: actor.id(), x: p.x, y: p.y, height: p.support.height,
                vx: if held { 0. } else { p.vx },
                vy: if held { 0. } else { p.vy },
            })
        }
    }
    pub fn status(&self) -> serde_json::Value {
        let native_tours=cfg!(not(target_arch="wasm32"))&&self.source_population_enabled()&&self.tours.is_some();
        serde_json::json!({"profile":if self.source_population_enabled(){"source_logical_crowd_local_query_physics"}else{"native_known_ordinary_crowd"},"source":self.source_population_status(),"limit":self.limit,"capacity":self.capacity,"ordinary_capacity":self.base_capacity,"source_birth_reserved":self.source_birth_kind().is_some(),"tram_reserved":self.tram_reserved,"tram_extra_live":self.tram_extra_live(),"ambient":self.ambient_actors.len(),"spare_ejections":self.spare_ejections(),"active":self.poses.len(),"steps":self.steps,
            "shared_admission":self.shared_admission,"pending":self.pending().map(|p|serde_json::json!({"appearance":p.appearance,"x":p.x,"y":p.y,"edge":p.edge.raw().id,"station":p.station})),
            "poses":self.poses,"held":self.poses.iter().filter(|p|p.held).count(),"logical_cpu_bytes":self.retained_bytes(),"work":self.core.last_work(),
            "walking":self.core.walking_stats(),
            "fault":self.fault().map(|e|format!("{e:?}")),"mission":self.mission_status(),"tours":self.tours_status(),
            "tours_scope":if cfg!(target_arch="wasm32"){"browser_deferred"}else if self.source_population_enabled(){"native_source_host"}else{"native_known_not_requested"},
            "missing":if native_tours{["source_base_grid","complete_fences","injury_responders"].as_slice()}else{["source_base_grid","complete_fences","tours_passengers","injury_responders","tour_guide_umbrellas"].as_slice()}})
    }
}
fn support(ground: &impl Ground, p: &Person) -> Result<Option<Support>, NetworkError> {
    source_support(ground,p,None)
}
fn source_support(ground: &impl Ground, p: &Person, coverage:Option<&sop_world::streaming::Coverage>) -> Result<Option<Support>, NetworkError> {
    if !source_support_ready(ground,[p.x,p.y],coverage) {return Ok(None);}
    track_floor(ground, p, coverage.is_some())
}
fn track_floor(ground: &impl Ground, p: &Person, source: bool) -> Result<Option<Support>, NetworkError> {
    let mut support = p.support.clone();
    let raw = p.edge.raw();
    support.edge = Some(EdgeHint {
        bridge: raw.bridge,
        tunnel: raw.tunnel,
        level: raw.level,
    });
    support.track(ground, p.x, p.y);
    if support.height.is_none_or(|h| !h.is_finite()) {
        return if source {Ok(None)}else{Err(NetworkError::Invalid("native crowd support height"))};
    }
    Ok(Some(support))
}
pub(crate) fn support_bounds([x,y]:[f64;2])->[[f64;2];2] {
    [[x - 8., y - 8.], [x + 8., y + 8.]]
}
/// Share a positive owner-coverage proof between nearby walkers, only during
/// this immutable roster traversal. Do not retain pages or reuse actor heights.
/// A failed large box proves nothing about an individual footprint.
struct FloorPass<'a, G> {
    ground: &'a G,
    coverage: Option<&'a sop_world::streaming::Coverage>,
    areas: [Option<([i32; 2], bool)>; 64],
}
impl<'a, G: Ground> FloorPass<'a, G> {
    fn new(ground: &'a G, coverage: Option<&'a sop_world::streaming::Coverage>) -> Self {
        Self { ground, coverage, areas: [None; 64] }
    }
    fn area_ready(&mut self, point: [f64; 2]) -> bool {
        // These are exact binary subdivisions inside the native query range.
        // A collision replaces the old proof, never aliases its key.
        if !point.into_iter().all(|v| v.abs() <= 600_000.) {
            return false;
        }
        const WIDTH: f64 = 128.;
        let key = point.map(|v| (v / WIDTH).floor() as i32);
        let slot = (key[0] as usize & 7) + 8 * (key[1] as usize & 7);
        if let Some((old, ready)) = self.areas[slot] && old == key {
            return ready;
        }
        let lo = key.map(|v| f64::from(v) * WIDTH);
        let hi = lo.map(|v| v + WIDTH);
        let ready = self.ground.ready_region([support_bounds(lo)[0], support_bounds(hi)[1]]);
        self.areas[slot] = Some((key, ready));
        ready
    }
    fn sample(&mut self, p: &Person) -> Result<Option<Support>, NetworkError> {
        if let Some(coverage) = self.coverage && self.area_ready([p.x, p.y]) {
            if coverage.at([p.x, p.y]).is_none() {
                return Ok(None);
            }
            return track_floor(self.ground, p, true);
        }
        source_support(self.ground, p, self.coverage)
    }
}
fn source_support_ready(ground:&impl Ground,point:[f64;2],coverage:Option<&sop_world::streaming::Coverage>)->bool {
    if coverage.is_some_and(|c|c.at(point).is_none()) { return false; }
    let [x, y] = point;
    // A prepared rectangle includes the centre and all eight perimeter probes.
    // On sparse map edges only the original point rules can establish support.
    if ground.ready_region(support_bounds(point)) { return true; }
    if !ground.ready(x, y) { return false; }
    for dx in [-8., 0., 8.] {
        for dy in [-8., 0., 8.] {
            if dx == 0. && dy == 0. { continue; }
            let probe=[point[0]+dx,point[1]+dy];
            if coverage.is_some_and(|c|c.at(probe).is_none()) { continue; }
            if !ground.ready(probe[0],probe[1]) {
                return false;
            }
        }
    }
    true
}
/// main.ts passes the walking-eye decision from before movement into
/// Crowd.update. Only the flight and ground clearances use the new pose.
fn walking_player(game: &Game, eye_gait_active: bool) -> Option<PlayerFoot> {
    let w = &game.walker;
    (eye_gait_active && game.view == View::Eye && !game.driving
        && w.flight.is_none() && w.z < 0.5 && w.perch < 0.4)
        .then_some(PlayerFoot {
            x: w.x, y: w.y, vx: w.vx, vy: w.vy,
            height: game.walker_support.height.unwrap_or(0.),
        })
}

#[cfg(test)]
mod road_tests {
    use super::*;
    #[test]
    fn passenger_motion_keeps_identity_after_an_earlier_walker_retires() {
        let check_contacts = |c: &NativeCrowd| {
            // Compare the row path to the previous copied-ID pass even when
            // encounter order and presentation order no longer match.
            let ids: Vec<_> = c.contact_people().map(|(id, _, _)| id).collect();
            for (row, &id) in ids.iter().enumerate() {
                let (expected, held) = c.contact_person(id).unwrap();
                let (live, actual, current_hold) = c.contact_row(row).unwrap();
                assert_eq!((live, current_hold), (id, held));
                assert!(std::ptr::eq(expected, actual));
                assert!(c.owns_contact_slot(id.slot()));
            }
            assert!(c.contact_row(ids.len()).is_none());
            assert!(!c.owns_contact_slot(u32::MAX));
        };
        struct Floor;
        impl Ground for Floor {
            fn height(&self, _: f64, _: f64) -> f64 { 0. }
            fn solid(&self, _: f64, _: f64) -> bool { false }
        }
        let mut graph = WalkGraph::default();
        let fixture: serde_json::Value = serde_json::from_slice(
            include_bytes!("../../../tests/fixtures/crowd.json")).unwrap();
        let _batch = graph.add_batch(serde_json::from_value(
            fixture["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
        let at = graph.edges()[0].path().at(2.);
        let point = [at.x, at.y];
        let ids = CityIds::new(graph.budget(), 32).unwrap();
        let mut c = NativeCrowd::new_with_capacity(&graph, ids, 2, 8).unwrap();
        c.sync_graph(&graph, 1).unwrap();
        for _ in 0..2 {
            assert!(c.prepare_first(&graph, &Floor, point, Wardrobe::default(), &mut || 0.4).unwrap());
            c.admit(&Floor, &mut |_| true).unwrap().unwrap();
        }
        let token = c.reserve_mission(&graph, 0).unwrap();
        let id = c.spawn_mission(&token, &graph, &Floor, point, Wardrobe::default(),
            &mut || 0.7, &mut |_| true, 100_000).unwrap().unwrap();
        let other = c.poses()[1];
        let old = c.poses()[0].id;
        assert!(c.picture_in_order);
        check_contacts(&c);
        assert!(c.retire(old));
        check_contacts(&c);
        assert!(!c.owns_contact_slot(old.slot()));
        assert!(!c.picture_in_order);
        assert!(c.contact_person(old).is_none());
        assert_eq!(c.core.people()[0].id(), id);
        assert_eq!(c.poses()[0].id, other.id);
        c.approach_mission(&token, [140., 1.]).unwrap();
        assert_eq!(c.poses()[1].id, id);
        assert_eq!(c.poses()[1].state, crowd::State::Flee);
        assert_eq!(c.poses()[0].state, other.state);
        c.depart_mission(&token, [1., -1.]).unwrap();
        assert_eq!(c.mission_person(&token).unwrap().unwrap().time, 2.5);
        c.refresh(&Floor).unwrap();
        assert!(c.picture_in_order);
        assert_eq!(c.poses()[0].id, id);
        c.retire_mission(&token).unwrap();
        assert_eq!(c.poses().len(), 1);
        assert_eq!(c.poses()[0].id, other.id);
        assert!(c.prepare_first(&graph, &Floor, point, Wardrobe::default(), &mut || 0.4).unwrap());
        let replacement = c.admit(&Floor, &mut |_| true).unwrap().unwrap();
        assert!(c.contact_person(old).is_none());
        assert!(c.contact_person(id).is_none());
        assert!(!c.contact_person(replacement).unwrap().1);
        check_contacts(&c);
        assert_eq!(c.poses()[c.pose_row(replacement)].id, replacement);
    }
    #[test]
    fn hidden_eye_passengers_do_not_claim_shoulder_room() {
        let mut game = Game::default();
        game.view = View::Eye;
        game.driving = false;
        game.walker_support.height = Some(12.);
        game.walker.vx = 2.;
        game.walker.vy = -1.;
        assert!(walking_player(&game, false).is_none());
        let foot = walking_player(&game, true).unwrap();
        assert_eq!([foot.vx, foot.vy, foot.height], [2., -1., 12.]);
        for (z, perch, present) in [(0.499, 0.399, true), (0.5, 0., false), (0., 0.4, false)] {
            game.walker.z = z;
            game.walker.perch = perch;
            assert_eq!(walking_player(&game, true).is_some(), present);
        }
        game.walker.perch = 0.;
        game.driving = true;
        assert!(walking_player(&game, true).is_none());
        game.driving = false;
        for view in [View::Overhead, View::Third] {
            game.view = view;
            assert!(walking_player(&game, true).is_none());
        }
    }

    #[test]
    fn complete_owner_region_avoids_nine_point_checks_and_unknown_falls_back() {
        struct Probe(bool, std::cell::Cell<u32>);
        impl Ground for Probe {
            fn height(&self, _: f64, _: f64) -> f64 { unreachable!() }
            fn solid(&self, _: f64, _: f64) -> bool { unreachable!() }
            fn ready_region(&self, bounds: [[f64; 2]; 2]) -> bool {
                assert_eq!(bounds, [[-7., -6.], [9., 10.]]);
                self.0
            }
            fn ready(&self, x: f64, y: f64) -> bool {
                self.1.set(self.1.get() + 1);
                [x,y] != [9.,10.]
            }
        }
        for complete in [true, false] {
            let probe = Probe(complete, Default::default());
            assert_eq!(source_support_ready(&probe, [1.,2.], None), complete);
            assert_eq!(probe.1.get(), if complete {0} else {9});
        }
    }
    #[test]
    fn actual_ujezd_source_perimeter_skips_holes_but_never_missing_indexed_floor() {
        use sop_world::{MapIndex,streaming::{Coverage,TileId}};
        let data=std::env::var_os("SOP_TEST_UJEZD_DATA").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
        let map=MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap();let coverage=Coverage::new(&map);
        struct Availability<'a>{coverage:&'a Coverage,missing:Option<TileId>}
        impl Ground for Availability<'_>{
            fn height(&self,_:f64,_:f64)->f64{panic!("readiness does not certify or sample a floor")}
            fn solid(&self,_:f64,_:f64)->bool{panic!("readiness does not certify a clear cell")}
            fn ready(&self,x:f64,y:f64)->bool{self.coverage.at([x,y]).is_some_and(|id|Some(id)!=self.missing)}
        }
        let ready=Availability{coverage:&coverage,missing:None};
        let edge=[-606.,-430.];assert_eq!(coverage.at(edge),Some(TileId(0,0)));
        assert!(source_support_ready(&ready,edge,Some(&coverage)));
        assert!(!source_support_ready(&ready,edge,None),"non-Source behavior stays strict");
        assert!(!source_support_ready(&ready,[-610.,-430.],Some(&coverage)),"absent centre has no support");
        let missing=Availability{coverage:&coverage,missing:Some(TileId(1,0))};
        assert!(!source_support_ready(&missing,[-362.,-430.],Some(&coverage)),"indexed missing perimeter must hold");
        let missing=Availability{coverage:&coverage,missing:Some(TileId(0,0))};
        assert!(!source_support_ready(&missing,edge,Some(&coverage)),"indexed missing centre must hold");
    }
    #[test]
    #[cfg(feature="rapier-physics")]
    fn crowd_parked_velocity_follows_promotion_then_frozen_retirement() {
        use crate::native_traffic::parked_queries::Builder;
        use sop_world::{MapIndex, streaming::{Budget, Cache}};
        use std::{collections::HashMap, sync::Arc};
        let graph = sop_core::network::DriveGraph::default();
        let ids = CityIds::new_with_parked_pool(graph.budget(), 1024, 1, 1).unwrap();
        let pool = ids.parked_pool().unwrap();
        let lease = pool.allocate().unwrap();
        let id = lease.id();
        let map = Arc::new(MapIndex::decode(br#"{"format":2,"area":"contacts","built":"primitive","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
        let cache = Cache::<()>::new(Budget { tiles: 1, jobs: 1, cpu_bytes: 4 * 1024 * 1024, gpu_bytes: 1 }).unwrap();
        let mut car = Car::new(0., 0., 0.);
        car.vx = 0.1;
        car.vy = -0.2;
        let count = Builder::circle_count(&car).unwrap();
        let mut support = Support::default();
        support.height = Some(8.);
        let mut builder = Builder::reserve(&cache, 1, count).unwrap();
        builder.push_stopped_at(0, id, &car, &support).unwrap();
        let bank = builder.finish(&map, 1, &pool).unwrap();
        let mut traffic = NativeTraffic::new(&graph, ids, Default::default()).unwrap();
        traffic.install_parked_sources(&cache, &map, 1, std::iter::once(bank.clone())).unwrap();
        let live = HashMap::from([(id, Velocity { vx: 4., vy: 2. })]);
        let sample = |traffic: &NativeTraffic, promoted: bool| {
            let env = NativeEnvironment { ground: &Field(Some(false)), traffic: Some(traffic),
                velocities: promoted.then_some(&live), foreground: None };
            let mut rows = Vec::new();
            env.obstacles(0., 0., 5., &mut |o| rows.push((o.height, [o.vx, o.vy]))).unwrap();
            rows
        };
        let scalar = traffic.parked_velocity(id).unwrap().unwrap();
        assert_eq!(sample(&traffic, false), vec![(Some(8.), scalar); count]);
        bank.invalidate(id).unwrap();
        assert_eq!(sample(&traffic, true), vec![(Some(8.), [4., 2.]); count]);
        traffic.install_parked_sources(&cache, &map, 1, std::iter::once(bank)).unwrap();
        assert!(sample(&traffic, true).is_empty());
    }
    #[test]
    #[cfg(feature="rapier-physics")]
    fn loose_pieces_enter_both_hashes_without_becoming_cars(){
        use sop_core::{traffic::{Obstacle,ObstacleKind},network::DriveGraph,city_identity::CityIds};
        let graph=DriveGraph::default();
        let budget=graph.budget();
        let ids=CityIds::new(budget,4).unwrap();
        let mut traffic=NativeTraffic::new(&graph,ids,crate::native_traffic::Limits{agents:4,..Default::default()}).unwrap();
        let piece=|id,vx|Obstacle{x:1.,y:1.,z:Some(10.),r:0.57,vx,vy:-0.1,kind:ObstacleKind::Piece,car_key:None,piece_key:Some(id)};
        let before=budget.usage().bytes;
        traffic.set_pieces([Ok(piece(22,4.)),Ok(piece(11,0.))].into_iter(),2,budget).unwrap();
        assert_eq!(budget.usage().bytes-before,2*std::mem::size_of::<Obstacle>());
        traffic.test_person_snapshot(&[]);
        // Staging the next inputs must not mutate the frozen traffic frame.
        traffic.set_pieces(std::iter::empty(),2,budget).unwrap();
        let mut keys=Vec::new();
        traffic.frozen_obstacles([1.,1.],4.,&mut |o|{keys.push(o.piece_key.unwrap());Ok(())}).unwrap();
        assert_eq!(keys,[11,22]);
        traffic.frozen_cars_near([1.,1.],4.,&mut |_|panic!("piece became car")).unwrap();
        traffic.frozen_body_circles([1.,1.],4.,&mut |_,_|panic!("piece became physical car contact")).unwrap();
        let env=NativeEnvironment{ground:&Field(Some(false)),traffic:Some(&traffic),velocities:None,foreground:None};
        let mut seen=Vec::new();
        env.obstacles(1.,1.,4.,&mut |o|{
            assert_eq!(o.kind,crowd::ObstructionKind::Piece);
            seen.push((o.height,o.radius,o.vx,o.vy));
        }).unwrap();
        assert_eq!(seen,[(Some(10.),0.57,0.,-0.1),(Some(10.),0.57,4.,-0.1)]);
        traffic.test_person_snapshot(&[]);
        traffic.frozen_obstacles([1.,1.],4.,&mut |_|panic!("stale piece")).unwrap();
        assert!(traffic.set_pieces([Ok(piece(8,0.)),Ok(piece(8,1.))].into_iter(),2,budget).is_err());
        assert!(traffic.set_pieces([Ok(piece(9,f64::NAN))].into_iter(),2,budget).is_err());
    }
    struct Field(Option<bool>);
    impl Ground for Field {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn road_at(&self, _: f64, _: f64) -> Option<bool> {
            self.0
        }
    }
    #[test]
    fn crowd_reads_the_shared_optional_field_without_inventing_pavement() {
        for value in [None, Some(false), Some(true)] {
            let ground = Field(value);
            let env = NativeEnvironment {
                ground: &ground,
                traffic: None,
                velocities: None,
                foreground: None,
            };
            assert_eq!(env.road(1., 2.).unwrap(), value);
            assert!(env.road(f64::NAN, 0.).is_err());
        }
    }
}

#[path="native_crowd/bus_driver.rs"]
mod bus_driver;
#[path="native_crowd/tram.rs"]
mod tram;
#[allow(unused_imports,reason="Lightweight path-imported Crowd carriers do not install the Main bus owner")]
pub(crate) use bus_driver::{Driver,DriverExit,DriverPlacement};

#[derive(Default)]
pub(crate) struct StreetCycles {
    pub initial_done: bool,
    pub initial: Option<StreetPass>,
}
pub(crate) struct StreetPass {
    pub at: [f64;2],
    pub count: usize,
    pub attempts: usize,
    pub pending: Option<sop_core::traffic::street_cycles::Choice>,
}
#[cfg(test)]
#[test]
fn metro_stairs_are_walled_but_open_in_front() {
    let s = Stairs { at: [10., 20.], down: [0.6, 0.8], half: 2.7, long: 5.6, slope: 0.55, thick: 0.42, lip: 0.35, rails: [f64::NAN; 6] };
    let at = |out: f64, across: f64| [10. - out * 0.6 + across * 0.8, 20. - out * 0.8 - across * 0.6];
    let solid = |out, across| { let [x, y] = at(out, across); s.solid(x, y) };
    for across in [-2., 0., 2.] { for out in [2., 0.5, 0., -2., -5.] { assert!(!solid(out, across), "{out} {across}"); } }
    for across in [-2.9, 2.9] { for out in [0.3, -2., -5.7] { assert!(solid(out, across), "{out} {across}"); } }
    for across in [-2.5, 0., 2.5] { assert!(solid(-5.8, across)); }
    for (out, across) in [(-2., 3.5), (-2., -3.5), (-6.5, 0.)] { assert!(!solid(out, across)); }
    assert!(s.posts().all(|[x, y]| s.solid(x, y)));
    let rail = Stairs { rails: [0.5, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN], ..s };
    let [x, y] = at(-1., 0.5);
    assert!(rail.solid(x, y) && !s.solid(x, y));
}
