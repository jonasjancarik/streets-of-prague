//! Actual retained native cycle side effects. Uses the same NativeKnown world,
//! Crowd, gameplay RNG and city leases; no alternate movement or render-ready flag.
use crate::{
    native_crowd::{EjectionInput, NativeCrowd},
    native_motion::{self, CycleEffects, Key},
};
use serde::Serialize;
use sop_core::{
    city_identity::CityActorId,
    crowd::{Person, Wardrobe},
    driving::{
        Car,
        cycle::{bags, ejection},
    },
    network::{GraphBudget, NetworkError, WalkGraph},
    play::Ground,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Sequence,
    Limit,
    Crowd(NetworkError),
    Bag(bags::Error),
    Ejection(ejection::Error),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "native cycle contacts: {self:?}")
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Event {
    pub car: CityActorId,
    pub person: CityActorId,
    pub bag: Option<u64>,
    pub source_look: Option<sop_core::crowd::Look>,
    pub external: Option<(u64, u64)>,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct BagPose {
    pub bag_id: u64,
    pub colour: bags::BagColour,
    pub x: f64,
    pub y: f64,
    pub height: f64,
    pub age: f64,
    pub model: [[f32; 4]; 4],
}
pub type CrashSink<'a> = dyn FnMut(native_motion::Smash<'_>, &mut dyn FnMut()->f64) + 'a;
pub struct Inputs<'a> {
    pub crash: Option<&'a mut CrashSink<'a>>,
    pub crowd: &'a mut NativeCrowd,
    pub graph: &'a WalkGraph,
    pub wardrobe: Wardrobe,
    pub random: &'a mut dyn FnMut() -> f64,
    pub ready: &'a mut dyn FnMut(&Person) -> bool,
}
#[cfg(feature = "rapier-physics")]
struct ActualThrow {
    key: Key,
    stamp: (u64, u64),
    velocity: [f64; 2],
    hurt: u8,
    position: [f64; 3],
    prepared: Option<ejection::PreparedThrow>,
}
#[cfg(feature="rapier-physics")]
#[path="native_cycle_support.rs"]
mod contact_support;
pub struct NativeCycleContacts {
    #[cfg(feature="rapier-physics")]
    contact_scope: Option<(u64,u64)>,
    #[cfg(feature="rapier-physics")]
    contact_support: Option<contact_support::Hold>,
    #[cfg(feature = "rapier-physics")]
    actual: Option<ActualThrow>,
    #[cfg(feature = "rapier-physics")]
    support: Option<[[f64; 2]; 2]>,
    _actual_charge: sop_core::network::GraphMemory,
    #[cfg(feature = "rapier-physics")]
    external: Option<(crate::native_crowd::rider_reservation::Token, (u64, u64))>,
    external_active: bool,
    source_open: bool,
    external_preparation_work: usize,
    last_external_refusal: Option<NetworkError>,
    bags: bags::Bags,
    throw: ejection::ThrowRider,
    events: Vec<Event>,
    #[cfg(feature="rapier-physics")]
    requests:Vec<Option<crate::native_crowd::rider_reservation::Request>>,
    poses: Vec<BagPose>,
    next: Vec<BagPose>,
    stamp: Option<u64>,
    fault: Option<Error>,
    work: usize,
}
pub struct Step<'a, 'b, G> {
    owner: &'a mut NativeCycleContacts,
    world: &'a G,
    input: &'a mut Inputs<'b>,
    retain_external: bool,
}
impl<'b, G> Step<'_, 'b, G> {
    /// Only the combined rigid car/standing/tram bridge extends this scope.
    /// It retains the original pre-solver token; no new reservation is made.
    pub(super) fn retain_external_contacts(&mut self, retain: bool) {
        self.retain_external = retain;
    }
    pub(super) fn finish_external_contacts(&mut self) -> Result<(), native_motion::Error> {
        self.retain_external = false;
        #[cfg(feature = "rapier-physics")]
        self.owner
            .cancel_external(self.input.crowd)
            .map_err(|_| native_motion::Error::Sequence)?;
        self.owner.external_active = false;
        Ok(())
    }
    /// Reborrow the same real Crowd/RNG only after begin_step completed Bags.
    /// Bridge ends this borrow before either body pass can eject a rider.
    pub(super) fn with_inputs<T>(&mut self, f: impl FnOnce(&mut Inputs<'b>) -> T) -> T {
        f(self.input)
    }
}
impl NativeCycleContacts {
    fn actual_record_bytes() -> usize {
        std::mem::size_of::<bool>() + std::mem::size_of::<sop_core::network::GraphMemory>() + {
            #[cfg(feature = "rapier-physics")]
            {
                std::mem::size_of::<Option<ActualThrow>>()
                    + std::mem::size_of::<Option<[[f64; 2]; 2]>>()
                    + std::mem::size_of::<Option<contact_support::Hold>>()
                    + std::mem::size_of::<Option<(u64,u64)>>()
                    +std::mem::size_of::<Vec<Option<crate::native_crowd::rider_reservation::Request>>>()+1024*std::mem::size_of::<Option<crate::native_crowd::rider_reservation::Request>>()
            }
            #[cfg(not(feature = "rapier-physics"))]
            {
                0
            }
        }
    }
    fn actual_bytes(&self) -> usize {
        Self::actual_record_bytes() + {
            #[cfg(feature = "rapier-physics")]
            {
                self.actual
                    .as_ref()
                    .and_then(|a| a.prepared.as_ref())
                    .map_or(0, |p| {
                        p.retained_bytes() - std::mem::size_of::<ejection::PreparedThrow>()
                    })
            }
            #[cfg(not(feature = "rapier-physics"))]
            {
                0
            }
        }
    }
    fn external_bytes(&self) -> usize {
        std::mem::size_of::<bool>()
            + std::mem::size_of::<usize>()
            + std::mem::size_of::<Option<NetworkError>>()
            + {
                #[cfg(feature = "rapier-physics")]
                {
                    std::mem::size_of::<
                        Option<(crate::native_crowd::rider_reservation::Token, (u64, u64))>,
                    >()
                }
                #[cfg(not(feature = "rapier-physics"))]
                {
                    0
                }
            }
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn cancel_external(&mut self, crowd: &mut NativeCrowd) -> Result<(), Error> {
        if let Some(mut pending) = self.actual.take()
            && let Some(prepared) = pending.prepared.take()
        {
            crowd
                .cancel_actual_r2_ejection(prepared)
                .map_err(Error::Ejection)?;
        }
        self.support = None;
        self.contact_support=None;
        self.contact_scope=None;
        if let Some((token, _)) = self.external.take() {
            crowd.release_r2_ejections(token).map_err(Error::Crowd)?;
        }
        self.external_active = false;
        self.source_open = false;
        self.external_preparation_work = 0;
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn reserve_external_iter(&mut self,stamp:(u64,u64),crowd:&mut NativeCrowd,graph:&WalkGraph,world:&impl Ground,
        requests:impl Iterator<Item=crate::native_crowd::rider_reservation::Request>,support:&mut dyn FnMut([[f64;2];2])->bool)->Result<(),Error>{
        let mut rows=std::mem::take(&mut self.requests);rows.clear();
        for r in requests {if rows.len()==1024{self.requests=rows;return Err(Error::Limit);}rows.push(Some(r));}
        let result=self.reserve_external(stamp,crowd,graph,world,&rows,support);self.requests=rows;result
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn reserve_external(
        &mut self,
        stamp: (u64, u64),
        crowd: &mut NativeCrowd,
        graph: &WalkGraph,
        world: &impl Ground,
        requests: &[Option<crate::native_crowd::rider_reservation::Request>],
        support: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<(), Error> {
        if self.actual.is_some() || self.source_open {
            return Err(Error::Sequence);
        }
        self.cancel_external(crowd)?;
        let count = requests.iter().flatten().count();
        if count == 0 {
            return Ok(());
        }
        if self.fault.is_some()
            || count > self.events.capacity()
            || self.bags.fault().is_some()
            || self.bags.available() < requests.iter().flatten().filter(|r| r.bag).count()
        {
            return Err(Error::Limit);
        }
        // Requests are bounded by the existing1024-car union; only actual
        // Source callbacks execute their retained100k-work cursor. Bag capacity
        // and every real request are checked before the sole solve.
        self.bags
            .preflight_drops(requests.iter().flatten().filter(|r| r.bag).count())
            .map_err(Error::Bag)?;
        let (token, prepared) = crowd
            .reserve_r2_ejections(stamp, graph, world, requests, support)
            .map_err(|e| {
                self.last_external_refusal = Some(e);
                Error::Crowd(e)
            })?;
        self.external_preparation_work = prepared.work;
        self.last_external_refusal = None;
        self.external = Some((token, stamp));
        Ok(())
    }
    pub fn new(budget: &GraphBudget) -> Result<Self, Error> {
        fn reserve<T>(n: usize) -> Result<Vec<T>, Error> {
            let mut v = Vec::new();
            v.try_reserve_exact(n).map_err(|_| Error::Limit)?;
            Ok(v)
        }
        Ok(Self {
            #[cfg(feature = "rapier-physics")]
            actual: None,
            #[cfg(feature="rapier-physics")]
            contact_scope: None,
            #[cfg(feature="rapier-physics")]
            contact_support: None,
            #[cfg(feature = "rapier-physics")]
            support: None,
            _actual_charge: budget
                .reserve_memory(Self::actual_record_bytes()+std::mem::size_of::<Vec<Event>>()+1024*std::mem::size_of::<Event>())
                .map_err(|_| Error::Limit)?,
            #[cfg(feature = "rapier-physics")]
            external: None,
            external_active: false,
            source_open: false,
            external_preparation_work: 0,
            last_external_refusal: None,
            bags: bags::Bags::new(budget, 128).map_err(|_| Error::Limit)?,
            throw: Default::default(),
            events: reserve(1024)?,
            #[cfg(feature="rapier-physics")]
            requests:reserve(1024)?,
            poses: reserve(128)?,
            next: reserve(128)?,
            stamp: None,
            fault: None,
            work: 0,
        })
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn held(&self) -> bool {
        self.actual.is_some() || self.contact_support.is_some()
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn support_region(&self) -> Option<[[f64; 2]; 2]> {
        match (self.support,self.contact_support.as_ref().map(|h|h.region)){
            (Some(a),Some(b))=>Some([[a[0][0].min(b[0][0]),a[0][1].min(b[0][1])],[a[1][0].max(b[1][0]),a[1][1].max(b[1][1])]]),
            (a,b)=>a.or(b),
        }
    }
    pub(crate) fn held_scope(&self) -> Option<(u64, u64)> {
        #[cfg(feature = "rapier-physics")]
        {
            self.actual.as_ref().map(|a| a.stamp).or_else(||self.contact_support.as_ref().map(|h|h.scope()))
        }
        #[cfg(not(feature = "rapier-physics"))]
        {
            None
        }
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    pub fn bag_poses(&self) -> &[BagPose] {
        &self.poses
    }
    pub(crate) fn preflight_source_drop(&self)->Result<(),Error>{self.bags.can_drop().map_err(Error::Bag)}
    pub(crate) fn drop_source_bag(&mut self,point:[f64;2],colour:bags::BagColour,heading:f64,world:&impl Ground)->Result<u64,Error>{
        let id=self.bags.drop_at(point,colour,heading,&mut|x,y|{if !world.ready(x,y){return Err(bags::Error::Unready);}let z=world.height(x,y);if !z.is_finite(){return Err(bags::Error::Invalid);}Ok(z)}).map_err(Error::Bag)?;self.refresh_poses()?;Ok(id)
    }
    pub fn bags(&self) -> &[bags::Bag] {
        self.bags.list()
    }
    pub fn bag_interaction_ready(&self) -> bool {
        self.fault.is_none() && self.bags.fault().is_none()
    }
    /// The ordinary E path uses the same source list and retained IDs as actual
    /// cycle drops. No mission-specific list or replayed placement is created.
    pub fn take_bag(&mut self, id: u64, carried: &mut bags::Carried) -> Result<(), Error> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        self.bags.take(id, carried).map_err(Error::Bag)?;
        self.refresh_poses()
    }
    pub fn put_down_bag(
        &mut self,
        carried: &mut bags::Carried,
        point: [f64; 2],
        heading: f64,
        world: &impl Ground,
    ) -> Result<Option<u64>, Error> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        let id = self
            .bags
            .put_down(carried, point, heading, &mut |x, y| {
                if !world.ready(x, y) {
                    return Err(bags::Error::Unready);
                }
                let z = world.height(x, y);
                if z.is_finite() {
                    Ok(z)
                } else {
                    Err(bags::Error::Invalid)
                }
            })
            .map_err(Error::Bag)?;
        self.refresh_poses()?;
        Ok(id)
    }
    pub fn stamp(&self) -> Option<u64> {
        self.stamp
    }
    pub fn retained_bytes(&self) -> usize {
        self.bags.retained_bytes()
            + self.events.capacity() * std::mem::size_of::<Event>()
            + (self.poses.capacity() + self.next.capacity()) * std::mem::size_of::<BagPose>()
            + self.external_bytes()
            + self.actual_bytes()
    }
    /// Bridge invokes only for an actual new successful Traffic step, after Crowd
    /// update and before both body passes. Initialization/Held never ages bags.
    pub fn begin_step<'a, 'b, G: Ground>(
        &'a mut self,
        stamp: u64,
        dt: f64,
        eye: [f64; 2],
        world: &'a G,
        input: &'a mut Inputs<'b>,
    ) -> Result<Step<'a, 'b, G>, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if stamp == 0 || self.stamp.is_some_and(|s| stamp <= s) {
            return Err(Error::Sequence);
        }
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) || !eye.into_iter().all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        self.source_open = self.retains_external();
        self.events.clear();
        self.stamp = Some(stamp);
        self.work = self.external_preparation_work;
        self.external_preparation_work = 0;
        let result = self
            .bags
            .update(dt, eye, &mut |x, y| {
                if !world.ready(x, y) {
                    return Err(bags::Error::Unready);
                }
                let z = world.height(x, y);
                if z.is_finite() {
                    Ok(z)
                } else {
                    Err(bags::Error::Invalid)
                }
            })
            .map_err(Error::Bag);
        if let Err(e) = result {
            self.fault = Some(e);
            return Err(e);
        }
        Ok(Step {
            owner: self,
            world,
            input,
            retain_external: false,
        })
    }
    pub(super) fn retains_external(&self) -> bool {
        #[cfg(feature = "rapier-physics")]
        {
            self.external.is_some() || self.contact_scope.is_some()
        }
        #[cfg(not(feature = "rapier-physics"))]
        {
            false
        }
    }
    pub(super) fn resume_step<'a, 'b, G: Ground>(
        &'a mut self,
        stamp: u64,
        world: &'a G,
        input: &'a mut Inputs<'b>,
    ) -> Result<Step<'a, 'b, G>, Error> {
        if self.fault.is_some()
            || self.stamp != Some(stamp)
            || !self.retains_external()
            || !self.source_open
        {
            return Err(Error::Sequence);
        }
        Ok(Step {
            owner: self,
            world,
            input,
            retain_external: true,
        })
    }
    /// One post-contact CPU packet extraction. Newly dropped bags are age0 and
    /// use actual source heading/height. Failed publication retains the old packet.
    pub fn refresh_poses(&mut self) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        self.next.clear();
        for b in self.bags.list() {
            let m = glam::DMat4::from_translation(glam::DVec3::new(b.x, b.height, -b.y))
                * glam::DMat4::from_rotation_y(b.heading);
            let m = m.as_mat4();
            if !m.is_finite() {
                self.fault = Some(Error::Invalid);
                return Err(Error::Invalid);
            }
            if self.next.len() == 128 {
                self.fault = Some(Error::Limit);
                return Err(Error::Limit);
            }
            self.next.push(BagPose {
                bag_id: b.id,
                colour: b.colour,
                x: b.x,
                y: b.y,
                height: b.height,
                age: b.age,
                model: m.to_cols_array_2d(),
            });
        }
        std::mem::swap(&mut self.poses, &mut self.next);
        Ok(())
    }
    fn actual_status(&self) -> serde_json::Value {
        #[cfg(feature = "rapier-physics")]
        {
            self.actual.as_ref().map_or(serde_json::Value::Null,|a|serde_json::json!({"car":format!("{:?}",a.key),"scope":a.stamp,"source_work":a.prepared.as_ref().map_or(0,|p|p.work()),"ready_candidate":a.prepared.as_ref().is_some_and(|p|p.complete()),"support":self.support,"retained_bytes":self.actual_bytes()}))
        }
        #[cfg(not(feature = "rapier-physics"))]
        {
            serde_json::Value::Null
        }
    }
    fn contact_support_status(&self)->serde_json::Value{
        #[cfg(feature="rapier-physics")]
        {self.contact_support.as_ref().map_or(serde_json::Value::Null,contact_support::Hold::status)}
        #[cfg(not(feature="rapier-physics"))]
        {serde_json::Value::Null}
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_cycle_contacts","stamp":self.stamp,"events":self.events,"bags":self.poses,"source_work":self.work,"actual_birth":self.actual_status(),"contact_support":self.contact_support_status(),"last_external_refusal":self.last_external_refusal.map(|e|format!("{e:?}")),"fault":self.fault.map(|e|format!("{e:?}")),"cpu_bytes":self.retained_bytes(),"missing":["source_full_fences","source_full_ground"]})
    }
}
impl<G: Ground> CycleEffects for Step<'_, '_, G> {
    fn smash(&mut self, hit:native_motion::Smash<'_>) {
        if let Some(crash)=&mut self.input.crash { crash(hit,self.input.random); }
    }
    #[cfg(feature="rapier-physics")]
    fn contact_support_pending(&self)->bool{self.owner.contact_support.is_some()}
    #[cfg(feature="rapier-physics")]
    fn prepare_contact_support(&mut self,bodies:&[(Key,native_motion::Body<'_>)])->Result<(),native_motion::Error>{
        self.owner.prepare_contact_support(self.world,bodies)
    }
    fn begin_external_contacts(
        &mut self,
        stamp: Option<(u64, u64)>,
    ) -> Result<(), native_motion::Error> {
        #[cfg(feature="rapier-physics")]
        if let Some(scope)=stamp {
            if self.owner.contact_scope.is_some_and(|old|old!=scope){return Err(native_motion::Error::Sequence);}
            self.owner.contact_scope=Some(scope);
            self.owner.source_open=true;
        }
        #[cfg(feature = "rapier-physics")]
        if let Some((_, expected)) = &self.owner.external {
            if stamp != Some(*expected) {
                return Err(native_motion::Error::Sequence);
            }
            self.owner.external_active = true;
        }
        #[cfg(not(feature = "rapier-physics"))]
        let _ = stamp;
        Ok(())
    }
    fn end_external_contacts(&mut self) -> Result<(), native_motion::Error> {
        #[cfg(feature = "rapier-physics")]
        if !self.retain_external {
            self.owner
                .cancel_external(self.input.crowd)
                .map_err(|_| native_motion::Error::Sequence)?;
        }
        self.owner.external_active = false;
        Ok(())
    }
    fn preflight(&mut self, key: Key, car: &Car) -> Result<(), native_motion::Error> {
        if self.owner.fault.is_some() {
            return Err(native_motion::Error::Provider);
        }
        if car.two_wheel().is_none() || car.rider.is_none() {
            return Ok(());
        }
        let Key::City(_) = key else {
            return Err(native_motion::Error::MissingCycleEffects);
        };
        if self.owner.events.len() == 1024 {
            return Err(native_motion::Error::Limit);
        }
        #[cfg(feature = "rapier-physics")]
        if self.owner.external.is_some() {
            let Key::City(id) = key else {
                return Err(native_motion::Error::MissingCycleEffects);
            };
            let (token, _) = self
                .owner
                .external
                .as_ref()
                .ok_or(native_motion::Error::Sequence)?;
            return self
                .input
                .crowd
                .preflight_r2_ejection(token, id, car, self.input.graph)
                .map_err(|error| {
                    self.owner.last_external_refusal = Some(error);
                    tracing::error!(?id, ?error, "R2 rider ejection preflight");
                    native_motion::Error::Provider
                });
        }
        self.input
            .crowd
            .preflight_cycle_ejection(self.input.graph)
            .map_err(|e| {
                self.owner.fault = Some(Error::Crowd(e));
                native_motion::Error::Provider
            })?;
        if car.courier.is_some() {
            self.owner.bags.can_drop().map_err(|e| {
                self.owner.fault = Some(Error::Bag(e));
                native_motion::Error::Provider
            })?;
        }
        Ok(())
    }
    fn prepare_throw(
        &mut self,
        key: Key,
        car: &Car,
        velocity: [f64; 2],
        hurt: u8,
    ) -> Result<(), native_motion::Error> {
        #[cfg(feature = "rapier-physics")]
        if let Some((token, stamp)) = &self.owner.external {
            if car.cycle_rider().is_none() {
                return Ok(());
            }
            let Key::City(id) = key else {
                return Err(native_motion::Error::MissingCycleEffects);
            };
            if self.owner.actual.is_none() {
                self.owner.actual = Some(ActualThrow {
                    key,
                    stamp: *stamp,
                    velocity,
                    hurt,
                    position: [car.x, car.y, car.h],
                    prepared: None,
                });
            }
            let pending = self.owner.actual.as_mut().unwrap();
            if pending.key != key
                || pending.stamp != *stamp
                || pending.velocity != velocity
                || pending.hurt != hurt
                || pending.position != [car.x, car.y, car.h]
            {
                return Err(native_motion::Error::Sequence);
            }
            let mut input = EjectionInput {
                graph: self.input.graph,
                owner: &mut self.owner.throw,
                bags: &mut self.owner.bags,
                wardrobe: self.input.wardrobe,
                random: self.input.random,
                ready: self.input.ready,
            };
            let outcome = self
                .input
                .crowd
                .prepare_actual_r2_ejection(
                    token,
                    id,
                    self.world,
                    car,
                    velocity,
                    hurt,
                    &mut pending.prepared,
                    &mut input,
                    &mut |bounds| self.world.ready_region(bounds),
                )
                .map_err(|error| {
                    self.owner.fault = Some(Error::Ejection(error));
                    native_motion::Error::Provider
                })?;
            self.owner.support = match outcome {
                crate::native_crowd::rider_reservation::ActualReadiness::Ready => None,
                crate::native_crowd::rider_reservation::ActualReadiness::Support(bounds) => {
                    Some(bounds)
                }
                crate::native_crowd::rider_reservation::ActualReadiness::Picture => None,
            };
            return if matches!(
                outcome,
                crate::native_crowd::rider_reservation::ActualReadiness::Ready
            ) {
                Ok(())
            } else {
                Err(native_motion::Error::Held)
            };
        }
        let _ = (key, car, velocity, hurt);
        Ok(())
    }
    fn throw_rider(
        &mut self,
        key: Key,
        car: &mut Car,
        velocity: [f64; 2],
        hurt: u8,
    ) -> Result<(), native_motion::Error> {
        self.preflight(key, car)?;
        if car.two_wheel().is_none() {
            return Ok(());
        }
        let had_rider = car.rider.is_some();
        let source_look = car.cycle_rider().map(|r| r.look);
        let external = {
            #[cfg(feature = "rapier-physics")]
            {
                self.owner
                    .external_active
                    .then(|| self.owner.external.as_ref().unwrap().1)
            }
            #[cfg(not(feature = "rapier-physics"))]
            {
                None
            }
        };
        let mut input = EjectionInput {
            graph: self.input.graph,
            owner: &mut self.owner.throw,
            bags: &mut self.owner.bags,
            wardrobe: self.input.wardrobe,
            random: self.input.random,
            ready: self.input.ready,
        };
        #[cfg(feature = "rapier-physics")]
        let result = if self.owner.external.is_some() {
            let Key::City(id) = key else {
                return Err(native_motion::Error::MissingCycleEffects);
            };
            let (token, _) = self
                .owner
                .external
                .as_ref()
                .ok_or(native_motion::Error::Sequence)?;
            self.input.crowd.throw_r2_rider(
                token,
                id,
                self.world,
                car,
                velocity,
                hurt,
                &mut input,
                self.owner.actual.as_ref().and_then(|a| a.prepared.as_ref()),
            )
        } else {
            self.input
                .crowd
                .throw_cycle_rider(self.world, car, velocity, hurt, &mut input)
        };
        #[cfg(not(feature = "rapier-physics"))]
        let result = self
            .input
            .crowd
            .throw_cycle_rider(self.world, car, velocity, hurt, &mut input);
        self.owner.work = self
            .owner
            .work
            .checked_add(self.owner.throw.work())
            .filter(|w| *w <= 1024*(100_000+8))
            .ok_or_else(|| {
                self.owner.fault = Some(Error::Limit);
                native_motion::Error::Limit
            })?;
        match result {
            Ok(Some(out)) => {
                #[cfg(feature = "rapier-physics")]
                {
                    self.owner.actual = None;
                    self.owner.support = None;
                }
                let Key::City(id) = key else {
                    return Err(native_motion::Error::MissingCycleEffects);
                };
                self.owner.events.push(Event {
                    car: id,
                    person: out.person,
                    bag: out.bag,
                    source_look,
                    external,
                });
                Ok(())
            }
            Ok(None) => {
                if had_rider {
                    self.owner.fault = Some(Error::Invalid);
                    return Err(native_motion::Error::Provider);
                }
                Ok(())
            }
            Err(e) => {
                self.owner.fault = Some(Error::Ejection(e));
                Err(native_motion::Error::Provider)
            }
        }
    }
}
