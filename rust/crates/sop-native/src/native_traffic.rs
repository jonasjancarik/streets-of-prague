//! Runnable native ordinary traffic, using the shared source controller/identity.
//! Main owns graph receipts, ready body assets, camera visibility and update order.
//! NativeKnownActors omits signal rendering, city parked cars, full crowd population, trams, responders and
//! furniture explicitly; it is not a receipt for the full source world population.
//! Supply the host-wide 1024-slot CityIds clone; this owner never creates an
//! allocator. A pending body/world candidate blocks its batch without rerolling.
//! The refill timer waits for that batch. Windows city maintenance continues independently.
//! A resumed batch queries newly supplied ordered receipts for later candidates;
//! this native readiness interruption does not claim global source RNG parity.
//! Fatal errors can follow partial core movement and latch: stop the host's
//! traffic path, report the error, and retire/recreate deliberately; never retry.
#[path="native_traffic_stops.rs"]
mod stops;
/// Published only after the actual source splice, physical retirement and
/// removal from the frozen query. No ownership or pose is retained.
#[derive(Clone,Copy,serde::Serialize)]
pub(crate) struct OriginalRemoval {
    pub epoch:u32,
    pub life:u64,
    pub scene_step:Option<u64>,
    pub cause:&'static str,
    pub distance:f64,
    pub standing_seconds:f64,
    pub offscreen:bool,
    pub speed:f64,
    pub driving_original:bool,
    pub player:[f64;2],
    pub original:[f64;2],
}
use serde::Serialize;
use sop_core::{
    city_identity::{CityActorId, CityIds},
    crowd::Wardrobe,
    driving::{
        Car, VehicleKind, body_contact,
        cycle::{Ride, RiderLook},
    },
    interaction::distance,
    network::{DriveEdge, DriveGraph, NetworkError},
    play::{Game, Ground},
    presentation::{self, Transform},
    traffic::{
        self, AdmissionGate, CarKey, CarMode, CityVehicle, ControllerInputs, ControllerLimits,
        Emergency, ExternalCar, Obstacle, ObstacleBuffer, ObstacleKind, SignalProvider, SpawnCandidate,
        SpawnKind, SpawnOutcome, SpawnSampler, Traffic, TrafficEvent, TrafficLimits, VehicleNeed,
        rail_crossing::{entry, left_turn},
    },
    two_wheel::Kind as CycleKind,
    vehicle::FourWheelClass,
};
use std::{cell::RefCell, sync::Arc};
#[path = "native_traffic_rail_queue.rs"]
mod rail_queue;
#[path = "native_traffic_population.rs"]
mod population;
#[path="native_traffic_bus.rs"]
mod bus;
#[path = "native_traffic_refuse.rs"]
mod refuse;
#[path="native_traffic_police_birth.rs"]
pub(crate) mod police_birth;
#[allow(unused_imports, reason = "Main owns Refuse; isolated legacy traffic carriers import only their existing consumers")]
pub(crate) use refuse::{Construction as RefuseConstruction, Staged as RefuseStaged};
#[path = "native_traffic_arrival.rs"]
mod arrival;
#[path = "native_signals.rs"]
pub mod signals;
#[allow(
    unused_imports,
    reason = "Additive city phase types also serve path-imported legacy carriers"
)]
pub use population::{CityLife, DeferredStep, Population};
#[allow(unused_imports)]
pub(crate) use population::{BusRefill,BusRefillFn};

const LIFE_RADIUS: f64 = 330.;
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Profile {
    NativeKnownActors,
}
/// Borrowed synchronous Source-object retirement before the same City slot refills.
/// The receiver either retains this one real lease or drops it at that phase.
pub type SourceRetirement<'a> = std::cell::RefCell<dyn FnMut(CityVehicle,bool)->Result<(),NetworkError>+'a>;

#[derive(Clone, Copy, PartialEq)]
pub struct Density {
    pub graphics: f64,
    pub country: f64,
    pub quiet: bool,
}
/// A missing query is never represented by a known-empty street list. Query is
/// invoked only when a scheduled batch actually constructs a new SpawnSampler,
/// including after a pending candidate admits and has further attempts left.
/// The provider validates all ordered receipts and bounds its own allocation
/// before returning. Candidate duplicates and receipt order must be preserved.
pub enum Candidates<'a> {
    Ready(&'a [Arc<DriveEdge>]),
    /// Ordered streets and the original pavement query centre, before resume.
    #[allow(dead_code, reason="Native streamed startup supplies the pre-resume centre")]
    Constructor(&'a [Arc<DriveEdge>], [f64; 2]),
    Query(&'a mut dyn FnMut() -> Result<Vec<Arc<DriveEdge>>, NetworkError>),
    /// The life demand query is distinct from the ordered spawn sampler.
    #[cfg(not(target_arch="wasm32"))]
    City(&'a mut dyn FnMut() -> Result<Vec<Arc<DriveEdge>>, NetworkError>,
         &'a mut dyn FnMut() -> Result<Option<f64>, NetworkError>, Option<[f64; 2]>),
}
impl Candidates<'_> {
    fn load(&mut self, cap: usize) -> Result<Vec<Arc<DriveEdge>>, NetworkError> {
        let values = match self {
            Self::Ready(values) | Self::Constructor(values, _) => {
                if values.len() > cap {
                    return Err(NetworkError::Limit("native traffic candidate references"));
                }
                values.to_vec()
            }
            Self::Query(query) => query()?,
            #[cfg(not(target_arch="wasm32"))]
            Self::City(query, _, _) => query()?,
        };
        if values.len() > cap || values.capacity() > cap {
            return Err(NetworkError::Limit("native traffic candidate references"));
        }
        Ok(values)
    }
}
pub struct Frame<'a> {
    pub game: &'a Game,
    pub dt: f64,
    pub clock: f64,
    pub density: Density,
    /// Source tile flattening order and duplicates; never graph.edges() order.
    pub edges: Candidates<'a>,
    pub offscreen: &'a mut dyn FnMut(f64, f64) -> bool,
    pub profile: Profile,
}
impl Frame<'_> {
    /// Source px/py follows the aircraft while piloting. Never move the
    /// inactive walker to satisfy a ground check or a population query.
    fn actor(&self) -> [f64; 2] {
        let air = match &self.edges {
            #[cfg(not(target_arch="wasm32"))]
            Candidates::City(_, _, point) => *point,
            _ => None,
        };
        population_point(self.game, air)
    }
}
#[derive(Clone, Copy)]
pub struct Limits {
    pub agents: usize,
    pub circles: usize,
    pub query_cells: usize,
    pub events: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            agents: 1024,
            circles: 8192,
            query_cells: 4096,
            events: 2048,
        }
    }
}
/// Shared wardrobe and contact-credit snapshot. Logical car admission uses only
/// its primary City pool and real body/Look readiness; future ejections reserve
/// from the actual contact request set independently.
#[derive(Clone, Copy)]
pub struct VehicleAdmission {
    pub wardrobe: Wardrobe,
    pub spare_ejections: usize,
}
/// A chosen initial body keeps its real support before constructor/admission
/// draws or a new lease. The callback borrows the same bootstrap pin owner.
pub(crate) struct InitialReadiness<'a>{
    pub admission:VehicleAdmission,
    pub ready:&'a mut dyn FnMut(VehicleNeed)->bool,
    pub support:&'a mut dyn FnMut([[f64;2];2])->bool,
}
enum Readiness<'a> {
    Legacy(&'a mut dyn FnMut(FourWheelClass) -> bool),
    #[allow(
        dead_code,
        reason = "Additive path stays gated until real cycle consumers are installed"
    )]
    Vehicles {
        admission: VehicleAdmission,
        ready: &'a mut dyn FnMut(VehicleNeed) -> bool,
        support:Option<&'a mut dyn FnMut([[f64;2];2])->bool>,
    },
}
impl Readiness<'_> {
    fn validate(&self) -> Result<(), NetworkError> {
        if let Self::Vehicles { admission, .. } = self
            && (admission.spare_ejections > 1024
                || ![admission.wardrobe.cold, admission.wardrobe.warm]
                    .into_iter()
                    .all(|v| v.is_finite() && (0. ..=1.).contains(&v)))
        {
            return Err(NetworkError::Invalid("native vehicle admission metadata"));
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Held {
    Paused,
    Ground,
    Uninitialized,
    Signals,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Receipt {
    pub updated: bool,
    pub held: Option<Held>,
    pub spawned: usize,
    pub recycled: usize,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Recycle {
    JamOrDistance,
    Surplus,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Event {
    ArrivalReleased { actor:CityActorId },
    Controller(TrafficEvent),
    Spawned(CityActorId),
    Recycled { actor: CityActorId, reason: Recycle },
}
/// Source Honk is emitted before that agent's route moves. Audio must not use
/// a later render pose or lose the actual origin when an actor retires.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct HonkOrigin {
    pub id: CityActorId,
    pub x: f64,
    pub y: f64,
    pub class: FourWheelClass,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct CycleHonkOrigin {
    pub id: CityActorId,
    pub x: f64,
    pub y: f64,
    pub kind: CycleKind,
}
/// Genuine cycle data; never a FourWheel class/body proxy.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct CyclePose {
    pub stand:Option<f32>,
    pub share_system:Option<usize>,
    pub wheels:Option<sop_core::driving::CycleWheels>,
    pub id: CityActorId,
    pub kind: CycleKind,
    pub courier: Option<sop_core::driving::cycle::bags::BagColour>,
    pub paint: [f32; 4],
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub height: f64,
    pub level: Option<i32>,
    pub vx: f64,
    pub vy: f64,
    pub angular_velocity: f64,
    pub loose: bool,
    pub braking: bool,
    pub transform: Transform,
    pub ride: Option<Ride>,
    pub rider: Option<RiderLook>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKey {
    Foreground,
    City(CityActorId),
}
/// Actual pre-Crowd person; no car-key alias or proxy city vehicle.
#[derive(Clone, Copy, Debug)]
pub struct PersonObstacle {
    pub id: CityActorId,
    pub x: f64,
    pub y: f64,
    pub height: Option<f64>,
    pub vx: f64,
    pub vy: f64,
}
// Fast negative membership for this tick only. The first 4096 slots
// cover the normal service and crowd pools. Larger namespaces alias here,
// so positives always require a full slot and generation comparison.
struct PersonSlots([u64; 64]);

impl PersonSlots {
    fn contains(&self, people: &[PersonObstacle], id: CityActorId) -> bool {
        let slot = id.slot() as usize;
        self.0[(slot / 64) % 64] & (1u64 << (slot % 64)) != 0
            && people.iter().any(|p| p.id == id)
    }

    fn validate(ids: &CityIds, people: &[PersonObstacle]) -> Result<Self, NetworkError> {
        let mut seen = Self([0; 64]);
        for (i, p) in people.iter().enumerate() {
            // is_live checks slot range and generation under the same lock.
            if !ids.is_live(p.id) {
                return Err(NetworkError::Limit("native crowd shared identity slots"));
            }
            if ![p.x, p.y, p.vx, p.vy].into_iter().all(f64::is_finite)
                || p.height.is_some_and(|v| !v.is_finite())
                || seen.contains(&people[..i], p.id)
            {
                return Err(NetworkError::Invalid("native crowd snapshot"));
            }
            let slot = p.id.slot() as usize;
            seen.0[(slot / 64) % 64] |= 1u64 << (slot % 64);
        }
        Ok(seen)
    }
}
/// A bounded Copy snapshot derived from one genuinely owned city vehicle.
/// Source motion holds/ownership remain with NativeMotion, never with this copy.
#[derive(Clone, Copy)]
pub struct ExternalBody {
    key: BodyKey,
    player: bool,
    x: f64,
    y: f64,
    h: f64,
    vx: f64,
    vy: f64,
    height: Option<f64>,
    length: f64,
    width: f64,
    moving: bool,
    standing: bool,
    mounted_rider: bool,
    emergency: bool,
    working: bool,
    bin_round: bool,
}
impl ExternalBody {
    pub(crate) fn with_emergency(mut self,on:bool)->Self{self.emergency=on;self}
    // The local coast integrator is deliberately inactive for a Rapier car.
    // Its solved motion must still participate in the Source near-car query.
    // This flag only publishes circles. It never schedules a second mover.
    fn query_membership(active: bool, standing: bool, rigid: bool) -> (bool, bool) {
        (active || (rigid && !standing), standing)
    }
    pub fn from_vehicle(v: &CityVehicle, moving: bool, held: bool) -> Result<Self, NetworkError> {
        body_contact::validate(&v.car).map_err(|_| NetworkError::Invalid("external loose body"))?;
        if v.support.height.is_some_and(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("external loose support"));
        }
        let c = &v.car;
        let d = c.dimensions();
        let (moving,standing)=Self::query_membership(moving,
            held || !sop_core::driving::native_coast::moving(c), c.external_motion.is_some());
        Ok(Self {
            key: BodyKey::City(v.id()),
            player: false,
            emergency: false,
            working: c.working,
            bin_round: c.bin_round,
            x: c.x,
            y: c.y,
            h: c.h,
            vx: c.vx,
            vy: c.vy,
            height: v.support.height,
            length: d.length,
            width: d.width,
            moving,
            mounted_rider: c.two_wheel().is_some() && c.rider.is_some(),
            standing,
        })
    }
}
/// Built only from genuine borrowed body ownership, not caller role flags.
#[derive(Clone, Copy, Default)]
pub struct HostSnapshot {
    values: [Option<ExternalBody>; 2],
}
impl HostSnapshot {
    pub(crate) fn from_values(values: [Option<ExternalBody>; 2]) -> Result<Self, NetworkError> {
        if values
            .iter()
            .flatten()
            .filter(|b| b.key == BodyKey::Foreground)
            .count()
            > 1
            || values.iter().flatten().filter(|b| b.player).count() > 1
        {
            return Err(NetworkError::Invalid("owned host snapshot"));
        }
        Ok(Self { values })
    }
}
impl ExternalBody {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_car(
        key: BodyKey,
        car: &Car,
        support: &sop_core::support::Support,
        moving: bool,
        held: bool,
        player: bool,
    ) -> Result<Self, NetworkError> {
        body_contact::validate(car).map_err(|_| NetworkError::Invalid("owned host body"))?;
        let (moving,standing)=Self::query_membership(moving,
            !player && (held || !sop_core::driving::native_coast::moving(car)), car.external_motion.is_some());
        if support.height.is_none_or(|z| !z.is_finite()) {
            return Err(NetworkError::Invalid("owned host support"));
        }
        let d = car.dimensions();
        Ok(Self {
            key,
            player,
            emergency: false,
            working: car.working,
            bin_round: car.bin_round,
            x: car.x,
            y: car.y,
            h: car.h,
            vx: car.vx,
            vy: car.vy,
            height: support.height,
            length: d.length,
            width: d.width,
            moving,
            standing,
            mounted_rider: !player && car.two_wheel().is_some() && car.rider.is_some(),
        })
    }
}
/// Retained source wheel/door picture copied from the actual same body. No
/// animation clock or synthetic steering is run while building a snapshot.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct WheelPicture {
    pub dents:sop_render::near_city_cars::dents::Dents,
    pub external:Option<sop_core::driving::ExternalMotion>,
    pub steering: f64,
    pub travel: [f64; 4],
    pub doors: [f32; 4],
    pub physical: bool,
}
impl From<WheelPicture> for sop_render::near_city_cars::WheelPicture {
    fn from(p: WheelPicture) -> Self {
        Self {
            dents: p.dents,
            external: p.external,
            steering: p.steering,
            travel: p.travel,
            doors: p.doors,
            physical: p.physical,
        }
    }
}
impl WheelPicture {
    pub(crate) fn door_angles(car: &Car) -> [f32; 4] {
        car.door.map_or([0.; 4], |d| [d[0], d[1], d[2], d[3]])
    }
    pub fn from_car(car: &Car) -> Option<Self> {
        car.four_wheel()?;
        Some(Self {
            dents:sop_render::near_city_cars::dents::Dents::from_car(car),
            external:car.external_motion,
            steering: car.steer,
            travel: car.travel,
            doors: Self::door_angles(car),
            physical: car.physical.is_some(),
        })
    }
}

/// Owned compact render input. Traffic Car's Physical origin is not updated by
/// route motion: current x/y/h plus tracked support are authoritative here.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Pose {
    pub id: CityActorId,
    pub class: FourWheelClass,
    /// Linear RGB, source #RRGGBB decoded once per city-ID generation; alpha1.
    pub paint: [f32; 4],
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub height: f64,
    pub level: Option<i32>,
    pub vx: f64,
    pub vy: f64,
    pub braking: bool,
    pub angular_velocity: f64,
    pub loose: bool,
    pub seated_after_crash:bool,
    pub broken: u8,
    pub wheel_picture: Option<WheelPicture>,
    pub transform: Transform,
}

/// Project the same ordered road bodies for a short driving reply.
/// Colour and wheel artwork are only needed by the full picture. In
/// particular keep the solved transform, even for an overturned car.
pub(crate) struct CommandPoses<'a>(pub &'a [Pose], pub bool);

impl Serialize for CommandPoses<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if !self.1 {
            return self.0.serialize(serializer);
        }
        #[derive(Serialize)]
        struct Movement<'a> {
            id: CityActorId,
            class: FourWheelClass,
            x: f64,
            y: f64,
            h: f64,
            height: f64,
            level: Option<i32>,
            vx: f64,
            vy: f64,
            braking: bool,
            angular_velocity: f64,
            loose: bool,
            seated_after_crash: bool,
            broken: u8,
            transform: &'a Transform,
        }
        serializer.collect_seq(self.0.iter().map(|p| Movement {
            id: p.id, class: p.class, x: p.x, y: p.y, h: p.h, height: p.height, level: p.level,
            vx: p.vx, vy: p.vy, braking: p.braking, angular_velocity: p.angular_velocity,
            loose: p.loose, seated_after_crash: p.seated_after_crash, broken: p.broken,
            transform: &p.transform,
        }))
    }
}

struct Pending {
    candidate: SpawnCandidate,
    gate: Option<AdmissionGate>,
}
#[derive(Clone, Copy)]
enum BatchKind {
    Initial,
    Refill,
}
struct Batch {
    kind: BatchKind,
    remaining: usize,
    selection: Option<Box<Selection>>,
}
/// Same Source sampler/cursor while its actual avoid query waits for Ground.
/// SpawnSampler's existing paid512-byte record allowance covers this wrapper.
struct Selection { sampler: SpawnSampler, cursor: traffic::SpawnCursor, point: Option<[f64;2]> }
const _:()=assert!(std::mem::size_of::<Selection>()+2*std::mem::size_of::<usize>()+64<=512);
// cell() admits ±60,000. Bias each coordinate into 17 bits so a single
// integer comparison preserves (resting, x, y) order, including negatives.
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
struct CellKey(u64);

impl CellKey {
    const BIAS: i32 = 1 << 16;
    const MASK: u64 = (1 << 17) - 1;

    fn new(resting: bool, [x, y]: [i32; 2]) -> Self {
        Self((u64::from(resting) << 34)
            | (((x + Self::BIAS) as u64) << 17)
            | (y + Self::BIAS) as u64)
    }

    fn coords(self) -> [i32; 2] {
        [self.0 >> 17, self.0].map(|v| (v & Self::MASK) as i32 - Self::BIAS)
    }

    fn resting(self) -> bool {
        self.0 >> 34 != 0
    }
}

#[derive(Clone, Copy)]
struct Circle {
    cell: CellKey,
    order: u32,
    // Immutable parked snapshots stamp this before sorting. Live circles
    // have no row and are visited through their ordinary body handle.
    parked_row: u32,
    // Preserve heading with the frozen pose. The live owner can already
    // have turned, changed controller or left this parking bank.
    car_axis: [f32; 2],
    value: Obstacle,
    body: Option<BodyKey>,
}
struct Snapshot {
    circles: Vec<Circle>,
    // Immutable parking banks are sized from an exact census. Only live
    // snapshots can grow, within the original prepaid wrapper capacity.
    live_budget: Option<sop_core::network::GraphBudget>,
    cap: usize,
    query_cap: usize,
}
impl Snapshot {
    fn car_circle_count(length:f64,width:f64)->Result<usize,NetworkError>{let radius=width/2.+0.02;if !length.is_finite()||length<=0.||!radius.is_finite()||radius<=0.{return Err(NetworkError::Invalid("native car query dimensions"));}let pieces=((length-2.*radius)/(2.*radius)).ceil();if !pieces.is_finite()||pieces>31.{return Err(NetworkError::Invalid("native car query dimensions"));}Ok(3_usize.max(pieces.max(0.) as usize+1))}
    fn new(limits: Limits, graph: &DriveGraph) -> Self {
        Self {
            circles: Vec::with_capacity(limits.circles.min(512)),
            live_budget: Some(graph.budget().clone()),
            cap: limits.circles,
            query_cap: limits.query_cells,
        }
    }
    fn push(&mut self, value: Obstacle) -> Result<(), NetworkError> {
        self.push_body(value, None, false, [0.; 2])
    }
    fn push_body(
        &mut self,
        value: Obstacle,
        body: Option<BodyKey>,
        resting: bool,
        car_axis: [f32; 2],
    ) -> Result<(), NetworkError> {
        if self.circles.len() >= self.cap {
            return Err(NetworkError::Limit("native traffic circles"));
        }
        let cell = cell(value.x, value.y)?;
        if self.circles.len() == self.circles.capacity() {
            let old = self.circles.len();
            let next = self.cap.min(old * 2);
            // During a moving reallocation the two banks can coexist.
            // Most growth fits entirely inside the original wrapper quote.
            let extra = (old + next).saturating_sub(self.cap);
            let budget = self.live_budget.as_ref().ok_or(NetworkError::Limit("parked circle census"))?;
            let _overlap = if extra == 0 { None } else {
                Some(budget.reserve_memory(extra * std::mem::size_of::<Circle>())?)
            };
            self.circles.try_reserve_exact(next - old)
                .map_err(|_| NetworkError::Limit("live circle allocation"))?;
            if self.circles.capacity() > self.cap {
                return Err(NetworkError::Limit("live circle capacity"));
            }
        }
        self.circles.push(Circle {
            cell: CellKey::new(resting, cell),
            order: u32::try_from(self.circles.len()).map_err(|_| NetworkError::Limit("native traffic circle order"))?,
            parked_row: u32::MAX,
            car_axis,
            value,
            body,
        });
        Ok(())
    }
    fn car(
        &mut self,
        car: &Car,
        key: BodyKey,
        z: Option<f64>,
        player: bool,
        resting: bool,
    ) -> Result<(), NetworkError> {
        self.car_values(
            car.x,
            car.y,
            car.h,
            car.vx,
            car.vy,
            car.dimensions().length,
            car.dimensions().width,
            key,
            z,
            player,
            resting,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn car_values(
        &mut self,
        x: f64,
        y: f64,
        h: f64,
        vx: f64,
        vy: f64,
        length: f64,
        width: f64,
        key: BodyKey,
        z: Option<f64>,
        player: bool,
        resting: bool,
    ) -> Result<(), NetworkError> {
        let radius = width / 2. + 0.02;
        let n = Self::car_circle_count(length,width)?;
        if ![x, y, h, vx, vy, radius].into_iter().all(f64::is_finite)
            || radius <= 0.
            || n > 32
            || z.is_some_and(|v| !v.is_finite())
        {
            return Err(NetworkError::Invalid("native foreground car"));
        }
        let end = length / 2. - radius;
        let (cs, sn) = (h.cos(), h.sin());
        for i in 0..n {
            let offset = -end + 2. * end * i as f64 / (n - 1) as f64;
            self.push_body(
                Obstacle {
                    x: x + cs * offset,
                    y: y + sn * offset,
                    z,
                    r: radius,
                    vx,
                    vy,
                    kind: if player {
                        ObstacleKind::Player
                    } else {
                        ObstacleKind::Car
                    },
                    car_key: Some(CarKey(match key {
                        BodyKey::Foreground => 2,
                        BodyKey::City(id) => id.encoded(),
                    })),
                    piece_key: None,
                },
                Some(key),
                resting,
                [cs as f32, sn as f32],
            )?;
        }
        Ok(())
    }
    fn finish(&mut self) {
        self.circles
            .sort_unstable_by_key(|c| (c.cell, c.order));
    }
    fn visit_combined(&self,parked:&parked_queries::Frozen,p:[f64;2],radius:f64,visit:&mut impl FnMut(&Circle)->Result<(),NetworkError>)->Result<(),NetworkError>{
        self.visit_indexed(parked,p,radius,&mut |circle,_|visit(circle))
    }
    fn query_cells(&self,p:[f64;2],radius:f64)->Result<[[i32;2];2],NetworkError>{
        if !radius.is_finite() || radius < 0. {
            return Err(NetworkError::Invalid("native traffic radius"));
        }
        let lo = cell(p[0] - radius, p[1] - radius)?;
        let hi = cell(p[0] + radius, p[1] + radius)?;
        let count = (i64::from(hi[0]) - i64::from(lo[0]) + 1)
            .checked_mul(i64::from(hi[1]) - i64::from(lo[1]) + 1)
            .filter(|n| *n >= 0 && *n as u64 <= self.query_cap as u64)
            .ok_or(NetworkError::Limit("native traffic query cells"))?;
        let _ = count;
        Ok([lo,hi])
    }
    fn visit_indexed(&self,frozen:&parked_queries::Frozen,p:[f64;2],radius:f64,
        visit:&mut impl FnMut(&Circle,Option<&sop_core::person_contact::Capsule>)->Result<(),NetworkError>)->Result<(),NetworkError>{
        let [lo,hi]=self.query_cells(p,radius)?;
        let parked = frozen.frames();
        let scalar = parked.len() > u64::BITS as usize;
        let homes = if scalar { 0 } else { frozen.homes(lo, hi) };
        // Source order is (moving/resting, x, y, home, insertion). Each
        // immutable home now seeks once per x, then advances through the
        // requested y range. Nothing is retained across queries or leases.
        let mut cursors = [0usize; u64::BITS as usize];
        for resting in [false, true] {
            let has_live = if resting {
                self.circles.last().is_some_and(|c| c.cell.resting())
            } else {
                self.circles.first().is_some_and(|c| !c.cell.resting())
            };
            if !has_live && (!resting || (!scalar && homes == 0)) { continue; }
            for i in lo[0]..=hi[0] {
                let start = CellKey::new(resting, [i, lo[1]]);
                let end = CellKey::new(resting, [i, hi[1]]);
                let mut at = if has_live {
                    self.circles.partition_point(|c| c.cell < start)
                } else { self.circles.len() };
                let mut active = 0u64;
                let mut bits = if resting { homes } else { 0 };
                while bits != 0 {
                    let k = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    if let Some(first) = parked[k].start_column(start, end) {
                        cursors[k] = first;
                        active |= 1 << k;
                    }
                }
                // A moving column never includes parked rows. Once no
                // home remains, the rest of the live slice is contiguous.
                if active != 0 || (resting && scalar) {
                    for j in lo[1]..=hi[1] {
                        let target = CellKey::new(true, [i, j]);
                        if scalar {
                            for frame in parked { frame.visit_cell([i, j], visit)?; }
                        } else {
                            let mut bits = active;
                            while bits != 0 {
                                let k = bits.trailing_zeros() as usize;
                                bits &= bits - 1;
                                if !parked[k].visit_column_cell(&mut cursors[k], target, end, visit)? {
                                    active &= !(1 << k);
                                }
                            }
                            if active == 0 { break; }
                        }
                        while let Some(c) = self.circles.get(at) && c.cell == target {
                            visit(c, None)?;
                            at += 1;
                        }
                    }
                }
                for c in &self.circles[at..] {
                    if c.cell > end { break; }
                    visit(c, None)?;
                }
            }
        }
        Ok(())
    }
}
fn cell(x: f64, y: f64) -> Result<[i32; 2], NetworkError> {
    // Keep both cell coordinates within +/-60000: the source's packed
    // i*131072+j hash is collision-free throughout this admitted domain.
    if ![x, y]
        .into_iter()
        .all(|v| v.is_finite() && v.abs() <= 600_000.)
    {
        return Err(NetworkError::Invalid("native traffic point"));
    }
    Ok([(x / 10.).floor() as i32, (y / 10.).floor() as i32])
}

// Same primary City-car union, independent of the pedestrian namespace.
const R2_MOVER_CARS: usize = 1024;
struct R2Movers {
    keys: Box<[Option<CityActorId>]>,
    staging: Box<[Option<CityActorId>]>,
    frame: Option<(u64, u64)>,
    _memory: sop_core::network::GraphMemory,
}
impl R2Movers {
    const fn bytes() -> usize {
        std::mem::size_of::<Self>()
            + 2 * R2_MOVER_CARS * std::mem::size_of::<Option<CityActorId>>()
            + 4 * std::mem::size_of::<usize>()
    }
    fn new(graph: &DriveGraph) -> Result<Self, NetworkError> {
        let memory = graph.budget().reserve_memory(Self::bytes())?;
        let table = || -> Result<Box<[Option<CityActorId>]>, NetworkError> {
            let mut values = Vec::new();
            values
                .try_reserve_exact(R2_MOVER_CARS)
                .map_err(|_| NetworkError::Limit("R2 Traffic seal allocation"))?;
            if values.capacity() != R2_MOVER_CARS {
                return Err(NetworkError::Limit("R2 Traffic seal capacity"));
            }
            values.resize(R2_MOVER_CARS, None);
            Ok(values.into_boxed_slice())
        };
        Ok(Self {
            keys: table()?,
            staging: table()?,
            frame: None,
            _memory: memory,
        })
    }
    fn install(
        &mut self,
        epoch: u64,
        sequence: u64,
        ids: impl IntoIterator<Item = CityActorId>,
        mut owner: impl FnMut(CityActorId) -> Result<bool, NetworkError>,
    ) -> Result<(), NetworkError> {
        if epoch == 0 || sequence == 0 {
            return Err(NetworkError::Invalid("external Traffic frame"));
        }
        self.staging.fill(None);
        let mut len = 0;
        for id in ids {
            if !owner(id)? {
                continue;
            }
            if len == self.staging.len() {
                return Err(NetworkError::Limit("external Traffic bodies"));
            }
            if self.staging[..len].contains(&Some(id)) {
                return Err(NetworkError::Invalid("duplicate external Traffic ID"));
            }
            self.staging[len] = Some(id);
            len += 1;
        }
        std::mem::swap(&mut self.keys, &mut self.staging);
        self.frame = Some((epoch, sequence));
        Ok(())
    }
}

#[path="native_parking_queries.rs"]
pub(crate) mod parked_queries;
// A ground fit is independent of the view, lights, paint and wheel clocks.
// Never reuse physical readback, a retained held pose, or a changing roll/lift.
// Compare exact bits so even a change across a tile or deck boundary refits.
#[derive(Clone, Copy, PartialEq)]
struct GroundFitKey {
    revision: (u32, u64),
    id: CityActorId,
    geometry: [u64; 7],
    level: Option<i32>,
    grounded: bool,
}
impl GroundFitKey {
    fn new(v: &CityVehicle, revision: Option<(u32, u64)>) -> Option<Self> {
        let revision = revision?;
        let c = &v.car;
        if c.physical.is_some() || c.external_motion.is_some() || c.rollover().is_some()
            || c.two_wheel().is_some_and(|bike| bike.tipped.is_some()) {
            return None;
        }
        let shape = c.dimensions();
        Some(Self {
            revision, id: v.id(), level: v.support.level, grounded: v.support.grounded,
            geometry: [c.x, c.y, c.h, c.lean(), shape.width, shape.length, v.support.height?].map(f64::to_bits),
        })
    }
}
type GroundFit = Option<(GroundFitKey, Transform)>;

/// What the live host knows about the ground under this picture.
#[derive(Clone, Copy, Default)]
struct PictureGround {
    revision: Option<(u32, u64)>,
    /// The game is paused, so nothing will drive off a street that has left.
    paused: bool,
}

// Only the terrain survey is reusable. The actual rider, wheels, doors,
// service roles and draw eligibility are sampled at their usual clocks.
fn picture_transform(
    fit: &mut GroundFit, ground: PictureGround, hits: &mut u64,
    v: &CityVehicle, world: &impl Ground,
) -> Result<Transform, presentation::ExtractError> {
    let key = GroundFitKey::new(v, ground.revision);
    if let Some((old, transform)) = *fit && Some(old) == key {
        *hits += 1;
        return Ok(transform);
    }
    let transform = match presentation::car_transform(&v.car, &v.support, world) {
        // A graphics level change can unload the street under a distant car.
        // While paused no solve will retire the car, so waiting for its ground
        // would stop the menu too. An unmoved car keeps the pose it was drawn in.
        // Its old key stays, so it is fitted again once the street is back.
        Err(presentation::ExtractError::Unready) if ground.paused => {
            return match (*fit, key) {
                (Some((old, transform)), Some(key)) if old.revision.0 == key.revision.0
                    && old == (GroundFitKey { revision: old.revision, ..key }) => Ok(transform),
                _ => Err(presentation::ExtractError::Unready),
            };
        }
        result => result?,
    };
    *fit = key.map(|k| (k, transform));
    Ok(transform)
}

pub struct NativeTraffic {
    ground_fits: Vec<GroundFit>,
    picture: PictureGround,
    pub(crate) reused_ground_fits: u64,
    parking_sources:Vec<std::sync::Arc<parked_queries::Bank>>,
    parking_frozen: parked_queries::Frozen,
    _parking_frame_memory:sop_core::network::GraphMemory,
    refuse_birth: Option<refuse::Birth>,
    police_birth:Option<Box<police_birth::Birth>>,
    r2_movers:R2Movers,
    bus_navigation:Option<bus::Guard>,
    bus_refill_pending:bool,
    traffic: Traffic,
    signals: signals::State,
    ids: CityIds,
    limits: Limits,
    snapshot: Snapshot,
    tram_obstacles: Vec<Obstacle>,
    tram_courses: Vec<left_turn::Course>,
    pub(crate) tram_return: Option<traffic::rail_crossing::Corridor>,
    tram_memory: Option<sop_core::network::GraphMemory>,
    tram_passenger:bool,
    pieces:Vec<Obstacle>,
    #[cfg(feature="rapier-physics")]
    piece_memory:Option<sop_core::network::GraphMemory>,
    funicular_obstacles:Vec<Obstacle>,
    funicular_memory:Option<sop_core::network::GraphMemory>,
    standing_passenger:bool,
    pub(crate) taxi_passenger:bool,
    bus_passenger:Option<CityActorId>,
    events: Vec<Event>,
    honk_origins: Vec<HonkOrigin>,
    cycle_honk_origins: Vec<CycleHonkOrigin>,
    poses: Vec<Pose>,
    paint_cache: Vec<Option<(CityActorId, [f32; 4], Transform)>>,
    paint_slots:std::collections::HashMap<CityActorId,usize>,
    _paint_slot_memory:sop_core::network::GraphMemory,
    next_poses: Vec<Pose>,
    external_bodies: Vec<ExternalBody>,
    people: Vec<PersonObstacle>,
    _people_memory: sop_core::network::GraphMemory,
    external: Vec<ExternalCar>,
    emergencies: Vec<Emergency>,
    external_mask: std::collections::HashSet<CityActorId>,
    _external_memory:sop_core::network::GraphMemory,
    original_removal:Option<OriginalRemoval>,
    retired_mask: std::collections::HashSet<CityActorId>,
    retired_limit:usize,
    query: RefCell<QueryMarks>,
    retire: Vec<(CityActorId, Recycle)>,
    held_actors: Vec<CityActorId>,
    held_mask: Vec<Option<CityActorId>>,
    population_owner: Arc<()>,
    pending_population: Option<population::Meta>,
    defer_population: bool,
    population_life: bool,
    population_before_life:bool,
    country_share: f64,
    life_t: f64,
    spawn_t: f64,
    initial_requested: usize,
    initialized: bool,
    batch: Option<Batch>,
    pending: Option<Pending>,
    initial_cancelled: bool,
    arrival_population_cancelled: Option<arrival::PopulationCancellation>,
    wanted: usize,
    fault: Option<NetworkError>,
    steps: u64,
    pub(crate) trace_world_step: Option<u64>,
    life_rounds: u64,
    refill_rounds: u64,
}
struct QueryMarks {
    stamp: u64,
    foreground: u64,
    slots:std::collections::HashSet<CityActorId>,
    max:usize,
    _memory:parked_queries::QueryCredit,
}
impl NativeTraffic {
    /// Caller-owned non-Graph storage, before constructing the shared wrapper.
    /// Core Traffic/controller, full namespace people and mover seals retain
    /// their own exact GraphBudget allocations and are excluded here.
    #[allow(dead_code,reason="The browser path-shared wrapper prepays this exact typed storage before construction")]
    pub fn wrapper_preparation_bytes(limits:Limits)->Result<usize,NetworkError>{
        let terms=[std::mem::size_of::<Self>(),
            limits.circles.checked_mul(std::mem::size_of::<Circle>()).ok_or(NetworkError::Limit("traffic wrapper invoice"))?,
            limits.agents.checked_mul(2*std::mem::size_of::<Pose>()+std::mem::size_of::<(CityActorId,Recycle)>()+std::mem::size_of::<CityActorId>()+std::mem::size_of::<HonkOrigin>()+std::mem::size_of::<CycleHonkOrigin>()).ok_or(NetworkError::Limit("traffic wrapper invoice"))?,
            limits.events.checked_mul(std::mem::size_of::<Event>()).ok_or(NetworkError::Limit("traffic wrapper invoice"))?,
            1024*(std::mem::size_of::<Option<(CityActorId,[f32;4],Transform)>>()+3*std::mem::size_of::<Option<CityActorId>>()+std::mem::size_of::<(Option<CityActorId>,u64)>()+std::mem::size_of::<Emergency>()),
            1025*(std::mem::size_of::<ExternalBody>()+std::mem::size_of::<ExternalCar>())];
        terms.into_iter().try_fold(0usize,|sum,n|sum.checked_add(n).ok_or(NetworkError::Limit("traffic wrapper invoice")))
    }
    /// Actual non-Graph storage covered by `wrapper_preparation_bytes`.
    /// Full-ID indices, parked-query frames, people and R2 seals carry their
    /// own GraphMemory. Comparing the combined diagnostic `scratch_bytes`
    /// against only the wrapper quote counted those other owners again.
    #[allow(dead_code,reason="Browser checks its paid wrapper independently of Graph-owned storage")]
    pub fn wrapper_retained_bytes(&self)->usize{
        std::mem::size_of::<Self>()
            +self.snapshot.circles.capacity()*std::mem::size_of::<Circle>()
            +(self.poses.capacity()+self.next_poses.capacity())*std::mem::size_of::<Pose>()
            +self.events.capacity()*std::mem::size_of::<Event>()
            +self.retire.capacity()*std::mem::size_of::<(CityActorId,Recycle)>()
            +self.paint_cache.capacity()*std::mem::size_of::<Option<(CityActorId,[f32;4],Transform)>>()
            +self.held_actors.capacity()*std::mem::size_of::<CityActorId>()
            +self.held_mask.capacity()*std::mem::size_of::<Option<CityActorId>>()
            +self.honk_origins.capacity()*std::mem::size_of::<HonkOrigin>()
            +self.cycle_honk_origins.capacity()*std::mem::size_of::<CycleHonkOrigin>()
            +self.external_bodies.capacity()*std::mem::size_of::<ExternalBody>()
            +self.emergencies.capacity()*std::mem::size_of::<Emergency>()
            +self.external.capacity()*std::mem::size_of::<ExternalCar>()
    }
    pub fn new(graph: &DriveGraph, ids: CityIds, limits: Limits) -> Result<Self, NetworkError> {
        if limits.agents == 0
            || limits.agents > 1024
            || limits.circles < 4
            || limits.circles > 8192
            || limits.query_cells == 0
            || limits.query_cells > 4096
            || limits.events < 2 * limits.agents
            || limits.events > 2048
        {
            return Err(NetworkError::Limit("native traffic limits"));
        }
        let paint_slot_memory=graph.budget().reserve_memory(
            limits.agents * std::mem::size_of::<GroundFit>() + 2048*(std::mem::size_of::<(CityActorId,usize)>()+1)+64+std::mem::size_of::<std::collections::HashMap<CityActorId,usize>>())?;
        let mut paint_slots=std::collections::HashMap::new();paint_slots.try_reserve(1024).map_err(|_|NetworkError::Limit("Traffic full-ID picture slots"))?;if paint_slots.capacity()>2048{return Err(NetworkError::Limit("Traffic picture slot invoice"));}
        let r2_movers=R2Movers::new(graph)?;
        let query=QueryMarks::new(graph.budget())?;
        let parking_frame_memory=graph.budget().reserve_memory(49*(std::mem::size_of::<std::sync::Arc<parked_queries::Bank>>()+std::mem::size_of::<parked_queries::Frame>())+2*std::mem::size_of::<usize>()+2*std::mem::size_of::<Vec<usize>>())?;
        let mut parking_sources=Vec::new();parking_sources.try_reserve_exact(49).map_err(|_|NetworkError::Limit("parked source references"))?;
        let parking_frozen = parked_queries::Frozen::new()?;
        // Source frame events plus the same bounded loose-car union. Full-ID
        // retirement witnesses survive generation reuse until the frame drains.
        let retired_limit=limits.events+1024;
        let retired_buckets=(retired_limit*8).div_ceil(7).next_power_of_two();
        let external_memory=graph.budget().reserve_memory((2048+retired_buckets)*(std::mem::size_of::<CityActorId>()+1)+64+2*std::mem::size_of::<std::collections::HashSet<CityActorId>>())?;
        let mut retired_mask=std::collections::HashSet::new();retired_mask.try_reserve(retired_limit).map_err(|_|NetworkError::Limit("retired full-ID reserve"))?;
        if retired_mask.capacity()>retired_buckets{return Err(NetworkError::Limit("retired full-ID allocation bound"));}
        let mut external_mask=std::collections::HashSet::new();external_mask.try_reserve(1024).map_err(|_|NetworkError::Limit("external full-ID reserve"))?;
        if external_mask.capacity()>2048{return Err(NetworkError::Limit("external full-ID allocation bound"));}
        // Full CPU people are independent of the primary car-slot tables.
        let people_capacity = ids.capacity()+ids.crowd_pool().map_or(0,|p|p.capacity());
        let people_memory = graph.budget().reserve_memory(
            people_capacity * std::mem::size_of::<PersonObstacle>() + 64 + std::mem::size_of::<Option<Box<Selection>>>(),
        )?;
        let mut traffic = Traffic::new(
            graph,
            ids.clone(),
            TrafficLimits {
                agents: limits.agents,
                ..Default::default()
            },
        )?;
        traffic.prepare_controller(
            graph,
            ControllerLimits {
                obstacles: limits.circles,
                external_cars: 1025,
                emergencies: 1024,
                events: limits.events,
                ..Default::default()
            },
        )?;
        Ok(Self {
            ground_fits: vec![None; limits.agents],
            picture: PictureGround::default(),
            reused_ground_fits: 0,
            parking_sources,parking_frozen,_parking_frame_memory:parking_frame_memory,
            refuse_birth: None,
            police_birth:None,
            r2_movers,
            bus_navigation:None,
            bus_refill_pending:false,
            traffic,
            signals: signals::State::new(graph),
            ids,
            limits,
            snapshot: Snapshot::new(limits, graph),
            tram_obstacles:Vec::new(),
            tram_courses:Vec::new(),
            tram_return:None,
            tram_memory:None,
            tram_passenger:false,
            pieces:Vec::new(),
            #[cfg(feature="rapier-physics")]
            piece_memory:None,
            funicular_obstacles:Vec::new(),
            funicular_memory:None,
            standing_passenger:false,
            taxi_passenger:false,
            bus_passenger:None,
            events: Vec::with_capacity(limits.events),
            honk_origins: Vec::with_capacity(limits.agents),
            cycle_honk_origins: Vec::with_capacity(limits.agents),
            poses: Vec::with_capacity(limits.agents.min(128)),
            paint_cache: vec![None; 1024],paint_slots,_paint_slot_memory:paint_slot_memory,
            next_poses: Vec::with_capacity(limits.agents.min(128)),
            external_bodies: Vec::with_capacity(1025),
            // Crowd remains capped at eight. Additional actual officer/crew
            // people share the SAME host-wide 1024 actor identity capacity.
            people: Vec::with_capacity(people_capacity),
            _people_memory: people_memory,
            external: Vec::with_capacity(1025),
            emergencies: Vec::with_capacity(1024),
            external_mask,
            _external_memory:external_memory,
            original_removal:None,retired_mask,retired_limit,
            query: RefCell::new(query),
            retire: Vec::with_capacity(limits.agents),
            held_actors: Vec::with_capacity(limits.agents),
            held_mask: Vec::with_capacity(1024),
            population_owner: Arc::new(()),
            pending_population: None,
            defer_population: false,
            population_life:false,population_before_life:false,
            country_share: 1.,
            life_t: 0.,
            spawn_t: 0.,
            initial_requested: 0,
            initialized: false,
            batch: None,
            pending: None,
            initial_cancelled: false,
            arrival_population_cancelled: None,
            wanted: 0,
            fault: None,
            steps: 0,
            trace_world_step: None,
            life_rounds: 0,
            refill_rounds: 0,
        })
    }
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Actual R2 borrowed movement authority; legacy default wrappers stay unchanged"))]
    pub fn vehicles_mut(&mut self)->impl Iterator<Item=&mut CityVehicle>{self.traffic.vehicles_mut()}
    pub fn body_pair_mut(&mut self,a:CityActorId,b:CityActorId)->Option<(&mut sop_core::driving::Car,&mut sop_core::driving::Car)>{
        if a==b{return None;}let(mut aa,mut bb)=(None,None);for v in self.traffic.vehicles_mut(){if v.id()==a{aa=Some(&mut v.car);}else if v.id()==b{bb=Some(&mut v.car);}}Some((aa?,bb?))
    }
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Actual R2 borrowed movement authority; legacy default wrappers stay unchanged"))]
    pub fn install_r2_movers(&mut self,epoch:u64,sequence:u64,ids:impl IntoIterator<Item=CityActorId>)->Result<(),NetworkError>{
        if epoch==0||sequence==0||self.fault.is_some(){return Err(NetworkError::Invalid("external Traffic frame"));}
        let traffic=&self.traffic;
        self.r2_movers.install(epoch,sequence,ids,|id|{
            let Some(v)=traffic.agents().iter().find(|a|a.vehicle().id()==id).map(|a|a.vehicle())else{return Ok(false);};
            if v.car.external_motion.is_none_or(|m|m.owner!=epoch||m.sequence!=sequence||!m.valid_wheels()){return Err(NetworkError::Invalid("external Traffic readback"));}
            Ok(true)
        })
    }

    /// Optional Source rail snapshot storage is reserved before service RNG/admission.
    /// It shares the existing circle/query caps; tram identities are never City IDs.
    pub fn prepare_trams(&mut self, budget:&sop_core::network::GraphBudget)->Result<(),NetworkError>{
        if self.tram_memory.is_some(){return Ok(())}
        let cap = sop_core::trams::MAX_TRAMS;
        let count = cap * 21;
        let bytes = count * std::mem::size_of::<Obstacle>() + cap * std::mem::size_of::<left_turn::Course>();
        let memory = budget.reserve_memory(bytes)?;
        let mut values = Vec::new();
        let mut courses = Vec::new();
        values.try_reserve_exact(count).map_err(|_| NetworkError::Limit("tram traffic snapshot allocation"))?;
        courses.try_reserve_exact(cap).map_err(|_| NetworkError::Limit("tram course allocation"))?;
        if values.capacity() != count || courses.capacity() != cap {
            return Err(NetworkError::Limit("tram traffic snapshot capacity"));
        }
        self.tram_obstacles = values;
        self.tram_courses = courses;
        self.tram_memory = Some(memory);
        Ok(())
    }
    /// Copy the genuine pre-Traffic frozen rail circles in source order. Complete
    /// validation precedes replacement, so a failed provider retains the last frame.
    pub fn set_trams(&mut self,values:&[Obstacle],ride:&sop_core::trams::Ride)->Result<(),NetworkError>{
        if self.tram_memory.is_none()||values.len()>self.tram_obstacles.capacity()||!values.len().is_multiple_of(21){return Err(NetworkError::Limit("tram traffic snapshot"))}
        for v in values{
            if v.kind!=ObstacleKind::Tram||v.car_key.is_some()||v.piece_key.is_some()||v.z.is_some()||v.r!=1.25||![v.x,v.y,v.vx,v.vy].into_iter().all(f64::is_finite){return Err(NetworkError::Invalid("actual tram traffic circle"))}
            cell(v.x,v.y)?;
        }
        self.tram_return=None;
        self.tram_courses.clear();
        self.tram_obstacles.clear();self.tram_obstacles.extend_from_slice(values);self.tram_passenger=ride.vehicle.is_some();Ok(())
    }
    // One prediction per actual frozen tram. Do not feed future
    // positions into the obstacle or contact solver as extra bodies.
    pub(crate) fn set_tram_courses(
        &mut self, mut course: impl FnMut(usize) -> (left_turn::Course, [Option<f64>; 3]),
    ) {
        self.tram_courses.clear();
        for (i, body) in self.tram_obstacles.chunks_exact_mut(21).enumerate() {
            let (path, heights) = course(i);
            self.tram_courses.push(path);
            // The source circles are planar. In the traffic copy each
            // of the three sections has its own frozen rail support.
            // A car on a flyover must not swerve for the tram below it.
            for (part, height) in body.chunks_exact_mut(7).zip(heights) {
                for circle in part {
                    circle.z = height.filter(|h| h.is_finite());
                }
            }
        }
    }

    fn tram_bytes(&self) -> usize {
        self.tram_obstacles.capacity() * std::mem::size_of::<Obstacle>()
            + self.tram_courses.capacity() * std::mem::size_of::<left_turn::Course>()
    }
    pub(crate) fn rail_start_allowed(
        &self, candidate: &SpawnCandidate, world: &impl Ground,
    ) -> Result<bool, NetworkError> {
        candidate.can_start_near_rails(world, &self.tram_obstacles, &self.tram_courses)
    }

    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn taxi_search_boundary(
        &mut self,
    ) -> Result<(&mut Traffic, &[Obstacle], &[left_turn::Course]), NetworkError> {
        if !self.population_edit_ready(){return Err(NetworkError::Invalid("taxi population boundary"));}
        Ok((&mut self.traffic, &self.tram_obstacles, &self.tram_courses))
    }

    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn taxi_boundary(&mut self) -> Result<&mut Traffic,NetworkError> {
        self.taxi_search_boundary().map(|(traffic, _, _)| traffic)
    }
    pub fn agents(&self) -> &[traffic::Agent] {
        self.traffic.agents()
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn resume_shared_lane(
        &mut self, graph: &DriveGraph, motion: &mut crate::native_motion::NativeMotion,
        id: CityActorId, random: &mut dyn FnMut() -> f64,
    ) -> anyhow::Result<bool> {
        if self.fault.is_some() || self.pending_population.is_some() || !self.initialized() {
            return Ok(false);
        }
        motion.rejoin_shared_lane(id, &mut self.traffic, graph, random)
            .map_err(|e| anyhow::anyhow!("shared lane owner: {e:?}"))
    }
    fn walker_obstacle(&self,driving:bool)->bool{
        !driving && !self.tram_passenger && !self.standing_passenger && !self.taxi_passenger && self.bus_passenger.is_none()
    }
    pub fn set_standing_passenger(&mut self,riding:bool){self.standing_passenger=riding;}
    /// Freeze looseFurniture.each once at the same boundary as the tram and
    /// funicular circles. A resumed controller reads the retained snapshot.
    #[cfg(feature="rapier-physics")]
    pub(crate) fn set_pieces(
        &mut self, values:impl Iterator<Item=Result<Obstacle,NetworkError>>,
        capacity:usize, budget:&sop_core::network::GraphBudget,
    )->Result<(),NetworkError>{
        self.pieces.clear();
        for row in values {
            let v=row?;
            if v.kind!=ObstacleKind::Piece || v.car_key.is_some() || !matches!(v.piece_key,Some(1..))
                || !v.z.is_some_and(f64::is_finite) || !v.r.is_finite() || v.r<=0.
                || !v.vx.is_finite() || !v.vy.is_finite(){
                return Err(NetworkError::Invalid("loose furniture circle"));
            }
            cell(v.x,v.y)?;
            if self.piece_memory.is_none(){
                let bytes=capacity.checked_mul(std::mem::size_of::<Obstacle>()).ok_or(NetworkError::Limit("loose furniture snapshot"))?;
                let charge=budget.reserve_memory(bytes)?;
                let mut bank=Vec::new();
                bank.try_reserve_exact(capacity).map_err(|_|NetworkError::Limit("loose furniture allocation"))?;
                if bank.capacity()!=capacity{return Err(NetworkError::Limit("loose furniture capacity"));}
                self.pieces=bank;
                self.piece_memory=Some(charge);
            }
            if self.pieces.len()>=capacity || self.pieces.len()==self.pieces.capacity(){
                return Err(NetworkError::Limit("loose furniture snapshot"));
            }
            self.pieces.push(v);
        }
        // Streaming can reorder the backing props. Source walks release order.
        self.pieces.sort_unstable_by_key(|o|o.piece_key);
        if self.pieces.windows(2).any(|p|p[0].piece_key==p[1].piece_key){
            return Err(NetworkError::Invalid("duplicate loose furniture body"));
        }
        Ok(())
    }
    /// Pedestrians see vehicles, tram circles and loose pieces. Walkers
    /// are handled separately by the crowd's own spatial index.
    pub(crate) fn frozen_walk_obstacles(
        &self,p:[f64;2],radius:f64,
        visit:&mut impl FnMut(Option<BodyKey>,Obstacle,Option<[f64; 2]>)->Result<(),NetworkError>,
    )->Result<(),NetworkError>{
        self.snapshot.visit_indexed(&self.parking_frozen,p,radius,&mut |c, parked|{
            match c.body {
                Some(BodyKey::City(id)) if self.retired_mask.contains(&id)=>Ok(()),
                None if !matches!(c.value.kind,ObstacleKind::Piece | ObstacleKind::Tram)=>Ok(()),
                _=>visit(c.body,c.value,parked.map(|capsule| capsule.velocity)),
            }
        })
    }
    pub fn set_funicular(&mut self,frame:Option<sop_core::funicular::contact::Frame>,riding:bool,at:[f64;2],budget:&sop_core::network::GraphBudget)->Result<(),NetworkError>{
        if self.funicular_memory.is_none(){
            let charge=budget.reserve_memory(96*std::mem::size_of::<Obstacle>())?;let mut values=Vec::new();values.try_reserve_exact(96).map_err(|_|NetworkError::Limit("funicular traffic snapshot allocation"))?;
            if values.capacity()!=96{return Err(NetworkError::Limit("funicular traffic snapshot capacity"));}self.funicular_obstacles=values;self.funicular_memory=Some(charge);
        }
        let mut next=[None;96];let mut len=0;
        if let Some(frame)=frame{for f in frame.bodies.into_iter().flatten(){
            if(f.point[0]-at[0]).hypot(f.point[1]-at[1])>=430.{continue;}
            let(points,n)=f.circles()?;for p in points.into_iter().take(n){cell(p[0],p[1])?;
                next[len]=Some(Obstacle{x:p[0],y:p[1],z:Some(f.height),r:f.width/2.,vx:f.velocity[0],vy:f.velocity[1],kind:ObstacleKind::Tram,car_key:None,piece_key:None});len+=1;
            }
        }}
        self.funicular_obstacles.clear();self.funicular_obstacles.extend(next[..len].iter().flatten().copied());self.standing_passenger=riding;Ok(())
    }
    /// Production opts in before initialize; old component callers remain
    /// explicitly unrequested, not a product all-green fallback.
    #[allow(dead_code)] // Main owns the forthcoming startup wiring.
    pub fn require_signals(&mut self) {
        self.signals.require();
    }
    #[allow(dead_code)] // Main owns the forthcoming actual map source installation.
    pub fn install_signals(
        &mut self,
        source: Arc<sop_world::signals::Source>,
        index: &Arc<sop_world::MapIndex>,
    ) -> Result<(), NetworkError> {
        self.signals.install(source, index)
    }
    #[allow(dead_code)] // Main supplies one actual progress.Clock.t snapshot per traffic step.
    pub fn set_signal_time(&mut self, time: f64) -> Result<(), NetworkError> {
        self.signals.set_time(time)
    }
    pub fn signal_status(&self) -> signals::Status {
        self.signals.status()
    }
    pub(crate) fn pedestrian_signals(&self) -> Option<(&sop_core::signals::Catalogue, f64)> {
        Some((self.signals.source.as_ref()?.catalogue(), self.signals.status().last_time?))
    }
    #[cfg(target_arch="wasm32")]
    pub(crate) fn police_signal_source(&self)->Option<&Arc<sop_world::signals::Source>>{self.signals.source.as_ref()}
    /// Initialization was attempted successfully, including an interrupted
    /// initial batch. Continue those attempts with step(), not initialize().
    pub fn initialized(&self) -> bool {
        self.initialized
    }
    #[cfg(any(feature="rapier-physics",target_arch="wasm32"))]
    pub(crate) fn actor_held(&self,id:CityActorId)->bool{held(&self.held_mask,id)}
    pub(crate) fn retired_before_contacts(&self,id:CityActorId)->bool{self.retired_mask.contains(&id)}
    pub(crate) fn retired_source_id(&self,slot:u32,generation:u32)->Option<CityActorId>{self.retired_mask.iter().copied().find(|id|id.slot()==slot&&id.generation()==generation)}
    pub(crate) fn source_loose_retirement_room(&self,additional:usize)->Result<(),NetworkError>{
        if additional>self.retired_limit.saturating_sub(self.retired_mask.len()){return Err(NetworkError::Limit("actual loose retirement full-ID cohort"));}Ok(())
    }
    pub(crate) fn mark_source_original_retired(&mut self,epoch:u64,proof:&crate::native_player_vehicle::OriginalRetired,#[cfg(not(target_arch="wasm32"))] receipt:OriginalRemoval)->Result<(),NetworkError>{
        if epoch==0||proof.epoch()!=epoch{return Err(NetworkError::Invalid("actual Original Source retirement epoch"));}
        #[cfg(not(target_arch="wasm32"))]
        if u64::from(receipt.epoch)!=epoch{return Err(NetworkError::Invalid("Original retirement receipt epoch"));}
        let _query=self.query.try_borrow_mut().map_err(|_|NetworkError::Invalid("Original retirement during frozen query"))?;
        self.snapshot.circles.retain(|c|c.body!=Some(BodyKey::Foreground));
        self.external_bodies.retain(|b|b.key!=BodyKey::Foreground);
        #[cfg(not(target_arch="wasm32"))]
        {self.original_removal=Some(receipt);}
        Ok(())
    }
    pub(crate) fn source_parked_retirement_ready(&self,vehicle:&sop_core::traffic::ParkedCar)->Result<(),NetworkError>{
        if !self.ids.parked_pool().is_some_and(|p|vehicle.has_city_owner(&p))||self.vehicle(vehicle.id()).is_some(){return Err(NetworkError::Invalid("actual logical parked retirement issuer"));}
        self.source_loose_retirement_room(usize::from(!self.retired_mask.contains(&vehicle.id())))
    }
    pub(crate) fn mark_source_parked_retired(&mut self,vehicle:&sop_core::traffic::ParkedCar)->Result<(),NetworkError>{self.source_parked_retirement_ready(vehicle)?;self.retired_mask.insert(vehicle.id());Ok(())}
    pub(crate) fn source_loose_retirement_ready(&self,vehicle:&CityVehicle)->Result<(),NetworkError>{
        let id=vehicle.id();let owned=vehicle.has_city_owner(&self.ids)||self.ids.parked_pool().is_some_and(|p|vehicle.has_city_owner(&p));
        if !owned||self.vehicle(id).is_some(){return Err(NetworkError::Invalid("actual loose retirement identity/namespace"));}
        if !self.retired_mask.contains(&id)&&self.retired_mask.len()==self.retired_limit{return Err(NetworkError::Limit("actual retired full-ID witnesses"));}
        let _query=self.query.try_borrow_mut().map_err(|_|NetworkError::Invalid("retirement during frozen query"))?;Ok(())
    }
    pub(crate) fn mark_source_loose_retired(&mut self,vehicle:&CityVehicle)->Result<(),NetworkError>{
        self.source_loose_retirement_ready(vehicle)?;let id=vehicle.id();
        self.snapshot.circles.retain(|c|!matches!(c.body,Some(BodyKey::City(old)) if old.slot()==id.slot()&&old!=id&&self.retired_mask.contains(&old)));
        self.retired_mask.insert(id);Ok(())
    }
    pub fn poses(&self) -> &[Pose] {
        &self.poses
    }
    // Reuse the compact published picture address even for activated parked
    // cars whose namespace slot exceeds the active Traffic capacity.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn picture_motion_slot(&self, id: CityActorId) -> Option<usize> {
        self.paint_slots.get(&id).copied().filter(|_| !held(&self.held_mask, id))
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    /// Called once per render refresh, never fixed-step. The bounded preview
    /// advances the actual admitted riders; drawing and callback credits are separate.
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel readiness gate"
    )]
    pub fn advance_cycle_presentation(&mut self, dt: f64) -> Result<(), NetworkError> {
        self.advance_cycle_presentation_owned(dt, &|_| false)
    }

    pub fn advance_cycle_presentation_owned(
        &mut self,
        dt: f64,
        owns: &impl Fn(CityActorId) -> bool,
    ) -> Result<(), NetworkError> {
        self.advance_cycle_picture(dt, owns, &|_| true)
    }

    pub fn advance_cycle_picture(
        &mut self,
        dt: f64,
        owns: &impl Fn(CityActorId) -> bool,
        drawn: &impl Fn(&sop_core::traffic::CityVehicle) -> bool,
    ) -> Result<(), NetworkError> {
        if !dt.is_finite() || dt < 0. {
            return Err(NetworkError::Invalid("native cycle render clock"));
        }
        let result = self
            .traffic
            .vehicles_mut()
            .filter(|v| v.car.two_wheel().is_some())
            .try_for_each(|v| {
                let visible = drawn(v);
                let rigid = v.car.external_motion.is_none() && owns(v.id());
                v.car.advance_peer_cycle(dt, rigid, visible)
                    .map_err(|_| NetworkError::Invalid("native cycle presentation"))
            });
        self.latch(result)
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel readiness gate"
    )]
    pub fn visit_cycle_cars_mut(
        &mut self,
        visit: &mut impl FnMut(CityActorId, &mut Car) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let result = self
            .traffic
            .vehicles_mut()
            .filter(|v| v.car.two_wheel().is_some())
            .try_for_each(|v| visit(v.id(), &mut v.car));
        self.latch(result)
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel readiness gate"
    )]
    #[cfg(test)]
    pub fn cycle_poses(&self) -> Vec<CyclePose> {
        let mut rows=Vec::with_capacity(self.limits.agents);
        self.append_cycle_poses(&mut rows).expect("successful actual Traffic snapshot");rows
    }
    /// Append the current successfully extracted Traffic rows directly into the
    /// Bridge's already-paid whole City-car snapshot bank. No second rider table.
    pub fn append_cycle_poses(&self,rows:&mut Vec<CyclePose>)->Result<(),NetworkError>{
        for a in self.traffic.agents(){let v=a.vehicle();let c=&v.car;let VehicleKind::TwoWheel(kind)=c.kind()else{continue;};
            if rows.len()==1024||rows.len()==rows.capacity(){return Err(NetworkError::Limit("whole city cycle snapshot bank"));}
            let (id,color,transform)=self.paint_slots.get(&v.id()).and_then(|i|self.paint_cache.get(*i)).copied().flatten().ok_or(NetworkError::Invalid("actual cycle published pose"))?;
            if id!=v.id(){return Err(NetworkError::Invalid("actual cycle snapshot generation"));}
            // A traffic rider can already be in the R2 scene before becoming loose.
            rows.push(CyclePose{stand:c.parked_stand(),share_system:c.share.as_ref().map(|s|s.system),wheels:c.external_cycle_wheels(),id,kind,courier:c.courier,paint:[color[0],color[1],color[2],if c.burnt==Some(true){2.}else{1.}],
                x:c.x,y:c.y,h:c.h,height:v.support.height.ok_or(NetworkError::Invalid("actual cycle support height"))?,level:v.support.level,
                vx:c.vx,vy:c.vy,angular_velocity:c.w,loose:false,braking:c.braking,transform,ride:c.cycle_animation(),rider:c.cycle_rider()});
        }Ok(())
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel readiness gate"
    )]
    pub fn cycle_honk_origins(&self) -> &[CycleHonkOrigin] {
        &self.cycle_honk_origins
    }
    pub fn mounted_riders(&self) -> usize {
        self.traffic
            .agents()
            .iter()
            .filter(|a| a.vehicle().car.two_wheel().is_some() && a.vehicle().car.rider.is_some())
            .count()
    }
    pub fn honk_origins(&self) -> &[HonkOrigin] {
        &self.honk_origins
    }
    pub fn step_sequence(&self) -> u64 {
        self.steps
    }
    pub fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle> {
        self.traffic
            .agents()
            .iter()
            .map(|a| a.vehicle())
            .find(|v| v.id() == id)
    }
    pub fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle> {
        self.traffic.vehicle_mut(id)
    }
    /// Actual Police.update explicit patrol branch, before the traffic snapshot.
    /// A failed body/capacity preflight retains the exact sealed candidate.
    pub(crate) fn prepare_police_patrol(
        &self,graph:&DriveGraph,sampler:&SpawnSampler,random:&mut dyn FnMut()->f64,
        avoid:&mut impl FnMut([f64;2],&DriveEdge,f64)->bool,
    )->Result<Option<SpawnCandidate>,NetworkError>{
        if self.fault.is_some()||self.pending_population.is_some(){return Err(NetworkError::Invalid("police patrol traffic phase"))}
        if !matches!(sampler.kind(),SpawnKind::Explicit(kind) if kind=="police"){return Err(NetworkError::Invalid("police patrol sampler"))}
        self.traffic.prepare_candidate(graph,sampler,random,avoid)
    }
    pub(crate) fn admit_police_patrol(
        &mut self,graph:&DriveGraph,candidate:SpawnCandidate,ready:&mut impl FnMut()->bool,
        random:&mut dyn FnMut()->f64,
    )->Result<SpawnOutcome,NetworkError>{
        if self.fault.is_some()||self.pending_population.is_some(){return Err(NetworkError::Invalid("police patrol admission phase"))}
        if self.events.len()==self.limits.events{return Err(NetworkError::Limit("police patrol event capacity"))}
        let outcome=self.traffic.admit_police(graph,candidate,ready,random)?;
        if let SpawnOutcome::Spawned(id)=outcome{self.event(Event::Spawned(id))?;}
        Ok(outcome)
    }
    pub(crate) fn police_ids(&self)->&CityIds{&self.ids}
    pub(crate) fn police_owner(&self)->&Arc<()>{&self.population_owner}
    #[allow(clippy::result_large_err,reason="Retain the exact linear car/lease on failed handoff without allocating")]
    pub(crate) fn rejoin_police(&mut self,graph:&DriveGraph,vehicle:CityVehicle,edge:Arc<DriveEdge>,station:f64,random:&mut dyn FnMut()->f64)->Result<(),traffic::PoliceReturnError>{
        let id = vehicle.id();
        let slot = if let Some(m) = vehicle.car.external_motion {
            if m.wheel_count != 4 || !m.valid_wheels() || self.r2_movers.frame != Some((m.owner, m.sequence))
                || self.r2_movers.keys.contains(&Some(id))
            {
                return Err(traffic::PoliceReturnError { vehicle, error: NetworkError::Invalid("returning patrol Traffic receipt") });
            }
            let Some(i) = self.r2_movers.keys.iter().position(Option::is_none) else {
                return Err(traffic::PoliceReturnError { vehicle, error: NetworkError::Limit("returning patrol Traffic movers") });
            };
            Some(i)
        } else {
            None
        };
        self.traffic.adopt_police(graph, vehicle, edge, station, random)?;
        if let Some(i) = slot {
            self.r2_movers.keys[i] = Some(id);
        }
        Ok(())
    }
    /// Source Traffic.release clears grounded/roadLevel and moves this SAME
    /// lease into Police.enlist. It never certifies a vacant cabin.
    pub(crate) fn enlist_police(&mut self,id:CityActorId)->Option<CityVehicle>{
        self.vehicle(id)?.police_body_key()?;
        let vehicle=self.traffic.detach(id)?;
        if let Some(slot)=self.r2_movers.keys.iter_mut().find(|k|**k==Some(id)){
            *slot=None;
        }
        Some(vehicle)
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn owns_mover(&self,id:CityActorId,stamp:(u64,u64))->bool{
        self.r2_movers.frame==Some(stamp)&&self.r2_movers.keys.contains(&Some(id))
    }
    pub(crate) fn release_source_fire(&mut self,id:CityActorId)->Option<CityVehicle>{self.traffic.detach(id)}
    pub fn take_for_shunt(&mut self, id: CityActorId) -> Option<CityVehicle> {
        self.traffic.detach_after_body_contact(id)
    }
    pub(crate) fn ordinary_driver_candidate(&self,id:CityActorId)->bool{self.fault.is_none()&&self.pending_population.is_none()&&self.traffic.ordinary_driver_candidate(id)}
    pub(crate) fn take_ordinary_driver(&mut self,id:CityActorId)->Result<(CityVehicle,traffic::OrdinaryDriver),NetworkError>{
        if self.fault.is_some()||self.pending_population.is_some(){return Err(NetworkError::Invalid("ordinary Traffic take Source phase"));}
        self.traffic.detach_ordinary_driver(id)
    }
    /// Retained pre-controller membership/order, source moving hash then resting
    /// hash. IDs actually retired by this NativeKnownActors step are excluded;
    /// a same-lease shunt is not a retirement and remains queryable.
    pub fn frozen_obstacles(
        &self,
        p: [f64; 2],
        radius: f64,
        visit: &mut dyn FnMut(Obstacle) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        self.frozen_oriented_obstacles(p, radius, &mut |o, _| visit(o))
    }
    pub(crate) fn frozen_oriented_obstacles(
        &self,
        p: [f64; 2],
        radius: f64,
        visit: &mut dyn FnMut(Obstacle, [f64; 2]) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        self.snapshot.visit_combined(&self.parking_frozen, p, radius, &mut |c| {
            if matches!(c.body, Some(BodyKey::City(id)) if self.retired_mask.contains(&id)) {
                return Ok(());
            }
            visit(c.value, c.car_axis.map(f64::from))
        })
    }
    pub fn frozen_cars_near(
        &self,
        p: [f64; 2],
        radius: f64,
        visit: &mut impl FnMut(BodyKey) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        let mut query = self
            .query
            .try_borrow_mut()
            .map_err(|_| NetworkError::Invalid("reentrant native body query"))?;
        query.stamp = query.stamp.checked_add(1).unwrap_or_else(|| {
            query.slots.clear();
            query.foreground = 0;
            1
        });
        query.slots.clear();
        let stamp = query.stamp;
        self.snapshot.visit_combined(&self.parking_frozen,p, radius, &mut |c| {
            let Some(key) = c.body else {
                return Ok(());
            };
            match key {
                BodyKey::Foreground => {
                    if query.foreground == stamp {
                        return Ok(());
                    }
                    query.foreground = stamp;
                }
                BodyKey::City(id) => {
                    if self.retired_mask.contains(& id) {
                        return Ok(());
                    }
                    if query.slots.len()==query.max{return Err(NetworkError::Limit("actual Source car query membership"));}
                    if !query.slots.insert(id){return Ok(());}
                }
            }
            visit(key)
        })
    }
    pub fn frozen_resting_circles(
        &self,
        p: [f64; 2],
        radius: f64,
        visit: &mut impl FnMut(BodyKey, [f64; 2], f64) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        self.snapshot.visit_combined(&self.parking_frozen,p, radius, &mut |circle| {
            if circle.cell.resting()
                && let Some(key) = circle.body
            {
                visit(key, [circle.value.x, circle.value.y], circle.value.r)?;
            }
            Ok(())
        })
    }
    /// Source carsOnly: raw frozen circles, moving hash then resting hash. The
    /// consumer resolves CURRENT velocities separately, never frozen vxy.
    pub fn frozen_body_circles(
        &self,
        p: [f64; 2],
        radius: f64,
        visit: &mut dyn FnMut(BodyKey, Obstacle) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        self.visit_person_circles(p,radius,&mut |key,obstacle,_|visit(key,obstacle))
    }
    // A logical capsule is available at the same authenticated row as
    // its frozen circles. Active velocities still come from their real
    // current owners, including promotions since the frozen snapshot.
    pub(crate) fn person_cells(&self, at: [f64; 2]) -> Result<[[i32; 2]; 2], NetworkError> {
        self.snapshot.query_cells(at, 5.)
    }
    #[cfg(test)]
    pub(crate) fn test_person_snapshot(&mut self, cars: &[(CityActorId, Car)]) {
        self.snapshot.circles.clear();
        for (i,(id,car)) in cars.iter().enumerate() {
            self.snapshot.car(car, BodyKey::City(*id), Some(0.), false, i % 2 == 0).unwrap();
        }
        for &v in &self.pieces {self.snapshot.push(v).unwrap();}
        self.snapshot.finish();
    }
    pub(crate) fn visit_person_circles(
        &self,p:[f64;2],radius:f64,
        visit:&mut impl FnMut(BodyKey,Obstacle,Option<&sop_core::person_contact::Capsule>)->Result<(),NetworkError>,
    )->Result<(),NetworkError>{
        self.snapshot.visit_indexed(&self.parking_frozen,p, radius, &mut |circle, parked| {
            let Some(key) = circle.body else {
                return Ok(());
            };
            if let BodyKey::City(id) = key
                && self.retired_mask.contains(& id)
            {
                return Ok(());
            }
            visit(key, circle.value, parked)
        })
    }
    pub fn fault(&self) -> Option<NetworkError> {
        self.fault
    }
    pub fn initialize(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.initialize_impl(graph, world, frame, random, &mut Readiness::Legacy(ready))
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel readiness gate"
    )]
    pub fn initialize_vehicles(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.initialize_impl(
            graph,
            world,
            frame,
            random,
            &mut Readiness::Vehicles { admission, ready, support:None },
        )
    }
    pub(crate) fn initial_complete(&self)->bool {self.initialized&&!self.initial_cancelled&&!self.batch.as_ref().is_some_and(|b|matches!(b.kind,BatchKind::Initial))}
    pub(crate) fn initialize_supported_vehicles(&mut self,graph:&DriveGraph,world:&impl Ground,frame:&mut Frame<'_>,random:&mut dyn FnMut()->f64,readiness:InitialReadiness<'_>)->Result<Receipt,NetworkError>{
        self.initialize_impl(graph,world,frame,random,&mut Readiness::Vehicles{admission:readiness.admission,ready:readiness.ready,support:Some(readiness.support)})
    }
    pub(crate) fn population_support_region(&self)->Option<[[f64;2];2]>{
        let p=self.batch.as_ref().and_then(|b|b.selection.as_ref()).and_then(|s|s.point).or_else(||self.pending.as_ref().map(|p|{let v=p.candidate.edge().path().at(p.candidate.station());[v.x,v.y]}))?;
        Some([[p[0]-8.,p[1]-8.],[p[0]+8.,p[1]+8.]])
    }
    pub(crate) fn population_status(&self,world:Option<&impl Ground>)->serde_json::Value{
        let region=self.population_support_region();let point=region.map(|b|[(b[0][0]+b[1][0])*0.5,(b[0][1]+b[1][1])*0.5]);
        serde_json::json!({"initialized":self.initialized,"complete":self.initial_complete(),"active":self.agents().len(),"remaining":self.batch.as_ref().map(|b|b.remaining),"point":point,"pending_kind":self.pending.as_ref().map(|p|p.candidate.kind()),"selection_wait":self.batch.as_ref().is_some_and(|b|b.selection.is_some()),"gate":self.pending.as_ref().map(|p|p.gate.map_or("Ground".to_owned(),|g|format!("{g:?}"))),"ground_ready":point.zip(world).map(|(p,w)|traffic_footprint_ready_at(w,p)),"base":point.zip(world).filter(|(p,w)|w.ready(p[0],p[1])).map(|(p,w)|w.grid_at(p[0],p[1]))})
    }
    /// Resume ONLY the already-drawn initial constructor batch. No mover, timer,
    /// contact, life/refill or world credit is replayed.
    pub(crate) fn resume_supported_initial_vehicles(&mut self,graph:&DriveGraph,world:&impl Ground,frame:&mut Frame<'_>,random:&mut dyn FnMut()->f64,readiness:InitialReadiness<'_>)->Result<Receipt,NetworkError>{
        self.resume_initial_impl(graph,world,frame,random,&mut Readiness::Vehicles{admission:readiness.admission,ready:readiness.ready,support:Some(readiness.support)})
    }
    fn resume_initial_impl(&mut self,graph:&DriveGraph,world:&impl Ground,frame:&mut Frame<'_>,random:&mut dyn FnMut()->f64,readiness:&mut Readiness<'_>)->Result<Receipt,NetworkError>{
        self.check(frame)?;let mut r=Receipt::default();
        if !self.initialized||self.initial_cancelled||self.pending_population.is_some()||self.batch.as_ref().is_some_and(|b|!matches!(b.kind,BatchKind::Initial)){return Err(NetworkError::Invalid("actual initial population cursor"));}
        readiness.validate()?;self.continue_batch(graph,world,frame,random,readiness,&mut r)?;self.traffic.track_support(world)?;self.extract(world)?;Ok(r)
    }
    fn initialize_impl(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut Readiness<'_>,
    ) -> Result<Receipt, NetworkError> {
        ready.validate()?;
        self.honk_origins.clear();
        self.cycle_honk_origins.clear();
        self.external_bodies.clear();
        self.external_mask.clear();
        self.retired_mask.clear();
        self.check(frame)?;
        if self.initialized {
            return Err(NetworkError::Invalid("native traffic already initialized"));
        }
        if !self.signals.check(graph, frame.clock)? {
            return Ok(Receipt {
                held: Some(Held::Signals),
                ..Default::default()
            });
        }
        if frame.game.paused {
            return Ok(Receipt {
                held: Some(Held::Paused),
                ..Default::default()
            });
        }
        if !foreground_ready(world, frame.game) {
            return Ok(Receipt {
                held: Some(Held::Ground),
                ..Default::default()
            });
        }
        self.events.clear();
        let initial = self.target(
            frame.clock,
            Density {
                country: 1.,
                quiet: false,
                ..frame.density
            },
        )?;
        self.initial_requested = initial;
        self.wanted = initial;
        self.batch = Some(Batch {
            kind: BatchKind::Initial,
            remaining: initial,
            selection: None,
        });
        self.initialized = true;
        let result = (|| {
            let mut receipt = Receipt::default();
            self.continue_batch(graph, world, frame, random, ready, &mut receipt)?;
            self.traffic.track_support(world)?;
            self.extract(world)?;
            Ok(receipt)
        })();
        self.latch(result)
    }
    #[allow(
        dead_code,
        reason = "Standalone controller API; the live contact host supplies real external bodies"
    )]
    pub fn step(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.step_impl(
            graph,
            world,
            frame,
            std::iter::empty(),
            &[],
            random,
            &mut Readiness::Legacy(ready),
            false,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    #[allow(dead_code)] // Existing no-person harness API; host uses the shared snapshot.
    pub fn step_with_external(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        bodies: impl IntoIterator<Item = ExternalBody>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.step_impl(
            graph,
            world,
            frame,
            bodies,
            &[],
            random,
            &mut Readiness::Legacy(ready),
            true,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn step_with_people(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        bodies: impl IntoIterator<Item = ExternalBody>,
        people: &[PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.step_impl(
            graph,
            world,
            frame,
            bodies,
            people,
            random,
            &mut Readiness::Legacy(ready),
            true,
            None,
        )
    }
    /// Genuine owned host keys with the unchanged four-wheel-only admission
    /// path. Do not select Vehicles merely to provide a HostSnapshot.
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn step_owned_with_people(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        bodies: impl IntoIterator<Item = ExternalBody>,
        people: &[PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
        hosts: &HostSnapshot,
    ) -> Result<Receipt, NetworkError> {
        self.step_impl(
            graph,
            world,
            frame,
            bodies,
            people,
            random,
            &mut Readiness::Legacy(ready),
            true,
            Some(hosts),
        )
    }
    #[allow(clippy::too_many_arguments)]
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel readiness gate"
    )]
    pub fn step_with_vehicles(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        bodies: impl IntoIterator<Item = ExternalBody>,
        people: &[PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.step_impl(
            graph,
            world,
            frame,
            bodies,
            people,
            random,
            &mut Readiness::Vehicles { admission, ready, support:None },
            true,
            None,
        )
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn step_owned_with_vehicles(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        bodies: impl IntoIterator<Item = ExternalBody>,
        people: &[PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        hosts: &HostSnapshot,
    ) -> Result<Receipt, NetworkError> {
        self.step_impl(
            graph,
            world,
            frame,
            bodies,
            people,
            random,
            &mut Readiness::Vehicles { admission, ready, support:None },
            true,
            Some(hosts),
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn step_impl(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        bodies: impl IntoIterator<Item = ExternalBody>,
        people: &[PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        ready: &mut Readiness<'_>,
        defer_extract: bool,
        hosts: Option<&HostSnapshot>,
    ) -> Result<Receipt, NetworkError> {
        if self.pending_population.is_some() {
            return Err(NetworkError::Invalid("unfinished native population phase"));
        }
        ready.validate()?;
        self.honk_origins.clear();
        self.cycle_honk_origins.clear();
        self.external_bodies.clear();
        self.emergencies.clear();
        self.people.clear();
        self.external_mask.clear();
        self.retired_mask.clear();
        self.check(frame)?;
        self.events.clear();
        if !self.signals.check(graph, frame.clock)? {
            return Ok(Receipt {
                held: Some(Held::Signals),
                ..Default::default()
            });
        }
        if !self.initialized {
            return Ok(Receipt {
                held: Some(Held::Uninitialized),
                ..Default::default()
            });
        }
        if frame.game.paused || frame.dt == 0. {
            return Ok(Receipt {
                held: Some(Held::Paused),
                ..Default::default()
            });
        }
        if if hosts.is_some() {
            let p = frame.actor();
            !world.ready(p[0], p[1])
        } else {
            !foreground_ready(world, frame.game)
        } {
            return Ok(Receipt {
                held: Some(Held::Ground),
                ..Default::default()
            });
        }
        if people.len() > self.people.capacity() {
            return Err(NetworkError::Limit("native crowd snapshot"));
        }
        let people_slots = PersonSlots::validate(&self.ids, people)?;
        self.people.extend_from_slice(people);
        for body in bodies.into_iter().chain(
            hosts
                .into_iter()
                .flat_map(|h| h.values.into_iter().flatten()),
        ) {
            if self.external_bodies.len() == 1025 {
                return Err(NetworkError::Limit("native external loose bodies"));
            }
            if let BodyKey::City(id) = body.key {
                if self.external_mask.len()==1024{return Err(NetworkError::Limit("native external car memberships"));}
                if !self.external_mask.insert(id){return Err(NetworkError::Invalid("duplicate external loose identity"));}
            } else if self
                .external_bodies
                .iter()
                .any(|b| b.key == BodyKey::Foreground)
            {
                return Err(NetworkError::Invalid("duplicate original host body"));
            }
            if body.emergency {
                let BodyKey::City(id)=body.key else{return Err(NetworkError::Invalid("external emergency must be actual City body"))};
                if self.emergencies.len()==1024{return Err(NetworkError::Limit("actual emergency sources"));}
                self.emergencies.push(Emergency{key:Some(CarKey(id.encoded())),x:body.x,y:body.y,h:body.h,vx:body.vx,vy:body.vy,gz:body.height});
            }
            self.external_bodies.push(body);
        }
        if self.external_bodies.len()+self.traffic.agents().len()>1024
        {
            return Err(NetworkError::Limit("shared native city actors"));
        }
        if self
            .traffic
            .agents()
            .iter()
            .any(|a| self.external_mask.contains(&a.vehicle().id()))
        {
            return Err(NetworkError::Invalid("duplicate traffic/loose ownership"));
        }
        if self.external_mask.iter().copied().chain(
            self.traffic.agents().iter().map(|a| a.vehicle().id())
        ).any(|id| people_slots.contains(people, id)) {
            return Err(NetworkError::Invalid("duplicate person/car city ownership"));
        }
        let result = self.advance(graph, world, frame, random, ready, defer_extract, hosts);
        self.latch(result)
    }
    fn check(&self, frame: &Frame<'_>) -> Result<(), NetworkError> {
        if let Some(fault) = self.fault {
            return Err(fault);
        }
        if !frame.dt.is_finite()
            || !(0. ..=0.05).contains(&frame.dt)
            || !frame.clock.is_finite()
            || !(0. ..604800.).contains(&frame.clock)
        {
            return Err(NetworkError::Invalid("native traffic clock"));
        }
        self.target(frame.clock, frame.density)?;
        let _ = frame.profile;
        Ok(())
    }
    fn latch<T>(&mut self, result: Result<T, NetworkError>) -> Result<T, NetworkError> {
        if let Err(error) = result {
            self.fault = Some(error);
        }
        result
    }
    fn target(&self, clock: f64, d: Density) -> Result<usize, NetworkError> {
        if !d.graphics.is_finite()
            || d.graphics < 0.
            || !d.country.is_finite()
            || !(0. ..=1.).contains(&d.country)
        {
            return Err(NetworkError::Invalid("native traffic density"));
        }
        let n = if d.quiet {
            0.
        } else {
            (f64::from(
                traffic::traffic_wanted(clock).ok_or(NetworkError::Invalid("traffic clock"))?,
            ) * d.country
                * d.graphics
                + 0.5)
                .floor()
        };
        if !n.is_finite() || n > self.limits.agents as f64 {
            return Err(NetworkError::Limit("native traffic desired population"));
        }
        Ok(n as usize)
    }
    #[allow(clippy::too_many_arguments)] // Shared source controller with optional genuine owned-body snapshot.
    fn advance(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut Readiness<'_>,
        defer_extract: bool,
        hosts: Option<&HostSnapshot>,
    ) -> Result<Receipt, NetworkError> {
        if self.traffic.agents().iter().any(|a|a.bus().is_some())&&self.bus_navigation.as_ref().is_none_or(|b|!graph.owns_identity(&b.owner)||b.before!=Some((self.steps,frame.dt))){return Err(NetworkError::Invalid("bus road preflight must precede snapshot"));}
        self.held_actors.clear();
        self.held_mask.clear();
        for a in self.traffic.agents() {
            let id = a.vehicle().id();
            if self.current_refuse_birth(id)||self.current_police_birth(id)||!traffic_footprint_ready(world, &a.vehicle().car)||self.bus_navigation.as_ref().is_some_and(|b|b.holds(id)) {
                if self.held_mask.len()==self.held_mask.capacity(){return Err(NetworkError::Limit("Traffic actual held car union"));}self.held_mask.push(Some(id));
                self.held_actors.push(id);
            }
        }
        self.held_mask.sort_unstable_by_key(|id|id.map_or(0,CityActorId::encoded));
        let mask = &self.held_mask;
        // A real late constructor runs its Source brain/RNG at this phase;
        // only its physical/contact eligibility waits for next sole solve.
        let birth = self.refuse_birth.as_ref().map(|birth| birth.id);
        let police_birth=self.police_birth.as_ref().map(|birth|birth.id);
        let mut admitted = |a: &traffic::Agent| !held(mask, a.vehicle().id()) || birth == Some(a.vehicle().id()) || police_birth == Some(a.vehicle().id());
        self.traffic.hold_unready(&mut admitted);
        self.traffic.track_support_guarded(world, &mut admitted)?;
        self.snapshot.circles.clear();
        self.parking_frozen.publish(self.parking_sources.iter().map(|b|b.frame()));
        for a in self.traffic.agents() {
            self.snapshot.car(
                &a.vehicle().car,
                BodyKey::City(a.vehicle().id()),
                a.vehicle().support.height,
                false,
                false,
            )?;
        }
        for b in &self.external_bodies {
            if b.moving {
                self.snapshot.car_values(
                    b.x, b.y, b.h, b.vx, b.vy, b.length, b.width, b.key, b.height, b.player, false,
                )?;
            }
            if b.standing {
                self.snapshot.car_values(
                    b.x, b.y, b.h, b.vx, b.vy, b.length, b.width, b.key, b.height, b.player, true,
                )?;
            }
        }
        let g = frame.game;
        if hosts.is_none() {
            self.snapshot.car(
                &g.car,
                BodyKey::Foreground,
                g.car_support.height,
                g.driving,
                !g.driving && !sop_core::driving::native_coast::moving(&g.car),
            )?;
        }
        if self.walker_obstacle(g.driving) {
            self.snapshot.push(Obstacle {
                x: g.walker.x,
                y: g.walker.y,
                z: g.walker
                    .flight
                    .map(|f| f.height)
                    .or(g.walker_support.height),
                r: 0.5,
                vx: g.walker.vx,
                vy: g.walker.vy,
                kind: ObstacleKind::Player,
                car_key: None,
                piece_key: None,
            })?;
        }
        for p in &self.people {
            self.snapshot.push(Obstacle {
                x: p.x,
                y: p.y,
                z: p.height,
                r: 0.4,
                vx: p.vx,
                vy: p.vy,
                kind: ObstacleKind::Person,
                car_key: None,
                piece_key: None,
            })?;
        }
        let tram_start=self.snapshot.circles.len();
        for &v in &self.tram_obstacles {self.snapshot.push(v)?;}
        stops::insert(world,&self.tram_obstacles,&mut self.snapshot)?;
        for &v in &self.funicular_obstacles {self.snapshot.push(v)?;}
        for &v in &self.pieces {self.snapshot.push(v)?;}
        self.snapshot.finish();
        self.external.clear();
        if hosts.is_none() {
            self.external.push(ExternalCar {
                key: CarKey(2),
                mode: if g.driving{CarMode::Other}else{CarMode::Loose},
                h: g.car.h,
                length: g.car.dimensions().length,
                working: g.car.working,
                bin_round: g.car.bin_round,
            });
        }
        for body in &self.external_bodies {
            self.external.push(ExternalCar {
                key: CarKey(match body.key {
                    BodyKey::Foreground => 2,
                    BodyKey::City(id) => id.encoded(),
                }),
                mode: if body.player || body.emergency{CarMode::Other}else{CarMode::Loose},
                h: body.h,
                length: body.length,
                working: body.working,
                bin_round: body.bin_round,
            });
        }
        let snapshot = &self.snapshot;
        let parked=&self.parking_frozen;
        let trams=&self.tram_obstacles;
        let mut near = |p, r, out: &mut ObstacleBuffer| snapshot.visit_combined(parked,p,r,&mut |c|{
            if c.value.kind==ObstacleKind::Tram {
                // Insertion order survives the spatial sort. Each seven
                // points run tail to nose along one frozen section.
                if let Some(i)=(c.order as usize).checked_sub(tram_start).filter(|&i|i<trams.len()) {
                    let section=&trams[i/7*7..][..7];
                    return out.push_rail(c.value,[section[6].x-section[0].x,section[6].y-section[0].y]);
                }
            }
            out.push(c.value)
        });
        let parked_car=|key|parked.frames().iter().find_map(|f|f.car(key));
        let signal_time = self.signals.take_time();
        let mut signal_queries = signals::Queries::default();
        let mut signal_query = |route: &sop_core::routing::Route, front, speed, reckless| {
            let source = self
                .signals
                .source
                .as_ref()
                .ok_or(NetworkError::Invalid("native signal table unavailable"))?;
            let time =
                signal_time.ok_or(NetworkError::Invalid("native signal clock unavailable"))?;
            let result = source
                .catalogue()
                .ahead(graph, route, front, speed, time, reckless)?;
            signal_queries.add(result);
            Ok(result)
        };
        let returning = self.tram_return;
        let courses = &self.tram_courses;
        let mut rail_queue=|driver:&traffic::Agent, light|{
            let gate = rail_queue::wait_at(driver,light,world,snapshot,parked,trams,courses)?;
            let gap = returning.and_then(|strip| rail_queue::return_gap(strip, driver));
            Ok(entry::with_hold(gate, gap))
        };
        let lights=self.signals.source.is_some();
        let mut inputs = ControllerInputs {
            near: &mut near,
            parked_cars:Some(&parked_car), external_cars: &self.external,
            emergencies: &self.emergencies,
            signals: if self.tram_memory.is_some() {
                SignalProvider::Street{
                    lights:if lights{Some(&mut signal_query)}else{None},
                    rail_queue:&mut rail_queue,
                    rail_aim:&|a, point, tangent, right| rail_queue::running_line(a,point,tangent,right,world),
                }
            }else if lights{
                SignalProvider::Driver(&mut signal_query)
            }else{
                SignalProvider::Absent
            },
        };
        for a in self.traffic.agents() {
            let v = a.vehicle();
            let c = &v.car;
            if ![c.x, c.y].into_iter().all(f64::is_finite) {
                return Err(NetworkError::Invalid("native honk origin"));
            }
            match c.kind() {
                VehicleKind::FourWheel(class) => self.honk_origins.push(HonkOrigin {
                    id: v.id(),
                    x: c.x,
                    y: c.y,
                    class,
                }),
                VehicleKind::TwoWheel(kind) => {
                    if self.cycle_honk_origins.len() == self.limits.agents {
                        return Err(NetworkError::Limit("native mounted rider preview"));
                    }
                    self.cycle_honk_origins.push(CycleHonkOrigin {
                        id: v.id(),
                        x: c.x,
                        y: c.y,
                        kind,
                    });
                }
            }
        }
        let movers=&self.r2_movers;
        let mut external=|a:&traffic::Agent|movers.frame.is_some_and(|(epoch,sequence)|a.vehicle().car.external_motion.is_some_and(|m|m.owner==epoch&&m.sequence==sequence)&&movers.keys.contains(&Some(a.vehicle().id())));
        // A booked cab can still be hundreds of metres away from the queue
        // at the pickup. Observe the actual controller pass at the player too.
        let sequence = self.steps;
        let world_step = self.trace_world_step;
        // Optional scripted service observations. Read the actual decision at
        // most once per simulated second, without a second controller solve.
        let road_trace = sequence.is_multiple_of(60)
            && tracing::enabled!(target:"sop_native::tram_lookout", tracing::Level::DEBUG);
        let origin = (road_trace || world_step.is_some()).then(|| frame.actor());
        let observe = |a: &traffic::Agent, decision: traffic::SpeedDecision| {
            let Some([px,py]) = origin else { return };
            let vehicle = a.vehicle();
            let c = &vehicle.car;
            let range = (c.x-px).hypot(c.y-py);
            // The actor is near the middle of a staffed 15T. A driver
            // leaving one section free beyond the cab can already be
            // outside 30 m. Sample that second ring less often so the
            // whole service still fits in the diagnostic log.
            if road_trace && (range <= 30. || (range <= 56. && sequence.is_multiple_of(180)))
                && (decision.target < 1. || c.speed() < 1.)
            {
                tracing::debug!(target:"sop_native::tram_lookout", sequence, clock=frame.clock,
                    slot=vehicle.id().slot(), id=?vehicle.id(), x=c.x, y=c.y, h=c.h, speed=c.speed(),
                    edge=%a.route().head().raw().id, station=a.route().station(),
                    turn=?a.route().legs()[0].turn(), kind=?c.kind(), scheduled_bus=a.bus().is_some(),
                    intent=?a.motion_intent(), queue=?a.queue_observation(), ?decision, "slow road user");
            }
            if world_step.is_some() && (a.taxi_order().is_some() || range <= 12.) {
                tracing::debug!(target:"sop_native::queue", ?world_step, sequence, id=?vehicle.id(),
                    x=c.x, y=c.y, speed=c.speed(), edge=%a.route().head().raw().id,
                    station=a.route().station(), queue=?a.queue_observation(), ?decision, "traffic request");
            }
        };
        let trace = road_trace || (world_step.is_some()
            && tracing::enabled!(target:"sop_native::queue", tracing::Level::DEBUG));
        for event in self.traffic.update_observed(
            graph, frame.dt, &mut inputs, random, &mut admitted, &mut external,
            trace.then_some(&observe),
        )?
        {
            self.events.push(Event::Controller(*event));
            if let TrafficEvent::Retired { actor } = *event {
                if !self.retired_mask.contains(&actor)&&self.retired_mask.len()==self.retired_limit{return Err(NetworkError::Limit("native retired full-ID witnesses"));}
                self.retired_mask.insert(actor);
            }
        }
        self.signals.queries = signal_queries;
        self.traffic.track_support_guarded(world, &mut admitted)?;
        self.steps += 1;
        let mut receipt = Receipt {
            updated: true,
            ..Default::default()
        };
        if self.defer_population {
            self.pending_population = Some(population::Meta::new(graph, frame, self.steps));
            return Ok(receipt);
        }
        self.advance_population(graph, world, frame, random, ready, &mut receipt, |_, _| {
            Ok(())
        })?;
        if !defer_extract {
            self.extract(world)?;
        }
        Ok(receipt)
    }
    fn recycle(
        &mut self,
        id: CityActorId,
        reason: Recycle,
        receipt: &mut Receipt,
        on_retired:&mut dyn FnMut(CityVehicle)->Result<(),NetworkError>,
    ) -> Result<(), NetworkError> {
        self.event(Event::Recycled { actor: id, reason })?;
        on_retired(
            self.traffic
                .detach(id)
                .ok_or(NetworkError::Invalid("native traffic recycled identity"))?,
        )?;
        receipt.recycled += 1;
        Ok(())
    }
    fn event(&mut self, event: Event) -> Result<(), NetworkError> {
        if self.events.len() >= self.limits.events {
            return Err(NetworkError::Limit("native traffic frame events"));
        }
        self.events.push(event);
        if let Event::Recycled { actor, .. } = event {
            if !self.retired_mask.contains(&actor)&&self.retired_mask.len()==self.retired_limit{return Err(NetworkError::Limit("native retired full-ID witnesses"));}
            self.retired_mask.insert(actor);
        }
        Ok(())
    }
    fn continue_batch(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut Readiness<'_>,
        receipt: &mut Receipt,
    ) -> Result<(), NetworkError> {
        let Some(mut batch) = self.batch.take() else {
            return Ok(());
        };
        let [x, y] = match (&frame.edges, &batch.kind) {
            (Candidates::Constructor(_, at), BatchKind::Initial) => *at,
            _ => frame.actor(),
        };
        // main.ts builds one weighted sampler per uninterrupted initial or
        // refill loop. Never carry a spent sampler into another live frame:
        // the next query may have a different ordered road cohort.
        let mut reusable: Option<Box<Selection>> = None;
        let constructor = matches!(batch.kind, BatchKind::Initial) && matches!(frame.edges, Candidates::Constructor(..));
        while batch.remaining > 0 {
            if matches!(batch.kind, BatchKind::Refill)
                && self.agents().len() >= self.wanted
                && self.pending.is_none()
            {
                break;
            }
            let candidate = if let Some(pending) = self.pending.take() {
                // A missing tile or body can defer publication. Recheck
                // the same choice against newly visible rails and the
                // current tram positions without rerolling its attempt.
                if !self.rail_start_allowed(&pending.candidate, world)? {
                    batch.remaining -= 1;
                    if matches!(batch.kind, BatchKind::Refill) {
                        break;
                    }
                    continue;
                }
                pending.candidate
            } else {
                let resumed_probe = batch.selection.is_some();
                if let Some(mut selection) = reusable.take() {
                    selection.cursor = if constructor {
                        traffic::SpawnCursor::initial(graph, &selection.sampler)
                    } else {
                        traffic::SpawnCursor::new(graph, &selection.sampler)
                    };
                    batch.selection = Some(selection);
                } else if !resumed_probe {
                    let sampler=SpawnSampler::new(
                        graph,
                        frame.edges.load(graph.budget().limits().candidates)?,
                        SpawnKind::Ordinary,
                    )?;
                    let cursor = if constructor {
                        traffic::SpawnCursor::initial(graph, &sampler)
                    } else {
                        traffic::SpawnCursor::new(graph, &sampler)
                    };
                    batch.selection=Some(Box::new(Selection{sampler,cursor,point:None}));
                }
                let mut avoid = |p: [f64; 2], _: &DriveEdge, _| {
                    if matches!(batch.kind, BatchKind::Refill) && !(frame.offscreen)(p[0], p[1]) {
                        return Ok(Some(false));
                    }
                    let d = distance(p[0] - x, p[1] - y);
                    if d <= if matches!(batch.kind, BatchKind::Initial) {
                        25.
                    } else {
                        40.
                    } || d >= LIFE_RADIUS {return Ok(Some(false));}
                    Ok(birth_allowed(world,p))
                };
                let selection=batch.selection.as_mut().unwrap();
                match self.traffic.advance_candidate_if(
                    graph, &selection.sampler, &mut selection.cursor, random, &mut avoid,
                    |route, kind| traffic::rail_crossing::passage::can_start(
                        route, kind, world, &self.tram_obstacles, &self.tram_courses,
                    ),
                )? {
                    traffic::SpawnProgress::Ready(candidate)=>{
                        reusable = batch.selection.take().filter(|_| !resumed_probe);
                        candidate
                    },
                    traffic::SpawnProgress::Waiting(point)=>{selection.point=Some(point);self.batch=Some(batch);return Ok(());},
                    traffic::SpawnProgress::Empty=>{
                        reusable = batch.selection.take().filter(|_| !resumed_probe);
                        batch.remaining -= 1;
                        if matches!(batch.kind, BatchKind::Refill) {break;}
                        continue;
                    }
                }
            };
            let p = candidate.edge().path().at(candidate.station());
            if !traffic_footprint_ready_at(world, [p.x, p.y]) {
                self.pending = Some(Pending {
                    candidate,
                    gate: None,
                });
                self.batch = Some(batch);
                return Ok(());
            }
            if world.grid_at(p.x,p.y)==255 {
                return Err(NetworkError::Invalid("selected traffic Source avoidance changed after readiness"));
            }
            if let Readiness::Vehicles{support:Some(support),..}=ready
                && !support([[p.x-8.,p.y-8.],[p.x+8.,p.y+8.]]){
                self.pending=Some(Pending{candidate,gate:None});
                self.batch=Some(batch);return Ok(());
            }
            // A car consumes one PRIMARY lease. Rider identities belong to the
            // separate Crowd pool only at an actual contact callback; a visual
            // or future-ejection preview cannot suppress this Source constructor.
            let outcome = if self.ids.available() == 0 {
                SpawnOutcome::Blocked { candidate, gate: AdmissionGate::ActorCapacity }
            } else {
                match ready {
                    Readiness::Legacy(ready) => {
                        self.traffic.admit(graph, candidate, ready, random)?
                    }
                    Readiness::Vehicles { admission, ready, .. } => {
                        self.traffic.admit_vehicle(
                            graph,
                            candidate,
                            ready,
                            random,
                            admission.wardrobe,
                        )?
                    }
                }
            };
            match outcome {
                SpawnOutcome::Spawned(id) => {
                    self.event(Event::Spawned(id))?;
                    receipt.spawned += 1;
                    batch.remaining -= 1;
                }
                SpawnOutcome::Blocked { candidate, gate } => {
                    self.pending = Some(Pending {
                        candidate,
                        gate: Some(gate),
                    });
                    self.batch = Some(batch);
                    return Ok(());
                }
                SpawnOutcome::Empty => {
                    return Err(NetworkError::Invalid("native traffic empty admission"));
                }
            }
        }
        Ok(())
    }
    pub(crate) fn four_pose(v:&sop_core::traffic::CityVehicle,class:FourWheelClass,height:f64,color:[f32;4],transform:Transform)->Pose{
        let c=&v.car;
        Pose {
        id: v.id(),
        class,
        paint: [color[0],color[1],color[2],if c.burnt==Some(true){2.}else{1.}],
        x: c.x,
        y: c.y,
        h: c.h,
        height,
        level: v.support.level,
        vx: c.vx,
        vy: c.vy,
        braking: c.braking,
        angular_velocity: c.w,
        loose: false,
        seated_after_crash:v.crashed_driver(),
        broken: c.damage_state().map_or(0, |d| d.broken()),
        wheel_picture: WheelPicture::from_car(c),
        transform,
    }
    }
    fn extract(&mut self, world: &impl Ground) -> Result<(), NetworkError> {
        self.extract_picture(world,false)
    }
    fn begin_picture(&mut self, count: usize) -> Result<(), NetworkError> {
        if count > self.limits.agents {
            return Err(NetworkError::Limit("native traffic picture actors"));
        }
        // Only the spare is disposable. Release it before growing, so the
        // live and staged pictures always fit the original two-bank quote.
        self.next_poses.clear();
        if self.next_poses.capacity() < count {
            self.next_poses = Vec::new();
            let target = count.next_power_of_two().min(self.limits.agents);
            self.next_poses.try_reserve_exact(target)
                .map_err(|_| NetworkError::Limit("native traffic picture allocation"))?;
            if self.next_poses.capacity() > self.limits.agents {
                return Err(NetworkError::Limit("native traffic picture capacity"));
            }
        }
        Ok(())
    }
    fn extract_picture(&mut self, world: &impl Ground, staged:bool) -> Result<(), NetworkError> {
        let mut cursor=0;
        if !staged { self.begin_picture(self.traffic.agents().len())?; }
        for (index, a) in self.traffic.agents().iter().enumerate() {
            let v = a.vehicle();
            let c = &v.car;
            let height = v
                .support
                .height
                .filter(|h| h.is_finite())
                .ok_or(NetworkError::Invalid("native traffic support height"))?;
            let slot=if let Some(slot)=self.paint_slots.get(&v.id()){*slot}else{
                if self.paint_slots.len()==1024{self.paint_slots.retain(|id,slot|{let keep=self.traffic.agents().iter().any(|a|a.vehicle().id()==*id);if !keep{self.paint_cache[*slot]=None;}keep});}
                let slot=self.paint_cache.iter().position(Option::is_none).ok_or(NetworkError::Limit("Traffic actual picture car union"))?;self.paint_slots.insert(v.id(),slot);slot
            };
            let cached=&mut self.paint_cache[slot];
            if staged && let VehicleKind::FourWheel(class) = c.kind() {
                let p=self.next_poses.get(cursor).filter(|p|p.id==v.id()&&p.class==class)
                    .ok_or(NetworkError::Invalid("traffic picture changed during admission"))?;
                // Cache stores the underlying paint, independent of burnt alpha.
                *cached=Some((p.id,[p.paint[0],p.paint[1],p.paint[2],1.],p.transform));
                cursor+=1;
                continue;
            }
            let color = if let Some((id, color, _)) = *cached
                && id == v.id()
            {
                color
            } else {
                paint(v.paint())?
            };
            let transform = if held(&self.held_mask, v.id()) && !self.refuse_birth.as_ref().is_some_and(|birth| birth.id == v.id()) && !self.police_birth.as_ref().is_some_and(|birth|birth.id==v.id()) {
                cached
                    .filter(|(id, _, _)| *id == v.id())
                    .map(|(_, _, pose)| pose)
                    .ok_or(NetworkError::Invalid("held traffic transform unavailable"))?
            } else if staged {
                // Four-wheelers used the staged packet above. Lean may have
                // changed since preflight for a two-wheeler, so recheck its key.
                picture_transform(&mut self.ground_fits[index], self.picture,
                    &mut self.reused_ground_fits, v, world)
                    .map_err(|_| NetworkError::Invalid("native traffic body transform"))?
            } else {
                presentation::car_transform(c, &v.support, world)
                    .map_err(|_| NetworkError::Invalid("native traffic body transform"))?
            };
            *cached = Some((v.id(), color, transform));
            match c.kind() {
                VehicleKind::TwoWheel(_) => {}
                VehicleKind::FourWheel(class) => self.next_poses.push(Self::four_pose(v,class,height,color,transform)),
            }
        }
        if staged && cursor!=self.next_poses.len(){
            return Err(NetworkError::Invalid("unconsumed traffic picture"));
        }
        std::mem::swap(&mut self.poses, &mut self.next_poses);
        Ok(())
    }
    /// Only after presentation_ready in the same exclusive bridge call.
    /// Two-wheel lean and rider animation are sampled after the cycle clock.
    pub(crate) fn publish_ready_poses(&mut self,world:&impl Ground)->Result<(),NetworkError>{
        let result=self.extract_picture(world,true);
        self.latch(result)
    }
    pub fn refresh_poses(&mut self, world: &impl Ground) -> Result<(), NetworkError> {
        let result = self.extract(world);
        self.latch(result)
    }
    // Only the live host can attest to the whole support generation. Other
    // callers (including staging worlds) always use the supplied Ground.
    pub(crate) fn with_picture_ground<T>(&mut self, revision: Option<(u32, u64)>,
        f: impl FnOnce(&mut Self) -> T) -> T {
        let prior = std::mem::replace(&mut self.picture.revision, revision);
        let result = f(self);
        self.picture.revision = prior;
        result
    }
    /// Set by the live host before each picture; see `PictureGround::paused`.
    pub(crate) fn picture_paused(&mut self, paused: bool) { self.picture.paused = paused; }

    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn picture_ground(&self) -> Option<(u32, u64)> {
        self.picture.revision
    }

    // Traffic fills the front of the prepaid fit bank. Loose bodies use
    // its tail in reverse order, independent of changes in traffic count.
    // A reduced-capacity bank simply surveys any overflow as before.
    pub(crate) fn loose_picture_transform(
        &mut self, index: usize, v: &CityVehicle, world: &impl Ground,
    ) -> Result<Transform, presentation::ExtractError> {
        let spare = &mut self.ground_fits[self.traffic.agents().len()..];
        let Some(fit) = spare.iter_mut().rev().nth(index) else {
            return presentation::car_transform(&v.car, &v.support, world);
        };
        picture_transform(fit, self.picture, &mut self.reused_ground_fits, v, world)
    }

    /// Presentation-only preflight. False means precisely an unavailable
    /// car_transform support query, never a gameplay hold or invalid body.
    /// Scan all agents so an unavailable one cannot hide an invalid peer.
    #[allow(dead_code, reason = "Host adopts presentation guard separately")]
    pub(crate) fn presentation_ready(&mut self, world: &impl Ground) -> Result<bool, NetworkError> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let result = (|| {
            // The spare picture buffer is exclusively borrowed until the
            // bridge either cancels or publishes this frame. Keep scanning
            // after missing support to expose failures on later actors.
            self.begin_picture(self.traffic.agents().len())?;
            let mut ready = true;
            for (fit, a) in self.ground_fits.iter_mut().zip(self.traffic.agents()) {
                let v = a.vehicle();
                let c = &v.car;
                let height = v.support.height.filter(|h|h.is_finite())
                    .ok_or(NetworkError::Invalid("native traffic support height"))?;
                let cached = self.paint_slots.get(&v.id()).and_then(|i|self.paint_cache.get(*i))
                    .and_then(|cached| *cached).filter(|(id, _, _)| *id == v.id());
                let transform = if held(&self.held_mask, v.id()) && !self.refuse_birth.as_ref().is_some_and(|birth| birth.id == v.id()) && !self.police_birth.as_ref().is_some_and(|birth|birth.id==v.id()) {
                    cached.ok_or(NetworkError::Invalid("held traffic transform unavailable"))?.2
                } else {
                    match picture_transform(fit, self.picture, &mut self.reused_ground_fits, v, world) {
                        Ok(t) => t,
                        Err(presentation::ExtractError::Unready) => { ready=false; continue; }
                        Err(_) => return Err(NetworkError::Invalid("native traffic body transform")),
                    }
                };
                if ready && let VehicleKind::FourWheel(class) = c.kind() {
                    let color = match cached { Some((_,color,_))=>color, None=>paint(v.paint())? };
                    self.next_poses.push(Self::four_pose(v,class,height,color,transform));
                }
            }
            if !ready { self.next_poses.clear(); }
            Ok(ready)
        })();
        self.latch(result)
    }
    pub(crate) const fn r2_mover_reservation_bytes()->usize{R2Movers::bytes()}
    pub fn scratch_bytes(&self) -> usize {
        self._paint_slot_memory.bytes()+self.bus_navigation.as_ref().map_or(0,|b|b.bytes())+Self::r2_mover_reservation_bytes()+self.tram_bytes()+(self.funicular_obstacles.capacity()+self.pieces.capacity())*std::mem::size_of::<Obstacle>()
            + self.snapshot.circles.capacity()*std::mem::size_of::<Circle>()
            + (self.poses.capacity() + self.next_poses.capacity()) * std::mem::size_of::<Pose>()
            + self.events.capacity() * std::mem::size_of::<Event>()
            + self.retire.capacity() * std::mem::size_of::<(CityActorId, Recycle)>()
            + self.paint_cache.capacity()
                * std::mem::size_of::<Option<(CityActorId, [f32; 4], Transform)>>()
            + self.held_actors.capacity() * std::mem::size_of::<CityActorId>()
            + self.held_mask.capacity()*std::mem::size_of::<Option<CityActorId>>()
            + (self.retired_mask.capacity()*8).div_ceil(7).next_power_of_two()*(std::mem::size_of::<CityActorId>()+1)+32
            + self.honk_origins.capacity() * std::mem::size_of::<HonkOrigin>()
            + self.cycle_honk_origins.capacity() * std::mem::size_of::<CycleHonkOrigin>()
            + (self.external_mask.capacity()*8).div_ceil(7).next_power_of_two()*(std::mem::size_of::<CityActorId>()+1)+32
            + self.external_bodies.capacity() * std::mem::size_of::<ExternalBody>()
            + self.people.capacity() * std::mem::size_of::<PersonObstacle>()
            + self.emergencies.capacity()*std::mem::size_of::<Emergency>()
            + self.external.capacity() * std::mem::size_of::<ExternalCar>()
            + self.query.borrow().retained_bytes()
            + self.parking_sources.capacity()*std::mem::size_of::<std::sync::Arc<parked_queries::Bank>>()
            + self.parking_frozen.capacity()*std::mem::size_of::<parked_queries::Frame>()
    }
    pub fn status(&self) -> serde_json::Value {
        // Explicit status/capture only, bounded by the existing 1024-agent cap.
        // Profile support does NOT certify vacancy, support or GPU readiness.
        let profiles: Vec<_> = self
            .agents()
            .iter()
            .map(|a| {
                let v = a.vehicle();
                let p = v.car.four_wheel();
                serde_json::json!({
                    "id":v.id(),
                    "class":p.map(|p|p.class),
                    "body_style":p.map(|p|p.body_style),
                    "variant":p.and_then(|p|p.variant.as_ref()),
                    "supported_player_four_wheel":CityVehicle::supported_player_four_wheel(&v.car),
                    "entry_geometry":v.car.interaction_geometry,"pavement_driver":v.pavement_driver(),"on_pavement":a.on_pavement(),
                })
            })
            .collect();
        serde_json::json!({"parked_query_credit":self.parked_query_credit_bytes(),"profile":"native_known_actors","missing":["signals","scheduled_buses","full_crowd_population","trams","responders","furniture"],
            "profiles":profiles,"signals":self.signal_status(),"retired_source_ids":self.retired_mask,"original_removal":self.original_removal,
            "people_snapshot":self.people.len(),"emergency_snapshot":self.emergencies.len(),"cycles":self.mounted_riders(),"mounted_riders":self.mounted_riders(),
            "initialized":self.initialized,"active":self.agents().len(),"wanted":self.wanted,"initial_requested":self.initial_requested,
            "initial_complete":self.initialized && !self.initial_cancelled && !self.batch.as_ref().is_some_and(|b|matches!(b.kind,BatchKind::Initial)),
            "initial_cancelled":self.initial_cancelled,"arrival_population_cancelled":self.arrival_population_cancelled,
            "remaining_attempts":self.batch.as_ref().map(|b|b.remaining),"pending":self.pending.as_ref().map(|p|serde_json::json!({"kind":p.candidate.kind(),"courier":p.candidate.courier(),"gate":p.gate.map_or("Ground".to_owned(),|g|format!("{g:?}")),"station":p.candidate.station(),"edge":p.candidate.edge().serial()})).or_else(|| {
                let (edge, station, kind) = self.batch.as_ref()?.selection.as_ref()?.cursor.ground_probe()?;
                Some(serde_json::json!({"kind":kind,"gate":"Ground","station":station,"edge":edge.serial(),"phase":"probe"}))
            }),
            "country_share":self.country_share,"life_t":self.life_t,"spawn_t":self.spawn_t,"steps":self.steps,"life_rounds":self.life_rounds,"refill_rounds":self.refill_rounds,
            "held_actors":self.held_actors,"held_count":self.held_actors.len(),"held_reason":(!self.held_actors.is_empty()).then_some("ground readiness"),
            "held_circles":self.snapshot.circles.iter().filter(|c|c.value.car_key.is_some_and(|k|held_key(&self.held_mask,k))).count(),
            "held_snapshot_moving":self.snapshot.circles.iter().filter(|c|c.value.car_key.is_some_and(|k|held_key(&self.held_mask,k))&&(c.value.vx!=0.||c.value.vy!=0.)).count(),
            "circles":self.snapshot.circles.len(),"piece_circles":self.pieces.len(),"tram_circles":self.tram_obstacles.len(),"tram_cpu_bytes":self.tram_bytes(),"scratch_bytes":self.scratch_bytes(),
            "fault":self.fault.map(|e|format!("{e:?}"))})
    }
}
fn held(mask: &[Option<CityActorId>], id: CityActorId) -> bool {
    mask.binary_search_by_key(&id.encoded(),|id|id.map_or(0,CityActorId::encoded)).is_ok()
}
fn held_key(mask: &[Option<CityActorId>], key: CarKey) -> bool {
    mask.binary_search_by_key(&key.0,|id|id.map_or(0,CityActorId::encoded)).is_ok()
}
/// A service operator can wait for an indexed owner, but not a permanent
/// map gap. Use the same nine positions as native_car::readiness before
/// publishing a new chassis. Never retire an existing vehicle here.
pub(crate) fn birth_outside_map(world: &impl Ground, car: &Car) -> Result<bool, NetworkError> {
    let [[x0,y0],[x1,y1]]=sop_core::play::native_car::readiness_region(car, 1. / 60.)
        .map_err(|_| NetworkError::Invalid("service chassis envelope"))?;
    Ok([x0, car.x, x1].into_iter().any(|x| [y0, car.y, y1].into_iter()
        .any(|y| world.outside_coverage(x, y))))
}

/// The native chassis envelope always includes Traffic's eight-metre square.
/// A successful region query certifies both against the same immutable owner.
/// No memo survives this call. On providers without full region proof keep
/// the two original point surveys, including both radii on long vehicles.
pub(crate) fn traffic_chassis_ready(world: &impl Ground, car: &Car) -> bool {
    use sop_core::play::native_car;
    const DT: f64 = 1. / 60.;
    let Ok(bounds) = native_car::readiness_region(car, DT) else { return false };
    world.ready_region(bounds)
        || traffic_footprint_ready(world, car) && native_car::ready(car, world, DT)
}

/// Before construction only. A missing indexed tile retains the exact random
/// probe. A wall or a permanent gap in required support rejects this attempt
/// within the original Source 40 attempts, without creating an identity.
pub(crate) fn birth_allowed(world:&impl Ground, [x,y]:[f64;2])->Option<bool>{
    if world.ready(x,y) && world.grid_at(x,y)==255{return Some(false)}
    if traffic_footprint_ready_at(world,[x,y]){return Some(true)}
    let absent=[-8.,0.,8.].into_iter().any(|dx|[-8.,0.,8.].into_iter()
        .any(|dy|world.outside_coverage(x+dx,y+dy)));
    absent.then_some(false)
}

pub(crate) fn traffic_footprint_ready(world: &impl Ground, car: &Car) -> bool {
    traffic_footprint_ready_at(world, [car.x, car.y])
}
pub(crate) const TRAFFIC_SUPPORT_HALF: f64 = 8.;
pub(crate) fn traffic_footprint_ready_at(world: &impl Ground, p: [f64; 2]) -> bool {
    let [x, y] = p;
    let h = TRAFFIC_SUPPORT_HALF;
    if world.ready_region([[x - h, y - h], [x + h, y + h]]) { return true; }
    if !world.ready(x, y) {
        return false;
    }
    for dx in [-h, 0., h] {
        for dy in [-h, 0., h] {
            if (dx != 0. || dy != 0.) && !world.ready(x + dx, y + dy) {
                return false;
            }
        }
    }
    true
}
pub(crate) fn population_point(g: &Game, air: Option<[f64; 2]>) -> [f64; 2] {
    if g.driving {
        [g.car.x, g.car.y]
    } else if let Some(point) = air {
        point
    } else {
        [g.walker.x, g.walker.y]
    }
}
fn foreground_ready(w: &impl Ground, g: &Game) -> bool {
    w.ready(g.car.x, g.car.y) && (g.driving || w.ready(g.walker.x, g.walker.y))
}
pub(crate) fn paint(s: &str) -> Result<[f32; 4], NetworkError> {
    let color = sop_render::hatch::HatchAppearance::from_hex(s, 0)
        .map_err(|_| NetworkError::Invalid("native traffic paint"))?
        .linear;
    Ok([color[0], color[1], color[2], 1.])
}

#[cfg(test)]
mod r2_mover_tests {
    use super::*;
    #[test]
    fn chassis_survey_reuses_only_complete_current_coverage() {
        use std::cell::Cell;
        struct Survey {
            complete: Cell<bool>,
            missing: Cell<Option<[f64; 2]>>,
            points: Cell<usize>,
            bounds: Cell<Option<[[f64; 2]; 2]>>,
        }
        impl Ground for Survey {
            fn ready_region(&self, bounds: [[f64; 2]; 2]) -> bool {
                self.bounds.set(Some(bounds));
                self.complete.get() && self.missing.get().is_none()
            }
            fn ready(&self, x: f64, y: f64) -> bool {
                self.points.set(self.points.get() + 1);
                self.missing.get() != Some([x, y])
            }
            fn height(&self, _: f64, _: f64) -> f64 { panic!("no placement") }
            fn solid(&self, _: f64, _: f64) -> bool { panic!("no contact") }
        }
        let world = Survey { complete: Cell::new(true), missing: Cell::new(None),
            points: Cell::new(0), bounds: Cell::new(None) };
        let mut car = Car::new(250., -250., 0.);
        for speed in [0., 18., 240.] {
            car.vx = speed;
            let bounds = sop_core::play::native_car::readiness_region(&car, 1. / 60.).unwrap();
            let radius = bounds[1][0] - car.x;
            assert!(radius >= 8.);
            if speed == 240. { assert!(radius > 8.); }
            world.points.set(0);
            world.complete.set(true);
            world.missing.set(None);
            assert!(traffic_chassis_ready(&world, &car));
            assert_eq!(world.bounds.get(), Some(bounds));
            assert_eq!(world.points.get(), 0);
            world.complete.set(false);
            assert!(traffic_chassis_ready(&world, &car));
            assert_eq!(world.points.get(), 18);
            for [lo, hi] in [[[car.x-8., car.y-8.], [car.x+8., car.y+8.]], bounds] {
                for x in [lo[0], car.x, hi[0]] {
                    for y in [lo[1], car.y, hi[1]] {
                        world.missing.set(Some([x, y]));
                        assert!(!traffic_chassis_ready(&world, &car));
                    }
                }
            }
        }
        world.complete.set(true);
        world.missing.set(None);
        world.bounds.set(None);
        car.vx = f64::NAN;
        assert!(!traffic_chassis_ready(&world, &car));
        assert_eq!(world.bounds.get(), None);
    }

    #[test]
    fn person_slots_preserve_generations_large_namespaces_and_duplicate_errors() {
        let graph = DriveGraph::default();
        let ids = CityIds::new_with_crowd_pool(graph.budget(), 4096, 8).unwrap();
        let crowd = ids.crowd_pool().unwrap();
        let a = ids.allocate().unwrap();
        let b = crowd.allocate().unwrap();
        assert_eq!(a.id().slot() + 4096, b.id().slot());
        let row = |id| PersonObstacle { id, x: 1., y: 2., height: None, vx: 0., vy: 0. };
        let first = row(a.id());
        let second = row(b.id());
        let one = PersonSlots::validate(&ids, &[first]).unwrap();
        assert!(!one.contains(&[first], second.id));
        let pair = [first, second];
        let both = PersonSlots::validate(&ids, &pair).unwrap();
        assert!(both.contains(&pair, first.id) && both.contains(&pair, second.id));
        assert!(matches!(PersonSlots::validate(&ids, &[first, second, first]),
            Err(NetworkError::Invalid("native crowd snapshot"))));
        drop(a);
        let fresh = ids.allocate().unwrap();
        assert_eq!(fresh.id().slot(), first.id.slot());
        assert!(!both.contains(&pair, fresh.id()));
        assert!(matches!(PersonSlots::validate(&ids, &pair),
            Err(NetworkError::Limit("native crowd shared identity slots"))));
        assert!(PersonSlots::validate(&ids, &[row(fresh.id()), second]).is_ok());
    }
    #[test]
    fn rolling_rigid_owner_never_falls_between_snapshot_lists() {
        for active in [false,true] {
            for standing in [false,true] {
                assert_eq!(ExternalBody::query_membership(active,standing,false),(active,standing));
                let pair=ExternalBody::query_membership(active,standing,true);
                assert!(pair.0 || pair.1);
                if active || standing { assert_eq!(pair,(active,standing)); }
                else { assert_eq!(pair,(true,false)); }
            }
        }
    }
    #[test]
    fn source_car_seal_bank_is_heap_paid_and_transactional_on_one_mib_stack(){
        std::thread::Builder::new().name("Traffic-seal-1MiB".into()).stack_size(1024*1024).spawn(||{
            let graph=DriveGraph::default();let budget=graph.budget().clone();let before=budget.usage().bytes;
            let mut bank=R2Movers::new(&graph).unwrap();assert_eq!(budget.usage().bytes-before,R2Movers::bytes());
            assert_eq!((bank.keys.len(),bank.staging.len()),(1024,1024));
            let ids=CityIds::new(&budget,1024).unwrap();let leases=(0..1024).map(|_|ids.allocate().unwrap()).collect::<Vec<_>>();
            let keys=leases.iter().map(|l|l.id()).collect::<Vec<_>>();bank.install(1,7,keys.iter().copied(),|id|Ok(ids.is_live(id))).unwrap();
            assert_eq!(bank.frame,Some((1,7)));assert!(keys.iter().all(|id|bank.keys.contains(&Some(*id))));let saved=bank.keys.to_vec();
            assert_eq!(bank.install(1,8,[keys[0],keys[0]],|_|Ok(true)),Err(NetworkError::Invalid("duplicate external Traffic ID")));
            assert_eq!(bank.frame,Some((1,7)));assert_eq!(&*bank.keys,saved.as_slice());
            assert_eq!(bank.install(1,8,keys.iter().copied(),|id|if id==keys[500]{Err(NetworkError::Invalid("external Traffic readback"))}else{Ok(true)}),Err(NetworkError::Invalid("external Traffic readback")));
            assert_eq!(bank.frame,Some((1,7)));assert_eq!(&*bank.keys,saved.as_slice());
            assert_eq!(bank.install(1,8,keys.iter().copied().chain([keys[0]]),|_|Ok(true)),Err(NetworkError::Limit("external Traffic bodies")));
            assert_eq!(bank.frame,Some((1,7)));assert_eq!(&*bank.keys,saved.as_slice());
            drop((saved,keys,leases,ids));drop(bank);assert_eq!(budget.usage().bytes,before);
            let ids=CityIds::new_with_crowd_pool(&budget,1024,2416).unwrap();
            let traffic=NativeTraffic::new(&graph,ids.clone(),Limits::default()).unwrap();
            assert!(!traffic.police_birth_pending(),"cold Traffic owns no sealed Police publication to release");
            assert!(traffic.wrapper_retained_bytes()<=NativeTraffic::wrapper_preparation_bytes(Limits::default()).unwrap());
            assert!(traffic.scratch_bytes()>traffic.wrapper_retained_bytes(),"Graph-owned indices and full-namespace people remain separately paid");
            assert_eq!(traffic.r2_movers.keys.len(),1024);assert_eq!(traffic.ids.namespace_capacity(),3440);
            eprintln!("actual default Source NativeTraffic header={}B namespace={} constructor Graph={}B",std::mem::size_of::<NativeTraffic>(),traffic.ids.namespace_capacity(),budget.usage().bytes);
            drop((traffic,ids));assert_eq!(budget.usage().bytes,before);
            eprintln!("Traffic seal banks=1024+1024 actual Graph charge={}B header={}B; 1MiB constructor/drop PASS",R2Movers::bytes(),std::mem::size_of::<R2Movers>());
        }).unwrap().join().unwrap();
    }
}

impl AsRef<[sop_core::traffic::Agent]> for NativeTraffic {fn as_ref(&self)->&[sop_core::traffic::Agent]{self.agents()}}
#[cfg(test)]
mod snapshot_tests {
    use super::*;

    #[test]
    fn spare_pictures_grow_without_replacing_the_live_bank() {
        let graph = DriveGraph::default();
        for cap in [129, 513, 1024] {
            let limits = Limits { agents: cap, ..Default::default() };
            let ids = CityIds::new(graph.budget(), 1024).unwrap();
            let mut t = NativeTraffic::new(&graph, ids, limits).unwrap();
            for n in [1, 128, 129, cap, 1, cap] {
                let live = t.poses.as_ptr();
                t.begin_picture(n).unwrap();
                assert_eq!(t.poses.as_ptr(), live);
                assert!((n..=cap).contains(&t.next_poses.capacity()));
                assert!(t.wrapper_retained_bytes() <= NativeTraffic::wrapper_preparation_bytes(limits).unwrap());
                std::mem::swap(&mut t.poses, &mut t.next_poses);
            }
            assert!(t.begin_picture(cap + 1).is_err());
        }
    }

    #[test]
    fn live_snapshot_grows_to_the_full_circle_limit_in_source_order() {
        let graph = DriveGraph::default();
        for cap in [4, 513, 4000, 8192] {
            let limits = Limits { circles: cap, ..Default::default() };
            let mut snapshot = Snapshot::new(limits, &graph);
            let before = graph.budget().usage().bytes;
            let make = |i: usize| Obstacle {
                x: i as f64, y: 1., z: Some(0.), r: 0.4,
                vx: 0., vy: 0., kind: ObstacleKind::Person,
                car_key: None, piece_key: None,
            };
            for i in 0..cap { snapshot.push(make(i)).unwrap(); }
            assert_eq!(snapshot.circles.capacity(), cap);
            assert_eq!(graph.budget().usage().bytes, before);
            assert_eq!(snapshot.push(make(cap)), Err(NetworkError::Limit("native traffic circles")));
            assert!(snapshot.circles.iter().enumerate().all(|(i, c)|
                c.order as usize == i && c.value.x == i as f64 && c.parked_row == u32::MAX
            ));
            let base = snapshot.circles.as_ptr();
            snapshot.circles.clear();
            for i in 0..cap { snapshot.push(make(i)).unwrap(); }
            assert_eq!(snapshot.circles.as_ptr(), base);
        }
    }
}

#[cfg(test)]
mod source_retirement_tests {
 use super::*;
 #[test]
 fn packed_cells_preserve_signed_order_and_motion_pass() {
     let mut last = None;
     for resting in [false, true] {
         for x in [-60_000, -1, 0, 1, 60_000] {
             for y in [-60_000, -1, 0, 1, 60_000] {
                 let key = CellKey::new(resting, [x, y]);
                 assert_eq!(key.coords(), [x, y]);
                 assert_eq!(key.resting(), resting);
                 assert!(last.is_none_or(|previous| previous < key));
                 last = Some(key);
             }
         }
     }
 }
 fn vehicle(graph:&DriveGraph,ids:&CityIds)->CityVehicle{CityVehicle::from_restored_four_wheel(graph.budget(),ids,Car::from_profile(sop_core::vehicle::profile(FourWheelClass::Van,None).unwrap(),0.,0.,0.).unwrap(),Default::default(),"#112233").unwrap()}
 #[test]
 fn walker_circle_returns_on_release_and_never_duplicates_a_rider(){
  let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),4).unwrap();
  let mut traffic=NativeTraffic::new(&graph,ids,Limits{agents:4,..Default::default()}).unwrap();
  assert!(traffic.walker_obstacle(false));
  traffic.set_standing_passenger(true);
  assert!(!traffic.walker_obstacle(false));
  traffic.set_standing_passenger(false);
  assert!(traffic.walker_obstacle(false));
  assert!(!traffic.walker_obstacle(true));
  traffic.taxi_passenger=true;
  assert!(!traffic.walker_obstacle(false));
 }
 #[test]
 fn source_loose_retirement_consumes_old_generation_query_rows_before_reusing_paid_witness(){
  let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),4).unwrap();let mut traffic=NativeTraffic::new(&graph,ids.clone(),Limits{agents:4,..Default::default()}).unwrap();
  let first=vehicle(&graph,&ids);let old=first.id();traffic.snapshot.car(&first.car,BodyKey::City(old),Some(0.),false,true).unwrap();traffic.mark_source_loose_retired(&first).unwrap();assert!(traffic.retired_before_contacts(old));drop(first);
  let second=vehicle(&graph,&ids);let id=second.id();assert_eq!(id.slot(),old.slot());assert_ne!(id.generation(),old.generation());assert!(!traffic.retired_before_contacts(id));
  traffic.snapshot.car(&second.car,BodyKey::City(id),Some(0.),false,true).unwrap();assert!(traffic.snapshot.circles.iter().any(|c|c.body==Some(BodyKey::City(old))));
  traffic.mark_source_loose_retired(&second).unwrap();assert!(traffic.retired_before_contacts(id));assert!(!traffic.snapshot.circles.iter().any(|c|c.body==Some(BodyKey::City(old))));
  let mut count=0;traffic.frozen_cars_near([0.,0.],8.,&mut |_|{count+=1;Ok(())}).unwrap();assert_eq!(count,0,"only authenticated actual retirements are absent from later Source queries");
 }
}
#[cfg(test)]
pub(crate) mod pavement_cache_tests{
    use super::*;
    struct Flat;impl Ground for Flat{fn ready(&self,_:f64,_:f64)->bool{true}fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}}
    #[test]
    fn full_parked_id_uses_paid_compact_picture_hold_and_arrival_slots(){
        parked_arrival(|native,_,_,_| assert_eq!(native.release_agents_for_arrival().unwrap(),1));
    }
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn picture_motion_slot_requires_unheld_published_identity() {
        parked_arrival(|native, _, _, id| {
            assert!(id.slot() >= 1024);
            assert_eq!(native.picture_motion_slot(id), None);
            native.held_mask.clear();
            assert_eq!(native.picture_motion_slot(id), Some(0));
            assert_eq!(native.release_agents_for_arrival().unwrap(), 1);
            assert_eq!(native.picture_motion_slot(id), None);
        });
    }
    pub(crate) fn parked_arrival(release:impl FnOnce(&mut NativeTraffic, &DriveGraph, &CityIds, CityActorId)) {
        let source:serde_json::Value=serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();let mut graph=DriveGraph::default();let _batch=graph.add_batch(serde_json::from_value(source["raws"].clone()).unwrap()).unwrap();let edge=graph.edges().iter().find(|e|e.path().length()>50.).unwrap().clone();let station=10.;let p=edge.path().at(station);let ids=CityIds::new_with_parked_pool(graph.budget(),1024,2416,1).unwrap();let pool=ids.parked_pool().unwrap();let mut count=pool.reserve_capacity(1).unwrap();let(profile,paint)=sop_core::traffic::source_constructor_profile(FourWheelClass::Hatch,&mut||0.5).unwrap();let car=Car::from_profile(profile,p.x+p.ang.sin()*3.,p.y-p.ang.cos()*3.,p.ang).unwrap();let mut support=sop_core::support::Support::default();assert!(support.restore_surface(car.x,car.y,0,0.));let parked=traffic::ParkedCar::from_prepared(&pool,&mut count,car,support,paint).unwrap();let id=parked.id();assert!(id.slot()>=3440);let run=traffic::PavementRun::choose(parked.car(),edge,station,&mut||0.).unwrap().unwrap();let mut native=NativeTraffic::new(&graph,ids.clone(),Default::default()).unwrap();let proof=parked.prepare_activation(graph.budget()).unwrap();let adoption=native.traffic.prepare_pavement(&graph,&pool,id,parked.car(),&run,&mut||0.5).unwrap();let vehicle=parked.activate(proof).unwrap_or_else(|_|panic!("actual parked lease"));native.traffic.adopt_pavement(vehicle,adoption).unwrap();native.extract(&Flat).unwrap();assert_eq!(native.poses()[0].id,id);assert_eq!(native.paint_slots.len(),1);assert_eq!(native.paint_cache.len(),1024);assert!(native._paint_slot_memory.bytes()>0);native.held_mask.push(Some(id));native.held_mask.sort_unstable_by_key(|id|id.map_or(0,CityActorId::encoded));assert!(held(&native.held_mask,id));assert!(held_key(&native.held_mask,CarKey(id.encoded())));let pose=native.poses()[0].transform;native.extract(&Flat).unwrap();assert_eq!(native.poses()[0].transform.render_matrix_f64(),pose.render_matrix_f64());native.initialized=true;
        release(&mut native,&graph,&ids,id);
        assert!(!ids.is_live(id));assert!(native.paint_slots.is_empty());assert!(native.held_mask.is_empty());assert_eq!(ids.active(),0);assert_eq!(pool.active(),0);
    }
}

#[cfg(test)]
mod presentation_tests {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    struct GroundProbe {
        missing: bool,
        gradient: f64,
        samples: Cell<usize>,
    }
    impl Ground for GroundProbe {
        fn ready(&self, _: f64, _: f64) -> bool { !self.missing }
        fn height(&self, x: f64, y: f64) -> f64 {
            self.samples.set(self.samples.get() + 1);
            (x + y) * self.gradient
        }
        fn solid(&self, _: f64, _: f64) -> bool { false }
    }

    #[test]
    #[cfg(not(target_arch="wasm32"))]
    fn flight_life_and_bus_refill_use_the_aircraft_without_moving_the_walker() {
        let graph=DriveGraph::default();
        let ids=CityIds::new(graph.budget(),1024).unwrap();
        let mut traffic=NativeTraffic::new(&graph,ids,Default::default()).unwrap();
        traffic.spawn_t=1.;
        let mut game=Game::default();
        game.driving=false;
        let foot=population_point(&game,None);
        let pilot=[foot[0]+900.,foot[1]+600.];
        let mut frame=Frame{
            game:&game,dt:0.1,clock:0.,
            density:Density{graphics:1.,country:1.,quiet:false},
            edges:Candidates::City(&mut||panic!("no ordinary spawn"),&mut||Ok(Some(1.)),Some(pilot)),
            offscreen:&mut|_,_|true,profile:Profile::NativeKnownActors,
        };
        let calls=Cell::new(0);
        let mut dispatch=|_:&mut Traffic,_:&mut dyn FnMut()->f64,avoid:&mut dyn FnMut(f64,f64)->bool,_:usize,phase:Option<(&CityLife,[f64;2])>| {
            let minimum=if let Some((_,at))=phase {
                assert_eq!(at,pilot);
                25.
            } else {40.};
            assert!(!avoid(foot[0]+70.,foot[1]));
            assert!(!avoid(pilot[0]+minimum,pilot[1]));
            assert!(avoid(pilot[0]+minimum+1.,pilot[1]));
            assert!(!avoid(pilot[0]+330.,pilot[1]));
            calls.set(calls.get()+1);
            Ok(BusRefill::Complete(None))
        };
        let mut callback:Option<&mut BusRefillFn<'_>>=Some(&mut dispatch);
        let mut rng=||panic!("unexpected draw");
        let world=GroundProbe::default();
        assert!(traffic.advance_population_polling(
            &graph,&world,&mut frame,&mut rng,&mut Readiness::Legacy(&mut|_|true),&mut Receipt::default(),
            &mut|_,_,_|Ok(true),&mut callback,&mut|_|panic!("no vehicles"),&mut None,
        ).unwrap());
        assert!(traffic.run_bus_refill(&world,&mut frame,&mut rng,&mut Receipt::default(),&mut callback).unwrap());
        assert_eq!(calls.get(),2);
        frame.edges=Candidates::Ready(&[]);
        assert_eq!(frame.actor(),foot);
    }

    #[test]
    #[cfg(not(target_arch="wasm32"))]
    fn constructor_never_holds_on_a_permanent_corner_or_accepts_a_cold_cell(){
        struct Map{edge:bool,wall:bool}
        impl Ground for Map{
            fn outside_coverage(&self,x:f64,y:f64)->bool{self.edge&&x==8.&&y==8.}
            fn ready(&self,x:f64,y:f64)->bool{x!=8.||y!=8.}
            fn height(&self,_:f64,_:f64)->f64{0.}
            fn solid(&self,_:f64,_:f64)->bool{self.wall}
            fn grid_at(&self,x:f64,y:f64)->u8{assert!(self.ready(x,y));if self.wall{255}else{0}}
        }
        let mut map=Map{edge:false,wall:false};
        assert_eq!(birth_allowed(&map,[0.;2]),None);
        assert_eq!(birth_allowed(&map,[8.;2]),None);
        map.edge=true;
        assert_eq!(birth_allowed(&map,[0.;2]),Some(false));
        assert_eq!(birth_allowed(&map,[8.;2]),Some(false));
        assert_eq!(birth_allowed(&map,[1.;2]),Some(true));
        map.wall=true;
        assert_eq!(birth_allowed(&map,[1.;2]),Some(false));
    }
    #[test]
    fn a_newly_loaded_crossing_cancels_the_waiting_choice_before_the_body_draw() {
        struct Crossing;
        impl Ground for Crossing {
            fn ready(&self, _: f64, _: f64) -> bool {
                true
            }
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
            fn crossing_rail(&self, x: f64, _: f64, _: i32, along: [f64; 2]) -> bool {
                (x - 150.).abs() <= 1.65 && along[0].abs() >= 0.5
            }
        }
        let mut graph = DriveGraph::default();
        let roads = graph
            .add_batch(vec![
                serde_json::from_value(serde_json::json!({
                    "id":"a>b","u":"a","v":"b","hw":"residential","oneway":true,
                    "width":3.75,"lanes":1,"pts":[[100.,0.],[200.,0.]]
                }))
                .unwrap(),
            ])
            .unwrap();
        let ids = CityIds::new(graph.budget(), 1024).unwrap();
        let mut traffic = NativeTraffic::new(&graph, ids, Default::default()).unwrap();
        let sampler = SpawnSampler::new(
            &graph,
            roads.edges().to_vec(),
            SpawnKind::Explicit("hatch".into()),
        )
        .unwrap();
        let game = Game::default();
        let mut frame = Frame {
            game: &game,
            dt: 0.1,
            clock: 0.,
            density: Density {
                graphics: 1.,
                country: 1.,
                quiet: false,
            },
            edges: Candidates::Query(&mut || panic!("no new sampler")),
            offscreen: &mut |_, _| true,
            profile: Profile::NativeKnownActors,
        };
        for kind in [BatchKind::Initial, BatchKind::Refill] {
            let candidate = traffic
                .traffic
                .prepare_candidate(&graph, &sampler, &mut || 0.5, &mut |_, _, _| true)
                .unwrap()
                .unwrap();
            assert!(
                traffic
                    .rail_start_allowed(&candidate, &GroundProbe::default())
                    .unwrap()
            );
            traffic.batch = Some(Batch {
                kind,
                remaining: 1,
                selection: None,
            });
            traffic.pending = Some(Pending {
                candidate,
                gate: None,
            });
            let before = traffic.ids.available();
            traffic
                .continue_batch(
                    &graph,
                    &Crossing,
                    &mut frame,
                    &mut || panic!("no paint draw"),
                    &mut Readiness::Legacy(&mut |_| panic!("no body admission")),
                    &mut Receipt::default(),
                )
                .unwrap();
            assert!(traffic.pending.is_none() && traffic.batch.is_none());
            assert_eq!(traffic.ids.available(), before);
            assert!(traffic.agents().is_empty());
        }
    }

    #[test]
    #[cfg(not(target_arch="wasm32"))]
    fn street_share_waits_before_life_and_stays_fixed_between_rounds() {
        let graph=DriveGraph::default();
        let ids=CityIds::new(graph.budget(),1024).unwrap();
        let mut traffic=NativeTraffic::new(&graph,ids,Default::default()).unwrap();
        traffic.spawn_t=1.;
        let game=Game::default();
        let world=GroundProbe::default();
        let queries=Cell::new(0);
        let life=Cell::new(0);
        let mut share=|| {
            queries.set(queries.get()+1);
            Ok(match queries.get() {1=>None,2=>Some(0.25),_=>Some(1.)})
        };
        let mut frame=Frame{
            game:&game,dt:0.1,clock:0.,
            density:Density{graphics:40./f64::from(traffic::traffic_wanted(0.).unwrap()),country:1.,quiet:false},
            edges:Candidates::City(&mut||panic!("spawn not due"),&mut share,None),
            offscreen:&mut|_,_|false,profile:Profile::NativeKnownActors,
        };
        let mut poll=|owner:&mut NativeTraffic|owner.advance_population_polling(
            &graph,&world,&mut frame,&mut||panic!("demand drew RNG"),
            &mut Readiness::Legacy(&mut|_|true),&mut Receipt::default(),
            &mut|_,_,_|{life.set(life.get()+1);Ok(life.get()!=1)},&mut None,
            &mut|_|panic!("no vehicles"),&mut None,
        ).unwrap();
        assert!(!poll(&mut traffic));
        assert_eq!((life.get(),queries.get()),(0,1));
        assert!(!poll(&mut traffic));
        assert_eq!(traffic.wanted,10);
        assert!(poll(&mut traffic));
        for _ in 0..4 {assert!(poll(&mut traffic));}
        assert_eq!((traffic.wanted,life.get(),queries.get()),(10,2,2));
        for _ in 0..2 {assert!(poll(&mut traffic));}
        assert_eq!((traffic.wanted,life.get(),queries.get()),(40,3,3));
    }

    #[test]
    #[cfg(windows)]
    fn bus_metadata_wait_keeps_live_maintenance_and_the_same_refill() {
        let graph = DriveGraph::default();
        let ids = CityIds::new(graph.budget(), 1024).unwrap();
        let mut traffic = NativeTraffic::new(&graph, ids, Default::default()).unwrap();
        traffic.batch = Some(Batch { kind: BatchKind::Refill, remaining: 10, selection: None });
        traffic.bus_refill_pending = true;
        traffic.spawn_t = 0.25;
        let world = GroundProbe::default();
        let game = Game::default();
        let mut frame = Frame {
            game: &game, dt: 1. / 60., clock: 0.,
            density: Density { graphics: 1., country: 1., quiet: false },
            edges: Candidates::City(&mut || panic!("ordinary draw while a bus is pending"), &mut || Ok(Some(1.)), None),
            offscreen: &mut |_, _| true, profile: Profile::NativeKnownActors,
        };
        let polls = Cell::new(0);
        let mut bus = |_: &mut Traffic, _: &mut dyn FnMut() -> f64, _: &mut dyn FnMut(f64, f64) -> bool,
                       _: usize, phase: Option<(&CityLife, [f64; 2])>| {
            assert!(phase.is_none(), "second dispatch would replace a pending route");
            polls.set(polls.get() + 1);
            Ok(if polls.get() <= 120 { BusRefill::Pending } else { BusRefill::Complete(None) })
        };
        let mut callback: Option<&mut BusRefillFn<'_>> = Some(&mut bus);
        let mut random = || panic!("unexpected redraw of a pending selection");
        let mut times = Vec::new();
        for step in 1..=120 {
            traffic.steps = step;
            assert!(traffic.advance_population_polling(
                &graph, &world, &mut frame, &mut random, &mut Readiness::Legacy(&mut |_| true),
                &mut Receipt::default(), &mut |life, _, _| { times.push(life.sequence()); Ok(true) },
                &mut callback, &mut |_| panic!("no vehicles"), &mut None,
            ).unwrap());
        }
        assert_eq!(times.len(), 4);
        assert!(times.windows(2).all(|pair| (30..=31).contains(&(pair[1] - pair[0]))));
        assert_eq!(polls.get(), 120);
        assert_eq!(traffic.batch.as_ref().unwrap().remaining, 10);
        assert_eq!((traffic.spawn_t, traffic.refill_rounds), (0.25, 0));
        assert!(traffic.run_bus_refill(&world, &mut frame, &mut random, &mut Receipt::default(), &mut callback).unwrap());
        assert!(!traffic.bus_refill_pending);
        assert_eq!(traffic.batch.as_ref().unwrap().remaining, 10);
    }

    #[test]
    fn loose_ground_fit_tail_respects_capacity_identity_support_and_revision() {
        let graph = DriveGraph::default();
        let ids = CityIds::new(graph.budget(), 32).unwrap();
        let mut traffic = NativeTraffic::new(&graph, ids.clone(), Limits {
            agents: 1, ..Default::default()
        }).unwrap();
        let world = GroundProbe::default();
        let bike = || {
            let mut support = sop_core::support::Support::default();
            support.track(&world, 20., 0.);
            CityVehicle::from_restored_cycle(
                graph.budget(), &ids,
                Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 20., 0., 0.).unwrap(),
                support, "#aabbcc",
            ).unwrap()
        };
        let mut first = bike();
        let second = bike();
        let stamp = Some((4, 1));
        let bytes = traffic.scratch_bytes();
        traffic.with_picture_ground(stamp, |t| {
            t.loose_picture_transform(0, &first, &world).unwrap();
            let samples = world.samples.get();
            t.loose_picture_transform(0, &first, &world).unwrap();
            assert_eq!(world.samples.get(), samples);
            // Overflow still surveys the body and cannot displace the fit.
            t.loose_picture_transform(1, &second, &world).unwrap();
            assert_eq!(world.samples.get(), samples + 4);
            t.loose_picture_transform(0, &first, &world).unwrap();
            first.support.grounded = !first.support.grounded;
            t.loose_picture_transform(0, &first, &world).unwrap();
            first.support.grounded = !first.support.grounded;
            t.loose_picture_transform(0, &first, &world).unwrap();
            t.loose_picture_transform(0, &second, &world).unwrap();
            assert_eq!(t.reused_ground_fits, 2);
        });
        let missing = GroundProbe { missing: true, ..Default::default() };
        for revision in [None, Some((4, 2)), Some((5, 1))] {
            assert!(matches!(traffic.with_picture_ground(revision, |t|
                t.loose_picture_transform(0, &second, &missing)),
                Err(presentation::ExtractError::Unready)));
        }
        // Paused, the unmoved bike keeps its drawn pose. A moved one, another
        // one or another scene still has to wait for real ground.
        traffic.picture_paused(true);
        let other = bike();
        for (revision, vehicle, kept) in [(Some((4, 2)), &second, true), (Some((4, 3)), &second, true),
            (Some((5, 1)), &second, false), (None, &second, false), (Some((4, 2)), &other, false)] {
            assert_eq!(traffic.with_picture_ground(revision, |t|
                t.loose_picture_transform(0, vehicle, &missing)).is_ok(), kept, "{revision:?}");
        }
        let mut second = second;
        second.car.x += 0.01;
        assert!(traffic.with_picture_ground(Some((4, 2)), |t| t.loose_picture_transform(0, &second, &missing)).is_err());
        second.car.x = 20.;
        // The returned street is surveyed again instead of trusting the old pose.
        let samples = world.samples.get();
        traffic.with_picture_ground(Some((4, 4)), |t| t.loose_picture_transform(0, &second, &world)).unwrap();
        assert!(world.samples.get() > samples);
        traffic.picture_paused(false);
        assert!(traffic.with_picture_ground(Some((4, 5)), |t| t.loose_picture_transform(0, &second, &missing)).is_err());
        assert_eq!(traffic.scratch_bytes(), bytes);
    }

    #[test]
    fn picture_wait_keeps_last_frame_then_publishes_one_support_sample_set() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
        for kind in ["hatch", "van"] {
            let case = fixture["cases"].as_array().unwrap().iter()
                .find(|c| c["kind"] == kind && c["mode"] == "ordinary").unwrap();
            let mut graph = DriveGraph::default();
            let _batch = graph.add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap()).unwrap();
            let edges = [graph.edges()[0].clone()];
            let ids = CityIds::new(graph.budget(), 1024).unwrap();
            let mut traffic = NativeTraffic::new(&graph, ids, Default::default()).unwrap();
            let mut draws = 0;
            let mut frame = Frame {
                game: &Game::default(),
                dt: 1. / 60.,
                clock: 0.,
                density: Density {
                    graphics: 1. / f64::from(traffic::traffic_wanted(0.).unwrap()),
                    country: 1.,
                    quiet: false,
                },
                edges: Candidates::Ready(&edges),
                offscreen: &mut |_, _| false,
                profile: Profile::NativeKnownActors,
            };
            let flat = GroundProbe::default();
            traffic.initialize(&graph, &flat, &mut frame, &mut || {
                let r = case["random"][draws].as_f64().unwrap_or(0.5);
                draws += 1;
                r
            }, &mut |_| true).unwrap();
            traffic.refresh_poses(&flat).unwrap();
            assert_eq!(traffic.poses().len(), 1);
            let initial = serde_json::to_value(traffic.poses()).unwrap();
            let missing = GroundProbe { missing: true, ..Default::default() };
            assert!(!traffic.presentation_ready(&missing).unwrap());
            assert_eq!(initial, serde_json::to_value(traffic.poses()).unwrap());
            let slope = GroundProbe { gradient: 0.02, ..Default::default() };
            assert!(traffic.presentation_ready(&slope).unwrap());
            let calls = slope.samples.get();
            assert!(calls >= 4);
            assert_eq!(initial, serde_json::to_value(traffic.poses()).unwrap());
            traffic.publish_ready_poses(&slope).unwrap();
            assert_eq!(slope.samples.get(), calls);
            let picture = serde_json::to_value(traffic.poses()).unwrap();
            assert_ne!(picture, initial);
            traffic.refresh_poses(&slope).unwrap();
            assert_eq!(slope.samples.get(), calls * 2);
            for (generation, multiple) in [(1, 3), (1, 3), (2, 4)] {
                assert!(traffic.with_picture_ground(Some((4, generation)), |t| t.presentation_ready(&slope)).unwrap());
                traffic.publish_ready_poses(&slope).unwrap();
                assert_eq!(slope.samples.get(), calls * multiple);
            }
            assert_eq!(traffic.reused_ground_fits, 1);
            assert!(!traffic.with_picture_ground(Some((5, 2)), |t| t.presentation_ready(&missing)).unwrap());
            assert_eq!(picture, serde_json::to_value(traffic.poses()).unwrap());
            // A paused menu still gets a complete picture without the street.
            traffic.picture_paused(true);
            assert!(traffic.with_picture_ground(Some((4, 3)), |t| {
                let ready = t.presentation_ready(&missing).unwrap();
                t.publish_ready_poses(&missing).unwrap();
                ready
            }));
            assert_eq!(picture, serde_json::to_value(traffic.poses()).unwrap());
        }
    }
}
