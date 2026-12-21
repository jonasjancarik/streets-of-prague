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
pub use player_cars::Event;
pub use player_cars::SourceMutation as Mutation;
pub use player_cars::{SourceExternalOwner as ExternalOwner,SourceExternalKey as ExternalKey};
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
    /// A genuine service object can outlive its removed loose car. Read-only;
    /// this never makes the retained data a body/contact candidate again.
    fn references_source_car(&self,_id:CityActorId)->bool{false}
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
use player_cars::Carrier;
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Receipt {
    pub updated: bool,
    pub queries: usize,
    pub candidates: usize,
    pub hits: usize,
    pub held: usize,
    pub work: usize,
}
// The snapshot and retirement mask are immutable for the civilian loop.
// Source SpatialHash.near enumerates whole cells. Two matching ranges
// therefore have the same ordered IDs even after a tram pushed a person.
// Only share the broad phase. Test each capsule against the live person.
#[derive(Clone, Copy)]
struct Neighbors {
    cells: [[i32; 2]; 2],
    work: usize,
    len: usize,
    keys: [Key; 8],
}
const NEIGHBOR_SLOTS: usize = 128;
const _: () = assert!(std::mem::size_of::<Option<Neighbors>>() * NEIGHBOR_SLOTS <= 20 * 1024);

pub struct NativePersonContacts {
    _memory: Option<sop_core::network::GraphMemory>,
    logical_memory:Option<sop_world::streaming::TemporaryCpu>,
    civilian_limit: usize,
    external_keys: Vec<ExternalKey>,
    bodies: std::collections::HashMap<Key,Body>,
    marks: std::collections::HashMap<Key,u64>,
    candidates: Vec<Key>,
    records: player_cars::records::Bank,
    carrier: Option<Carrier>,
    // Last height actually published by the Source car-top branch, including
    // its gradual descent after leaving the roof. Never accept a foreign lift.
    roof_perch: f64,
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
            + 2048 * (std::mem::size_of::<(Key,Body)>() + std::mem::size_of::<(Key,u64)>() + 2) + 64
            + 1024 * std::mem::size_of::<ExternalKey>()
            + limits.cars * std::mem::size_of::<Key>()
            + player_cars::records::Bank::payload_bytes(limits.records)?;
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
        let mut bodies=std::collections::HashMap::new();bodies.try_reserve(1025).map_err(|_|NetworkError::Limit("person body full-ID reserve"))?;
        let mut marks=std::collections::HashMap::new();marks.try_reserve(1025).map_err(|_|NetworkError::Limit("person mark full-ID reserve"))?;
        if bodies.capacity()>2048||marks.capacity()>2048{return Err(NetworkError::Limit("person full-ID allocation bound"));}
        Ok(Self {
            _memory: memory, logical_memory:None, civilian_limit: people,
            bodies,
            external_keys: reserve(1024)?,
            marks,
            candidates: reserve(limits.cars)?,
            records: player_cars::records::Bank::new(limits.records)?,
            carrier: None,
            roof_perch: 0.,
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
        self.bodies.clear();
        self.external_keys.clear();
        self.marks.clear();
        self.candidates.clear();
        self.records.clear();
        self.carrier = None;
        self.roof_perch = 0.;
        self.fault = None;
        self.last_sequence = None;
        self.query_stamp = 0;
        self.last = Receipt::default();
    }
    pub fn events(&self) -> player_cars::records::Events<'_> {
        self.records.events()
    }
    pub fn mutations(&self) -> player_cars::records::Mutations<'_> {
        self.records.mutations()
    }
    pub fn fault(&self) -> Option<NetworkError> {
        self.fault
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.external_keys.capacity() * std::mem::size_of::<ExternalKey>()
            + (self.bodies.capacity()*8).div_ceil(7).next_power_of_two() * (std::mem::size_of::<(Key,Body)>()+1)+32
            + (self.marks.capacity()*8).div_ceil(7).next_power_of_two() * (std::mem::size_of::<(Key,u64)>()+1)+32
            + self.candidates.capacity() * std::mem::size_of::<Key>()
            + self.records.allocated_payload_bytes()
    }
    fn charge(&mut self) -> Result<(), NetworkError> {
        self.charge_count(1)
    }
    fn charge_count(&mut self, n: usize) -> Result<(), NetworkError> {
        if n > self.limits.work - self.last.work {
            self.last.work = self.limits.work;
            return Err(NetworkError::Limit("native person contact work"));
        }
        self.last.work += n;
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub fn rigid_external(&mut self,owner:&mut impl PeopleHost,crowd:&NativeCrowd,ground:&impl Ground,hit:RigidExternalContact,random:&mut dyn FnMut()->f64)->Result<(),NetworkError>{
        self.charge()?;
        if !hit.velocity.into_iter().chain(hit.normal).chain([hit.speed,hit.capsule.mass]).all(f64::is_finite)||hit.speed<0.{return Err(NetworkError::Invalid("R2 external person values"));}
        let p=owner.person(hit.person).ok_or(NetworkError::Invalid("R2 live external person disappeared"))?;
        if p.held{return Err(NetworkError::Invalid("R2 external person held after preflight"));}
        if self.records.len()+3>self.limits.records{return Err(NetworkError::Limit("R2 external person records"));}
        self.last.hits+=1;
        if hit.speed>3.&&p.down<=0.{
            let velocity=[hit.velocity[0]*0.9+hit.normal[0]*2.,hit.velocity[1]*0.9+hit.normal[1]*2.];
            owner.knock(hit.person,velocity)?;
            self.mutation(Mutation::ExternalKnock{person:hit.person,car:hit.car,velocity})?;
            if !matches!(hit.person.owner,ExternalOwner::Medic|ExternalOwner::Fighter){self.event(Event::PersonCrash{victim:Some(hit.person.id),car:hit.car,point:p.point,speed:hit.speed,mass:hit.capsule.mass})?;}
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
        if self.records.len() >= self.limits.records {
            Err(NetworkError::Limit("native person contact records"))
        } else {
            Ok(())
        }
    }
    fn mutation(&mut self, m: Mutation) -> Result<(), NetworkError> {
        self.record()?;
        self.records.mutation(m)?;
        Ok(())
    }
    pub(crate) fn event(&mut self, e: Event) -> Result<(), NetworkError> {
        self.record()?;
        self.records.event(e)?;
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
        if self.bodies.len()==1025{return Err(NetworkError::Limit("person body active membership"));}
        let std::collections::hash_map::Entry::Vacant(slot) = self.bodies.entry(key) else {
            return Err(NetworkError::Invalid("duplicate person-pass car owner"));
        };
        slot.insert(Body {
            key,
            capsule: Capsule::from_car(car, height)?,
            role,
            external: car.external_motion.is_some(),
        });
        Ok(())
    }
    fn body(&self,key:Key,traffic:&NativeTraffic)->Result<Body,NetworkError>{
        if let Some(body)=self.bodies.get(&key){return Ok(*body);}
        if let Key::City(id)=key&&let Some(capsule)=traffic.parked_capsule(id)?{return Ok(Body{key,capsule,role:Role::Loose,external:false});}
        Err(NetworkError::Invalid("missing current person-pass car"))
    }
    pub(crate) fn owns_roof_perch(&self, height: f64) -> bool {
        self.fault.is_none() && self.last_sequence.is_some() && height.is_finite()
            && height > 0. && self.roof_perch == height
    }
    fn civilian_query(&mut self, traffic: &NativeTraffic, at: [f64; 2],
        local: &mut [Option<Neighbors>; NEIGHBOR_SLOTS]) -> Result<(), NetworkError> {
        let Ok(cells) = traffic.person_cells(at) else { return self.query(traffic, at, true); };
        let [[x,y],_] = cells;
        let slot = &mut local[(x.wrapping_mul(23).wrapping_add(y) as usize) % NEIGHBOR_SLOTS];
        if let Some(row) = slot && row.cells == cells && row.work <= self.limits.work - self.last.work {
            self.last.queries += 1;
            self.last.work += row.work;
            self.last.candidates += row.len;
            self.candidates.clear();
            self.candidates.extend_from_slice(&row.keys[..row.len]);
            return Ok(());
        }
        // Retain original per-circle fault order on a short budget. A dense
        // cell runs the full query regardless of the small memo capacity.
        let before = self.last.work;
        self.query(traffic, at, true)?;
        let len = self.candidates.len();
        let mut keys = [Key::Foreground; 8];
        if len <= keys.len() {
            keys[..len].copy_from_slice(&self.candidates);
            *slot = Some(Neighbors { cells, work: self.last.work - before, len, keys });
        }
        Ok(())
    }
    fn query(&mut self, traffic: &NativeTraffic, at: [f64; 2], include_rigid: bool) -> Result<(), NetworkError> {
        self.charge()?;
        self.last.queries += 1;
        self.candidates.clear();
        self.query_stamp = self.query_stamp.checked_add(1).unwrap_or_else(|| {
            self.marks.clear();
            1
        });
        let stamp = self.query_stamp;
        traffic.visit_person_circles(at, 5., &mut |key, _, parked| {
            self.charge()?;
            let key = match key {
                BodyKey::Foreground => Key::Foreground,
                BodyKey::City(id) => Key::City(id),
            };
            // Charge every circle, but resolve the same full ID only once
            // per query. Marks are scoped to this fixed contact snapshot.
            // A full mark table can still service a small query without
            // allocating or rejecting a valid new key.
            if self.marks.get(&key) == Some(&stamp) { return Ok(()); }
            if self.marks.len() == self.candidates.capacity() && !self.marks.contains_key(&key) {
                self.marks.clear();
                self.marks.extend(self.candidates.iter().map(|k| (*k, stamp)));
            }
            // The complete active owner map was installed first. Reuse
            // only spare, prepaid entries for this pass's immutable logical
            // capsules. An active owner always wins over a prior frozen row.
            if let Some(capsule)=parked && self.bodies.len()<1025 {
                self.bodies.entry(key).or_insert_with(||Body{
                    key,capsule:*capsule,role:Role::Loose,external:false,
                });
            }
            // SELF and Crowd still need the Source outline for clearance.
            // Service owners already project through rigid_external.
            if self.body(key,traffic)?.external && !include_rigid { return Ok(()); }
            if self.candidates.len() == self.candidates.capacity() {
                return Err(NetworkError::Limit("native person candidates"));
            }
            self.marks.insert(key,stamp);
            self.candidates.push(key);
            self.last.candidates += 1;
            Ok(())
        })
    }
    fn free(&mut self, ground: &impl Ground, point: [f64; 2]) -> Result<bool, NetworkError> {
        self.charge()?;
        Ok(ground.ready(point[0], point[1]) && ground.grid_at(point[0], point[1]) == 0)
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
            if !ground.ready(x, y) || ground.grid_at(x, y) != 0 {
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
            if !ground.ready(x, y) || ground.walker_cell_at(x, y, level, z) != 0 {
                return Ok(false);
            }
        }
        Ok(!game.walker.fence_blocked_at(ground,level==ROOFTOP,point[0],point[1],Some(z))?)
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
        let riding=traffic.taxi_passenger || self.funicular_passenger.is_some() || tram_frame.is_some_and(|f|f.riding()) || self.bus_passenger.is_some_and(|id|traffic.vehicle(id).or_else(||motion.vehicle(id)).is_some_and(|v|matches!(v.car.body_key(),"bus"|"minibus")));
        let trams=tram_frame.map(|f|f.bodies()).unwrap_or_default();
        let funicular=self.funicular_frame;
        if let Some(e) = self.fault {
            return Err(e);
        }
        self.records.clear();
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
            let mut external_slots = [0u64; 16];
            owner.visit(&mut |key| {
                self.charge()?;
                if key.id.slot() >= 1024 || self.external_keys.len() == 1024 {
                    return Err(NetworkError::Limit("external person identities"));
                }
                let slot = key.id.slot() as usize;
                let bit = 1u64 << (slot % 64);
                if external_slots[slot / 64] & bit != 0 {
                    return Err(NetworkError::Invalid("duplicate external person slot"));
                }
                external_slots[slot / 64] |= bit;
                if crowd.owns_contact_slot(key.id.slot()) {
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
            self.bodies.clear();self.marks.clear();
            let keys = owner.host().keys();
            if let Some(Carrier { key: Key::City(id), .. }) = self.carrier
                && (owner.host().retired_before_contacts(id) || traffic.retired_before_contacts(id)) {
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
                    .contains_key(&Key::City(key.id))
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
            // The tram frame and origin are fixed through this contact pass.
            // Retain Source's order, including work for each skipped body,
            // so exhaustion still interrupts before the same mutation.
            let mut local = [0usize; sop_core::trams::MAX_TRAMS];
            let mut count = 0;
            let nearby = |t: &crate::native_motion::trams::TramBody| {
                !((t.point[0]-origin[0]).abs()>=150. || (t.point[1]-origin[1]).abs()>=150.)
            };
            for (i,t) in trams.iter().enumerate().take(local.len()) {
                if nearby(t) {
                    local[count] = i;
                    count += 1;
                }
            }
            let candidates = || {
                let tail = trams.iter().enumerate().skip(local.len()).filter(|(_,t)|nearby(t)).map(|(i,_)|i);
                let mut next = 0;
                local[..count].iter().copied().chain(tail).chain(std::iter::once(trams.len())).map(move |i| {
                    let charges = i + usize::from(i < trams.len()) - next;
                    next += charges;
                    (charges, trams.get(i))
                })
            };
            // Until the external pass, only leap and push can mutate Crowd.
            // Neither can admit, retire or reorder a person. Keep every
            // fresh post-impact lookup below, without copying the whole roster.
            let civilians = crowd.contact_people().len();
            if civilians > self.civilian_limit { return Err(NetworkError::Limit("Source person contact snapshot")); }
            let mut neighbors = [None; NEIGHBOR_SLOTS];
            for person_index in 0..civilians {
                self.charge()?;
                let (id, p, held) = crowd.contact_row(person_index)
                    .ok_or(NetworkError::Invalid("person contact civilian"))?;
                if held {
                    self.last.held += 1;
                    continue;
                }
                if (p.x - origin[0]).abs() >= 120. || (p.y - origin[1]).abs() >= 120. {
                    continue;
                }
                for (work, body) in candidates() {
                    self.charge_count(work)?;
                    let Some(t) = body else { break };
                    let(p,_)=crowd.contact_person(id).ok_or(NetworkError::Invalid("tram civilian owner"))?;
                    if (p.x-t.point[0]).abs()>=18.||(p.y-t.point[1]).abs()>=18.{continue}
                    if let Some(hit) = sop_core::trams::person_hit(
                        &t.parts, &t.heights, [p.x,p.y], p.support.height, 0.3,
                    )? {
                        let from = [p.x,p.y];
                        let tram = t.key.id();
                        let leap = tram_frame.and_then(|frame| frame.civilian_leap(
                            tram, t.velocity, hit.normal, p.state == sop_core::crowd::State::Down,
                        ));
                        let push = self.free(ground, hit.target)?;
                        let needed = usize::from(push) + usize::from(leap.is_some());
                        if self.records.len() + needed > self.limits.records {
                            return Err(NetworkError::Limit("tram civilian contact records"));
                        }
                        if push {
                            crowd.push_contact(id, hit.target)?;
                            self.mutation(Mutation::TramCivilianPush{person:id,tram,from,to:hit.target})?;
                        }
                        if let Some(normal) = leap {
                            crowd.leap_contact(id, normal, random)?;
                            self.mutation(Mutation::TramCivilianLeap{person:id,tram,normal})?;
                        }
                    }
                }
                if let Some(frame)=funicular {for f in frame.bodies.into_iter().flatten(){
                    self.charge()?;let(p,_)=crowd.contact_person(id).ok_or(NetworkError::Invalid("funicular civilian owner"))?;
                    if let Some(hit)=f.hit([p.x,p.y],p.support.height,0.3)?{
                        if !self.free(ground,hit.target)? { break; }
                        let from=[p.x,p.y];self.record()?;crowd.push_contact(id,hit.target)?;self.mutation(Mutation::FunicularCivilianPush{person:id,epoch:frame.epoch,car:f.car,from,to:hit.target})?;
                        break;
                    }
                }}
                let(p,_)=crowd.contact_person(id).ok_or(NetworkError::Invalid("funicular civilian remained owned"))?;
                self.civilian_query(traffic, [p.x, p.y], &mut neighbors)?;
                for i in 0..self.candidates.len() {
                    self.charge()?;
                    let body = self.body(self.candidates[i],traffic)?;
                    let (p, _) = crowd
                        .contact_person(id)
                        .ok_or(NetworkError::Invalid("person contact civilian"))?;
                    let Some(hit) = body.capsule.hit([p.x, p.y], p.support.height, 0.3)? else {
                        continue;
                    };
                    self.last.hits += 1;
                    // Rapier has already delivered the strongest impact for
                    // a rigid peer. Never draw twice for the same leap.
                    if !body.external && body.capsule.speed > 3.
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
                for (work, body) in candidates() {
                    self.charge_count(work)?;
                    let Some(t) = body else { break };
                    let p=owner.person(key).ok_or(NetworkError::Invalid("tram external owner"))?;
                    if(p.point[0]-t.point[0]).abs()>=18.||(p.point[1]-t.point[1]).abs()>=18.{continue}
                    if let Some(hit)=sop_core::trams::person_hit(&t.parts,&t.heights,p.point,Some(p.height),0.3)?&&self.external_free(ground,key,hit.target)?{self.record()?;owner.push(key,hit.target)?;self.mutation(Mutation::TramExternalPush{person:key,tram:t.key.id(),from:p.point,to:hit.target})?;}
                }
                if let Some(frame)=funicular{for f in frame.bodies.into_iter().flatten(){
                    self.charge()?;let p=owner.person(key).ok_or(NetworkError::Invalid("funicular external owner"))?;
                    if let Some(hit)=f.hit(p.point,Some(p.height),0.3)?{
                        if !self.external_free(ground,key,hit.target)? { break; }
                        self.record()?;owner.push(key,hit.target)?;self.mutation(Mutation::FunicularExternalPush{person:key,epoch:frame.epoch,car:f.car,from:p.point,to:hit.target})?;
                        break;
                    }
                }}
                let p=owner.person(key).ok_or(NetworkError::Invalid("funicular external remained owned"))?;
                self.query(traffic, p.point, false)?;
                for j in 0..self.candidates.len() {
                    self.charge()?;
                    let body = self.body(self.candidates[j],traffic)?;
                    let p = owner
                        .person(key)
                        .ok_or(NetworkError::Invalid("external effect owner"))?;
                    let Some(hit) = body.capsule.hit(p.point, Some(p.height), 0.3)? else {
                        continue;
                    };
                    self.last.hits += 1;
                    // Reserve the entire bounded hit receipt before the first effect.
                    if self.records.len() + 3 > self.limits.records {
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
                            victim: Some(key.id),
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
                for (work, body) in candidates() {
                    self.charge_count(work)?;
                    let Some(t) = body else { break };
                    if(game.walker.x-t.point[0]).abs()>=18.||(game.walker.y-t.point[1]).abs()>=18.{continue}
                    if let Some(hit)=sop_core::trams::person_hit(&t.parts,&t.heights,[game.walker.x,game.walker.y],game.walker_support.height,0.35)?{
                        if self.records.len()+4>self.limits.records{return Err(NetworkError::Limit("tram SELF contact records"))}
                        if self.walker_free(ground,game,hit.target)?{let from=[game.walker.x,game.walker.y];[game.walker.x,game.walker.y]=hit.target;self.mutation(Mutation::TramPlayerPush{tram:t.key.id(),from,to:hit.target})?;}
                        if game.walker.down<=0.&&t.velocity[0]*hit.normal[0]+t.velocity[1]*hit.normal[1]>2.{let velocity=[t.velocity[0]+hit.normal[0]*2.,t.velocity[1]+hit.normal[1]*2.];game.walker.knock(velocity[0],velocity[1]);self.mutation(Mutation::TramPlayerKnock{tram:t.key.id(),velocity})?;self.event(Event::PlayerHurt{points:velocity[0].hypot(velocity[1])*2.5})?;self.event(Event::Shake{amount:0.8})?;}
                    }
                }
                if let Some(frame)=funicular{for f in frame.bodies.into_iter().flatten(){
                    self.charge()?;
                    if let Some(hit)=f.hit([game.walker.x,game.walker.y],game.walker_support.height,0.35)?{
                        if self.records.len()+4>self.limits.records{return Err(NetworkError::Limit("funicular SELF contact records"));}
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
                let mut carrier=self.carrier;
                let descending=self.owns_roof_perch(game.walker.perch);
                let result=player_cars::apply(game,ground,dt,&mut carrier,&mut PlayerCars{state:self,traffic});
                self.carrier=carrier;
                result?;
                self.roof_perch=if carrier.is_some() || descending { game.walker.perch } else { 0. };
            } else {
                self.carrier = None;
                self.roof_perch = 0.;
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
    pub(crate) fn prepare_parked_queries<T>(&mut self,cache:&sop_world::streaming::Cache<T>,parked:usize)->Result<(),NetworkError>{
        let count=self.limits.cars.checked_add(parked).ok_or(NetworkError::Limit("Source parked/person query count"))?;
        if count<=self.candidates.capacity(){return Ok(());}
        let buckets=count.checked_mul(8).map(|n|n.div_ceil(7).max(4)).and_then(usize::checked_next_power_of_two).ok_or(NetworkError::Limit("Source parked/person query buckets"))?;
        let bytes=count*std::mem::size_of::<Key>()+buckets*(std::mem::size_of::<(Key,u64)>()+1)+32+2*std::mem::size_of::<Vec<usize>>();
        let credit=cache.reserve_temporary_cpu(bytes).ok_or(NetworkError::Limit("Source parked/person query credit"))?;
        let mut candidates=Vec::new();candidates.try_reserve_exact(count).map_err(|_|NetworkError::Limit("Source parked/person candidate reserve"))?;
        let mut marks=std::collections::HashMap::new();marks.try_reserve(count).map_err(|_|NetworkError::Limit("Source parked/person marks reserve"))?;
        if candidates.capacity()>count||marks.capacity()>buckets{return Err(NetworkError::Limit("Source parked/person query invoice"));}
        let old_candidates=std::mem::replace(&mut self.candidates,candidates);let old_marks=std::mem::replace(&mut self.marks,marks);drop(old_candidates);drop(old_marks);self.logical_memory=Some(credit);Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_person_contacts","fault":self.fault.map(|e|format!("{e:?}")),"sequence":self.last_sequence,"receipt":self.last,"events":self.events().iter().map(|e|format!("{e:?}")).collect::<Vec<_>>(),"mutations":self.mutations().len(),"mutation_records":self.mutations().iter().take(64).collect::<Vec<_>>(),"mutation_records_truncated":self.mutations().len()>64,"carrier":self.carrier.map(|c|key(c.key)),"logical_cpu_bytes":self.retained_bytes(),"missing":["trams_funicular","crews_officers","complete_source_fences"]})
    }
}
fn key(key: Key) -> u64 {
    match key {
        Key::Foreground => 2,
        Key::City(id) => id.encoded(),
    }
}
#[cfg(test)]
mod contact_lookup_tests {
    use super::*;
    use sop_core::{city_identity::CityIds, network::DriveGraph};

    #[test]
    fn civilian_cells_preserve_order_counts_boundaries_dense_fallback_and_exhaustion() {
        let graph = DriveGraph::default();
        let ids = CityIds::new(graph.budget(), 1024).unwrap();
        let leases: Vec<_> = (0..12).map(|_| ids.allocate().unwrap()).collect();
        let cars: Vec<_> = leases.iter().enumerate().map(|(i,l)| {
            (l.id(), Car::new(if i < 4 { 0. } else { 13. }, -0.1, 0.))
        }).collect();
        let mut traffic = NativeTraffic::new(&graph, ids, Default::default()).unwrap();
        traffic.test_person_snapshot(&cars);
        let mut memo = [None; NEIGHBOR_SLOTS];
        let mut fast = NativePersonContacts::new(Default::default()).unwrap();
        let mut original = NativePersonContacts::new(Default::default()).unwrap();
        for state in [&mut fast, &mut original] {
            for (id, car) in &cars {
                state.insert(Key::City(*id), car, Some(0.), Role::Traffic).unwrap();
            }
        }
        for x in [-4.99, -0.5, 0., 4.999, 5., 5.2, 1280., 1281., -1., 1.] {
            let at = [x, 0.1];
            original.query(&traffic, at, true).unwrap();
            fast.civilian_query(&traffic, at, &mut memo).unwrap();
            assert_eq!(fast.candidates, original.candidates);
            assert_eq!(fast.last.work, original.last.work);
            assert_eq!(fast.last.queries, original.last.queries);
            assert_eq!(fast.last.candidates, original.last.candidates);
            if x == 5. { assert!(fast.candidates.len() > 8); }
            if x == 0. { assert_eq!(fast.candidates.len(), 4); }
        }
        fast.limits.work = fast.last.work + 4;
        original.limits.work = fast.limits.work;
        let error = original.query(&traffic, [1.,0.1], true).unwrap_err();
        assert_eq!(fast.civilian_query(&traffic, [1.,0.1], &mut memo), Err(error));
        assert_eq!(fast.candidates, original.candidates);
        assert_eq!(fast.last.work, original.last.work);
        assert_eq!(fast.last.candidates, original.last.candidates);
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
        async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
            match std::fs::read(self.0.join(p)) {
                Ok(data) => Ok(Some(data)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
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
    fn tracked_ujezd_walkers_preserve_surface_across_real_bridge_mask() {
        use sop_core::support::{CLIMB, Support, lowest_bridge, surface};
        // Use the survey with real bridge levels. The portable legacy
        // controls predate levels and only have the bare terrain here.
        let input = Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
        let index = Arc::new(MapIndex::decode(&ready(input.read("index.json")).unwrap()).unwrap());
        // Ground support uses the landmark footprint but has no dependency
        // on a production traffic-sign art bank for this small survey.
        let manifest = ready(input.read("landmarks.json")).unwrap();
        let sources = Arc::new(sop_world::tile_sources::TileSources::decode(Some(&manifest)).unwrap());
        let tile = ready(TileBytes::fetch(&input, &index, TileId(0, 2))).unwrap()
            .build_r1(index, Some(sources), None, || false).unwrap();
        let world = &*tile.world;
        // This tile has one bridge. Walk a cross section spanning both mask
        // edges and compare to the original ground/reach/wall decision.
        let mut masked = 0;
        for i in 0..64 {
            let (x, y) = (-560., 78. + f64::from(i) * 0.25);
            assert!(world.has_levels(x, y));
            let ground = world.terrain_height(x, y);
            let deck = lowest_bridge(world, x, y);
            masked += usize::from(deck.is_some());
            for z in [ground, deck.map_or(ground, |(_, h)| h)] {
                let expected = deck.filter(|&(_, h)| {
                    (h - z).abs().min((h - ground).abs()) < CLIMB || world.base_cell(x, y) == 255
                }).map_or(0, |(level, _)| level);
                let mut walker = Support::default();
                assert!(walker.restore_surface(x, y - 0.25, 0, z));
                assert_eq!(walker.track(world, x, y), expected);
                assert_eq!(walker.height, Some(surface(world, x, y, expected)));
            }
        }
        assert!(masked > 0 && masked < 64);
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
            // The R19 correction case on the December 19 Prague survey.
            // Independently sampled with src/tin.ts at this same point.
            11.373594226947887,
            "surveyed floor at the R19 corner"
        );
        let free = |p: [f64; 2]| {
            sop_core::police::foot_samples(p)
                .into_iter()
                .all(|[x, y]| world.ready(x, y) && world.grid_at(x, y) == 0)
        };
        assert_eq!(world.grid_at(stalled[0], stalled[1]), 0);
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
                && world.grid_at(hit.target[0], hit.target[1]) == 0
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
        assert!(contacts.mutations().is_empty() && contacts.events().is_empty());
        assert!(ids.is_live(lease.id()));
        eprintln!(
            "R19 actual police corner: historical push={bad:?}; real radius-safe continuation={actual:?}, rejected={rejected}, bounded work={}",
            contacts.last.work
        );
    }
}

#[cfg(any(not(test),target_arch="wasm32"))] use sop_app::road_people as player_cars;
#[cfg(all(test,not(target_arch="wasm32")))] #[path="../../sop-app/src/road_people.rs"] mod player_cars;
struct PlayerCars<'a>{state:&'a mut NativePersonContacts,traffic:&'a NativeTraffic}
impl player_cars::Context for PlayerCars<'_>{
 fn body(&self,key:Key)->Result<player_cars::Body,NetworkError>{let b=self.state.body(key,self.traffic)?;Ok(player_cars::Body{key:b.key,capsule:b.capsule})}
 fn query(&mut self,p:[f64;2])->Result<(),NetworkError>{self.state.query(self.traffic,p,true)}
 fn rigid_impact(&self,key:Key)->Result<bool,NetworkError>{Ok(self.state.body(key,self.traffic)?.external)}
 fn candidates(&self)->usize{self.state.candidates.len()}
 fn candidate(&self,i:usize)->Result<Key,NetworkError>{self.state.candidates.get(i).copied().ok_or(NetworkError::Invalid("SELF candidate index"))}
 fn charge(&mut self)->Result<(),NetworkError>{self.state.charge()}
 fn record(&self)->Result<(),NetworkError>{self.state.record()}
 fn hit(&mut self)->Result<(),NetworkError>{self.state.last.hits+=1;Ok(())}
 fn event(&mut self,e:Event)->Result<(),NetworkError>{self.state.event(e)}
 fn mutation(&mut self,m:player_cars::Mutation)->Result<(),NetworkError>{self.state.mutation(match m{
  player_cars::Mutation::PlayerCarry{car,from,to}=>Mutation::PlayerCarry{car,from,to},
  player_cars::Mutation::PlayerPush{car,from,to}=>Mutation::PlayerPush{car,from,to},
  player_cars::Mutation::PlayerKnock{car,velocity,carried}=>Mutation::PlayerKnock{car,velocity,carried},
 })}
 fn free(&mut self,g:&impl Ground,p:[f64;2])->Result<bool,NetworkError>{self.state.free(g,p)}
 fn walker_free(&mut self,g:&impl Ground,game:&Game,p:[f64;2])->Result<bool,NetworkError>{self.state.walker_free(g,game,p)}
}
