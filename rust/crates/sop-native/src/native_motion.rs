//! Native/MVP body contacts and loose ownership. This consumes the current real
//! Ground provider, not a fabricated source LiveMotionWorld registry.
#[allow(dead_code,reason="Real Source tram consumer is assembled before admission") ]
#[path="native_motion_trams.rs"]
pub mod trams;
#[path="native_motion_funicular.rs"]
pub mod funicular;

use sop_core::{
    city_identity::CityActorId,
    driving::{
        body_contact::{self, Contact, Role},
        native_coast,
    },
    play::{Game, Ground, native_car},
    presentation::{self, Transform},
    traffic::CityVehicle,
};
#[allow(clippy::duplicate_mod,reason="Exact bounded actor-pair layout shared with standalone native carriers")]
#[path="native_contact_capacity.rs"]
#[allow(dead_code,reason="Same exact local envelope also serves Scene and police CPU carriers")]
mod contact_capacity;
pub const EXTERNAL_CONTACT_CAPACITY:usize=contact_capacity::HOST_CAR_PAIRS;
const _:()=assert!(std::mem::size_of::<Option<CarContact>>()<=contact_capacity::HOST_CONTACT_RECORD_BYTES);
const _:()=assert!(std::mem::size_of::<Option<(CityActorId,[f64;2])>>()<=32);
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
#[path = "native_motion_reservations.rs"]
#[allow(
    dead_code,
    reason = "Player mounting host waits for movement, render and save integration"
)]
mod reservations;
#[path = "native_motion_retirement.rs"]
mod retirement;
#[path="native_motion_scripted.rs"] mod scripted;
#[cfg_attr(test, allow(unused_imports, reason = "Public transition type is not named by every standalone movement carrier"))]
pub use scripted::PreSnapshotReturn;
#[path = "native_motion_shared_bikes.rs"]
#[allow(
    dead_code,
    reason = "Source shared-bike host is installed with its complete rental boundary"
)]
mod shared_bikes;
#[allow(
    unused_imports,
    reason = "Private metadata also follows the actual controlled owner"
)]
pub(crate) use reservations::{ReturnMotionState, ReturnOwner};
#[path = "native_motion_bodies.rs"]
#[allow(
    dead_code,
    reason = "Identity-aware bodies install with the native mounting host"
)]
mod bodies;
#[allow(
    unused_imports,
    reason = "Owned body provider is shared with the mounting host"
)]
pub use bodies::{Body, HostBodies};
#[allow(
    unused_imports,
    reason = "Shared handoff types also serve path-imported legacy harnesses"
)]
pub use reservations::{ControlTransfer, RejectedTransfer, RejectedVehicle, ReturnReservation};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Key {
    Foreground,
    City(CityActorId),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Unready,
    Limit,
    Provider,
    Sequence,
    MissingBody,
    MissingCycleEffects,
    ContactCallback,
    Contact(body_contact::Error),
    Motion(native_car::Error),
}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub loose: usize,
    pub slots: usize,
    pub candidates: usize,
    pub pairs: usize,
    pub events: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            loose: 1024,
            slots: 1024,
            candidates: 1025,
            pairs: 16384,
            events: 4096,
        }
    }
}
/// Bounded retained query result. Source pre-traffic circle membership and
/// insertion order are frozen; candidate Car fields are looked up live below.
pub struct Candidates {
    values: Vec<Key>,
    cap: usize,
}
impl Candidates {
    pub fn push(&mut self, key: Key) -> Result<(), Error> {
        if self.values.len() == self.cap {
            return Err(Error::Limit);
        }
        self.values.push(key);
        Ok(())
    }
}
/// Real source rider side effects, owned outside the car controller. Admission
/// must reserve the required person/visual/bag resources before the same shunt.
pub trait CycleEffects {
    fn begin_external_contacts(&mut self,_stamp:Option<(u64,u64)>)->Result<(),Error>{Ok(())}
    fn end_external_contacts(&mut self)->Result<(),Error>{Ok(())}
    fn preflight(&mut self, key: Key, car: &sop_core::driving::Car) -> Result<(), Error>;
    fn throw_rider(
        &mut self,
        key: Key,
        car: &mut sop_core::driving::Car,
        velocity: [f64; 2],
        hurt: u8,
    ) -> Result<(), Error>;
}
struct NoCycleEffects;
/// Initial external-owned pairs resolve through HostBodies only. Any attempt
/// to reach an unstamped legacy provider is a hard error, never an empty world.
struct NoLegacyAccess;
impl TrafficAccess for NoLegacyAccess {
    fn candidates(&self,_:[f64;2],_:f64,_:&mut Candidates)->Result<(),Error>{Err(Error::Provider)}
    fn vehicle(&self,_:CityActorId)->Option<&CityVehicle>{None}
    fn vehicle_mut(&mut self,_:CityActorId)->Option<&mut CityVehicle>{None}
    fn take_for_shunt(&mut self,_:CityActorId)->Option<CityVehicle>{None}
}
impl CycleEffects for NoCycleEffects {
    fn preflight(&mut self, _: Key, car: &sop_core::driving::Car) -> Result<(), Error> {
        if car.two_wheel().is_some() && car.rider.is_some() {
            Err(Error::MissingCycleEffects)
        } else {
            Ok(())
        }
    }
    fn throw_rider(
        &mut self,
        key: Key,
        car: &mut sop_core::driving::Car,
        velocity: [f64; 2],
        _: u8,
    ) -> Result<(), Error> {
        self.preflight(key, car)?;
        car.tip_cycle(velocity[0], velocity[1])
            .map(|_| ())
            .map_err(Error::Contact)
    }
}
/// Actual Source pair boundaries, not an aggregated/replayed impact stream.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PairPhase { Preflight, Released, Resolved }
#[derive(Clone,Copy,Debug)]
pub struct PairNotice {pub phase:PairPhase,pub a:Key,pub b:Key,pub traffic:bool,pub shunted:bool,pub closing:f64,pub hit:f64}
pub trait TrafficAccess {
    fn retired_before_contacts(&self,_id:CityActorId)->bool{false}
    fn candidates(&self, center: [f64; 2], radius: f64, out: &mut Candidates) -> Result<(), Error>;
    fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle>;
    fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle>;
    fn pair_mut(&mut self,_a:CityActorId,_b:CityActorId)->Option<(&mut sop_core::driving::Car,&mut sop_core::driving::Car)>{None}
    /// Move the existing non-Clone CityVehicle/lease out of Traffic::detach.
    /// Must not allocate, replace its body/model, consume RNG, or retire its ID.
    fn take_for_shunt(&mut self, id: CityActorId) -> Option<CityVehicle>;
}
#[derive(Clone, Copy, Debug)]
pub struct StandingCircle {
    pub body: Key,
    pub point: [f64; 2],
    pub radius: f64,
}
pub struct StandingCircles {
    values: Vec<StandingCircle>,
    cap: usize,
}
impl StandingCircles {
    pub fn push(&mut self, circle: StandingCircle) -> Result<(), Error> {
        if self.values.len() == self.cap {
            return Err(Error::Limit);
        }
        self.values.push(circle);
        Ok(())
    }
}
/// Actual remaining source agent order and raw frozen resting circles. Kept
/// separate so legacy active-only providers cannot masquerade as ready input.
pub trait StandingTrafficAccess: TrafficAccess {
    fn traffic_actors(&self, out: &mut Candidates) -> Result<(), Error>;
    fn resting_circles(
        &self,
        center: [f64; 2],
        radius: f64,
        out: &mut StandingCircles,
    ) -> Result<(), Error>;
}
#[derive(Clone, Copy)]
struct StandingHit {
    actor: CityActorId,
    body: Key,
    pen: f64,
    closing: f64,
}
#[derive(Debug)]
pub struct LooseVehicle {
    vehicle: CityVehicle,
    settled: bool,
    held: bool,
    transform: Option<Transform>,
    active: bool,
    already_advanced: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldReason {
    MotionFootprintUnavailable,
}
impl LooseVehicle {
    pub fn vehicle(&self) -> &CityVehicle {
        &self.vehicle
    }
    pub fn settled(&self) -> bool {
        self.settled
    }
    pub fn held(&self) -> bool {
        self.held
    }
    pub fn hold_reason(&self) -> Option<HoldReason> {
        self.held.then_some(HoldReason::MotionFootprintUnavailable)
    }
    /// Last genuine source plain-car/solver transform. A held actor must use
    /// this value without querying its unavailable ground or creating Physics.
    pub fn retained_transform(&self) -> Option<Transform> {
        self.transform
    }
    pub fn active_this_step(&self) -> bool {
        self.active
    }
}
#[derive(Clone, Copy, Debug)]
pub struct ContactEvent {
    pub a: Key,
    pub b: Key,
    pub contact: Contact,
    /// Present only after the actual same-lease transfer, before resolution.
    pub detached: Option<CityActorId>,
    pub detached_source:Option<CityActorId>,
    /// Source crash() notification occurs before both owned dent mutations.
    pub crash: bool,
    /// Source crash mass is the heavier actual body, not a generic car default.
    pub mass: f64,
    pub kinematic_a: bool,
    pub kinematic_b: bool,
}
/// Genuine external-solver result. This conveys an impulse, never an externally
/// corrected Car pose. Full actor identity and Hatch epoch/sequence bind it.
#[derive(Clone,Copy,Debug)]
#[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Same-Scene dual-body response is opt-in; legacy default keeps its original solver"))]
pub enum ExternalResponse {
    LegacyRelay,
    /// Both real bodies were solved by the same Scene. Gameplay only.
    AlreadySolved,
}
#[derive(Clone,Copy,Debug)]
pub struct ExternalContact {
    pub source: Key,pub other: Key,pub owner:u64,pub sequence:u64,pub contact:Contact,pub impulse:[f64;2],
    pub response: ExternalResponse,
    /// Actual presolve contact-point velocity, not Hatch post-solve speed.
    pub incoming_velocity:[f64;2],
    pub other_velocity:[f64;2],
}
/// Payload of one sealed actual car/car batch. The owner and sequence live
/// once in NativeMotion, while every full source/peer key and f64 value stays.
#[derive(Clone,Copy,Debug)]
pub(crate) struct CarContact {
    pub source:Key,pub other:Key,pub contact:Contact,pub impulse:[f64;2],
    pub response:ExternalResponse,
    pub incoming_velocity:[f64;2],pub other_velocity:[f64;2],
}
impl ExternalContact {
    fn payload(self)->CarContact {
        CarContact{source:self.source,other:self.other,contact:self.contact,impulse:self.impulse,
            response:self.response,incoming_velocity:self.incoming_velocity,other_velocity:self.other_velocity}
    }
}
const _:()={assert!(std::mem::size_of::<ExternalContact>()<=256);};
/// Actual Car.swing notification, copied before any owner replacement.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct DoorShut {
    pub key: Key,
    pub x: f64,
    pub y: f64,
    pub count: u8,
}
pub(crate) fn door_step_ready(car: &sop_core::driving::Car, dt: f64) -> Result<(), Error> {
    if !dt.is_finite() || dt < 0. {
        return Err(Error::Motion(native_car::Error::Invalid));
    }
    if let Some(door) = car.door {
        if door.into_iter().any(|v| !v.is_finite()) {
            return Err(Error::Contact(body_contact::Error::Invalid));
        }
        body_contact::validate(car).map_err(Error::Contact)?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Counters {
    pub external_retired_before_effects:usize,
    pub queries: usize,
    pub candidates: usize,
    pub pairs: usize,
    pub moved: usize,
    pub held: usize,
    pub resumed: usize,
    pub standing_queries: usize,
    pub standing_circles: usize,
    pub standing_hits: usize,
    pub standing_resolved: usize,
    pub standing_work: usize,
}
pub struct NativeMotion {
    external_contacts:Vec<Option<CarContact>>,
    external_scratch:Vec<Option<CarContact>>,
    external_falls:[Option<(CityActorId,[f64;2])>;contact_capacity::ACTORS],
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="R2 contact admission is an opt-in feature; default collision path is unchanged"))]
    last_external:Option<(u64,u64)>,
    loose: Vec<LooseVehicle>,
    indices: Vec<Option<usize>>,
    done: Vec<Option<CityActorId>>,
    seen: Vec<Option<CityActorId>>,
    active: Vec<CityActorId>,
    candidates: Candidates,
    events: Vec<ContactEvent>,
    tram_events:Vec<trams::Contact>,
    last_tram:Option<(Arc<()>,u32,u64)>,
    last_funicular:Option<funicular::Receipt>,
    tram_charge:Option<sop_core::network::GraphMemory>,
    limits: Limits,
    fatal: Option<Error>,
    advanced: bool,
    phase_generation:u64,
    scripted_return:Option<CityActorId>,
    guarded: bool,
    counters: Counters,
    standing: StandingCircles,
    standing_hits: Vec<StandingHit>,
    standing_pending: bool,
    return_slot: Arc<AtomicU64>,
}
impl NativeMotion {
    pub fn new(limits: Limits) -> Result<Self, Error> {
        if limits.loose > 4096
            || limits.slots > 1_048_576
            || limits.loose > limits.slots
            || limits.candidates > 16384
            || limits.events > 65536
            || limits.pairs > 1_048_576
        {
            return Err(Error::Limit);
        }
        fn reserve<T>(n: usize) -> Result<Vec<T>, Error> {
            let mut v = Vec::new();
            v.try_reserve_exact(n).map_err(|_| Error::Limit)?;
            Ok(v)
        }
        let loose = reserve(limits.loose)?;
        let mut indices = reserve(limits.slots)?;
        indices.resize(limits.slots, None);
        let mut done = reserve(limits.slots)?;
        done.resize(limits.slots, None);
        let mut seen = reserve(limits.slots)?;
        seen.resize(limits.slots, None);
        Ok(Self {
            external_contacts:vec![None;32],
            external_scratch:vec![None;32],
            external_falls:[None;contact_capacity::ACTORS],
            last_external:None,
            loose,
            indices,
            done,
            seen,
            active: reserve(limits.loose)?,
            candidates: Candidates {
                values: reserve(limits.candidates)?,
                cap: limits.candidates,
            },
            events: reserve(limits.events)?,
            tram_events:Vec::new(),
            last_tram:None,
            last_funicular:None,
            tram_charge:None,
            limits,
            fatal: None,
            advanced: false,
            phase_generation:0,
            scripted_return:None,
            guarded: false,
            counters: Default::default(),
            standing: StandingCircles {
                values: reserve(8192)?,
                cap: 8192,
            },
            standing_hits: reserve(limits.pairs.min(16384))?,
            standing_pending: false,
            return_slot: Arc::new(AtomicU64::new(0)),
        })
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; standalone four-wheel harness remains compatible"
    )]
    pub fn visit_cycle_cars_mut(
        &mut self,
        visit: &mut impl FnMut(
            CityActorId,
            &mut sop_core::driving::Car,
        ) -> Result<(), sop_core::network::NetworkError>,
    ) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        let result = self
            .loose
            .iter_mut()
            .filter(|v| v.vehicle.car.two_wheel().is_some())
            .try_for_each(|v| {
                visit(v.vehicle.id(), &mut v.vehicle.car).map_err(|_| Error::Provider)
            });
        if let Err(e) = result {
            self.fatal = Some(e);
        }
        result
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; standalone four-wheel harness remains compatible"
    )]
    pub fn mounted_riders(&self) -> usize {
        self.loose
            .iter()
            .filter(|v| v.vehicle.car.two_wheel().is_some() && v.vehicle.car.rider.is_some())
            .count()
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; standalone four-wheel harness remains compatible"
    )]
    pub fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle> {
        self.index(id).map(|i| &self.loose[i].vehicle)
    }
    /// Source render clock, once for each actual loose body in insertion order.
    /// No movement/Physics or world query is performed. Validate all data first.
    #[allow(
        dead_code,
        reason = "Host installs actual loose-door render clock separately"
    )]
    pub fn advance_loose_doors(
        &mut self,
        dt: f64,
        notify: &mut impl FnMut(DoorShut),
    ) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if !dt.is_finite() || dt < 0. {
            return Err(Error::Motion(native_car::Error::Invalid));
        }
        for v in &self.loose {
            door_step_ready(&v.vehicle.car, dt)?;
        }
        for v in &mut self.loose {
            let count = v.vehicle.car.swing_doors(dt);
            if count > 0 {
                notify(DoorShut {
                    key: Key::City(v.vehicle.id()),
                    x: v.vehicle.car.x,
                    y: v.vehicle.car.y,
                    count,
                });
            }
        }
        Ok(())
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; standalone four-wheel harness remains compatible"
    )]
    pub fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle> {
        let i = self.index(id)?;
        Some(&mut self.loose[i].vehicle)
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; standalone four-wheel harness remains compatible"
    )]
    pub fn advance_cycle_presentation(&mut self, dt: f64) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if !dt.is_finite() || dt < 0. {
            return Err(Error::Invalid);
        }
        let result = (|| {
            for v in &mut self.loose {
                if v.vehicle.car.two_wheel().is_some() {
                    v.vehicle
                        .car
                        .advance_cycle_lean(dt)
                        .and_then(|_| v.vehicle.car.advance_cycle_rider(dt, false))
                        .map_err(Error::Contact)?;
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.fatal = Some(e);
        }
        result
    }
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Actual R2 borrowed movement authority; legacy default wrappers stay unchanged"))]
    pub fn vehicles_mut(&mut self)->impl Iterator<Item=&mut CityVehicle>{self.loose.iter_mut().map(|b|&mut b.vehicle)}
    pub fn loose(&self) -> &[LooseVehicle] {
        &self.loose
    }
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="R2 contact admission is an opt-in feature; default collision path is unchanged"))]
    pub fn has_external_contacts(&self)->bool{self.external_contacts.iter().any(Option::is_some)||self.external_falls.iter().any(Option::is_some)}
    /// Only the actual Source retirement consumer calls this. Unrelated solved
    /// pairs retain their exact order and can still be delivered in this phase.
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Actual Source body retirement is an R2 consumer"))]
    pub fn retire_external_body(&mut self,key:Key){
        for c in &mut self.external_contacts{if c.is_some_and(|c|c.source==key||c.other==key){*c=None;self.counters.external_retired_before_effects+=1;}}
        if let Key::City(id)=key{for f in &mut self.external_falls{if f.is_some_and(|(i,_)|i==id){*f=None;self.counters.external_retired_before_effects+=1;}}}
    }
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="R2 contact admission is an opt-in feature; default collision path is unchanged"))]
    pub fn preflight_external_contacts(&self,n:usize)->Result<(),Error>{
        if self.fatal.is_some()||self.has_external_contacts()||self.advanced{return Err(Error::Sequence);}
        if n>self.external_contacts.capacity()||self.limits.events<n||self.loose.len()+self.reserved_returns()+n.min(contact_capacity::HOST_CAR_BODIES)>self.limits.loose{return Err(Error::Limit);}Ok(())
    }
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Initial migrated-pair consumer is opt-in R2"))]
    pub fn prepare_external_capacity(&mut self)->Result<(),Error>{
        if self.has_external_contacts(){return Err(Error::Sequence);}
        if self.external_contacts.capacity()<EXTERNAL_CONTACT_CAPACITY{self.external_contacts.try_reserve_exact(EXTERNAL_CONTACT_CAPACITY-self.external_contacts.len()).map_err(|_|Error::Limit)?;}
        if self.external_contacts.capacity()>EXTERNAL_CONTACT_CAPACITY{return Err(Error::Limit);}
        if self.external_scratch.capacity()<EXTERNAL_CONTACT_CAPACITY{self.external_scratch.try_reserve_exact(EXTERNAL_CONTACT_CAPACITY-self.external_scratch.len()).map_err(|_|Error::Limit)?;}
        if self.external_scratch.capacity()>EXTERNAL_CONTACT_CAPACITY{return Err(Error::Limit);}
        Ok(())
    }
    pub fn initial_external_ready(&self)->bool{
        self.fatal.is_none()&&!self.advanced&&!self.standing_pending&&self.phase_generation==0&&self.loose.is_empty()
    }
    /// The ordinary first Traffic phase initializes its population, without a
    /// legacy movement/contact phase. Consume only actual already-solved hosted
    /// car/two-wheel pairs here. No dt, query, constructor, RNG or cycle aging.
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Initial migrated-pair consumer is opt-in R2"))]
    pub fn finish_initial_external_owned(&mut self,host:&mut impl HostBodies,world:&impl Ground)->Result<(),Error>{
        if !self.initial_external_ready()||!self.has_external_contacts(){return Err(Error::Sequence);}
        let (owner,sequence)=self.last_external.ok_or(Error::Sequence)?;
        for hit in self.external_contacts.iter().flatten(){
            if !matches!(hit.response,ExternalResponse::AlreadySolved){return Err(Error::Provider);}
            for key in [hit.source,hit.other]{
                if !host.keys().contains(&Some(key)){return Err(Error::Provider);}
                let c=host.body(key).ok_or(Error::MissingBody)?.car;
                if c.external_motion.is_none_or(|m|m.owner!=owner||m.sequence!=sequence||m.wheel_count!=if c.two_wheel().is_some(){2}else{4}||!m.valid_wheels()){return Err(Error::Sequence);}
                body_contact::validate(c).map_err(Error::Contact)?;
                if !native_car::ready(c,world,1./60.){return Err(Error::Unready);}
            }
        }
        self.events.clear();self.tram_events.clear();self.counters=Default::default();self.guarded=true;
        for i in 0..self.external_contacts.len(){if let Some(hit)=self.external_contacts[i].take(){
            let circles=host.body(hit.source).ok_or(Error::MissingBody)?.car.collision_circles().map_err(Error::Contact)?;
            self.pair(host,&mut NoLegacyAccess,world,hit.source,hit.other,&circles,&mut NoCycleEffects,Some(hit),&mut|_,_,_,_,_|Ok(()))?;
        }}
        Ok(())
    }
    #[allow(dead_code,reason="Slice-based existing CPU carriers; live R2 streams the identical checked records")]
    pub fn queue_external_contacts(&mut self,owner:u64,sequence:u64,records:&[Option<ExternalContact>])->Result<(),Error>{
        self.queue_external_contacts_iter(owner,sequence,records.iter().copied())
    }
    pub fn queue_external_contacts_iter(&mut self,owner:u64,sequence:u64,records:impl Iterator<Item=Option<ExternalContact>>)->Result<(),Error>{
        self.queue_car_batch(owner,sequence,records.map(|record|match record{
            Some(c) if c.owner!=owner||c.sequence!=sequence=>Err(Error::Invalid),
            Some(c)=>Ok(Some(c.payload())),None=>Ok(None),
        }))
    }
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Live R2 producer supplies unstamped car payloads; legacy carriers retain explicit stamp validation"))]
    pub(crate) fn queue_car_contacts_iter(&mut self,owner:u64,sequence:u64,records:impl Iterator<Item=Option<CarContact>>)->Result<(),Error>{
        self.queue_car_batch(owner,sequence,records.map(Ok))
    }
    fn queue_car_batch(&mut self,owner:u64,sequence:u64,records:impl Iterator<Item=Result<Option<CarContact>,Error>>)->Result<(),Error>{
        if owner==0||sequence==0||self.has_external_contacts()
            ||self.last_external.is_some_and(|(o,s)|o==owner&&s>=sequence){return Err(Error::Sequence);}
        self.external_scratch.clear();
        let staged=(||{
            for record in records {
                let c=record?;
                if let Some(c)=c
                    && (c.other==c.source
                        ||!c.impulse.into_iter().chain(c.incoming_velocity).chain(c.other_velocity).chain(c.contact.point).chain(c.contact.normal).chain([c.contact.hit]).all(f64::is_finite)
                        ||self.external_scratch.iter().flatten().any(|r|(r.source==c.source&&r.other==c.other)||(r.source==c.other&&r.other==c.source))) {return Err(Error::Invalid);}
                if self.external_scratch.len()==self.external_scratch.capacity()||self.external_scratch.len()==self.external_contacts.capacity(){return Err(Error::Limit);}
                self.external_scratch.push(c);
            }
            Ok(())
        })();
        if let Err(error)=staged{self.external_scratch.clear();return Err(error);}
        std::mem::swap(&mut self.external_contacts,&mut self.external_scratch);
        self.external_scratch.clear();
        self.last_external=Some((owner,sequence));Ok(())
    }
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Same-Scene native Bike fall delivery"))]
    pub fn queue_external_falls(&mut self,owner:u64,sequence:u64,falls:impl Iterator<Item=(CityActorId,[f64;2])>)->Result<(),Error>{
        if self.last_external!=Some((owner,sequence))||self.external_falls.iter().any(Option::is_some){return Err(Error::Sequence);}
        let mut next=[None;contact_capacity::ACTORS];for (n,(id,v))in falls.enumerate(){if n==next.len()||!v.into_iter().all(f64::is_finite)||next[..n].iter().flatten().any(|(i,_)|*i==id){return Err(Error::Limit);}next[n]=Some((id,v));}self.external_falls=next;Ok(())
    }
    pub fn events(&self) -> &[ContactEvent] {
        &self.events
    }
    pub fn fatal(&self) -> Option<Error> {
        self.fatal
    }
    pub fn frame_pending(&self) -> bool {
        self.advanced
    }
    pub fn counters(&self) -> Counters {
        self.counters
    }
    pub fn scratch_bytes(&self) -> usize {
        64 + std::mem::size_of_val(&self.last_funicular) + (self.external_contacts.capacity()+self.external_scratch.capacity())*std::mem::size_of::<Option<CarContact>>()
            + self.loose.capacity() * std::mem::size_of::<LooseVehicle>()
            + self.indices.capacity() * std::mem::size_of::<Option<usize>>()
            + (self.done.capacity() + self.seen.capacity())
                * std::mem::size_of::<Option<CityActorId>>()
            + self.active.capacity() * std::mem::size_of::<CityActorId>()
            + self.candidates.values.capacity() * std::mem::size_of::<Key>()
            + self.events.capacity() * std::mem::size_of::<ContactEvent>() + self.tram_events.capacity()*std::mem::size_of::<trams::Contact>()
            + self.standing.values.capacity() * std::mem::size_of::<StandingCircle>()
            + self.standing_hits.capacity() * std::mem::size_of::<StandingHit>()
    }
    fn index(&self, id: CityActorId) -> Option<usize> {
        self.indices
            .get(id.slot() as usize)
            .copied()
            .flatten()
            .filter(|&i| self.loose[i].vehicle.id() == id)
    }
    /// Host calls before advancing Game/Clock/Traffic, so a streaming hold cannot
    /// leave half of the shared actor frame advanced. Stationary settled loose
    /// cars do not require world queries, exactly like the source mover list.
    pub fn ready(&self, ground: &impl Ground, dt: f64) -> bool {
        self.fatal.is_none()
            && dt.is_finite()
            && dt > 0.
            && dt <= 0.05
            && self.loose.iter().all(|v| {
                v.settled && !native_coast::moving(&v.vehicle.car)
                    || native_car::ready(&v.vehicle.car, ground, dt)
            })
    }
    /// Source loose mover phase, after the player and before frozen obstacle
    /// snapshot/Traffic.update. Newly shunted cars join the NEXT mover list.
    #[allow(
        dead_code,
        reason = "All-ready reference API; the bounded-map host uses individual guarded holds"
    )]
    pub fn advance_loose(
        &mut self,
        ground: &impl Ground,
        dt: f64,
        paused: bool,
    ) -> Result<bool, Error> {
        self.advance(ground, dt, paused, false)
    }
    /// NativeKnownActors map-edge policy: one missing loose footprint holds
    /// only that actor. The foreground must gate on its own Game footprint,
    /// never on the strict all-loose ready() above.
    pub fn advance_loose_guarded(
        &mut self,
        ground: &impl Ground,
        dt: f64,
        paused: bool,
    ) -> Result<bool, Error> {
        self.advance(ground, dt, paused, true)
    }
    fn advance(
        &mut self,
        ground: &impl Ground,
        dt: f64,
        paused: bool,
        guarded: bool,
    ) -> Result<bool, Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if paused || dt == 0. {
            return Ok(false);
        }
        if self.advanced {
            return Err(Error::Sequence);
        }
        if !dt.is_finite() || dt < 0. || dt > 0.05 {
            return Err(Error::Invalid);
        }
        if !guarded && !self.ready(ground, dt) {
            return Err(Error::Unready);
        }
        self.phase_generation=self.phase_generation.checked_add(1).ok_or(Error::Limit)?;
        self.consume_scripted_return()?;
        self.active.clear();
        self.standing_pending = false;
        self.events.clear();self.tram_events.clear();
        self.counters = Default::default();
        self.guarded = guarded;
        for v in &mut self.loose {
            let game_active = v.active;
            v.active = false;
            // Invalid stored body state is an error, not a streaming hold.
            if let Err(e) = body_contact::validate(&v.vehicle.car) {
                let e = Error::Contact(e);
                self.fatal = Some(e);
                return Err(e);
            }
            // The one Scene already advanced this same full-ID loose body.
            // Validate its current frame receipt; never run legacy coast or
            // zero its external velocity under a later support hold.
            if let Some(external)=v.vehicle.car.external_motion {
                if self.last_external!=Some((external.owner,external.sequence)) {
                    return Err(Error::Sequence);
                }
                v.already_advanced=false;
                v.held=false;
                v.active=true;
                self.active.push(v.vehicle.id());
                v.transform=Some(presentation::car_transform(&v.vehicle.car,&v.vehicle.support,ground)
                    .map_err(|_|Error::MissingBody)?);
                continue;
            }
            // The final shared Game boarding tick already advanced this same
            // body. Consume its one-step receipt without a second coast clock.
            if std::mem::take(&mut v.already_advanced) {
                v.active = game_active;
                v.held = false;
                if v.active {
                    self.active.push(v.vehicle.id());
                }
                v.transform =
                    match presentation::car_transform(&v.vehicle.car, &v.vehicle.support, ground) {
                        Ok(p) => Some(p),
                        Err(_) => {
                            self.fatal = Some(Error::MissingBody);
                            return Err(Error::MissingBody);
                        }
                    };
                continue;
            }
            if guarded && !native_car::ready(&v.vehicle.car, ground, dt) {
                v.held = true;
                v.vehicle.car.vx = 0.;
                v.vehicle.car.vy = 0.;
                v.vehicle.car.w = 0.;
                v.vehicle.car.braking = true;
                self.counters.held += 1;
                continue;
            }
            let resumed = v.held;
            v.held = false;
            self.counters.resumed += usize::from(resumed);
            let moving = native_coast::moving(&v.vehicle.car);
            if moving || !v.settled || resumed {
                v.settled = !moving;
                self.active.push(v.vehicle.id());
                v.active = true;
                if let Err(e) = native_car::advance(
                    &mut v.vehicle.car,
                    &mut v.vehicle.support,
                    ground,
                    None,
                    dt,
                ) {
                    let e = Error::Motion(e);
                    self.fatal = Some(e);
                    return Err(e);
                }
                self.counters.moved += 1;
                match presentation::car_transform(&v.vehicle.car, &v.vehicle.support, ground) {
                    Ok(pose) => v.transform = Some(pose),
                    Err(_) => {
                        self.fatal = Some(Error::MissingBody);
                        return Err(Error::MissingBody);
                    }
                }
            }
        }
        self.advanced = true;
        Ok(true)
    }
    /// Close an already advanced loose phase when its matching controller call
    /// reports Held. No stale frozen hash, movement, clock or impulse is replayed.
    pub fn finish_frame_without_contacts(&mut self) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if !self.advanced {
            return Err(Error::Sequence);
        }
        self.advanced = false;
        self.standing_pending = false;
        self.consume_scripted_return()?;
        self.events.clear();self.tram_events.clear();
        Ok(())
    }
    /// Source active pair pass for the admitted player + owned loose bodies.
    /// No trams/crowd/responders/static props are invented by this profile.
    #[allow(
        dead_code,
        reason = "Legacy Game wrapper is retained beside the same owned-body algorithm"
    )]
    pub fn collide(
        &mut self,
        game: &mut Game,
        traffic: &mut impl TrafficAccess,
        ground: &impl Ground,
    ) -> Result<(), Error> {
        self.collide_with_cycles(game, traffic, ground, &mut NoCycleEffects)
    }
    #[allow(
        dead_code,
        reason = "Legacy Game wrapper is retained beside the same owned-body algorithm"
    )]
    pub fn collide_with_cycles(
        &mut self,
        game: &mut Game,
        traffic: &mut impl TrafficAccess,
        ground: &impl Ground,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        self.collide_owned(game, traffic, ground, effects)
    }
    #[allow(
        dead_code,
        reason = "Bridge consumes this genuine no-cycle owner overload; standalone path harnesses omit Bridge"
    )]
    pub fn collide_owned_without_cycles(
        &mut self,
        host: &mut impl HostBodies,
        traffic: &mut impl TrafficAccess,
        world: &impl Ground,
    ) -> Result<(), Error> {
        self.collide_owned(host, traffic, world, &mut NoCycleEffects)
    }
    #[allow(
        dead_code,
        reason = "Bridge consumes this genuine no-cycle owner overload; standalone path harnesses omit Bridge"
    )]
    pub fn collide_standing_owned_without_cycles(
        &mut self,
        host: &mut impl HostBodies,
        traffic: &mut impl StandingTrafficAccess,
        world: &impl Ground,
    ) -> Result<(), Error> {
        self.collide_standing_owned(host, traffic, world, &mut NoCycleEffects)
    }
    pub fn collide_owned(
        &mut self,
        game: &mut impl HostBodies,
        traffic: &mut impl TrafficAccess,
        ground: &impl Ground,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        self.collide_owned_with_contacts(game,traffic,ground,effects,&mut|_,_,_,_,_|Ok(()))
    }
    pub fn collide_owned_without_cycles_with_contacts<H:HostBodies,T:TrafficAccess>(
        &mut self,host:&mut H,traffic:&mut T,world:&impl Ground,
        contact:&mut impl FnMut(&mut Self,&mut H,&mut T,PairNotice)->Result<(),Error>,
    )->Result<(),Error>{
        self.collide_owned_with_contacts(host,traffic,world,&mut NoCycleEffects,&mut|m,h,t,_,notice|contact(m,h,t,notice))
    }
    pub fn collide_owned_with_contacts<H:HostBodies,T:TrafficAccess,E:CycleEffects>(
        &mut self,game:&mut H,traffic:&mut T,ground:&impl Ground,effects:&mut E,
        contact:&mut impl FnMut(&mut Self,&mut H,&mut T,&mut E,PairNotice)->Result<(),Error>,
    )->Result<(),Error>{
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if game.game().paused {
            return Ok(());
        }
        if !self.advanced {
            return Err(Error::Sequence);
        }
        self.advanced = false;
        self.done.fill(None);
        let result = self.collide_inner(game, traffic, ground, effects,contact);
        self.standing_pending = result.is_ok();
        if let Err(e) = result {
            self.fatal = Some(e);
        }
        result
    }
    /// Source second body pass. All capsule hits are collected before any
    /// standing resolution; one detached agent cannot resolve later queued hits.
    #[allow(
        dead_code,
        reason = "Legacy Game wrapper is retained beside the same owned-body algorithm"
    )]
    pub fn collide_standing(
        &mut self,
        game: &mut Game,
        traffic: &mut impl StandingTrafficAccess,
        ground: &impl Ground,
    ) -> Result<(), Error> {
        self.collide_standing_with_cycles(game, traffic, ground, &mut NoCycleEffects)
    }
    #[allow(
        dead_code,
        reason = "Legacy Game wrapper is retained beside the same owned-body algorithm"
    )]
    pub fn collide_standing_with_cycles(
        &mut self,
        game: &mut Game,
        traffic: &mut impl StandingTrafficAccess,
        ground: &impl Ground,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        self.collide_standing_owned(game, traffic, ground, effects)
    }
    pub fn collide_standing_owned(
        &mut self,
        game: &mut impl HostBodies,
        traffic: &mut impl StandingTrafficAccess,
        ground: &impl Ground,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if game.game().paused {
            return Ok(());
        }
        if !self.standing_pending {
            return Err(Error::Sequence);
        }
        self.standing_pending = false;
        self.consume_scripted_return()?;
        let result = self.standing_inner(game, traffic, ground, effects);
        if let Err(e) = result {
            self.fatal = Some(e);
        }
        result
    }
    fn standing_work(&mut self) -> Result<(), Error> {
        let cap = self.limits.pairs.saturating_mul(64).min(1_000_000);
        if self.counters.standing_work == cap {
            return Err(Error::Limit);
        }
        self.counters.standing_work += 1;
        Ok(())
    }
    fn standing_inner(
        &mut self,
        game: &mut impl HostBodies,
        traffic: &mut impl StandingTrafficAccess,
        ground: &impl Ground,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        self.candidates.values.clear();
        self.standing_hits.clear();
        traffic.traffic_actors(&mut self.candidates)?;
        for ai in 0..self.candidates.values.len() {
            let Key::City(actor) = self.candidates.values[ai] else {
                return Err(Error::Provider);
            };
            let a = traffic.vehicle(actor).ok_or(Error::Provider)?;
            if sop_core::interaction::distance(a.car.vx, a.car.vy) < 0.3 {
                continue;
            }
            let capsule = body_contact::StandingCapsule::new(&a.car).map_err(Error::Contact)?;
            let center = [a.car.x, a.car.y];
            let height = a.support.height;
            self.standing.values.clear();
            traffic.resting_circles(center, 8., &mut self.standing)?;
            self.counters.standing_queries += 1;
            for oi in 0..self.standing.values.len() {
                self.standing_work()?;
                self.counters.standing_circles += 1;
                let circle = self.standing.values[oi];
                if circle.body == Key::City(actor) {
                    continue;
                }
                let bheight = if let Some(body) = game.body(circle.body) {
                    body.support.height
                } else if let Key::City(id) = circle.body {
                    if let Some(i) = self.index(id) {
                        self.loose[i].vehicle.support.height
                    } else if traffic.vehicle(id).is_some() {
                        continue;
                    } else {
                        return Err(Error::Provider);
                    }
                } else {
                    return Err(Error::Provider);
                };
                if body_contact::apart(height, bheight) {
                    continue;
                }
                let Some(hit) = capsule
                    .sample(circle.point, circle.radius)
                    .map_err(Error::Contact)?
                else {
                    continue;
                };
                let mut existing = None;
                for hi in 0..self.standing_hits.len() {
                    self.standing_work()?;
                    let h = self.standing_hits[hi];
                    if h.actor == actor && h.body == circle.body {
                        existing = Some(hi);
                        break;
                    }
                }
                if let Some(i) = existing {
                    if hit.penetration > self.standing_hits[i].pen {
                        self.standing_hits[i].pen = hit.penetration;
                        self.standing_hits[i].closing = hit.closing;
                    }
                } else {
                    if self.standing_hits.len() == self.limits.pairs.min(16384) {
                        return Err(Error::Limit);
                    }
                    self.standing_hits.push(StandingHit {
                        actor,
                        body: circle.body,
                        pen: hit.penetration,
                        closing: hit.closing,
                    });
                    self.counters.standing_hits += 1;
                }
            }
        }
        for i in 0..self.standing_hits.len() {
            self.standing_work()?;
            let hit = self.standing_hits[i];
            if traffic.vehicle(hit.actor).is_none() || (hit.closing <= 3.5 && hit.pen < 0.25) {
                continue;
            }
            self.resolve_standing(game, traffic, ground, hit, effects)?;
        }
        Ok(())
    }
    fn resolve_standing(
        &mut self,
        game: &mut impl HostBodies,
        traffic: &mut impl StandingTrafficAccess,
        ground: &impl Ground,
        hit: StandingHit,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        let a = traffic.vehicle(hit.actor).ok_or(Error::Provider)?;
        let bi = if game.body(hit.body).is_some() {
            None
        } else if let Key::City(id) = hit.body {
            Some(self.index(id).ok_or(Error::Provider)?)
        } else {
            return Err(Error::Provider);
        };
        let body = self.actual_body(game, traffic, hit.body)?;
        let (b, bsupport) = (body.car, body.support);
        if b.external_motion.is_some(){return Ok(());}
        let kinematic_b = body.held;
        if !native_car::ready(&a.car, ground, 0.05) {
            return Err(Error::Unready);
        }
        if kinematic_b {
            if bsupport.height.is_none_or(|z| !z.is_finite()) || body.transform.is_none() {
                return Err(Error::MissingBody);
            }
        } else {
            if !native_car::ready(b, ground, 0.05) {
                return Err(Error::Unready);
            }
            presentation::car_transform(b, bsupport, ground).map_err(|_| Error::MissingBody)?;
        }
        presentation::car_transform(&a.car, &a.support, ground).map_err(|_| Error::MissingBody)?;
        let ca = a.car.collision_circles().map_err(Error::Contact)?;
        let cb = b.collision_circles().map_err(Error::Contact)?;
        let shunt = hit.closing > 3.5;
        if self.events.len() == self.limits.events {
            return Err(Error::Limit);
        }
        if shunt && self.loose.len() + self.reserved_returns() >= self.limits.loose {
            return Err(Error::Limit);
        }
        if shunt {
            effects.preflight(Key::City(hit.actor), &a.car)?;
        }
        let ai = if shunt {
            if hit.actor.slot() as usize >= self.indices.len() {
                return Err(Error::Provider);
            }
            let v = traffic.take_for_shunt(hit.actor).ok_or(Error::Provider)?;
            let actual = v.id();
            let i = self.loose.len();
            self.loose.push(LooseVehicle {
                vehicle: v,
                settled: false,
                held: false,
                transform: None,
                active: false,
                already_advanced: false,
            });
            if actual != hit.actor {
                return Err(Error::Provider);
            }
            self.indices[hit.actor.slot() as usize] = Some(i);
            Some(i)
        } else {
            None
        };
        let b_role = if game.controls(hit.body) {
            Role::Player
        } else {
            Role::Loose
        };
        let (a, b) = self.mutable_pair(game, traffic, Key::City(hit.actor), hit.body)?;
        if shunt {
            effects.throw_rider(
                Key::City(hit.actor),
                a,
                [a.vx, a.vy],
                u8::from(hit.closing > 9.),
            )?;
        }
        let ia = if shunt { 1. / a.mass() } else { 0. };
        let ib = if kinematic_b { 0. } else { 1. / b.mass() };
        let contact = body_contact::resolve(
            a,
            if shunt { Role::Loose } else { Role::Traffic },
            &ca,
            ia,
            b,
            b_role,
            &cb,
            ib,
        )
        .map_err(Error::Contact)?;
        let event = ContactEvent {
            a: Key::City(hit.actor),
            b: hit.body,
            contact,
            detached: shunt.then_some(hit.actor),
            detached_source:None,
            crash: contact.impulse && contact.hit >= 1.2,
            mass: a.mass().max(b.mass()),
            kinematic_a: !shunt,
            kinematic_b,
        };
        if shunt {
            body_contact::smash_for_roles(a, Role::Loose, b, b_role, contact, true, false)
                .map_err(Error::Contact)?;
        }
        self.events.push(event);
        if let Some(i) = bi {
            self.loose[i].settled = false;
        }
        for i in [ai, bi].into_iter().flatten() {
            if !self.loose[i].held {
                let v = &mut self.loose[i];
                v.transform = Some(
                    presentation::car_transform(&v.vehicle.car, &v.vehicle.support, ground)
                        .map_err(|_| Error::MissingBody)?,
                );
            }
        }
        if game.body(hit.body).is_some() {
            game.refresh_transform(hit.body, ground)?;
        }
        if let Some(i) = ai {
            self.loose[i].vehicle.complete_source_contact_release();
        }
        self.counters.standing_resolved += 1;
        Ok(())
    }
    fn collide_inner<H:HostBodies,T:TrafficAccess,E:CycleEffects>(
        &mut self,
        game: &mut H,
        traffic: &mut T,
        ground: &impl Ground,
        effects: &mut E,
        contact:&mut impl FnMut(&mut Self,&mut H,&mut T,&mut E,PairNotice)->Result<(),Error>,
    ) -> Result<(), Error> {
        let stamp=self.last_external;
        effects.begin_external_contacts(stamp)?;
        for i in 0..self.external_contacts.len(){
            if let Some(hit)=self.external_contacts[i].take(){
                let (owner,sequence)=stamp.ok_or(Error::Sequence)?;
                if [hit.source,hit.other].into_iter().any(|key|matches!(key,Key::City(id) if game.body(key).is_none()&&self.index(id).is_none()&&traffic.vehicle(id).is_none()&&(traffic.retired_before_contacts(id)||game.retired_before_contacts(id)))){self.counters.external_retired_before_effects+=1;continue;}
                let car=self.actual_body(game,traffic,hit.source)?.car;
                if car.external_motion.is_none_or(|m|m.owner!=owner||m.sequence!=sequence){return Err(Error::Sequence);}
                if matches!(hit.response,ExternalResponse::AlreadySolved)
                    && self.actual_body(game,traffic,hit.other)?.car.external_motion.is_none_or(|m|m.owner!=owner||m.sequence!=sequence){return Err(Error::Sequence);}
                if let Key::City(id)=hit.other
                    && game.body(hit.other).is_none()&&self.index(id).is_none()&&traffic.vehicle(id).is_none()&&(traffic.retired_before_contacts(id)||game.retired_before_contacts(id)){
                    self.counters.external_retired_before_effects+=1;continue;
                }
                let mut detached_source=None;
                if let Key::City(id)=hit.source
                    && game.body(hit.source).is_none() && self.index(id).is_none() && hit.contact.hit>3.5{
                    effects.preflight(hit.source,&traffic.vehicle(id).ok_or(Error::MissingBody)?.car)?;
                    if self.loose.len()+self.reserved_returns()==self.limits.loose{return Err(Error::Limit);}
                    let notice=PairNotice{phase:PairPhase::Preflight,a:hit.other,b:hit.source,traffic:true,shunted:true,closing:hit.contact.hit,hit:0.};
                    contact(self,game,traffic,effects,notice)?;
                    let vehicle=traffic.take_for_shunt(id).ok_or(Error::Provider)?;
                    if vehicle.id()!=id{return Err(Error::Provider);}
                    let i=self.loose.len();self.loose.push(LooseVehicle{vehicle,settled:false,held:false,transform:None,active:false,already_advanced:false});self.indices[id.slot()as usize]=Some(i);
                    effects.throw_rider(hit.source,&mut self.loose[i].vehicle.car,hit.other_velocity,u8::from(hit.contact.hit>9.))?;
                    let v=&mut self.loose[i];v.transform=Some(presentation::car_transform(&v.vehicle.car,&v.vehicle.support,ground).map_err(|_|Error::MissingBody)?);v.vehicle.complete_source_contact_release();
                    detached_source=Some(id);
                    contact(self,game,traffic,effects,PairNotice{phase:PairPhase::Released,..notice})?;
                }
                let car=self.actual_body(game,traffic,hit.source)?.car;
                let ca=car.collision_circles().map_err(Error::Contact)?;
                self.pair(game,traffic,ground,hit.source,hit.other,&ca,effects,Some(hit),contact)?;
                if let Some(id)=detached_source&&let Some(event)=self.events.last_mut(){event.detached_source=Some(id);}
            }
        }
        // Same reserved Cycle Step, after genuine solved pairs. A native balance
        // fall releases its SAME lease/rider once without inventing a crash hit.
        for i in 0..self.external_falls.len(){if let Some((id,velocity))=self.external_falls[i].take(){
            let key=Key::City(id);
            let body=match self.actual_body(game,traffic,key){Ok(v)=>v,Err(_)if (traffic.retired_before_contacts(id)||game.retired_before_contacts(id))=>{self.counters.external_retired_before_effects+=1;continue;},Err(e)=>return Err(e)};
            if body.car.cycle_rider().is_none(){continue;}
            if body.car.two_wheel().is_none_or(|s|s.fell.is_none())||body.car.external_motion.is_none_or(|m|Some((m.owner,m.sequence))!=self.last_external){return Err(Error::Sequence);}
            effects.preflight(key,body.car)?;
            let pos=if let Some(j)=self.index(id){j}else{
                if game.body(key).is_some(){return Err(Error::Provider);}
                if self.loose.len()+self.reserved_returns()==self.limits.loose{return Err(Error::Limit);}
                let vehicle=traffic.take_for_shunt(id).ok_or(Error::Provider)?;if vehicle.id()!=id{return Err(Error::Provider);}
                let j=self.loose.len();self.loose.push(LooseVehicle{vehicle,settled:false,held:false,transform:None,active:false,already_advanced:false});self.indices[id.slot()as usize]=Some(j);j
            };
            let v=&mut self.loose[pos];effects.throw_rider(key,&mut v.vehicle.car,velocity,0)?;
            v.transform=Some(presentation::car_transform(&v.vehicle.car,&v.vehicle.support,ground).map_err(|_|Error::MissingBody)?);v.vehicle.complete_source_contact_release();
        }}
        effects.end_external_contacts()?;
        let mut foreground_done = false;
        let keys = game.active_keys();
        let mut borrowed = None;
        for &key in keys.iter().flatten() {
            if let Some(position) = game.borrowed_loose_index(key) {
                if borrowed.is_some() || position > self.loose.len() {
                    return Err(Error::Provider);
                }
                borrowed = Some((key, position));
            }
        }
        let host_count = keys
            .iter()
            .flatten()
            .filter(|&&k| game.borrowed_loose_index(k).is_none())
            .count();
        let insert = borrowed.map(|(_, position)| {
            self.active
                .iter()
                .take_while(|&&id| self.index(id).is_some_and(|i| i < position))
                .count()
        });
        let ordinary_count = self.active.len() + host_count + usize::from(borrowed.is_some());
        let extra = game.external_count();
        if extra > 1024 || extra + self.loose.len() > self.indices.len() { return Err(Error::Limit); }
        let count = ordinary_count + extra;
        for index in 0..count {
            let a = if index >= ordinary_count {
                let key=game.external_key(index-ordinary_count).ok_or(Error::Provider)?;
                if !matches!(key,Key::City(_)) || game.body(key).is_none() { return Err(Error::Provider); }
                if !game.external_active(key) { continue; }
                key
            } else if index < host_count {
                keys.iter()
                    .flatten()
                    .filter(|&&k| game.borrowed_loose_index(k).is_none())
                    .nth(index)
                    .copied()
                    .ok_or(Error::Provider)?
            } else {
                let offset = index - host_count;
                if insert == Some(offset) {
                    borrowed.expect("admitted hosted loose member").0
                } else {
                    Key::City(self.active[offset - usize::from(insert.is_some_and(|i| offset > i))])
                }
            };
            match a {
                Key::Foreground => foreground_done = true,
                Key::City(id) => {
                    let slot = self
                        .done
                        .get_mut(id.slot() as usize)
                        .ok_or(Error::Provider)?;
                    if *slot == Some(id) {
                        return Err(Error::Provider);
                    }
                    *slot = Some(id);
                }
            }
            let c = self.actual_body(game, traffic, a)?.car;
            let ca = c.collision_circles().map_err(Error::Contact)?;
            let center = [c.x, c.y];
            self.candidates.values.clear();
            traffic.candidates(center, 8., &mut self.candidates)?;
            self.counters.queries += 1;
            self.seen.fill(None);
            let mut saw_foreground = false;
            for ci in 0..self.candidates.values.len() {
                self.counters.candidates += 1;
                let b = self.candidates.values[ci];
                if a == b {
                    continue;
                }
                match b {
                    Key::Foreground => {
                        if foreground_done || saw_foreground {
                            continue;
                        }
                        saw_foreground = true;
                    }
                    Key::City(id) => {
                        let slot = id.slot() as usize;
                        if slot >= self.seen.len() {
                            return Err(Error::Provider);
                        }
                        if self.done[slot] == Some(id) || self.seen[slot] == Some(id) {
                            continue;
                        }
                        self.seen[slot] = Some(id);
                    }
                }
                if self.counters.pairs == self.limits.pairs {
                    return Err(Error::Limit);
                }
                self.counters.pairs += 1;
                self.pair(game, traffic, ground, a, b, &ca, effects, None, contact)?;
            }
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)] // Actual source bodies, frozen circles and effects remain separate owners.
    fn pair<H:HostBodies,T:TrafficAccess,E:CycleEffects>(
        &mut self,
        game: &mut H,
        traffic: &mut T,
        ground: &impl Ground,
        a: Key,
        b: Key,
        ca: &body_contact::Circles,
        effects: &mut E,
        external:Option<CarContact>,
        contact:&mut impl FnMut(&mut Self,&mut H,&mut T,&mut E,PairNotice)->Result<(),Error>,
    ) -> Result<(), Error> {
        let ai = if game.body(a).is_some() {
            None
        } else if let Key::City(id) = a {
            self.index(id)
        } else {
            return Err(Error::Provider);
        };
        let bi = if game.body(b).is_some() {
            None
        } else if let Key::City(id) = b {
            self.index(id)
        } else {
            None
        };
        let abody = self.actual_body(game, traffic, a)?;
        let bbody = self.actual_body(game, traffic, b)?;
        let (ac, asupport) = (abody.car, abody.support);
        let (bc, bsupport) = (bbody.car, bbody.support);
        if external.is_none()&&(ac.external_motion.is_some()||bc.external_motion.is_some()){return Ok(());}
        let is_traffic = game.body(b).is_none() && bi.is_none();
        // Source main's near is an axis-aligned strict box, not a circle.
        let dx = ac.x - bc.x;
        let dy = ac.y - bc.y;
        let (az, bz) = (asupport.height, bsupport.height);
        if external.is_none()&&(dx.abs() >= 7. || dy.abs() >= 7. || body_contact::apart(az, bz)) {
            return Ok(());
        }
        let cb = bc.collision_circles().map_err(Error::Contact)?;
        if external.is_none()&&!body_contact::touching(ca, &cb) {
            return Ok(());
        }
        let ar_ready = native_car::ready(ac, ground, 0.05);
        let br_ready = native_car::ready(bc, ground, 0.05);
        let kinematic_a = abody.held;
        // An already-held Traffic actor remains in Traffic until its real
        // footprint is available; it cannot be detached into unready coast.
        let kinematic_b = bbody.held || (self.guarded && is_traffic && !br_ready);
        if !self.guarded && (!ar_ready || !br_ready) {
            return Ok(());
        }
        if self.guarded {
            if (!ar_ready && !kinematic_a) || (!br_ready && !kinematic_b) {
                return Err(Error::Unready);
            }
            for (body, z, kinematic) in [(abody, az, kinematic_a), (bbody, bz, kinematic_b)] {
                if kinematic
                    && (z.is_none_or(|z| !z.is_finite())
                        || (!is_traffic && body.transform.is_none()))
                {
                    return Err(Error::MissingBody);
                }
            }
            if kinematic_a && kinematic_b {
                return Ok(());
            }
        }
        // Missing actual body placement is refused before detach, separation,
        // impulses or dents. Unexpected later provider changes remain fatal.
        if !kinematic_a {
            presentation::car_transform(ac, asupport, ground).map_err(|_| Error::MissingBody)?;
        }
        if !kinematic_b {
            presentation::car_transform(bc, bsupport, ground).map_err(|_| Error::MissingBody)?;
        }
        let closing = external.map_or_else(||body_contact::center_closing(ac, bc),|e|e.contact.hit);
        let shunt = is_traffic && !kinematic_b && closing > 3.5;
        if shunt {
            effects.preflight(b, bc)?;
        }
        if self.events.len() == self.limits.events {
            return Err(Error::Limit);
        }
        if shunt && self.loose.len() + self.reserved_returns() >= self.limits.loose {
            return Err(Error::Limit);
        }
        let notice=PairNotice{phase:PairPhase::Preflight,a,b,traffic:is_traffic,shunted:shunt,closing,hit:0.};
        contact(self,game,traffic,effects,notice)?;
        let mut bi = bi;
        let detached = if shunt {
            let Key::City(id) = b else {
                return Err(Error::Provider);
            };
            if id.slot() as usize >= self.indices.len() {
                return Err(Error::Provider);
            }
            let vehicle = traffic.take_for_shunt(id).ok_or(Error::Provider)?;
            let actual = vehicle.id();
            let i = self.loose.len();
            // Own the lease BEFORE any subsequent failure or body mutation.
            self.loose.push(LooseVehicle {
                vehicle,
                settled: false,
                held: false,
                transform: None,
                active: false,
                already_advanced: false,
            });
            if actual != id {
                return Err(Error::Provider);
            }
            self.indices[id.slot() as usize] = Some(i);
            bi = Some(i);
            Some(id)
        } else {
            None
        };
        let ar = if game.controls(a) {
            Role::Player
        } else if ai.is_none()&&game.body(a).is_none(){Role::Traffic}else {
            Role::Loose
        };
        let br = if is_traffic && !shunt {
            Role::Traffic
        } else if game.controls(b) {
            Role::Player
        } else {
            Role::Loose
        };
        if shunt {
            {let(ac,bc)=self.mutable_pair(game,traffic,a,b)?;effects.throw_rider(b,bc,external.map_or([ac.vx,ac.vy],|e|e.incoming_velocity),u8::from(closing>9.))?;}
            // Live Car borrows end before actual crime/crew ownership effects.
            contact(self,game,traffic,effects,PairNotice{phase:PairPhase::Released,..notice})?;
        }
        let (ac, bc) = self.mutable_pair(game, traffic, a, b)?;
        let ia = if kinematic_a { 0. } else { 1. / ac.mass() };
        let ib = if br == Role::Traffic || kinematic_b {
            0.
        } else {
            1. / bc.mass()
        };
        let c = if let Some(e)=external{
            // Rapier has already solved this pair for the Hatch. Relay exactly
            // its opposite impulse to the still-legacy owner; NO separation,
            // velocity rewrite or second impulse is applied to the Hatch.
            if !kinematic_b&&matches!(e.response,ExternalResponse::LegacyRelay){
                bc.vx+=e.impulse[0]/bc.mass();bc.vy+=e.impulse[1]/bc.mass();
                let d=bc.dimensions();let iz=0.9*bc.mass()*(d.length*d.length+d.width*d.width)/12.;
                bc.w+=((e.contact.point[0]-bc.x)*e.impulse[1]-(e.contact.point[1]-bc.y)*e.impulse[0])/iz;
            }
            e.contact
        }else{body_contact::resolve(ac, ar, ca, ia, bc, br, &cb, ib).map_err(Error::Contact)?};
        if c.hit > 0. {
            let event = ContactEvent {
                a,
                b,
                contact: c,
                detached,
                detached_source:None,
                crash: c.impulse && c.hit >= 1.2,
                mass: ac.mass().max(bc.mass()),
                kinematic_a,
                kinematic_b,
            };
            body_contact::smash_for_roles(ac, ar, bc, br, c, br != Role::Traffic, false)
                .map_err(Error::Contact)?;
            self.events.push(event);
            if let Some(i) = ai {
                self.loose[i].settled = false;
            }
            if let Some(i) = bi {
                self.loose[i].settled = false;
            }
            game.record_impact(a, b, c.hit);
            for key in [a, b] {
                if game.body(key).is_some() {
                    game.refresh_transform(key, ground)?;
                }
            }
            // Publish only actual ready poses after correction. Held bodies
            // retain the prior genuine transform and are never floor-sampled.
            for i in [ai, bi].into_iter().flatten() {
                if !self.loose[i].held {
                    let v = &mut self.loose[i];
                    v.transform = Some(
                        presentation::car_transform(&v.vehicle.car, &v.vehicle.support, ground)
                            .map_err(|_| Error::MissingBody)?,
                    );
                }
            }
        }
        // Source low-closing/non-traffic crimes observe corrected velocities
        // and dents. The borrowed bodies have ended before this callback.
        if !shunt{contact(self,game,traffic,effects,PairNotice{phase:PairPhase::Resolved,hit:c.hit,..notice})?;}
        if detached.is_some() {
            let v = &mut self.loose[bi.ok_or(Error::Provider)?];
            // Centre closing can release an actor even when the deepest pair
            // yields no impulse. Retain its real post-pair pose before sealing
            // vacancy too; the positive-hit branch already prepared it above.
            if v.transform.is_none() {
                v.transform = Some(
                    presentation::car_transform(&v.vehicle.car, &v.vehicle.support, ground)
                        .map_err(|_| Error::MissingBody)?,
                );
            }
            v.vehicle.complete_source_contact_release();
        }
        Ok(())
    }
    fn actual_body<'a>(
        &'a self,
        host: &'a impl HostBodies,
        traffic: &'a impl TrafficAccess,
        key: Key,
    ) -> Result<Body<'a>, Error> {
        if let Some(body) = host.body(key) {
            return Ok(body);
        }
        let Key::City(id) = key else {
            return Err(Error::Provider);
        };
        if let Some(i) = self.index(id) {
            let v = &self.loose[i];
            Ok(Body {
                car: &v.vehicle.car,
                support: &v.vehicle.support,
                held: v.held,
                transform: v.transform,
            })
        } else {
            let v = traffic.vehicle(id).ok_or(Error::Provider)?;
            Ok(Body {
                car: &v.car,
                support: &v.support,
                held: false,
                transform: None,
            })
        }
    }
    fn mutable_pair<'a>(
        &'a mut self,
        host: &'a mut impl HostBodies,
        traffic: &'a mut impl TrafficAccess,
        a: Key,
        b: Key,
    ) -> Result<
        (
            &'a mut sop_core::driving::Car,
            &'a mut sop_core::driving::Car,
        ),
        Error,
    > {
        let ah = host.body(a).is_some();
        let bh = host.body(b).is_some();
        let ai = if let Key::City(id) = a {
            self.index(id)
        } else {
            None
        };
        let bi = if let Key::City(id) = b {
            self.index(id)
        } else {
            None
        };
        if ah && bh {
            return host.pair_mut(a, b).ok_or(Error::Provider);
        }
        if ah {
            let ac = host.car_mut(a).ok_or(Error::Provider)?;
            let bc = if let Some(i) = bi {
                &mut self.loose[i].vehicle.car
            } else if let Key::City(id) = b {
                &mut traffic.vehicle_mut(id).ok_or(Error::Provider)?.car
            } else {
                return Err(Error::Provider);
            };
            return Ok((ac, bc));
        }
        if bh {
            let bc = host.car_mut(b).ok_or(Error::Provider)?;
            let ac = if let Some(i) = ai {
                &mut self.loose[i].vehicle.car
            } else if let Key::City(id) = a {
                &mut traffic.vehicle_mut(id).ok_or(Error::Provider)?.car
            } else {
                return Err(Error::Provider);
            };
            return Ok((ac, bc));
        }
        match (ai, bi) {
            (Some(ai), Some(bi)) if ai < bi => {
                let (l, r) = self.loose.split_at_mut(bi);
                Ok((&mut l[ai].vehicle.car, &mut r[0].vehicle.car))
            }
            (Some(ai), Some(bi)) if ai > bi => {
                let (l, r) = self.loose.split_at_mut(ai);
                Ok((&mut r[0].vehicle.car, &mut l[bi].vehicle.car))
            }
            (Some(ai), None) => {
                if let Key::City(id) = b {
                    Ok((
                        &mut self.loose[ai].vehicle.car,
                        &mut traffic.vehicle_mut(id).ok_or(Error::Provider)?.car,
                    ))
                } else {
                    Err(Error::Provider)
                }
            }
            (None, Some(bi)) => {
                if let Key::City(id) = a {
                    Ok((
                        &mut traffic.vehicle_mut(id).ok_or(Error::Provider)?.car,
                        &mut self.loose[bi].vehicle.car,
                    ))
                } else {
                    Err(Error::Provider)
                }
            }
            _ => if let (Key::City(a),Key::City(b))=(a,b){traffic.pair_mut(a,b).ok_or(Error::Provider)}else{Err(Error::Provider)},
        }
    }
}

#[cfg(test)]
#[path="native_motion_contact_batch.rs"]
mod contact_batch_tests;
