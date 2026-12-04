//! Actual main.ts person pass over NativeKnown actors, after both car/body
//! passes. No car, lease or independent movement controller is created here.
use crate::{
    native_crowd::NativeCrowd,
    native_motion::{HostBodies, Key, NativeMotion},
    native_traffic::{BodyKey, NativeTraffic},
};
use sop_core::{
    city_identity::CityActorId,
    driving::{Car, body_contact::Role},
    network::NetworkError,
    person_contact::Capsule,
    play::{Game, Ground},
    support::ROOFTOP,
};
pub use sop_core::funicular::contact as funicular;
#[derive(Clone, Copy, Debug)]
pub enum Event {
    PlayerHurt {
        points: f64,
    },
    Shake {
        amount: f64,
    },
    PersonCrash {
        car: Key,
        point: [f64; 2],
        speed: f64,
        mass: f64,
    },
}
/// Diagnostic source mutations, not invented global gameplay/audio events.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub enum Mutation {
    FunicularCivilianPush{person:CityActorId,epoch:u32,car:usize,from:[f64;2],to:[f64;2]},
    FunicularExternalPush{person:ExternalKey,epoch:u32,car:usize,from:[f64;2],to:[f64;2]},
    FunicularPlayerPush{epoch:u32,car:usize,from:[f64;2],to:[f64;2]},
    FunicularPlayerKnock{epoch:u32,car:usize,velocity:[f64;2]},
    TramCivilianPush{person:CityActorId,tram:sop_core::trams::TramId,from:[f64;2],to:[f64;2]},
    TramExternalPush{person:ExternalKey,tram:sop_core::trams::TramId,from:[f64;2],to:[f64;2]},
    TramPlayerPush{tram:sop_core::trams::TramId,from:[f64;2],to:[f64;2]},
    TramPlayerKnock{tram:sop_core::trams::TramId,velocity:[f64;2]},
    ExternalKnock {
        person: ExternalKey,
        car: Key,
        velocity: [f64; 2],
    },
    ExternalPush {
        person: ExternalKey,
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
    CivilianLeap {
        person: CityActorId,
        car: Key,
        normal: [f64; 2],
    },
    CivilianPush {
        person: CityActorId,
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
    PlayerKnock {
        car: Key,
        velocity: [f64; 2],
        carried: bool,
    },
    PlayerPush {
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
    PlayerCarry {
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
}
/// Full actor generation and real owner; effect delivery must match both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum ExternalOwner {
    Dustman,
    Medic,
    Fighter,
    #[allow(
        dead_code,
        reason = "Actual police owner is wired with the complete arrest feature"
    )]
    Officer,
    #[allow(
        dead_code,
        reason = "Inspector admission awaits its actual arrest consumer"
    )]
    Inspector,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ExternalKey {
    pub id: CityActorId,
    pub owner: ExternalOwner,
}
#[derive(Clone, Copy, Debug)]
pub struct ExternalPerson {
    pub point: [f64; 2],
    pub height: f64,
    pub down: f64,
    pub held: bool,
}
/// Genuine same-Scene contact, delivered in this existing Source person phase.
#[cfg(feature="rapier-physics")]
pub struct RigidExternalContact {
    pub person:ExternalKey,
    pub car:Key,
    pub velocity:[f64;2],
    pub normal:[f64;2],
    pub speed:f64,
    pub capsule:Capsule,
}
/// Source police/inspector people remain in their actual owners. No lease or
/// mutable Person escapes; foreign/stale effects must refuse without mutation.
pub trait ExternalPeople {
    /// Optional actual primary namespace for a borrowed independent service.
    fn namespace(&self) -> Option<&sop_core::city_identity::CityIds> { None }
    #[cfg(feature = "rapier-physics")]
    fn rigid_contains(&self, _id: CityActorId) -> bool { false }
    #[cfg(feature = "rapier-physics")]
    fn prepare_rigid(&mut self, _stamp:(u64,u64), _selected:&dyn Fn(CityActorId)->bool) -> Result<(),NetworkError> {
        Err(NetworkError::Invalid("external rigid person preparation absent"))
    }
    /// true=live, false=retired before effects. The owner consumes its one
    /// existing witness; an absent/default provider cannot fabricate one.
    #[cfg(feature = "rapier-physics")]
    fn consume_rigid(&mut self, _stamp:(u64,u64), _key:ExternalKey, _live:bool) -> Result<bool,NetworkError> {
        Err(NetworkError::Invalid("external rigid person witness absent"))
    }
    fn visit(
        &self,
        visitor: &mut dyn FnMut(ExternalKey) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError>;
    fn person(&self, key: ExternalKey) -> Option<ExternalPerson>;
    fn knock(&mut self, key: ExternalKey, velocity: [f64; 2]) -> Result<(), NetworkError>;
    fn push(&mut self, key: ExternalKey, to: [f64; 2]) -> Result<(), NetworkError>;
    /// Source crime occurs synchronously after knock and crash notification,
    /// only for the actual controlled player car (hitCop versus fare inspector).
    fn hit_by_player(
        &mut self,
        key: ExternalKey,
        at: [f64; 2],
        crowd: &NativeCrowd,
    ) -> Result<(), NetworkError>;
}
/// A single real owner may supply both bodies and independently owned people.
/// Each borrow ends before the next synchronous effect; no alias is created.
pub trait PeopleHost {
    type Host: crate::native_motion::HostBodies;
    fn host(&self) -> &Self::Host;
    fn host_mut(&mut self) -> &mut Self::Host;
    fn visit(
        &self,
        visitor: &mut dyn FnMut(ExternalKey) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError>;
    fn person(&self, key: ExternalKey) -> Option<ExternalPerson>;
    fn knock(&mut self, key: ExternalKey, velocity: [f64; 2]) -> Result<(), NetworkError>;
    fn push(&mut self, key: ExternalKey, to: [f64; 2]) -> Result<(), NetworkError>;
    fn hit_by_player(
        &mut self,
        key: ExternalKey,
        at: [f64; 2],
        crowd: &NativeCrowd,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), NetworkError>;
}
struct Separate<'a, H, E> {
    host: &'a mut H,
    people: &'a mut E,
}
impl<H: crate::native_motion::HostBodies, E: ExternalPeople> PeopleHost for Separate<'_, H, E> {
    type Host = H;
    fn host(&self) -> &H {
        self.host
    }
    fn host_mut(&mut self) -> &mut H {
        self.host
    }
    fn visit(
        &self,
        v: &mut dyn FnMut(ExternalKey) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        self.people.visit(v)
    }
    fn person(&self, k: ExternalKey) -> Option<ExternalPerson> {
        self.people.person(k)
    }
    fn knock(&mut self, k: ExternalKey, v: [f64; 2]) -> Result<(), NetworkError> {
        self.people.knock(k, v)
    }
    fn push(&mut self, k: ExternalKey, v: [f64; 2]) -> Result<(), NetworkError> {
        self.people.push(k, v)
    }
    fn hit_by_player(
        &mut self,
        k: ExternalKey,
        v: [f64; 2],
        c: &NativeCrowd,
        _: &mut dyn FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        self.people.hit_by_player(k, v, c)
    }
}
struct NoExternalPeople;
impl ExternalPeople for NoExternalPeople {
    fn visit(
        &self,
        _: &mut dyn FnMut(ExternalKey) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        Ok(())
    }
    fn person(&self, _: ExternalKey) -> Option<ExternalPerson> {
        None
    }
    fn knock(&mut self, _: ExternalKey, _: [f64; 2]) -> Result<(), NetworkError> {
        Err(NetworkError::Invalid("absent external person"))
    }
    fn push(&mut self, _: ExternalKey, _: [f64; 2]) -> Result<(), NetworkError> {
        Err(NetworkError::Invalid("absent external person"))
    }
    fn hit_by_player(
        &mut self,
        _: ExternalKey,
        _: [f64; 2],
        _: &NativeCrowd,
    ) -> Result<(), NetworkError> {
        Err(NetworkError::Invalid("absent external person"))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub cars: usize,
    pub records: usize,
    pub work: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            cars: 1025,
            records: 20_480,
            work: 100_000,
        }
    }
}
#[derive(Clone, Copy)]
struct Body {
    key: Key,
    capsule: Capsule,
    role: Role,
    external: bool,
}
// The external tag fits the existing role/alignment word of each source body.
const _:()=assert!(std::mem::size_of::<Body>()<=std::mem::size_of::<Key>()+std::mem::size_of::<Capsule>()+8);
#[derive(Clone, Copy)]
struct Carrier {
    key: Key,
    position: [f64; 2],
    heading: f64,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Receipt {
    pub updated: bool,
    pub queries: usize,
    pub candidates: usize,
    pub hits: usize,
    pub held: usize,
    pub work: usize,
}
pub struct NativePersonContacts {
    _memory: Option<sop_core::network::GraphMemory>,
    civilian_ids: Vec<CityActorId>,
    external_keys: Vec<ExternalKey>,
    external_bodies: [Option<Key>; 2],
    bodies: Vec<Option<Body>>,
    marks: Vec<Option<(Key, u64)>>,
    candidates: Vec<Key>,
    events: Vec<Event>,
    mutations: Vec<Mutation>,
    carrier: Option<Carrier>,
    limits: Limits,
    fault: Option<NetworkError>,
    last_sequence: Option<u64>,
    bus_passenger: Option<CityActorId>,
    funicular_passenger:Option<crate::native_funicular_passenger::Passenger>,
    funicular_frame:Option<funicular::Frame>,
    query_stamp: u64,
    last: Receipt,
}
impl NativePersonContacts {
    pub(crate) fn set_bus_passenger(&mut self,id:Option<CityActorId>){self.bus_passenger=id;}
    pub(crate)fn set_standing_passenger(&mut self,p:Option<crate::native_funicular_passenger::Passenger>,epoch:u32)->Result<(),NetworkError>{if p.as_ref().is_some_and(|p|!p.current(epoch)){return Err(NetworkError::Invalid("standing-transit passenger epoch"));}self.funicular_passenger=p;Ok(())}
    pub(crate)fn set_funicular_passenger(&mut self,p:Option<crate::native_funicular_passenger::Passenger>,epoch:u32)->Result<(),NetworkError>{self.set_standing_passenger(p,epoch)}
    pub(crate) fn set_funicular_frame(&mut self,frame:Option<funicular::Frame>,epoch:u32)->Result<(),NetworkError>{
        if frame.is_some_and(|f|f.epoch!=epoch||epoch==0){return Err(NetworkError::Invalid("funicular contact frame epoch"));}self.funicular_frame=frame;Ok(())
    }
    pub fn new(limits: Limits) -> Result<Self, NetworkError> {
        Self::new_configured(limits, crate::native_crowd::MAX_CIVILIANS, None)
    }
    pub(crate) fn new_population(limits: Limits, people: usize, budget: &sop_core::network::GraphBudget) -> Result<Self, NetworkError> {
        if people == 0 || limits.cars == 0 || limits.cars > 1025 || limits.records == 0
            || limits.records > 20_480 || limits.work == 0 || limits.work > 100_000
            || people > sop_core::crowd::population::PEOPLE * sop_core::crowd::population::MAX_FACTOR
            + sop_core::crowd::population::EXTRA_PICTURES { return Err(NetworkError::Limit("Source person contact roster")); }
        let bytes = std::mem::size_of::<Self>() + 64
            + people * std::mem::size_of::<CityActorId>()
            + 1025 * (std::mem::size_of::<Option<Body>>() + std::mem::size_of::<Option<(Key, u64)>>())
            + 1024 * std::mem::size_of::<ExternalKey>()
            + limits.cars * std::mem::size_of::<Key>()
            + limits.records * (std::mem::size_of::<Event>() + std::mem::size_of::<Mutation>());
        let memory = budget.reserve_memory(bytes)?;
        let out = Self::new_configured(limits, people, Some(memory))?;
        if out.retained_bytes() > bytes { return Err(NetworkError::Limit("actual person contact owner invoice")); }
        Ok(out)
    }
    fn new_configured(limits: Limits, people: usize, memory: Option<sop_core::network::GraphMemory>) -> Result<Self, NetworkError> {
        if limits.cars == 0
            || limits.cars > 1025
            || limits.records == 0
            || limits.records > 20_480
            || limits.work == 0
            || limits.work > 100_000
        {
            return Err(NetworkError::Limit("native person contact limits"));
        }
        fn reserve<T>(n: usize) -> Result<Vec<T>, NetworkError> {
            let mut out = Vec::new();
            out.try_reserve_exact(n)
                .map_err(|_| NetworkError::Limit("native person contact allocation"))?;
            Ok(out)
        }
        let mut bodies = reserve(1025)?;
        bodies.resize(1025, None);
        let mut marks = reserve(1025)?;
        marks.resize(1025, None);
        Ok(Self {
            _memory: memory, civilian_ids: reserve(people)?,
            external_bodies: [None; 2],
            bodies,
            external_keys: reserve(1024)?,
            marks,
            candidates: reserve(limits.cars)?,
            events: reserve(limits.records)?,
            mutations: reserve(limits.records)?,
            carrier: None,
            limits,
            fault: None,
            last_sequence: None,
            bus_passenger: None,
            funicular_passenger:None,
            funicular_frame:None,
            query_stamp: 0,
            last: Receipt::default(),
        })
    }
    pub fn reset(&mut self) {
        self.bus_passenger = None;
        self.funicular_passenger=None;
        self.funicular_frame=None;
        self.external_bodies = [None; 2];
        self.bodies.fill(None);
        self.external_keys.clear();
        self.marks.fill(None);
        self.candidates.clear();
        self.events.clear();
        self.mutations.clear();
        self.carrier = None;
        self.fault = None;
        self.last_sequence = None;
        self.query_stamp = 0;
        self.last = Receipt::default();
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    pub fn mutations(&self) -> &[Mutation] {
        &self.mutations
    }
    pub fn fault(&self) -> Option<NetworkError> {
        self.fault
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.civilian_ids.capacity() * std::mem::size_of::<CityActorId>()
            + self.external_keys.capacity() * std::mem::size_of::<ExternalKey>()
            + self.bodies.capacity() * std::mem::size_of::<Option<Body>>()
            + self.marks.capacity() * std::mem::size_of::<Option<(Key, u64)>>()
            + self.candidates.capacity() * std::mem::size_of::<Key>()
            + self.events.capacity() * std::mem::size_of::<Event>()
            + self.mutations.capacity() * std::mem::size_of::<Mutation>()
    }
    fn charge(&mut self) -> Result<(), NetworkError> {
        if self.last.work == self.limits.work {
            return Err(NetworkError::Limit("native person contact work"));
        }
        self.last.work += 1;
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub fn rigid_external(&mut self,owner:&mut impl PeopleHost,crowd:&NativeCrowd,ground:&impl Ground,hit:RigidExternalContact,random:&mut dyn FnMut()->f64)->Result<(),NetworkError>{
        self.charge()?;
        if !hit.velocity.into_iter().chain(hit.normal).chain([hit.speed,hit.capsule.mass]).all(f64::is_finite)||hit.speed<0.{return Err(NetworkError::Invalid("R2 external person values"));}
        let p=owner.person(hit.person).ok_or(NetworkError::Invalid("R2 live external person disappeared"))?;
        if p.held{return Err(NetworkError::Invalid("R2 external person held after preflight"));}
        if self.events.len()+self.mutations.len()+3>self.limits.records{return Err(NetworkError::Limit("R2 external person records"));}
        self.last.hits+=1;
        if hit.speed>3.&&p.down<=0.{
            let velocity=[hit.velocity[0]*0.9+hit.normal[0]*2.,hit.velocity[1]*0.9+hit.normal[1]*2.];
            owner.knock(hit.person,velocity)?;
            self.mutation(Mutation::ExternalKnock{person:hit.person,car:hit.car,velocity})?;
            if !matches!(hit.person.owner,ExternalOwner::Medic|ExternalOwner::Fighter){self.event(Event::PersonCrash{car:hit.car,point:p.point,speed:hit.speed,mass:hit.capsule.mass})?;}
            if owner.host().controls(hit.car){owner.hit_by_player(hit.person,p.point,crowd,random)?;}
        }
        // Rapier already supplied the physical response. Only the established
        // Source person correction is applied, using the actual car capsule.
        if let Some(c)=hit.capsule.hit(p.point,Some(p.height),0.3)?&&self.external_free(ground,hit.person,c.target)?{
            owner.push(hit.person,c.target)?;
            self.mutation(Mutation::ExternalPush{person:hit.person,car:hit.car,from:p.point,to:c.target})?;
        }
        Ok(())
    }
    fn record(&self) -> Result<(), NetworkError> {
        if self.events.len() + self.mutations.len() >= self.limits.records {
            Err(NetworkError::Limit("native person contact records"))
        } else {
            Ok(())
        }
    }
    fn mutation(&mut self, m: Mutation) -> Result<(), NetworkError> {
        self.record()?;
        self.mutations.push(m);
        Ok(())
    }
    fn event(&mut self, e: Event) -> Result<(), NetworkError> {
        self.record()?;
        self.events.push(e);
        Ok(())
    }
    fn insert(
        &mut self,
        key: Key,
        car: &Car,
        height: Option<f64>,
        role: Role,
    ) -> Result<(), NetworkError> {
        self.charge()?;
        let index = index(key)?;
        if self.bodies[index].is_some() {
            return Err(NetworkError::Invalid("duplicate person-pass car owner"));
        }
        self.bodies[index] = Some(Body {
            key,
            capsule: Capsule::from_car(car, height)?,
            role,
            external: car.external_motion.is_some(),
        });
        Ok(())
    }
    fn body(&self, key: Key) -> Result<Body, NetworkError> {
        self.bodies
            .get(index(key)?)
            .and_then(|v| *v)
            .filter(|b| b.key == key)
            .ok_or(NetworkError::Invalid("missing current person-pass car"))
    }
    fn query(&mut self, traffic: &NativeTraffic, at: [f64; 2]) -> Result<(), NetworkError> {
        self.charge()?;
        self.last.queries += 1;
        self.candidates.clear();
        self.query_stamp = self.query_stamp.checked_add(1).unwrap_or_else(|| {
            self.marks.fill(None);
            1
        });
        let stamp = self.query_stamp;
        traffic.frozen_body_circles(at, 5., &mut |key, _| {
            self.charge()?;
            let key = match key {
                BodyKey::Foreground => Key::Foreground,
                BodyKey::City(id) => Key::City(id),
            };
            if self.external_bodies.contains(&Some(key)) {
                return Ok(());
            }
            if self.body(key)?.external{return Ok(());}
            let i = index(key)?;
            if self.marks[i] == Some((key, stamp)) {
                return Ok(());
            }
            self.marks[i] = Some((key, stamp));
            if self.candidates.len() == self.limits.cars {
                return Err(NetworkError::Limit("native person candidates"));
            }
            self.body(key)?;
            self.candidates.push(key);
            self.last.candidates += 1;
            Ok(())
        })
    }
    fn free(&mut self, ground: &impl Ground, point: [f64; 2]) -> Result<bool, NetworkError> {
        self.charge()?;
        Ok(ground.ready(point[0], point[1]) && ground.base_cell(point[0], point[1]) == 0)
    }
    // Source's car projection can put a centre in a free cell while the
    // officer's real radius intersects a wall, trapping the next axis walk.
    // Use the SAME five Source probes as native_police::blocked before commit.
    fn external_free(
        &mut self,
        ground: &impl Ground,
        person: ExternalKey,
        point: [f64; 2],
    ) -> Result<bool, NetworkError> {
        if !matches!(person.owner, ExternalOwner::Officer | ExternalOwner::Dustman) {
            return self.free(ground, point);
        }
        for [x, y] in sop_core::police::foot_samples(point) {
            self.charge()?;
            if !ground.ready(x, y) || ground.base_cell(x, y) != 0 {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn walker_free(
        &mut self,
        ground: &impl Ground,
        game: &Game,
        point: [f64; 2],
    ) -> Result<bool, NetworkError> {
        let level = game.walker_support.level.unwrap_or(0);
        let z = game
            .walker_support
            .height
            .ok_or(NetworkError::Invalid("player contact support absent"))?;
        for d in [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]] {
            self.charge()?;
            let x = point[0] + d[0];
            let y = point[1] + d[1];
            if !ground.ready(x, y) || ground.cell_at(x, y, level, z) != 0 {
                return Ok(false);
            }
        }
        // Same native foot collision/support policy; complete source fences
        // remain an explicit NativeKnown fidelity gap.
        Ok(true)
    }
    /// Once per successful actual Traffic/body frame. Call before final crowd,
    /// avatar/camera extraction and consume ordered effects in this same step.
    #[allow(clippy::too_many_arguments)]
    #[allow(
        dead_code,
        reason = "Legacy Game wrapper remains used by focused source regressions"
    )]
    pub fn step(
        &mut self,
        crowd: &mut NativeCrowd,
        game: &mut Game,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        ground: &impl Ground,
        dt: f64,
        updated: bool,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Receipt, NetworkError> {
        self.step_owned(crowd, game, traffic, motion, ground, dt, updated, random)
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn step_owned(
        &mut self,
        crowd: &mut NativeCrowd,
        host: &mut impl crate::native_motion::HostBodies,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        ground: &impl Ground,
        dt: f64,
        updated: bool,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Receipt, NetworkError> {
        self.step_owned_with_people(
            crowd,
            host,
            traffic,
            motion,
            ground,
            dt,
            updated,
            random,
            &mut NoExternalPeople,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn step_owned_with_people(
        &mut self,
        crowd: &mut NativeCrowd,
        host: &mut impl crate::native_motion::HostBodies,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        ground: &impl Ground,
        dt: f64,
        updated: bool,
        random: &mut dyn FnMut() -> f64,
        external: &mut impl ExternalPeople,
    ) -> Result<Receipt, NetworkError> {
        self.step_owner(
            crowd,
            &mut Separate {
                host,
                people: external,
            },
            traffic,
            motion,
            ground,
            dt,
            updated,
            random,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn step_owner(
        &mut self,
        crowd: &mut NativeCrowd,
        owner: &mut impl PeopleHost,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        ground: &impl Ground,
        dt: f64,
        updated: bool,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Receipt, NetworkError> {
        self.step_owner_with_trams(crowd,owner,traffic,motion,ground,dt,updated,random,None)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn step_owner_with_trams(
        &mut self,
        crowd: &mut NativeCrowd,
        owner: &mut impl PeopleHost,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        ground: &impl Ground,
        dt: f64,
        updated: bool,
        random: &mut dyn FnMut() -> f64,
        tram_frame:Option<crate::native_motion::trams::Frame<'_>>,
    ) -> Result<Receipt, NetworkError> {
        let riding=self.funicular_passenger.is_some() || tram_frame.is_some_and(|f|f.riding()) || self.bus_passenger.is_some_and(|id|traffic.vehicle(id).or_else(||motion.vehicle(id)).is_some_and(|v|matches!(v.car.body_key(),"bus"|"minibus")));
        let trams=tram_frame.map(|f|f.bodies()).unwrap_or_default();
        let funicular=self.funicular_frame;
        if let Some(e) = self.fault {
            return Err(e);
        }
        self.events.clear();
        self.mutations.clear();
        self.last = Receipt::default();
        if !updated || owner.host().game().paused || dt == 0. {
            return Ok(self.last);
        }
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(NetworkError::Invalid("native person contact dt"));
        }
        let sequence = traffic.step_sequence();
        if sequence == 0 || self.last_sequence == Some(sequence) {
            return Err(NetworkError::Invalid("native person contact replay/phase"));
        }
        let result = (|| {
            self.external_keys.clear();
            owner.visit(&mut |key| {
                self.charge()?;
                if key.id.slot() >= 1024 || self.external_keys.len() == 1024 {
                    return Err(NetworkError::Limit("external person identities"));
                }
                for existing in &self.external_keys {
                    if existing.id.slot() == key.id.slot() {
                        return Err(NetworkError::Invalid("duplicate external person slot"));
                    }
                }
                if crowd
                    .contact_people()
                    .any(|(id, _, _)| id.slot() == key.id.slot())
                {
                    return Err(NetworkError::Invalid("external person also owned by Crowd"));
                }
                let p = owner
                    .person(key)
                    .ok_or(NetworkError::Invalid("external person owner"))?;
                if !p
                    .point
                    .into_iter()
                    .chain([p.height, p.down])
                    .all(f64::is_finite)
                {
                    return Err(NetworkError::Invalid("external person state"));
                }
                self.external_keys.push(key);
                Ok(())
            })?;
            self.bodies.fill(None);
            let keys = owner.host().keys();
            self.external_bodies = keys.map(|key| {
                key.filter(|&k| {
                    owner
                        .host()
                        .body(k)
                        .is_some_and(|b| b.car.external_motion.is_some())
                })
            });
            if self
                .carrier
                .is_some_and(|c| self.external_bodies.contains(&Some(c.key)))
            {
                self.carrier = None;
            }
            if owner.host().external_count() > 1024 {
                return Err(NetworkError::Limit("external person-pass body count"));
            }
            if traffic.agents().len()
                + motion.loose().len()
                + keys.iter().flatten().count()
                + owner.host().external_count()
                > self.limits.cars
            {
                return Err(NetworkError::Limit("native person car table"));
            }
            for key in keys.into_iter().flatten() {
                if self.external_bodies.contains(&Some(key)) {
                    continue;
                }
                let b = owner
                    .host()
                    .body(key)
                    .ok_or(NetworkError::Invalid("missing owned person-pass body"))?;
                self.insert(
                    key,
                    b.car,
                    b.support.height,
                    if owner.host().controls(key) {
                        Role::Player
                    } else {
                        Role::Loose
                    },
                )?;
            }
            for index in 0..owner.host().external_count() {
                let key = owner
                    .host()
                    .external_key(index)
                    .ok_or(NetworkError::Invalid("external person-pass key"))?;
                if !matches!(key, Key::City(_)) {
                    return Err(NetworkError::Invalid("external foreground alias"));
                }
                let b = owner
                    .host()
                    .body(key)
                    .ok_or(NetworkError::Invalid("external person-pass body"))?;
                self.insert(key, b.car, b.support.height, Role::Loose)?;
            }
            for a in traffic.agents() {
                let v = a.vehicle();
                self.insert(Key::City(v.id()), &v.car, v.support.height, Role::Traffic)?;
            }
            for a in motion.loose() {
                let v = a.vehicle();
                self.insert(Key::City(v.id()), &v.car, v.support.height, Role::Loose)?;
            }
            for key in &self.external_keys {
                if self
                    .bodies
                    .get(key.id.slot() as usize + 1)
                    .is_some_and(Option::is_some)
                {
                    return Err(NetworkError::Invalid("external person also owns car slot"));
                }
            }
            let player_scripted = owner.host().player_scripted();
            let origin = {
                let game = owner.host().game();
                if game.driving {
                    [game.car.x, game.car.y]
                } else {
                    [game.walker.x, game.walker.y]
                }
            };
            self.civilian_ids.clear();
            for (id, _, _) in crowd.contact_people() {
                if self.civilian_ids.len() == self.civilian_ids.capacity() { return Err(NetworkError::Limit("Source person contact snapshot")); }
                self.civilian_ids.push(id);
            }
            for person_index in 0..self.civilian_ids.len() {
                let id = self.civilian_ids[person_index];
                self.charge()?;
                let (p, held) = crowd.contact_person(id)
                    .ok_or(NetworkError::Invalid("person contact civilian"))?;
                if held {
                    self.last.held += 1;
                    continue;
                }
                if (p.x - origin[0]).abs() >= 120. || (p.y - origin[1]).abs() >= 120. {
                    continue;
                }
                for t in trams{
                    self.charge()?;
                    if (t.point[0]-origin[0]).abs()>=150.||(t.point[1]-origin[1]).abs()>=150.{continue}
                    let(p,_)=crowd.contact_person(id).ok_or(NetworkError::Invalid("tram civilian owner"))?;
                    if (p.x-t.point[0]).abs()>=18.||(p.y-t.point[1]).abs()>=18.{continue}
                    if let Some(hit)=sop_core::trams::person_hit(&t.parts,&t.heights,[p.x,p.y],p.support.height,0.3)?&&self.free(ground,hit.target)?{
                        let from=[p.x,p.y];self.record()?;crowd.push_contact(id,hit.target)?;
                        self.mutation(Mutation::TramCivilianPush{person:id,tram:t.key.id(),from,to:hit.target})?;
                    }
                }
                if let Some(frame)=funicular {for f in frame.bodies.into_iter().flatten(){
                    self.charge()?;let(p,_)=crowd.contact_person(id).ok_or(NetworkError::Invalid("funicular civilian owner"))?;
                    if let Some(hit)=f.hit([p.x,p.y],p.support.height,0.3)?&&self.free(ground,hit.target)?{
                        let from=[p.x,p.y];self.record()?;crowd.push_contact(id,hit.target)?;self.mutation(Mutation::FunicularCivilianPush{person:id,epoch:frame.epoch,car:f.car,from,to:hit.target})?;
                    }
                }}
                let(p,_)=crowd.contact_person(id).ok_or(NetworkError::Invalid("funicular civilian remained owned"))?;
                self.query(traffic, [p.x, p.y])?;
                for i in 0..self.candidates.len() {
                    self.charge()?;
                    let body = self.body(self.candidates[i])?;
                    let (_, p, _) = crowd
                        .contact_people()
                        .find(|p| p.0 == id)
                        .ok_or(NetworkError::Invalid("person contact civilian"))?;
                    let Some(hit) = body.capsule.hit([p.x, p.y], p.support.height, 0.3)? else {
                        continue;
                    };
                    self.last.hits += 1;
                    if body.capsule.speed > 3.
                        && p.state != sop_core::crowd::State::Down
                        && body.role != Role::Traffic
                    {
                        self.record()?;
                        crowd.leap_contact(id, hit.normal, random)?;
                        self.mutation(Mutation::CivilianLeap {
                            person: id,
                            car: body.key,
                            normal: hit.normal,
                        })?;
                    }
                    if self.free(ground, hit.target)? {
                        let (p, _) = crowd.contact_person(id).unwrap();
                        let from = [p.x, p.y];
                        self.record()?;
                        crowd.push_contact(id, hit.target)?;
                        self.mutation(Mutation::CivilianPush {
                            person: id,
                            car: body.key,
                            from,
                            to: hit.target,
                        })?;
                    }
                }
            }
            // main.ts officers/inspector follow civilians and precede the player.
            for i in 0..self.external_keys.len() {
                let key = self.external_keys[i];
                self.charge()?;
                let p = owner
                    .person(key)
                    .ok_or(NetworkError::Invalid("external person changed owner"))?;
                if p.held {
                    self.last.held += 1;
                    continue;
                }
                for t in trams{
                    self.charge()?;if(t.point[0]-origin[0]).abs()>=150.||(t.point[1]-origin[1]).abs()>=150.{continue}
                    let p=owner.person(key).ok_or(NetworkError::Invalid("tram external owner"))?;
                    if(p.point[0]-t.point[0]).abs()>=18.||(p.point[1]-t.point[1]).abs()>=18.{continue}
                    if let Some(hit)=sop_core::trams::person_hit(&t.parts,&t.heights,p.point,Some(p.height),0.3)?&&self.external_free(ground,key,hit.target)?{self.record()?;owner.push(key,hit.target)?;self.mutation(Mutation::TramExternalPush{person:key,tram:t.key.id(),from:p.point,to:hit.target})?;}
                }
                if let Some(frame)=funicular{for f in frame.bodies.into_iter().flatten(){
                    self.charge()?;let p=owner.person(key).ok_or(NetworkError::Invalid("funicular external owner"))?;
                    if let Some(hit)=f.hit(p.point,Some(p.height),0.3)?&&self.external_free(ground,key,hit.target)?{
                        self.record()?;owner.push(key,hit.target)?;self.mutation(Mutation::FunicularExternalPush{person:key,epoch:frame.epoch,car:f.car,from:p.point,to:hit.target})?;
                    }
                }}
                let p=owner.person(key).ok_or(NetworkError::Invalid("funicular external remained owned"))?;
                self.query(traffic, p.point)?;
                for j in 0..self.candidates.len() {
                    self.charge()?;
                    let body = self.body(self.candidates[j])?;
                    let p = owner
                        .person(key)
                        .ok_or(NetworkError::Invalid("external effect owner"))?;
                    let Some(hit) = body.capsule.hit(p.point, Some(p.height), 0.3)? else {
                        continue;
                    };
                    self.last.hits += 1;
                    // Reserve the entire bounded hit receipt before the first effect.
                    if self.events.len() + self.mutations.len() + 3 > self.limits.records {
                        return Err(NetworkError::Limit("external person contact records"));
                    }
                    if body.capsule.speed > 3. && p.down <= 0. {
                        let v = body.capsule.velocity;
                        let velocity = [
                            v[0] * 0.9 + hit.normal[0] * 2.,
                            v[1] * 0.9 + hit.normal[1] * 2.,
                        ];
                        owner.knock(key, velocity)?;
                        self.mutation(Mutation::ExternalKnock {
                            person: key,
                            car: body.key,
                            velocity,
                        })?;
                        if !matches!(key.owner,ExternalOwner::Medic|ExternalOwner::Fighter){self.event(Event::PersonCrash {
                            car: body.key,
                            point: p.point,
                            speed: body.capsule.speed,
                            mass: body.capsule.mass,
                        })?;}
                        if body.role == Role::Player {
                            owner.hit_by_player(key, p.point, crowd, random)?;
                        }
                    }
                    if self.external_free(ground, key, hit.target)? {
                        owner.push(key, hit.target)?;
                        self.mutation(Mutation::ExternalPush {
                            person: key,
                            car: body.key,
                            from: p.point,
                            to: hit.target,
                        })?;
                    }
                }
            }
            let game = owner.host_mut().game_mut();
            if !game.driving
                && !player_scripted
                && !riding
                && !game.boarding.active()
                && game.walker.flight.is_none()
                && game.walker_support.level != Some(ROOFTOP)
            {
                if !ground.ready(game.walker.x, game.walker.y) {
                    self.last.held += 1;
                    return Ok(());
                }
                for t in trams{
                    self.charge()?;if(t.point[0]-origin[0]).abs()>=150.||(t.point[1]-origin[1]).abs()>=150.{continue}
                    if(game.walker.x-t.point[0]).abs()>=18.||(game.walker.y-t.point[1]).abs()>=18.{continue}
                    if let Some(hit)=sop_core::trams::person_hit(&t.parts,&t.heights,[game.walker.x,game.walker.y],game.walker_support.height,0.35)?{
                        if self.events.len()+self.mutations.len()+4>self.limits.records{return Err(NetworkError::Limit("tram SELF contact records"))}
                        if self.walker_free(ground,game,hit.target)?{let from=[game.walker.x,game.walker.y];[game.walker.x,game.walker.y]=hit.target;self.mutation(Mutation::TramPlayerPush{tram:t.key.id(),from,to:hit.target})?;}
                        if game.walker.down<=0.&&t.velocity[0]*hit.normal[0]+t.velocity[1]*hit.normal[1]>2.{let velocity=[t.velocity[0]+hit.normal[0]*2.,t.velocity[1]+hit.normal[1]*2.];game.walker.knock(velocity[0],velocity[1]);self.mutation(Mutation::TramPlayerKnock{tram:t.key.id(),velocity})?;self.event(Event::PlayerHurt{points:velocity[0].hypot(velocity[1])*2.5})?;self.event(Event::Shake{amount:0.8})?;}
                    }
                }
                if let Some(frame)=funicular{for f in frame.bodies.into_iter().flatten(){
                    self.charge()?;
                    if let Some(hit)=f.hit([game.walker.x,game.walker.y],game.walker_support.height,0.35)?{
                        if self.events.len()+self.mutations.len()+4>self.limits.records{return Err(NetworkError::Limit("funicular SELF contact records"));}
                        if self.walker_free(ground,game,hit.target)?{let from=[game.walker.x,game.walker.y];[game.walker.x,game.walker.y]=hit.target;self.mutation(Mutation::FunicularPlayerPush{epoch:frame.epoch,car:f.car,from,to:hit.target})?;}
                        // Actual Source funicular threshold is1m/s, and only SELF
                        // is knocked here. Civilians and officers are pushed.
                        if game.walker.down<=0.&&f.velocity[0]*hit.normal[0]+f.velocity[1]*hit.normal[1]>1.{
                            let velocity=[f.velocity[0]+hit.normal[0]*2.,f.velocity[1]+hit.normal[1]*2.];game.walker.knock(velocity[0],velocity[1]);
                            self.mutation(Mutation::FunicularPlayerKnock{epoch:frame.epoch,car:f.car,velocity})?;self.event(Event::PlayerHurt{points:velocity[0].hypot(velocity[1])*2.5})?;self.event(Event::Shake{amount:0.8})?;
                        }
                        break;
                    }
                }}
                if let Some(carrier) = self.carrier
                    && game.walker.down <= 0.
                    && game.walker.perch > 0.3
                {
                    let body = self.body(carrier.key)?;
                    let c = body.capsule;
                    let dh = c.heading - carrier.heading;
                    let cs = dh.cos();
                    let sn = dh.sin();
                    let rx = game.walker.x - carrier.position[0];
                    let ry = game.walker.y - carrier.position[1];
                    let to = [
                        c.position[0] + rx * cs - ry * sn,
                        c.position[1] + rx * sn + ry * cs,
                    ];
                    if self.walker_free(ground, game, to)? {
                        let from = [game.walker.x, game.walker.y];
                        self.record()?;
                        [game.walker.x, game.walker.y] = to;
                        self.mutation(Mutation::PlayerCarry {
                            car: body.key,
                            from,
                            to,
                        })?;
                    }
                    game.walker.h += dh;
                    if c.speed > 8. {
                        let lx = -c.heading.sin();
                        let ly = c.heading.cos();
                        let side = if (game.walker.x - c.position[0]) * lx
                            + (game.walker.y - c.position[1]) * ly
                            >= 0.
                        {
                            1.
                        } else {
                            -1.
                        };
                        let velocity = [
                            c.velocity[0] * 0.6 + side * lx * 3.,
                            c.velocity[1] * 0.6 + side * ly * 3.,
                        ];
                        self.record()?;
                        game.walker.knock(velocity[0], velocity[1]);
                        self.mutation(Mutation::PlayerKnock {
                            car: body.key,
                            velocity,
                            carried: true,
                        })?;
                        self.event(Event::Shake { amount: 0.6 })?;
                    }
                }
                let mut top = 0.;
                let mut under = None;
                self.query(traffic, [game.walker.x, game.walker.y])?;
                for i in 0..self.candidates.len() {
                    self.charge()?;
                    let body = self.body(self.candidates[i])?;
                    let c = body.capsule;
                    let Some(hit) = c.hit(
                        [game.walker.x, game.walker.y],
                        game.walker_support.height,
                        0.35,
                    )?
                    else {
                        continue;
                    };
                    self.last.hits += 1;
                    let on = game.walker.perch > 0.3;
                    if !c.two_wheel
                        && game.walker.down <= 0.
                        && if c.speed < 2. {
                            game.walker.jumping() || on
                        } else {
                            self.carrier.is_some_and(|old| old.key == body.key) && on
                        }
                    {
                        if hit.distance < c.radius {
                            let height = c.top_at([game.walker.x, game.walker.y])?;
                            if height > top {
                                top = height;
                                under = Some(body)
                            }
                        }
                        continue;
                    }
                    if c.speed > 4. && game.walker.down <= 0. && !game.walker.airborne() {
                        let velocity = [
                            c.velocity[0] + hit.normal[0] * 2.,
                            c.velocity[1] + hit.normal[1] * 2.,
                        ];
                        self.record()?;
                        game.walker.knock(velocity[0], velocity[1]);
                        self.mutation(Mutation::PlayerKnock {
                            car: body.key,
                            velocity,
                            carried: false,
                        })?;
                        self.event(Event::PlayerHurt {
                            points: c.speed * 2.5,
                        })?;
                        self.event(Event::Shake { amount: 0.6 })?;
                        self.event(Event::PersonCrash {
                            car: body.key,
                            point: [game.walker.x, game.walker.y],
                            speed: c.speed,
                            mass: c.mass,
                        })?;
                    }
                    if self.free(ground, hit.target)? {
                        let from = [game.walker.x, game.walker.y];
                        self.record()?;
                        [game.walker.x, game.walker.y] = hit.target;
                        self.mutation(Mutation::PlayerPush {
                            car: body.key,
                            from,
                            to: hit.target,
                        })?;
                    }
                }
                game.walker.perch = if top > game.walker.perch {
                    game.walker.perch + (top - game.walker.perch) * (dt * 14.).min(1.)
                } else {
                    top.max(game.walker.perch - dt * 5.)
                };
                self.carrier = under
                    .filter(|_| game.walker.down <= 0.)
                    .map(|body| Carrier {
                        key: body.key,
                        position: body.capsule.position,
                        heading: body.capsule.heading,
                    });
                if ground.ready(game.walker.x, game.walker.y) {
                    game.walker_support
                        .track(ground, game.walker.x, game.walker.y);
                }
            } else {
                self.carrier = None
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.fault = Some(e);
            return Err(e);
        }
        self.last_sequence = Some(sequence);
        self.last.updated = true;
        Ok(self.last)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_person_contacts","fault":self.fault.map(|e|format!("{e:?}")),"sequence":self.last_sequence,"receipt":self.last,"events":self.events.iter().map(|e|format!("{e:?}")).collect::<Vec<_>>(),"mutations":self.mutations.len(),"mutation_records":self.mutations.iter().take(64).collect::<Vec<_>>(),"mutation_records_truncated":self.mutations.len()>64,"carrier":self.carrier.map(|c|key(c.key)),"logical_cpu_bytes":self.retained_bytes(),"missing":["trams_funicular","crews_officers","complete_source_fences"]})
    }
}
fn index(key: Key) -> Result<usize, NetworkError> {
    match key {
        Key::Foreground => Ok(0),
        Key::City(id) if id.slot() < 1024 => Ok(id.slot() as usize + 1),
        _ => Err(NetworkError::Limit("person contact identity slots")),
    }
}
fn key(key: Key) -> u64 {
    match key {
        Key::Foreground => 2,
        Key::City(id) => id.encoded(),
    }
}
#[cfg(test)]
mod officer_projection_tests {
    use super::*;
    use sop_world::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
    use std::{
        future::Future,
        path::PathBuf,
        sync::Arc,
        task::{Context, Poll, Waker},
    };
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(p))?)
        }
    }
    fn ready<F: Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(v) => v,
            _ => panic!("immediate actual Source"),
        }
    }
    #[test]
    fn actual_police_corner_projection_preserves_the_same_walkable_radius() {
        let input =
            Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index = Arc::new(MapIndex::decode(&ready(input.read("index.json")).unwrap()).unwrap());
        let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&input)).unwrap());
        let tile = ready(TileBytes::fetch(&input, &index, TileId(52, 60)))
            .unwrap()
            .build_r1(index, Some(context), None, || false)
            .unwrap();
        let world = &*tile.world;
        let stalled = [-4144.752617768639, 1935.9573485526412];
        assert_eq!(
            world.height(stalled[0], stalled[1]),
            11.392946325689024,
            "same real R19 support"
        );
        let free = |p: [f64; 2]| {
            sop_core::police::foot_samples(p)
                .into_iter()
                .all(|[x, y]| world.ready(x, y) && world.base_cell(x, y) == 0)
        };
        assert_eq!(world.base_cell(stalled[0], stalled[1]), 0);
        assert!(!free(stalled));
        let graph = sop_core::network::DriveGraph::default();
        let ids = sop_core::city_identity::CityIds::new(graph.budget(), 1).unwrap();
        let lease = ids.allocate().unwrap();
        let officer = ExternalKey {
            id: lease.id(),
            owner: ExternalOwner::Officer,
        };
        let inspector = ExternalKey {
            owner: ExternalOwner::Inspector,
            ..officer
        };
        let cop = Car::from_profile(
            sop_core::vehicle::profile_with_style(
                sop_core::vehicle::FourWheelClass::Police,
                sop_core::vehicle::BodyStyle::PoliceCity,
                None,
            )
            .unwrap(),
            -4145.81859104006,
            1938.0327645839411,
            -1.5567842086122812,
        )
        .unwrap();
        let capsule = Capsule::from_car(&cop, Some(11.24100594658091)).unwrap();
        let mut contacts = NativePersonContacts::new(Default::default()).unwrap();
        assert!(!contacts.external_free(world, officer, stalled).unwrap());
        assert!(
            contacts.external_free(world, inspector, stalled).unwrap(),
            "unrelated Inspector policy remains unchanged"
        );
        let initial = [-4144.603281072336, 1935.995196376585];
        let velocity = [-3.1146324297104373, -5.590980667807399];
        let mut original = initial;
        let mut bad = None;
        for _ in 0..120 {
            let next = [
                original[0] + velocity[0] / 60.,
                original[1] + velocity[1] / 60.,
            ];
            if free([next[0], original[1]]) {
                original[0] = next[0];
            }
            if free([original[0], next[1]]) {
                original[1] = next[1];
            }
            if let Some(hit) = capsule
                .hit(original, Some(world.height(original[0], original[1])), 0.3)
                .unwrap()
                && world.base_cell(hit.target[0], hit.target[1]) == 0
            {
                original = hit.target;
            }
            if !free(original) {
                bad = Some(original);
                break;
            }
        }
        let bad = bad.expect("the preserved centre-only correction reproduces R19");
        assert!((bad[0] - stalled[0]).hypot(bad[1] - stalled[1]) < 0.002);
        let mut actual = initial;
        let mut rejected = 0;
        for _ in 0..120 {
            let next = [actual[0] + velocity[0] / 60., actual[1] + velocity[1] / 60.];
            if free([next[0], actual[1]]) {
                actual[0] = next[0];
            }
            if free([actual[0], next[1]]) {
                actual[1] = next[1];
            }
            if let Some(hit) = capsule
                .hit(actual, Some(world.height(actual[0], actual[1])), 0.3)
                .unwrap()
            {
                if contacts.external_free(world, officer, hit.target).unwrap() {
                    actual = hit.target;
                } else {
                    rejected += 1;
                }
            }
            assert!(
                free(actual),
                "a car correction may not invalidate the officer's next real walk"
            );
        }
        assert!(rejected > 0);
        assert!((actual[0] - initial[0]).hypot(actual[1] - initial[1]) > 6.);
        assert!(contacts.mutations.is_empty() && contacts.events.is_empty());
        assert!(ids.is_live(lease.id()));
        eprintln!(
            "R19 actual police corner: historical push={bad:?}; real radius-safe continuation={actual:?}, rejected={rejected}, bounded work={}",
            contacts.last.work
        );
    }
}
