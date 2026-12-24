//! One actual Source brigade: two active/four retained engines, global detached
//! City crew, and an opaque retained Source prefix. Main owns the shared clock,
//! one Scene mover and final Contacts/Fires/Population tail.
use crate::{
    native_fire_assets::Assets,
    native_fire_people::{Fighter, Memo, Prepared},
    native_fire_pose::{self, Scratch},
    native_fires,
    native_motion::{self, HostBodies},
    native_police_routes,
    native_traffic::NativeTraffic,
    navigation::Navigation,
};
use sop_core::{
    brigade::{self, Call, EngineCar, Phase, Target},
    city_identity::{ActorCapacity, CityActorId, CityIds},
    driving::{Car, Controls},
    fire,
    network::{DriveGraphIdentity, GraphMemory, NetworkError, Point},
    play::{Ground, native_car},
    presentation::{self, Transform},
    support::Support,
    traffic::{CityVehicle, FireCrew},
    vehicle::RoadConditions,
};
use sop_world::streaming::Coverage;
use std::sync::Arc;
const RUNTIME_BYTES: usize = 16 * 1024 * 1024;
const CALL_BYTES: usize = 1024 * 1024;
#[path = "native_fire_dispatch.rs"]
mod dispatch;
#[path = "native_fire_environment.rs"]
mod environment;
#[path = "native_fire_takeover.rs"]
mod takeover;
#[path = "native_fire_tick.rs"]
mod tick;
pub(crate) use environment::Environment;
pub(crate) trait Targets {
    /// Actual current Source car and selected support, never a renderer proxy.
    fn target(&self, key: fire::Key) -> Result<Option<(Target, fire::Body)>, NetworkError>;
    fn reserved(&self, key: fire::Key) -> bool;
    fn douse(
        &mut self,
        fires: &mut native_fires::State,
        key: fire::Key,
        amount: f64,
    ) -> Result<(), NetworkError>;
    /// Move the SAME retiring Source object to the fire/call reference owner
    /// when needed. This is not a new loose actor or a second movement phase.
    fn retain_retired(
        &mut self,
        vehicle: CityVehicle,
        referenced: bool,
        driven: bool,
    ) -> Result<(), NetworkError>;
}
impl Rig {
    /// Called both before the tick and after refreshing the target in it.
    /// Crew exits, new targets and departure routes have separate gates.
    pub(crate) fn policy_ready(
        &self,
        mut scope: impl FnMut(Point, Point, f64) -> Result<bool, NetworkError>,
        mut navigation: impl FnMut(Point, f64) -> Result<bool, NetworkError>,
    ) -> Result<bool, NetworkError> {
        let p = [self.vehicle.car.x, self.vehicle.car.y];
        if !scope(p, p, brigade::CANNON_RANGE.max(16.))? {
            return Ok(false);
        }
        if self.policy.wrecked || self.policy.phase != Phase::Go {
            return Ok(true);
        }
        if self.policy.needs_distant_sight(p, self.target.point)
            && !scope(p, self.target.point, 1.)? {
            return Ok(false);
        }
        Ok(navigation(p, 431.)? && navigation(self.target.point, 101.)?)
    }
    pub(crate) fn driven(&self) -> bool {
        self.vehicle.car.service_driven(self.policy.wrecked)
    }
}
pub(crate) struct Rig {
    pub vehicle: CityVehicle,
    crew_authority: FireCrew,
    crew_capacity: [Option<ActorCapacity>; 3],
    pub policy: brigade::Engine,
    pub target: Target,
    pub controls: Option<Controls>,
    pub transform: Transform,
}
#[derive(Clone, Copy)]
struct Waiting {
    call: Call,
    target: Target,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Event {
    Dispatched {
        car: CityActorId,
        target: fire::Key,
    },
    CrewOut {
        car: CityActorId,
        people: [CityActorId; 3],
    },
    Returned {
        person: CityActorId,
    },
    Retired {
        car: CityActorId,
    },
    Taken {
        car: CityActorId,
    },
    Doused {
        target: fire::Key,
        amount: f64,
    },
}
enum Stage {
    Start,
    Dispatch,
    Cannon(usize),
    Policy(usize),
    Effects(usize, brigade::Step),
    Motion(usize),
    Retire(usize),
    Walk(usize),
    Finish,
}
#[derive(Clone, Copy)]
struct Credit {
    stamp: u64,
    dt: f64,
    me: Point,
    radius: f64,
    conditions: RoadConditions,
}
pub(crate) struct Frame<'a, E: Environment, T: Targets> {
    pub environment: &'a E,
    pub navigation: &'a Navigation,
    pub coverage: &'a Coverage,
    pub traffic: &'a NativeTraffic,
    pub motion: &'a native_motion::NativeMotion,
    pub routes: &'a mut native_police_routes::State,
    pub targets: &'a mut T,
    pub fires: &'a mut native_fires::State,
    pub me: Point,
    pub radius: f64,
    pub dt: f64,
    pub stamp: u64,
    pub conditions: RoadConditions,
    pub protected_ids: usize,
}
#[cfg(feature = "rapier-physics")]
pub(crate) struct R2Skin {
    pub id: CityActorId,
    pub cache: Option<Box<crate::native_police::r2_bounds::Cache>>,
}
pub(crate) struct State {
    owner: DriveGraphIdentity,
    ids: CityIds,
    pub(crate) assets: Arc<Assets>,
    pub(crate) rigs: Vec<Rig>,
    pub(crate) crew: Vec<Fighter>,
    calls: Vec<Waiting>,
    pub(crate) scratch: Box<Scratch>,
    pub(crate) gear: Vec<sop_render::fire_gear::Instance>,
    events: Vec<Event>,
    totals: [u64; 6],
    spawn_t: f64,
    dispatch: Option<dispatch::Pending>,
    credit: Option<Credit>,
    stage: Stage,
    completed: Option<u64>,
    hold: Option<&'static str>,
    fault: Option<NetworkError>,
    r2_movers: Option<(u64, u64, [Option<CityActorId>; brigade::RETAINED_ENGINES])>,
    pub(crate) retired: [Option<CityActorId>; brigade::RETAINED_ENGINES],
    impacts: [Option<(native_motion::Key, native_car::Impacts)>; brigade::RETAINED_ENGINES],
    #[cfg(feature = "rapier-physics")]
    pub(crate) r2_people: crate::native_crowd::rigid_contacts::Frame<24>,
    #[cfg(feature = "rapier-physics")]
    pub(crate) local_skins: Vec<R2Skin>,
    notice:String,
    charged_bytes:usize,
    _memory: GraphMemory,
}
impl State {
    pub(crate) fn scripted_faulted(&self)->bool{self.fault.is_some()}
    /// Complete global owner payload, with independently charged escaping
    /// routes/candidates and pose scratch excluded exactly once.
    pub const fn capacity_bytes(population:usize)->usize{
        let bytes = std::mem::size_of::<Self>()
            + population
                * (std::mem::size_of::<Fighter>()

                    + std::mem::size_of::<sop_render::fire_gear::Instance>())
            + brigade::RETAINED_ENGINES * std::mem::size_of::<Rig>()
            + (population * 3 + 32) * std::mem::size_of::<Event>()
            + dispatch::PLANS_BYTES
            + CALL_BYTES+96;
        #[cfg(feature = "rapier-physics")]
        let bytes = bytes
            + 24 * (std::mem::size_of::<R2Skin>()
                + std::mem::size_of::<crate::native_police::r2_bounds::Cache>()
                + 2 * std::mem::size_of::<usize>());
        bytes
    }
    pub fn new(
        nav: &Navigation,
        traffic: &NativeTraffic,
        assets: Arc<Assets>,
    ) -> Result<Self, NetworkError> {
        let ids = traffic.police_ids().clone();
        let population = ids.capacity();
        if population == 0 || population > 1024 {
            return Err(NetworkError::Limit("fire actual City population"));
        }
        let bytes=Self::capacity_bytes(population);
        if bytes > RUNTIME_BYTES - native_fire_pose::SCRATCH_BYTES {
            return Err(NetworkError::Limit("fire actual global retained invoice"));
        }
        // Complete reserved capacities, transient candidate vectors and local
        // skin caches are admitted BEFORE their first allocation. Each car
        // constructor and route owns its separate existing Graph reservation.
        let memory=nav.drive.budget().reserve_memory(bytes)?;
        let scratch = Box::new(
            Scratch::new(&assets, nav.drive.budget())
                .map_err(|_| NetworkError::Invalid("fire actual shared pose evaluator"))?,
        );
        Ok(Self {
            owner: nav.drive.identity(),
            ids,
            assets,
            rigs: Vec::with_capacity(brigade::RETAINED_ENGINES),
            crew: Vec::with_capacity(population),
            calls: Vec::with_capacity(CALL_BYTES / std::mem::size_of::<Waiting>()),
            scratch,
            gear: Vec::with_capacity(population),
            events: Vec::with_capacity(population * 3 + 32),
            totals: [0; 6],
            spawn_t: 0.,
            dispatch: None,
            credit: None,
            stage: Stage::Start,
            completed: None,
            hold: None,
            fault: None,
            r2_movers: None,
            retired: [None; brigade::RETAINED_ENGINES],
            impacts: [None; brigade::RETAINED_ENGINES],
            #[cfg(feature = "rapier-physics")]
            r2_people: Default::default(),
            #[cfg(feature = "rapier-physics")]
            local_skins: Vec::with_capacity(24),
            notice:String::with_capacity(96),
            charged_bytes:bytes,
            _memory: memory,
        })
    }
    pub fn jets<'a>(&'a self,world:&'a impl Ground)->impl Iterator<Item=(fire::Key,sop_core::cannon::Jet)>+'a{
        self.rigs.iter().filter(|r|r.policy.spraying).map(move|r|{
            let c=&r.vehicle.car;let d=c.dimensions();let p=[c.x+c.h.cos()*d.length*0.2,c.y+c.h.sin()*d.length*0.2];
            (fire::Key::City(r.vehicle.id()),sop_core::cannon::Jet{from:[p[0],p[1],world.level_height(p[0],p[1],r.vehicle.support.level.unwrap_or(0))+d.height],to:[r.target.point[0],r.target.point[1],r.target.ground+r.target.height*0.5]})
        }).chain(self.crew.iter().filter(|f|f.policy.spraying).map(|f|{
            let p=f.policy.point;let h=f.policy.heading;let t=f.memo.target;
            (fire::Key::City(f.memo.car.id),sop_core::cannon::Jet{from:[p[0]+h.cos()*0.6,p[1]+h.sin()*0.6,f.support.height.unwrap_or(f64::NAN)+1.3],to:[t.point[0],t.point[1],t.ground+t.height*0.5]})
        }))
    }
    pub fn hud_line(&mut self,car_fire:bool,driving_fire:bool,cannon:&sop_core::cannon::Cannon,czech:bool,pad:bool,touch:bool)->Option<&str>{
        use std::fmt::Write;self.notice.clear();
        if car_fire{self.notice.push_str(if czech{"AUTO HOŘÍ! VYSTUPTE A USTUPTE."}else{"YOUR CAR IS ON FIRE! GET OUT AND MOVE AWAY."});}
        else if driving_fire {
            let _=write!(self.notice,"{} {:.0}%", if czech{"VODA"}else{"WATER"},(cannon.tank/sop_core::cannon::TANK*100.).ceil().clamp(0.,100.));
            if !touch {
                let _=write!(self.notice,"   {} {}",if pad{"RB"}else{"F"},if czech{"VODNÍ DĚLO"}else{"WATER CANNON"});
            }
        }
        (!self.notice.is_empty()).then_some(self.notice.as_str())
    }
    pub(crate) fn preflight_arrival(&self) -> Result<(), NetworkError> {
        if let Some(e) = self.fault { return Err(e); }
        if !self.can_rebind_physics() || self.dispatch.is_some() {
            return Err(NetworkError::Invalid("brigade unfinished arrival prefix"));
        }
        let count = self.rigs.len();
        if count > self.retired.iter().filter(|id| id.is_none()).count()
            || count > self.events.capacity() - self.events.len()
            || self.totals[3].checked_add(count as u64).is_none()
        {
            return Err(NetworkError::Limit("brigade arrival retirements"));
        }
        Ok(())
    }
    /// Source brigade.reset dismisses the crew and removes service-owned
    /// cars. The next R2 census consumes the same full IDs as normal exits.
    pub(crate) fn reset_for_arrival(&mut self, mut retire: impl FnMut(CityVehicle) -> Result<(), NetworkError>) -> Result<(), NetworkError> {
        self.preflight_arrival()?;
        while let Some(person) = self.crew.pop() {
            self.retire_person(person.id());
        }
        #[cfg(feature="rapier-physics")]
        self.local_skins.clear();
        self.calls.clear();
        self.hold = None;
        self.r2_movers = None;
        self.stage = Stage::Start;
        self.gear.clear();
        while !self.rigs.is_empty() {
            let id = self.rigs[0].vehicle.id();
            *self.retired.iter_mut().find(|s| s.is_none()).expect("preflighted arrival") = Some(id);
            self.event(Event::Retired { car: id })?;
            retire(self.rigs.remove(0).vehicle)?;
        }
        Ok(())
    }
    pub fn rigs(&self) -> &[Rig] {
        &self.rigs
    }
    pub fn rigs_mut(&mut self) -> &mut [Rig] {
        &mut self.rigs
    }
    pub fn crew(&self) -> &[Fighter] {
        &self.crew
    }
    pub fn crew_mut(&mut self) -> &mut [Fighter] {
        &mut self.crew
    }
    pub fn assets(&self) -> &Arc<Assets> {
        &self.assets
    }
    pub fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle> {
        self.rigs
            .iter()
            .find(|r| r.vehicle.id() == id)
            .map(|r| &r.vehicle)
    }
    pub fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle> {
        self.rigs
            .iter_mut()
            .find(|r| r.vehicle.id() == id)
            .map(|r| &mut r.vehicle)
    }
    pub fn actor_obligations(&self) -> usize {
        self.crew.len()
            + self
                .rigs
                .iter()
                .flat_map(|r| &r.crew_capacity)
                .flatten()
                .map(ActorCapacity::remaining)
                .sum::<usize>()
    }
    fn event(&mut self, event: Event) -> Result<(), NetworkError> {
        if self.events.len() == self.events.capacity() {
            return Err(NetworkError::Limit("fire per-prefix events"));
        }
        let i = match event {
            Event::Dispatched { .. } => 0,
            Event::CrewOut { .. } => 1,
            Event::Returned { .. } => 2,
            Event::Retired { .. } => 3,
            Event::Taken { .. } => 4,
            Event::Doused { .. } => 5,
        };
        self.totals[i] = self.totals[i]
            .checked_add(1)
            .ok_or(NetworkError::Limit("fire event counter"))?;
        self.events.push(event);
        Ok(())
    }
    fn wait(&mut self, why: &'static str) -> Result<bool, NetworkError> {
        tracing::debug!(target:"sop_native::residency", reason=why, "fire support wait");
        self.hold = Some(why);
        Ok(false)
    }
    fn target<E: Environment, T: Targets>(
        &self,
        key: fire::Key,
        f: &Frame<'_, E, T>,
    ) -> Result<Option<Target>, NetworkError> {
        let value = if let fire::Key::City(id) = key
            && let Some(v) = self.vehicle(id)
        {
            Some(target_from(v, key)?)
        } else {
            f.targets.target(key)?
        };
        Ok(value.map(|(mut t, b)| {
            t.on_fire = f.fires.on_fire(key, b.burnt);
            t.smouldering = f.fires.smouldering(key, b.burnt);
            t
        }))
    }
    fn water<E: Environment, T: Targets>(
        &mut self,
        key: fire::Key,
        amount: f64,
        f: &mut Frame<'_, E, T>,
    ) -> Result<(), NetworkError> {
        if let fire::Key::City(id) = key
            && let Some(v) = self.vehicle_mut(id)
        {
            let body = fire::Body {
                damage: v.car.damage,
                burnt: v.car.burnt == Some(true),
                pedal_bike: false,
                driven: true,
            };
            if let Some(damage) = f.fires.douse(key, body, amount)? {
                v.car.damage = damage;
            }
        } else {
            f.targets.douse(f.fires, key, amount)?;
        }
        self.event(Event::Doused {
            target: key,
            amount,
        })
    }
    fn memo(&self, i: usize) -> Result<Memo, NetworkError> {
        let r = &self.rigs[i];
        Ok(Memo {
            car: engine_car(&r.vehicle),
            target: r.target,
            phase: r.policy.phase,
            wrecked: r.policy.wrecked,
            time: r.policy.time,
        })
    }
    pub fn call<T: Targets>(&mut self, target: Target, sources: &T) -> Result<(), NetworkError> {
        // Source compares live target objects, not their last dispatch positions.
        for r in &self.rigs {
            if r.policy.phase != Phase::Leave {
                let p = sources
                    .target(r.target.key)?
                    .map_or(r.target.point, |(t, _)| t.point);
                if distance(p, target.point) < brigade::NEXT {
                    return Ok(());
                }
            }
        }
        for c in &self.calls {
            let p = sources
                .target(c.target.key)?
                .map_or(c.target.point, |(t, _)| t.point);
            if distance(p, target.point) < brigade::NEXT {
                return Ok(());
            }
        }
        self.enqueue(target, false)
    }
    fn enqueue(&mut self, target: Target, roads: bool) -> Result<(), NetworkError> {
        if self.calls.len() == self.calls.capacity() {
            return Err(NetworkError::Limit("fire Source call bytes"));
        }
        self.calls.push(Waiting {
            call: Call {
                target: target.key,
                waited: 0.,
                roads,
            },
            target,
        });
        Ok(())
    }
    pub fn awaited<T: Targets>(&self, target: Target, sources: &T) -> Result<bool, NetworkError> {
        if sources.reserved(target.key) {
            return Ok(false);
        }
        if self.calls.iter().any(|c|c.call.target==target.key&&c.call.waited<5.){return Ok(true);}
        for r in &self.rigs{
            if r.policy.wrecked||!(r.policy.phase==Phase::Go||r.policy.phase==Phase::Work&&r.policy.time<60.){continue;}
            let current=if let fire::Key::City(id)=r.target.key&&let Some(v)=self.vehicle(id){Some(target_from(v,r.target.key)?)}else{sources.target(r.target.key)?};
            if current.is_some_and(|(t,_)|distance(t.point,target.point)<brigade::NEXT){return Ok(true);}
        }
        Ok(false)
    }
}
impl State{
    pub fn references(&self,key:fire::Key)->bool{self.calls.iter().any(|c|c.call.target==key)||self.rigs.iter().any(|r|r.target.key==key)||self.crew.iter().any(|c|c.memo.target.key==key||key==fire::Key::City(c.memo.car.id))}
    pub fn completed_stamp(&self)->Option<u64>{self.completed}
    pub fn retired_before_contacts(&self,id:CityActorId)->bool{self.retired.contains(&Some(id))}
    pub fn take_impacts(&mut self)->impl Iterator<Item=(native_motion::Key,native_car::Impacts)>+'_ {self.impacts.iter_mut().filter_map(Option::take)}
    pub fn install_r2_movers(&mut self,epoch:u64,sequence:u64,ids:impl Iterator<Item=CityActorId>)->Result<(),NetworkError>{
        if epoch==0||sequence==0{return Err(NetworkError::Invalid("fire R2 owner stamp"));}
        let mut keys=[None;brigade::RETAINED_ENGINES];
        for(i,id)in ids.enumerate(){if i==keys.len()||keys[..i].contains(&Some(id))||self.vehicle(id).is_none(){return Err(NetworkError::Invalid("fire actual R2 full-ID mover set"));}keys[i]=Some(id);}
        for r in &self.rigs{if let Some(m)=r.vehicle.car.external_motion&&(m.owner!=epoch||m.sequence!=sequence||m.wheel_count!=4||!m.valid_wheels()||!keys.contains(&Some(r.vehicle.id()))||r.vehicle.car.physical.is_some()){return Err(NetworkError::Invalid("fire contradictory finite mover"));}}
        self.r2_movers=Some((epoch,sequence,keys));Ok(())
    }
    pub fn begin_pictures(&mut self){self.gear.clear();}
    #[cfg(any(target_arch="wasm32",test))]
    pub fn pictures_into(&mut self,role:usize,life_size:bool,visible:impl Fn(&Fighter)->bool,packets:&mut crate::native_service_packets::Packets)->Result<(),NetworkError>{
        if role>=2{return Err(NetworkError::Invalid("actual Fire role"));}packets.clear();
        for f in self.crew.iter().filter(|f|usize::from(f.policy.member)%2==role){if !visible(f){continue;}let(packet,gear)=self.scratch.picture(&self.assets,f,life_size).map_err(|_|NetworkError::Invalid("Fire actual Source crew/equipment picture"))?;packets.push(f.id(),packet)?;self.gear.push(gear);}Ok(())
    }
    pub fn gear(&self)->&[sop_render::fire_gear::Instance]{&self.gear}
    pub fn can_rebind_physics(&self)->bool{self.credit.is_none()&&self.impacts.iter().all(Option::is_none)}
    pub fn rebind_physics(&mut self)->anyhow::Result<()>{
        anyhow::ensure!(self.credit.is_none()&&self.impacts.iter().all(Option::is_none),"settle actual Fire Source prefix before rebind");self.r2_movers=None;self.retired.fill(None);#[cfg(feature="rapier-physics")]{self.r2_people=Default::default();}Ok(())
    }
    pub fn status(&self)->serde_json::Value{
        serde_json::json!({"profile":"source_fire_brigade","retained_invoice":self.charged_bytes,"retained_ceiling":RUNTIME_BYTES,"stamp":self.completed,"totals":{"dispatched":self.totals[0],"crew_out":self.totals[1],"returned":self.totals[2],"retired":self.totals[3],"taken":self.totals[4],"doused":self.totals[5]},"held_prefix":self.credit.map(|c|c.stamp),"hold":self.hold,"fault":self.fault.map(|e|format!("{e:?}")),"calls":self.calls.iter().map(|c|serde_json::json!({"target":c.call.target,"waited":c.call.waited,"roads":c.call.roads})).collect::<Vec<_>>(),"engines":self.rigs.iter().map(|r|serde_json::json!({"id":r.vehicle.id(),"target":r.target.key,"point":[r.vehicle.car.x,r.vehicle.car.y],"h":r.vehicle.car.h,"height":r.vehicle.support.height,"level":r.vehicle.support.level,"speed":r.vehicle.car.speed(),"damage":r.vehicle.car.damage,"burnt":r.vehicle.car.burnt,"entry_points":r.vehicle.car.interaction_vehicle().geometry.doors.iter().map(|d|r.vehicle.car.interaction_vehicle().beside(*d,0.8)).collect::<Vec<_>>(),"phase":r.policy.phase,"crew":r.policy.crew_aboard,"wrecked":r.policy.wrecked,"spraying":r.policy.spraying,"controls":r.controls,"wheel_picture":crate::native_traffic::WheelPicture::from_car(&r.vehicle.car)})).collect::<Vec<_>>(),"crew":self.crew.iter().map(|f|serde_json::json!({"id":f.id(),"car":f.memo.car.id,"member":f.policy.member,"point":f.policy.point,"animation":f.policy.animation,"revision":f.revision,"down":f.policy.down,"back":f.policy.back,"chase":f.policy.chase,"spraying":f.policy.spraying})).collect::<Vec<_>>(),"events":self.events,"runtime_bytes":RUNTIME_BYTES})
    }
}
pub(crate) fn source_body(id:CityActorId,car:&Car)->bool{
    CityVehicle::supported_fire_body(car)||car.source_burn_owner().is_some_and(|(_,key)|key==fire::Key::City(id))&&car.four_wheel().is_some_and(|c|c.class==sop_core::vehicle::FourWheelClass::Fire&&c.body_style==sop_core::vehicle::BodyStyle::Default&&c.variant.is_none())&&sop_core::vehicle::matches_car(car)
}
fn engine_car(v: &CityVehicle) -> EngineCar {
    EngineCar {
        id: v.id(),
        point: [v.car.x, v.car.y],
        heading: v.car.h,
        half_width: v.car.dimensions().width / 2.,
    }
}
fn target_from(v: &CityVehicle, key: fire::Key) -> Result<(Target, fire::Body), NetworkError> {
    let c = &v.car;
    let d = c.dimensions();
    let ground = v
        .support
        .height
        .filter(|h| h.is_finite())
        .ok_or(NetworkError::Invalid("fire actual target support"))?;
    Ok((
        Target {
            key,
            point: [c.x, c.y],
            ground,
            level: v
                .support
                .level
                .ok_or(NetworkError::Invalid("fire actual target level"))?,
            length: d.length,
            height: d.height,
            on_fire: false,
            smouldering: false,
        },
        fire::Body {
            damage: c.damage,
            burnt: c.burnt == Some(true),
            pedal_bike: false,
            driven: true,
        },
    ))
}
fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
