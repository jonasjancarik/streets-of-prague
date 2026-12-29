//! Source StopWaiting queues over the SAME bounded NativeCrowd. No person mover.
use crate::{native_crowd::NativeCrowd, native_traffic::NativeTraffic};
#[cfg(not(target_arch="wasm32"))]
use crate::{native_funicular,native_tram_service};
use anyhow::{Result, ensure};
use sop_core::{
    city_identity::CityActorId,
    crowd::{self, Hold, Wardrobe},

    network::{GraphMemory, WalkGraph},
    play::Ground,
};
use std::{collections::VecDeque, mem::size_of};
#[cfg(not(target_arch="wasm32"))] use sop_core::footfall::Footfall;
#[cfg(not(target_arch="wasm32"))]
#[path="native_stop_waiting_budget.rs"]
mod budget;
use sop_world::timetables::buses::StopView;
#[cfg(target_arch="wasm32")]
const MAX_QUEUES: usize = 32;
#[cfg(not(target_arch="wasm32"))]
// Initial Graph credit only. Queue growth is independent of GPU array layers.
const MAX_QUEUES: usize = 128;
const MAX_SPOTS: usize = 24;
// Source WAITING.most, independent of Native's historical eight-person roster.
const MAX_PEOPLE: usize = 10;
const MAX_EVENTS: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Bus,
    Tram,
    Funicular,
}
impl Kind {
    fn index(self) -> usize {
        match self {
            Self::Bus => 0,
            Self::Tram => 1,
            Self::Funicular => 2,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Vehicle {
    Bus(CityActorId),
    Tram(sop_core::trams::TramId),
    Funicular(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Key {
    kind: Kind,
    id: usize,
}
#[derive(Clone)]
struct Stop {
    key: Key,
    point: [f64; 2],
    angle: f64,
    name: String,
    platform: Option<String>,
    refs: Vec<String>,
    along: [f64; 2],
    out: [f64; 2],
    both: bool,
    many: f64,
    open: bool,
}
impl Stop {
    /// Printed signs list the whole day. Recruit only for lines with an
    /// actual scheduled car, including a relief driven by the player.
    fn tram_queue(&self, running: impl Fn(&str) -> bool) -> Self {
        let mut stop = self.clone();
        stop.refs.retain(|name| running(name));
        stop.open = !stop.refs.is_empty();
        stop
    }

    fn destination(&self, waiter: &Waiter) -> Option<&String> {
        self.refs.get(waiter.reference?)
    }
}

fn remap(reference: Option<usize>, old: &[String], new: &[String]) -> Option<usize> {
    let line = old.get(reference?)?;
    new.iter().position(|name| name == line)
}

pub(crate) struct TramSign {
    stop: Stop,
    track: [f64; 2],
    placed: bool,
}
impl TramSign {
    pub(crate) fn site(&self) -> ([f64;2],f64,bool) {
        (self.stop.point,self.stop.angle,self.placed)
    }
}
#[derive(Clone, Copy)]
struct Spot {
    point: [f64; 2],
    heading: f64,
    taken: bool,
    score: f64,
}
struct Waiter {
    id: CityActorId,
    serial: u64,
    spot: usize,
    reference: Option<usize>,
    since: f64,
    patience: f64,
    on: Option<Vehicle>,
}
/// Source stopWaiting.vehicle uses one bounded busy interval for both
/// automatic dwell and the player's bus. The manual tram has its own timer.
fn exchange_busy(boarding: bool, leaving: usize, elapsed: f64) -> bool {
    (boarding || leaving != 0) && elapsed < 25.
}

fn hidden_candidate<T>(len: usize, r: &mut dyn FnMut() -> f64, mut pick: impl FnMut(usize) -> Option<T>) -> Option<T> {
    // Even an empty Source people array consumes the forty failed draws.
    (0..40).find_map(|_| pick((r() * len as f64) as usize))
}

struct Queue {
    stop: Stop,
    spots: Vec<Spot>,
    waiters: Vec<Waiter>,
    want: usize,
    want_at: f64,
    next: f64,
    seen: u64,
    at: Option<Vehicle>,
    arrived: f64,
    leaving: usize,
    leave_at: f64,
}
#[derive(Clone, Copy)]
struct Door {
    point: [f64; 2],
    normal: [f64; 2],
}
struct Standing {
    off:bool,
    key: Vehicle,
    kind: Kind,
    reference: String,
    end: bool,
    doors: Vec<Door>,
    point: [f64; 2],
    angle: f64,
    length: f64,
    station: Option<Key>,
}
impl Standing {
    fn by(&self,stop:&Stop)->bool {
        if self.kind != stop.key.kind {
            return false;
        }
        if self.kind == Kind::Tram && self.station.is_some() {
            return self.station == Some(stop.key);
        }
        if self.kind == Kind::Funicular {
            return self.station == Some(stop.key)
                && (self.point[0] - stop.point[0]).hypot(self.point[1] - stop.point[1])
                    < 12.;
        }
        let dx = stop.point[0] - self.point[0];
        let dy = stop.point[1] - self.point[1];
        (self.angle - stop.angle).cos() > 0.7
            && (dx * self.angle.cos() + dy * self.angle.sin()).abs()
                < if self.kind == Kind::Bus {
                    self.length / 2. + 8.
                } else {
                    12.
                }
            && (dx * self.angle.sin() - dy * self.angle.cos()).abs()
                < if self.kind == Kind::Bus { 8. } else { 6. }
    }
}
#[derive(Clone, serde::Serialize)]
pub struct Event {
    sequence: u64,
    action: &'static str,
    kind: Kind,
    person: CityActorId,
    vehicle: Option<Vehicle>,
    stop: Key,
    point: [f64; 2],
}
struct Pending {
    point: [f64; 2],
    normal: [f64; 2],
    kind: Kind,
    vehicle: Vehicle,
    stop: Key,
}
#[derive(Debug,PartialEq)]
pub(crate) enum DoorAction<'a> { Closed, NoStop, Moving, Busy, Opened(&'a str) }
pub(crate) enum TramEvent<'a> {
    Board(sop_core::trams::TramId, &'a mut bool),
    Hold(sop_core::trams::TramId),
}
pub struct State {
    epoch: u32,
    mine:Option<(CityActorId,bool)>,
    closing:Option<CityActorId>,
    clock: f64,
    frame: u64,
    serial: u64,
    queues: Vec<Queue>,
    standing: Vec<Standing>,
    stops: Vec<Stop>,
    events: VecDeque<Event>,
    sequence: u64,
    pending: Option<Pending>,
    pub boarded: [u64; 3],
    pub alighted: [u64; 3],
    pub released: u64,
    pub overflow: usize,
    pub capacity_refusals: u64,
    pub error: Option<String>,
    next_discovery: f64,
    discovery: StopView,
    tram_signs: Vec<TramSign>,
    tram_owner: std::sync::Weak<sop_world::tram_service::PreparedService>,
    #[cfg(not(target_arch="wasm32"))]
    tram_memory:Option<GraphMemory>,
    #[cfg(not(target_arch="wasm32"))]
    budget_owner:Option<sop_core::network::GraphBudget>,
    #[cfg(not(target_arch="wasm32"))]
    network_quote:Option<budget::NetworkQuote>,
    _memory: Option<GraphMemory>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            epoch: 0,
            mine:None,closing:None,
            clock: 0.,
            frame: 0,
            serial: 0,
            queues: Vec::with_capacity(MAX_QUEUES),
            standing: Vec::with_capacity(64),
            stops: Vec::with_capacity(MAX_QUEUES),
            events: VecDeque::with_capacity(MAX_EVENTS),
            sequence: 0,
            pending: None,
            boarded: [0; 3],
            alighted: [0; 3],
            released: 0,
            overflow: 0,
            capacity_refusals: 0,
            error: None,
            next_discovery: 0.,
            discovery: StopView::from_city(([0.;2],90.)),
            tram_signs: Vec::new(),
            tram_owner: std::sync::Weak::new(),
            #[cfg(not(target_arch="wasm32"))]
            tram_memory:None,
            #[cfg(not(target_arch="wasm32"))]
            budget_owner:None,
            #[cfg(not(target_arch="wasm32"))]
            network_quote:None,
            _memory: None,
        }
    }
}
fn blocked(world: &impl Ground, p: [f64; 2]) -> Result<bool> {
    if world.grid_at(p[0], p[1]) != 0 { return Ok(true); }
    world.crowd_fence(p[0], p[1], 0.15, 0., &|_,_| true)
        .map_err(|e| anyhow::anyhow!("waiting fence query: {e:?}"))
}
fn road(world: &impl Ground, p: [f64; 2]) -> bool {
    world.road_at(p[0], p[1]) != Some(false)
}
fn clear(world: &impl Ground, a: [f64; 2], b: [f64; 2]) -> bool {
    (1..=4).all(|k| {
        let f = k as f64 / 5.;
        !road(world, [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f])
    })
}
impl State {
    pub(crate) fn walk_points(&self) -> impl Iterator<Item = [f64; 2]> + '_ {
        self.stops.iter().map(|stop| stop.point)
    }
    #[cfg(any(target_arch="wasm32",test))]
    pub(crate) fn bus_bytes(stops:&sop_world::timetables::buses::Stops,routes:&sop_world::timetables::buses::Routes)->Result<usize>{
        let error=||anyhow::anyhow!("waiting checked actual catalogue bytes");
        let add=|a:usize,b:usize|a.checked_add(b).ok_or_else(error);
        let mul=|a:usize,b:usize|a.checked_mul(b).ok_or_else(error);
        let mut stop_bytes=0;
        for s in &stops.stops{
            ensure!(!s.lines.is_empty(),"waiting actual served Stop");
            let refs=s.lines.iter().try_fold(0,|n,l|{
                let line=routes.lines.get(l.line).ok_or_else(||anyhow::anyhow!("waiting actual line index"))?;
                add(n,line.reference.len())
            })?;
            // Pay all simultaneous discovery/Queue clones, pre-sized ref Vecs,
            // and the one under-construction stop, preserving Source order.
            let strings=add(add(s.name.len(),s.platform.as_ref().map_or(0,String::len))?,refs)?;
            stop_bytes=stop_bytes.max(add(strings,mul(s.lines.len(),size_of::<String>())?)?);
        }
        let reference=routes.lines.iter().map(|l|l.reference.len()).max().unwrap_or(0);
        [size_of::<Self>(),
            mul(2*MAX_QUEUES+1,add(size_of::<Stop>(),stop_bytes)?)?,
            mul(MAX_QUEUES,add(add(size_of::<Queue>(),MAX_SPOTS*size_of::<Spot>())?,MAX_PEOPLE*size_of::<Waiter>())?)?,
            // Web reserves 64 headers including one transient observation;
            // sorting/shrinking the real bus spots also retains its input Vec.
            mul(65,add(size_of::<Standing>()+3*size_of::<Door>(),reference)?)?,
            MAX_EVENTS*size_of::<Event>(),1024*size_of::<Spot>(),3*size_of::<f64>()]
            .into_iter().try_fold(0,add)
    }
    #[cfg(any(target_arch="wasm32",test))]
    pub(crate) fn new_buses(epoch:u32,budget:&sop_core::network::GraphBudget,stops:&sop_world::timetables::buses::Stops,routes:&sop_world::timetables::buses::Routes)->Result<Self>{
        let memory=budget.reserve_memory(Self::bus_bytes(stops,routes)?)?;
        Ok(Self{epoch,_memory:Some(memory),..Self::default()})
    }
    #[cfg(target_arch="wasm32")]
    pub(crate) fn discover_bus_only(&mut self,epoch:u32,at:[f64;2],stops:&sop_world::timetables::buses::Stops,routes:&sop_world::timetables::buses::Routes)->Result<()>{
        ensure!(self.epoch==epoch&&self._memory.is_some(),"waiting paid actual epoch");
        if self.clock>=self.next_discovery || (at[0]-self.discovery.centre[0]).hypot(at[1]-self.discovery.centre[1])>=5. {self.begin_discovery(StopView::from_city((at,90.)));self.discover_buses(stops,routes);}
        Ok(())
    }
    #[cfg(target_arch="wasm32")]
    pub(crate) fn observe_buses(&mut self,traffic:&NativeTraffic){self.bus_standing(traffic);}
    // Every scheduled car serves one sign, including its platform letter.
    // Neighbouring platforms may have the same name and a different queue.
    #[cfg(not(target_arch="wasm32"))]
    fn tram_sign(&self,t:&native_tram_service::State,v:&sop_core::trams::Actor)->Option<Key>{
        let line=t.service.line_for(v);
        let halt=line.halts.get(v.halt)?;
        let p=line.at(halt.station);
        self.platform_at(&p,halt,&line.reference)
    }
    #[cfg(not(target_arch="wasm32"))]
    fn platform_at(&self,p:&sop_core::trams::Part,halt:&sop_core::trams::Halt,line:&str)->Option<Key>{
        self.stops.iter().filter(|s|s.key.kind==Kind::Tram && s.name==halt.name
            && (halt.platform.is_none() || s.platform==halt.platform)
            && (s.angle-p.angle).cos()>0. && s.refs.iter().any(|r|r==line))
            .filter_map(|s|{
                let d=(s.point[0]-p.x).hypot(s.point[1]-p.y);
                (d<18.).then_some((s.key,d))
            }).min_by(|a,b|a.1.total_cmp(&b.1)).map(|(key,_)|key)
    }

    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn tram_requests(&self,t:&native_tram_service::State,crowd:&NativeCrowd)->u8 {
        let Some(id)=t.passengers.vehicle else {return 0;};
        let Some(v)=t.service.actor(id) else {return 0;};
        let Some(run)=v.manual.as_ref().and_then(|d|d.duty.as_ref()) else {
            return u8::from(self.queues.iter().any(|q|q.waiters.iter().any(|w|w.on==Some(Vehicle::Tram(id)))));
        };
        let Some((gates,open))=t.passengers.platform(&t.service,v) else {return 0;};
        let Some(key)=self.tram_sign(t,v) else {return 0;};
        let Some(q)=self.queues.iter().find(|q|q.stop.key==key) else {return 0;};
        let mut requests=0;
        if q.at.is_some_and(|car|car!=Vehicle::Tram(id)) {return 0;}
        for w in &q.waiters {
            // Once the vehicle arrives only its assigned waiters approach.
            // New recruits behind them are waiting for the following service.
            if w.on!=q.at || q.stop.destination(w)!=Some(&t.service.line_for(v).reference) {continue;}
            let Some(p)=crowd.waiting_person(w.id) else {continue;};
            let distance=|g:&sop_core::trams::Part|(g.x-p.point[0]).hypot(g.y-p.point[1]);
            if let Some((i,_))=gates.iter().enumerate()
                .filter(|(i,_)|open&(1<<i)!=0 || run.demand && run.warning==0. && run.released&(1<<i)==0)
                .min_by(|(_,a),(_,b)|distance(a).total_cmp(&distance(b))) {
                requests|=1<<i;
            }
        }
        requests
    }
    fn event(
        &mut self,
        action: &'static str,
        kind: Kind,
        person: CityActorId,
        vehicle: Option<Vehicle>,
        stop: Key,
        point: [f64; 2],
    ) {
        self.sequence += 1;
        if self.events.len() == MAX_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(Event {
            sequence: self.sequence,
            action,
            kind,
            person,
            vehicle,
            stop,
            point,
        });
    }
    pub fn rebind(&mut self, epoch: u32) {
        self.epoch = epoch;
    }
    pub fn reset_scene(&mut self, epoch: u32) {
        *self = Self {
            epoch,
            ..Default::default()
        };
    }
    fn admit_stop(&mut self, s: Stop) {
        if self.stops.len() < self.stops.capacity() {
            self.stops.push(s)
        } else {
            self.overflow += 1
        }
    }
    #[cfg(not(target_arch="wasm32"))]
    #[allow(clippy::too_many_arguments)]
    pub fn discover(
        &mut self,
        epoch: u32,
        graph: &WalkGraph,
        world: &impl Ground,
        view: StopView,
        buses: Option<(&crate::native_departures::Prepared,[u8;32])>,
        trams: Option<&native_tram_service::State>,
        funicular: &native_funicular::State,
    ) -> Result<()> {
        if self.epoch!=epoch {self.reset_scene(epoch);}
        // Stable catalogue order controls seeded queue creation. Check actual
        // membership at each tick without rebuilding strings or graph quotes
        // while the same placed stops remain visible.
        let bus=buses.map(|(b,_)|b);
        let digest=buses.map(|(_,hash)|hash);
        let cached=self.network_quote.filter(|q|q.matches(digest,trams.is_some(),
            trams.is_some_and(|t|self.tram_owner.ptr_eq(&std::sync::Arc::downgrade(&t.prepared)))));
        if cached.is_some() && self.clock < self.next_discovery && self.same_platforms(view,bus,trams,funicular) {
            self.discovery = view;
            return Ok(());
        }
        let network=match cached {
            Some(q)=>q,
            None=>budget::NetworkQuote::new(digest,trams.is_some(),Self::network_cost(bus,trams)?),
        };
        self.prepare_native_budget(graph,network.cost,trams,funicular,view,bus)?;
        self.network_quote=Some(network);
        self.begin_discovery(view);
        if let Some(b)=bus{self.discover_buses(&b.stops,&b.routes);}
        if let Some(t) = trams {self.discover_trams(t, world)?;}
        self.discover_funicular(funicular);
        ensure!(self.overflow==0,"platform discovery exceeded its funded membership");
        Ok(())
    }
    #[cfg(not(target_arch="wasm32"))]
    fn same_platforms(&self,view:StopView,bus:Option<&crate::native_departures::Prepared>,
        trams:Option<&native_tram_service::State>,funicular:&native_funicular::State)->bool {
        if self.overflow!=0 {return false;}
        let mut old=self.stops.iter();
        if let Some(b) = bus {
            for (id,s) in b.stops.in_view(view).filter(|(_,s)|s.placed) {
                if old.next().is_none_or(|o|o.key!=(Key{kind:Kind::Bus,id}) || o.point!=[s.x,s.y]) {return false;}
            }
        }
        if trams.is_some(){
            for s in &self.tram_signs {
                let ([x,y],_,placed)=s.site();
                if view.shows(x,y) && (placed && old.next().is_none_or(|o|o.key!=s.stop.key)
                    || !placed && !self.discovery.shows(x,y)) {return false;}
            }
        }
        if let Some(f)=&funicular.prepared {
            for (li,line) in f.metadata.lines.iter().enumerate() {
                let car=f.cars.iter().find(|c|c.line==li).unwrap();
                for (hi,h) in line.stops.iter().enumerate(){
                    let [x,y]=car.path.at(h.at / line.length * car.path.length).point;
                    if view.shows(x,y) && old.next().is_none_or(|o|o.key!=(Key{kind:Kind::Funicular,id:li*3+hi})
                        || o.open!=funicular.owner.poses[car.id].open) {return false;}
                }
            }
        }
        old.next().is_none()
    }
    fn begin_discovery(&mut self,view:StopView){
        self.next_discovery = self.clock + 0.25;
        self.discovery = view;
        self.stops.clear();
        self.overflow = 0;
    }
    fn discover_buses(&mut self,stops:&sop_world::timetables::buses::Stops,routes:&sop_world::timetables::buses::Routes){
            for (id,s) in stops.in_view(self.discovery).filter(|(_,s)|s.placed) {
                let refs = s
                    .lines
                    .iter()
                    .map(|l| &routes.lines[l.line].reference)
                    .fold(Vec::with_capacity(s.lines.len()), |mut v, r| {
                        if !v.contains(r) {
                            v.push(r.clone())
                        }
                        v
                    });
                self.admit_stop(Stop {
                    key: Key {
                        kind: Kind::Bus,
                        id,
                    },
                    point: [s.x, s.y],
                    angle: s.angle,
                    name: s.name.clone(),
                    platform: s.platform.clone(),
                    refs,
                    along: [-11., 2.5],
                    out: [0.5, 3.2],
                    both: false,
                    many: 1.,
                    open: true,
                });
            }
    }
    #[cfg(not(target_arch="wasm32"))]
    fn discover_funicular(&mut self,funicular:&native_funicular::State){
        if let Some(f) = &funicular.prepared {
            for (li, line) in f.metadata.lines.iter().enumerate() {
                let car = f.cars.iter().find(|c| c.line == li).unwrap();
                for (hi, h) in line.stops.iter().enumerate() {
                    let p = car.path.at(h.at / line.length * car.path.length);
                    if !self.discovery.shows(p.point[0],p.point[1]) {
                        continue;
                    }
                    self.admit_stop(Stop {
                        key: Key {
                            kind: Kind::Funicular,
                            id: li * 3 + hi,
                        },
                        point: p.point,
                        angle: p.heading,
                        name: h.name.clone(),
                        platform: None,
                        refs: vec![line.spec.name.clone()],
                        along: [-line.spec.length / 2. + 0.5, line.spec.length / 2. - 0.5],
                        out: [line.spec.width / 2. + 0.6, line.spec.width / 2. + 2.6],
                        both: true,
                        many: if line.spec.ticket { 3. } else { 0.5 },
                        open: funicular.owner.poses[car.id].open,
                    });
                }
            }
        }
    }

    #[cfg(not(target_arch="wasm32"))]
    const LAYOUT:budget::Layout=budget::Layout{state:size_of::<Self>(),stop:size_of::<Stop>(),queue:size_of::<Queue>(),spot:size_of::<Spot>(),waiter:size_of::<Waiter>(),standing:size_of::<Standing>(),door:size_of::<Door>(),event:size_of::<Event>(),sign:size_of::<TramSign>()};
    #[cfg(not(target_arch="wasm32"))]
    fn network_cost(bus:Option<&crate::native_departures::Prepared>,trams:Option<&native_tram_service::State>)->Result<budget::Catalogue> {
        let mut quote=budget::Catalogue::default();
        if let Some(b)=bus{
            for s in &b.stops.stops{let refs=s.lines.iter().map(|l|b.routes.lines[l.line].reference.len()).sum();quote.stop(s.name.len(),s.platform.as_ref().map_or(0,String::len),s.lines.len(),refs)?;}
            for l in &b.routes.lines{quote.standing(l.reference.len(),3);}quote.spots(13.5,2.7,false)?;
        }
        if let Some(t)=trams{
            let refs=t.service.lines().iter().map(|l|l.reference.len()).sum();let mut name=0;let mut platform=0;
            for l in t.service.lines(){quote.standing(l.reference.len(),6);for h in &l.halts{name=name.max(h.name.len());platform=platform.max(h.platform.as_ref().map_or(0,String::len));quote.tram_halt(h.name.len(),h.platform.as_ref().map_or(0,String::len),l.reference.len())?;}}
            quote.stop(name,platform,t.service.lines().len(),refs)?;quote.spots(25.,2.2,false)?;
        }
        Ok(quote)
    }
    #[cfg(not(target_arch="wasm32"))]
    fn prepare_native_budget(&mut self, graph:&WalkGraph, mut quote:budget::Catalogue,
        trams:Option<&native_tram_service::State>, funicular:&native_funicular::State,
        view:StopView, bus:Option<&crate::native_departures::Prepared>) -> Result<()> {
        ensure!(self.budget_owner.as_ref().is_none_or(|b|b.same_owner(graph.budget())),"waiting foreign graph credit");
        // Until old queues close they may own names and references from
        // a different catalogue. Include their actual retained payload.
        for q in &self.queues {
            let s=&q.stop;
            quote.stop(s.name.capacity(),s.platform.as_ref().map_or(0,String::capacity),
                s.refs.capacity(),s.refs.iter().map(String::capacity).sum())?;
        }
        let mut visible=bus.map_or(0, |b| b.stops.in_view(view).filter(|(_,s)|s.placed).count());
        if let Some(t)=trams {
            self.prepare_tram_catalogue(t,graph.budget(),quote.catalogue_bytes(Self::LAYOUT)?)?;
            // Include even unplaced signs. Discovery may place each of them
            // this tick and tests the same position before moving the pole.
            visible+=self.tram_signs.iter().filter(|s|view.shows(s.stop.point[0],s.stop.point[1])).count();
        }
        if let Some(f)=&funicular.prepared {
            for l in &f.metadata.lines {
                visible+=l.stops.len();
                for h in &l.stops {quote.stop(h.name.len(),0,1,l.spec.name.len())?;}
                quote.standing(l.spec.name.len(),2*(l.spec.length/3.5).round().max(1.)as usize);
                quote.spots((l.spec.length-1.).max(0.),2.,true)?;
            }
        }
        // Matching is quadratic in the local view, never the whole network.
        ensure!(visible<=1024,"pathological simultaneous platform count");
        let stops=visible.max(self.stops.capacity());
        let queues=(self.queues.len()+visible).max(self.queues.capacity());
        quote.platforms(stops,queues);
        let bytes=quote.runtime_bytes(Self::LAYOUT)?;
        let growth=stops>self.stops.capacity() || queues>self.queues.capacity();
        // Keep the old vector headers paid through a possible realloc.
        let _old=growth.then(||graph.budget().reserve_memory(
            self.stops.capacity()*std::mem::size_of::<Stop>()+
            self.queues.capacity()*std::mem::size_of::<Queue>())).transpose()?;
        budget::fund(&mut self._memory,&mut self.budget_owner,graph.budget(),bytes)?;
        if growth {
            self.stops.try_reserve_exact(stops-self.stops.len())?;
            self.queues.try_reserve_exact(queues-self.queues.len())?;
            ensure!(self.stops.capacity()<=stops && self.queues.capacity()<=queues,"platform allocation beyond quote");
        }
        Ok(())
    }
    #[cfg(not(target_arch="wasm32"))]
    fn prepare_tram_catalogue(&mut self,t:&native_tram_service::State,budget:&sop_core::network::GraphBudget,bytes:usize)->Result<()> {
        let owner=std::sync::Arc::downgrade(&t.prepared);
        if self.tram_owner.ptr_eq(&owner){return Ok(());}
        let memory=budget.reserve_memory(bytes)?;
        ensure!(bytes<=1024*1024,"bounded complete tram stop catalogue");
        let signs=Self::tram_catalogue(t.service.lines())?;
        // Current rows/credit survive any refusal. Publish complete same-order
        // candidate, destroy old rows, THEN release their still-live credit.
        let old=std::mem::replace(&mut self.tram_signs,signs);drop(old);
        let old=self.tram_memory.replace(memory);drop(old);self.tram_owner=owner;Ok(())
    }
    #[cfg(not(target_arch="wasm32"))]
    fn tram_catalogue(lines:&[std::sync::Arc<sop_core::trams::Line>])->Result<Vec<TramSign>>{
        let count=lines.iter().map(|l|l.halts.len()).sum::<usize>();
        ensure!(count<=4096,"bounded complete tram stop catalogue");
        let mut signs:Vec<TramSign>=Vec::new();signs.try_reserve_exact(count)?;
        ensure!(signs.capacity()==count,"actual tram catalogue row allocation");
        for (li,l) in lines.iter().enumerate(){for(hi,h)in l.halts.iter().enumerate(){
            let p=l.at(h.station);let point=[p.x+p.angle.sin()*2.9,p.y-p.angle.cos()*2.9];
            if let Some(s)=signs.iter_mut().map(|s|&mut s.stop).find(|s|s.name==h.name&&(s.platform.is_none()||h.platform.is_none()||s.platform==h.platform)&&(s.point[0]-point[0]).hypot(s.point[1]-point[1])<14.&&(s.angle-p.angle).cos()>0.){
                if s.platform.is_none(){s.platform=h.platform.clone();}
                if !s.refs.contains(&l.reference){s.refs.push(l.reference.clone());}continue;
            }
            signs.push(TramSign{track:[p.x,p.y],placed:false,stop:Stop{key:Key{kind:Kind::Tram,id:li*2048+hi},point,angle:p.angle,name:h.name.clone(),platform:h.platform.clone(),refs:vec![l.reference.clone()],along:[-22.,3.],out:[0.4,2.6],both:false,many:1.,open:true}});
        }}
        Ok(signs)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn tram_sites(&self, owner: Option<&native_tram_service::State>)->Result<&[TramSign]>{
        let Some(t)=owner else {return Ok(&[])};
        if !self.tram_owner.ptr_eq(&std::sync::Arc::downgrade(&t.prepared)){return Ok(&[]);}
        ensure!([sop_world::models::stop_bank::TRAM_CATALOG, sop_world::asset_hash::digest(b"a7c1c569654baad9d119376e04a91651e0a08d99347a21369aba08b9d0ce5dbd"), sop_world::asset_hash::digest(b"f218a54cf65a007f43b06e34848130d14bc0b9fd40747d8afa0fe926285d2864")].contains(&t.prepared.source_sha256)
            && self.tram_signs.len()==sop_world::models::stop_bank::TRAM_SIGNS, "tram sign catalogue identity");
        Ok(&self.tram_signs)
    }
    #[cfg(not(target_arch="wasm32"))]
    fn discover_trams(
        &mut self,
        t: &native_tram_service::State,
        world: &impl Ground,
    ) -> Result<()> {
        ensure!(self.tram_owner.ptr_eq(&std::sync::Arc::downgrade(&t.prepared)),"waiting complete tram catalogue must be prepaid");
        for i in 0..self.tram_signs.len() {
            let sg = &mut self.tram_signs[i];
            if !self.discovery.shows(sg.stop.point[0],sg.stop.point[1])
            {
                continue;
            }
            if !sg.placed {
                let mut missing = false;
                for side in [1., -1.] {
                    let axis = [side * sg.stop.angle.sin(), -side * sg.stop.angle.cos()];
                    let pt = |d| [sg.track[0] + axis[0] * d, sg.track[1] + axis[1] * d];
                    if !world.ready(sg.track[0], sg.track[1])
                        || !world.ready(pt(16.)[0], pt(16.)[1])
                    {
                        missing = true;
                        break;
                    }
                    let mut d = 2.2;
                    while d < 16. && road(world, pt(d)) {
                        d += 0.25;
                    }
                    if road(world, pt(d)) || world.grid_at(pt(d)[0], pt(d)[1]) == 255 {
                        continue;
                    }
                    let kerb = d;
                    d += 0.4;
                    while d > kerb + 0.1 && (world.grid_at(pt(d)[0], pt(d)[1]) == 255 || road(world, pt(d))) {
                        d -= 0.1;
                    }
                    sg.stop.point = pt(d);
                    break;
                }
                sg.placed = !missing;
            }
            if sg.placed {
                let s = sg.stop.tram_queue(|reference| {
                    t.service.actors().iter().any(|v| {
                        v.scheduled() && t.service.line_for(v).reference == reference
                    })
                });
                self.admit_stop(s);
            }
        }
        Ok(())
    }
    fn admit_standing(&mut self, s: Standing) {
        // StopWaiting.vehicle takes the first matching vehicle in Source
        // order. Only retain a row when at least one current platform can
        // still select it. Only a vehicle without a booked stop relies on proximity.
        if self.stops.iter().any(|stop| s.by(stop) && !self.standing.iter().any(|old|old.by(stop))) {
            debug_assert!(self.standing.len()<self.stops.len());
            self.standing.push(s);
        }
    }
    fn by_bus(s:&Stop,c:&sop_core::driving::Car)->bool{
        let dx=s.point[0]-c.x;let dy=s.point[1]-c.y;
        s.key.kind==Kind::Bus && (c.h-s.angle).cos()>0.7 && (dx*c.h.cos()+dy*c.h.sin()).abs()<c.dimensions().length/2.+8. && (dx*c.h.sin()-dy*c.h.cos()).abs()<8.
    }
    pub(crate) fn take_closed_bus(&mut self)->Option<CityActorId>{self.closing.take()}
    pub(crate) fn driven_doors_open(&self,id:CityActorId)->bool{self.mine==Some((id,false))}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn driven_stop(&self,c:&sop_core::driving::Car)->Option<&str>{
        // main.ts busAtStop is a wider prompt threshold than openDoors.
        if c.speed()>=1. {return None;}
        self.queues.iter().find(|q|Self::by_bus(&q.stop,c)).map(|q|q.stop.name.as_str())
    }
    pub(crate) fn toggle_driven_doors(&mut self,id:CityActorId,c:&mut sop_core::driving::Car)->DoorAction<'_>{
        if self.driven_doors_open(id){self.mine=None;c.passenger_doors(false);return DoorAction::Closed;}
        let Some(q)=self.queues.iter().find(|q|Self::by_bus(&q.stop,c)) else{return DoorAction::NoStop;};
        if c.speed()>0.3{return DoorAction::Moving;}
        if self.mine.is_some(){return DoorAction::Busy;}
        self.mine=Some((id,false));
        c.passenger_doors(true);
        DoorAction::Opened(&q.stop.name)
    }
    fn driven_standing(&mut self,id:CityActorId,c:&sop_core::driving::Car,reference:&str,destination:&str){
        let Some(s)=self.queues.iter().find(|q|Self::by_bus(&q.stop,c)).map(|q|&q.stop) else{return};
        let end=!reference.is_empty()&&s.name==destination;
        let size=c.dimensions();let out=size.width/2.+0.35;
        let ds:&[f64]=if size.length<10.{&[size.length/2.-2.75,-size.length/2.+2.6]}else{&[size.length/2.-1.35,0.6,-3.8]};
        let doors=ds.iter().map(|d|Door{point:[c.x+c.h.cos()*d+c.h.sin()*out,c.y+c.h.sin()*d-c.h.cos()*out],normal:[c.h.sin(),-c.h.cos()]}).collect();
        self.admit_standing(Standing{off:true,key:Vehicle::Bus(id),kind:Kind::Bus,reference:reference.trim().into(),end,doors,point:[c.x,c.y],angle:c.h,length:size.length,station:None});
    }
    #[cfg(not(target_arch="wasm32"))]
    fn standing(
        &mut self,
        traffic: &NativeTraffic,
        trams: Option<&native_tram_service::State>,
        funicular: &native_funicular::State,
    ) {
        self.bus_standing(traffic);
        self.other_standing(trams,funicular);
    }
    fn bus_standing(&mut self,traffic:&NativeTraffic){
        self.standing.clear();
        for a in traffic.agents() {
            let Some(run) = a.bus().filter(|r| !r.lost && r.dwell > 0.) else {
                continue;
            };
            let c = &a.vehicle().car;
            if !self.stops.iter().any(|s| {
                s.key.kind == Kind::Bus && (s.point[0] - c.x).hypot(s.point[1] - c.y) < 30.
            }) {
                continue;
            }
            let size = c.dimensions();
            let out = size.width / 2. + 0.35;
            let ds: Vec<f64> = if size.length < 10. {
                vec![size.length / 2. - 2.75, -size.length / 2. + 2.6]
            } else {
                vec![size.length / 2. - 1.35, 0.6, -3.8]
            };
            let doors = ds
                .into_iter()
                .map(|d| Door {
                    point: [
                        c.x + c.h.cos() * d + c.h.sin() * out,
                        c.y + c.h.sin() * d - c.h.cos() * out,
                    ],
                    normal: [c.h.sin(), -c.h.cos()],
                })
                .collect();
            self.admit_standing(Standing {
                off:true,key: Vehicle::Bus(a.vehicle().id()),
                kind: Kind::Bus,
                reference: run.line.reference.clone(),
                end: run.stop >= run.line.stops.len() - 1,
                doors,
                point: [c.x, c.y],
                angle: c.h,
                length: size.length,
                station: None,
            });
        }
    }
    #[cfg(not(target_arch="wasm32"))]
    fn other_standing(&mut self,trams:Option<&native_tram_service::State>,funicular:&native_funicular::State){
        if let Some(t) = trams {
            // Source appends the driven tram after all automatic observations.
            for v in t.service.actors().iter().filter(|v|v.manual.is_none())
                .chain(t.service.actors().iter().filter(|v|v.manual.is_some())) {
                if v.manual.is_none() && v.parts.get(1).is_none_or(|p|!self.discovery.expanded(40.).shows(p.x,p.y)) {continue;}
                if v.manual.as_ref().map_or(v.dwell<=0.,|d|!d.doors) {
                    continue;
                }
                let l = t.service.line_for(v);
                let front = t.service.path_at(v,v.station + sop_core::trams::HALF);
                if !self.stops.iter().any(|s| {
                    s.key.kind == Kind::Tram
                        && (s.point[0] - front.x).hypot(s.point[1] - front.y) < 30.
                }) {
                    continue;
                }
                let h = l.halts.get(v.halt);
                let convert=|p:&sop_core::trams::Part|Door{
                    point:[p.x,p.y],normal:[p.angle.sin(),-p.angle.cos()],
                };
                // The two exit platforms at Řepy are less than six metres
                // apart. The old rectangular pickup window unloaded one
                // arriving line 10 twice and blocked the queue for line 9.
                let station=if v.scheduled() {
                    let Some(key)=self.tram_sign(t,v) else {continue;};
                    Some(key)
                }else{None};
                let doors=if v.on_duty() {
                    let Some((gates,open))=t.passengers.platform(&t.service,v) else {continue;};
                    if open==0 {continue;}
                    let mut doors=Vec::with_capacity(open.count_ones() as usize);
                    for (i,p) in gates.iter().enumerate() {
                        if open&(1<<i)!=0 {doors.push(convert(p));}
                    }
                    doors
                }else {
                    v.parts.iter().map(|p|Door{
                        point:[p.x+p.angle.sin()*1.6,p.y-p.angle.cos()*1.6],
                        normal:[p.angle.sin(),-p.angle.cos()],
                    }).collect()
                };
                self.admit_standing(Standing {
                    off:v.manual.is_none(),key: Vehicle::Tram(v.id),
                    kind: Kind::Tram,
                    reference: l.reference.clone(),
                    end: v.manual.is_none()&&h.is_some_and(|h| h.to.is_some() || h.name == l.headsign(v.station)),
                    doors,
                    point: [front.x, front.y],
                    angle: front.angle,
                    length: 24.,
                    station,
                });
            }
        }
        if let Some(f) = &funicular.prepared {
            for c in &f.cars {
                let p = funicular.owner.poses[c.id];
                let Some(h) = p.stop else { continue };
                if !p.open || !p.visible {
                    continue;
                }
                let line = &f.metadata.lines[c.line];
                let s = &line.spec;
                let n = (s.length / 3.5).round().max(1.) as usize;
                let mut doors = Vec::with_capacity(n * 2);
                for k in 0..n {
                    let a = -s.length / 2. + s.length * (k as f64 + 0.5) / n as f64;
                    for side in [1., -1.] {
                        let normal = [side * p.heading.sin(), -side * p.heading.cos()];
                        doors.push(Door {
                            point: [
                                p.point[0] + p.heading.cos() * a + normal[0] * (s.width / 2. + 0.4),
                                p.point[1] + p.heading.sin() * a + normal[1] * (s.width / 2. + 0.4),
                            ],
                            normal,
                        });
                    }
                }
                self.admit_standing(Standing {
                    off:true,key: Vehicle::Funicular(c.id),
                    kind: Kind::Funicular,
                    reference: s.name.clone(),
                    end: h == 0 || h == line.stops.len() - 1,
                    doors,
                    point: p.point,
                    angle: p.heading,
                    length: s.length,
                    station: Some(Key {
                        kind: Kind::Funicular,
                        id: c.line * 3 + h,
                    }),
                });
            }
        }
    }
    fn spots(s: &Stop, world: &impl Ground, r: &mut dyn FnMut() -> f64) -> Result<Vec<Spot>> {
        let mut all = Vec::with_capacity(512);
        let best = s.along[1] - 4.5;
        for side in if s.both { &[1., -1.][..] } else { &[1.][..] } {
            let mut a = s.along[0];
            while a <= s.along[1] {
                let mut o = s.out[0];
                while o <= s.out[1] {
                    let ja = a + (r() - 0.5) * 0.45;
                    let jo = (o + (r() - 0.5) * 0.3) * side;
                    let normal = [s.angle.sin() * side, -s.angle.cos() * side];
                    let p = [
                        s.point[0] + s.angle.cos() * ja + s.angle.sin() * jo,
                        s.point[1] + s.angle.sin() * ja - s.angle.cos() * jo,
                    ];
                    if ja.hypot(jo) >= 0.6
                        && !blocked(world, p)?
                        && !road(world, p)
                        && !blocked(world, [p[0] + normal[0] * 0.4, p[1] + normal[1] * 0.4])?
                        && !blocked(
                            world,
                            [p[0] + s.angle.cos() * 0.35, p[1] + s.angle.sin() * 0.35],
                        )?
                        && !blocked(
                            world,
                            [p[0] - s.angle.cos() * 0.35, p[1] - s.angle.sin() * 0.35],
                        )?
                    {
                        all.push(Spot {
                            point: p,
                            heading: s.angle
                                + side * (std::f64::consts::FRAC_PI_2 + r() * 1.1 - 0.25),
                            taken: false,
                            score: (ja - best).abs() * 0.35 + jo.abs() * 0.5 + r() * 1.6,
                        });
                    }
                    o += 0.9;
                }
                a += 1.05;
            }
        }
        all.sort_by(|a, b| a.score.total_cmp(&b.score));
        all.truncate(MAX_SPOTS);
        all.shrink_to_fit();
        Ok(all)
    }
    fn bring(
        &mut self,
        q: &mut Queue,
        world: &impl Ground,
        crowd: &mut NativeCrowd,
        r: &mut dyn FnMut() -> f64,
        offscreen: &mut dyn FnMut(f64, f64) -> bool,
        hidden: bool,
    ) -> Result<bool> {
        let before = q.waiters.len();
        let si = q.spots.iter().position(|p| !p.taken);
        if let Some(si) = si {
            let spot = q.spots[si];
            let len = crowd.waiting_len();
            let p = if hidden {
                hidden_candidate(len, r, |i| {
                    crowd.waiting_at(i).filter(|p| p.free && offscreen(p.point[0], p.point[1]))
                })
            } else {
                crowd.waiting_people()
                    .filter(|p| {
                        p.free
                            && (p.point[0] - spot.point[0]).hypot(p.point[1] - spot.point[1]) < 30.
                            && clear(world, p.point, spot.point)
                    })
                    .min_by(|a, b| {
                        (a.point[0] - spot.point[0])
                            .hypot(a.point[1] - spot.point[1])
                            .total_cmp(
                                &(b.point[0] - spot.point[0]).hypot(b.point[1] - spot.point[1]),
                            )
                    })
            };
            if let Some(p) = p {
                self.serial += 1;
                let hold = Hold {
                    key: sop_core::crowd::HoldKey::ORDINARY,
                    serial: self.serial,
                    x: spot.point[0],
                    y: spot.point[1],
                    heading: spot.heading,
                };
                if crowd.waiting_hold(p.id, hold, hidden)? {
                    q.spots[si].taken = true;
                    let reference = (r() * q.stop.refs.len() as f64) as usize;
                    q.waiters.push(Waiter {
                        id: p.id,
                        serial: self.serial,
                        spot: si,
                        reference: Some(reference),
                        since: self.clock,
                        patience: 180. + r() * 420.,
                        on: None,
                    });
                    self.event("acquired", q.stop.key.kind, p.id, None, q.stop.key, p.point);
                }
            }
        }
        Ok(q.waiters.len() > before)
    }
    fn wanted(
        q: &Queue,
        field: &mut impl FnMut(f64,f64)->Result<f64>,
        world_clock: f64,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<usize> {
        if !q.stop.open {
            return Ok(0);
        }
        let busy = field(q.stop.point[0], q.stop.point[1])?;
        let demand = 0.15
            + 0.85
                * sop_core::traffic::road_load(world_clock)
                    .unwrap_or(0.)
                    .sqrt();
        let n = (1.5 + 0.9 * (q.stop.refs.len() as f64 - 1.))
            * (0.6 + 6. * busy).clamp(0.6, 2.2)
            * demand
            * q.stop.many
            * (0.6 + 0.8 * r());
        Ok((n.round() as usize).min(10).min(q.spots.len()))
    }
    #[allow(clippy::too_many_arguments)]
    #[cfg(not(target_arch="wasm32"))]
    pub fn update(
        &mut self,
        dt: f64,
        clock: f64,
        world: &impl Ground,
        graph: &WalkGraph,
        crowd: &mut NativeCrowd,
        traffic: &mut NativeTraffic,
        mut trams: Option<&mut native_tram_service::State>,
        funicular: &native_funicular::State,
        driven:Option<(CityActorId,&mut sop_core::driving::Car,bool,&str,&str)>,
        field: &Footfall,
        wardrobe: Wardrobe,
        protected: usize,
        r: &mut dyn FnMut() -> f64,
        offscreen: &mut dyn FnMut(f64, f64) -> bool,
        ready: &mut dyn FnMut(&crowd::Person) -> bool,
    ) -> Result<()> {
        ensure!(dt.is_finite()&&(0. ..=0.05).contains(&dt),"stop waiting frame");
        if dt==0.{return Ok(());}
        self.standing(traffic,trams.as_deref(),funicular);
        self.update_prepared(dt,clock,world,graph,crowd,traffic,driven,&mut|x,y|Ok(field.at(x,y)?),wardrobe,protected,r,offscreen,ready,&mut|event|{
            match event{
                TramEvent::Board(id,permit)=>{
                    if let Some(t)=trams.as_deref_mut() && t.passengers.vehicle==Some(id) {
                        *permit=t.passengers.board_waiter(&mut t.service,id);
                    }
                },
                TramEvent::Hold(id)=>{if let Some(v)=trams.as_deref_mut().and_then(|t|t.service.actor_mut(id)).filter(|v|v.manual.is_none()){v.dwell=v.dwell.max(2.);}},
            }
        })
    }
    #[allow(clippy::too_many_arguments,reason="Same Source queues borrow actual transit observations; Native owns optional rail adapters")]
    pub(crate) fn update_prepared(&mut self,dt:f64,clock:f64,world:&impl Ground,graph:&WalkGraph,crowd:&mut NativeCrowd,traffic:&mut NativeTraffic,mut driven:Option<(CityActorId,&mut sop_core::driving::Car,bool,&str,&str)>,field:&mut impl FnMut(f64,f64)->Result<f64>,wardrobe:Wardrobe,protected:usize,r:&mut dyn FnMut()->f64,offscreen:&mut dyn FnMut(f64,f64)->bool,ready:&mut dyn FnMut(&crowd::Person)->bool,tram:&mut impl FnMut(TramEvent))->Result<()>{
        ensure!(
            dt.is_finite() && (0. ..=0.05).contains(&dt),
            "stop waiting frame"
        );
        if dt == 0. {
            return Ok(());
        }
        self.clock += dt;
        self.frame += 1;
        // stopWaiting.ts advances time but never draws a platform roster
        // or consumes RNG before there are actual paths for the crowd.
        if graph.edges().is_empty() {return Ok(());}
        if let Some((id,c,driving,reference,destination))=driven.as_mut(){
            if self.mine.is_some_and(|m|m.0!=*id){self.closing=self.mine.take().map(|m|m.0);}
            if self.mine.is_some_and(|m|m.0==*id){
                if self.mine.unwrap().1 || !*driving || c.speed()>1.{c.passenger_doors(false);self.mine=None;}
                else{self.driven_standing(*id,c,reference,destination);}
            }
        }else{self.closing=self.mine.take().map(|m|m.0);}
        if let Some(p) = &self.pending
            && let Some(id) = crowd.waiting_spawn(
                graph, world, p.point, p.normal, wardrobe, protected, r, ready,
            )?
        {
            let p = self.pending.take().unwrap();
            self.alighted[p.kind.index()] += 1;
            self.event("alighted", p.kind, id, Some(p.vehicle), p.stop, p.point);
        }
        for si in 0..self.stops.len() {
            let s = &self.stops[si];
            if let Some(q) = self.queues.iter_mut().find(|q| q.stop.key == s.key) {
                if s.key.kind == Kind::Tram && q.stop.refs != s.refs {
                    // A change of hour must never transfer someone to the
                    // line which inherited their old slot. A withdrawn
                    // rider goes back through the normal hold release.
                    for w in &mut q.waiters {
                        w.reference = remap(w.reference, &q.stop.refs, &s.refs);
                        if w.reference.is_none() {
                            w.on = None;
                        }
                    }
                    q.stop.refs = s.refs.clone();
                    q.want = 0;
                    q.want_at = 0.;
                }
                q.stop.open = s.open;
                q.seen = self.frame;
                continue;
            }
            if self.queues.len() == self.queues.capacity() {
                self.overflow += 1;
                continue;
            }
            let mut q = Queue {
                stop: s.clone(),
                spots: Self::spots(s, world, r)?,
                waiters: Vec::with_capacity(MAX_PEOPLE),
                want: 0,
                want_at: 0.,
                next: 0.,
                seen: self.frame,
                at: None,
                arrived: 0.,
                leaving: 0,
                leave_at: 0.,
            };
            q.want = Self::wanted(&q, field, clock, r)?;
            q.want_at = self.clock
                + if q.spots.is_empty() {
                    2.
                } else {
                    20. + r() * 20.
                };
            while q.waiters.len() < q.want
                && self.bring(&mut q, world, crowd, r, offscreen, true)?
            {}
            self.queues.push(q);
        }
        let mut qi = 0;
        while qi < self.queues.len() {
            let mut q = self.queues.remove(qi);
            let current = q.seen == self.frame;
            let mut wi = 0;
            while wi < q.waiters.len() {
                let x = &q.waiters[wi];
                let valid = crowd.waiting_person(x.id).is_some_and(|p| {
                    p.state == crowd::State::Hold
                        && p.hold.is_some_and(|h| h.serial == x.serial&&h.key==sop_core::crowd::HoldKey::ORDINARY)
                });
                if !valid {
                    q.spots[x.spot].taken = false;
                    q.waiters.remove(wi);
                } else {
                    wi += 1;
                }
            }
            if !current {
                for x in q.waiters.drain(..) {
                    let p = crowd.waiting_person(x.id);
                    if let Some(p) = p
                        && crowd.waiting_release(
                            graph,
                            world,
                            x.id,
                            x.serial,
                            offscreen(p.point[0], p.point[1]),
                            r,
                        )?
                    {
                        self.released += 1;
                        self.event("released", q.stop.key.kind, x.id, x.on, q.stop.key, p.point);
                    }
                }
                continue;
            }
            let at = self.standing.iter().find(|a| a.by(&q.stop));
            if at.map(|a| a.key) != q.at {
                for x in &mut q.waiters {
                    if x.on.take().is_some() {
                        let s = q.spots[x.spot];
                        crowd.waiting_move(
                            x.id,
                            Hold {
                                key: sop_core::crowd::HoldKey::ORDINARY,
                                serial: x.serial,
                                x: s.point[0],
                                y: s.point[1],
                                heading: s.heading,
                            },
                        )?;
                    }
                }
                q.arrived = self.clock;
                q.leaving = 0;
                if let Some(a) = at {
                    // Source unloads at arrival even just beyond the camera.
                    if a.off {
                        let n = if a.end {
                            3. + r() * 6.
                        } else {
                            (0.4 + r() * 1.8)
                                * (1. + 8. * field(q.stop.point[0], q.stop.point[1])?)
                                * (0.4
                                    + 0.15
                                    + 0.85
                                        * sop_core::traffic::road_load(clock).unwrap_or(0.).sqrt())
                        };
                        q.leaving = (n.floor() as usize).min(if a.end { 9 } else { 6 });
                    }
                    q.leave_at = self.clock + 0.6;
                    for x in &mut q.waiters {
                        if !a.reference.is_empty() && q.stop.destination(x) == Some(&a.reference) {
                            x.on = Some(a.key);
                        }
                    }
                }
            }
            q.at = at.map(|a| a.key);
            if let Some(a) = at {
                if q.leaving > 0 && self.clock > q.leave_at && !crowd.waiting_available(protected) {
                    self.capacity_refusals += 1;
                }
                if q.leaving > 0
                    && self.clock > q.leave_at
                    && self.pending.is_none()
                    && crowd.waiting_available(protected)
                {
                    let mut d = a.doors[(r() * a.doors.len() as f64) as usize];
                    for _ in 0..6 {
                        if !blocked(
                            world,
                            [
                                d.point[0] + d.normal[0] * 0.8,
                                d.point[1] + d.normal[1] * 0.8,
                            ],
                        )? {
                            break;
                        }
                        d = a.doors[(r() * a.doors.len() as f64) as usize];
                    }
                    if !blocked(
                        world,
                        [
                            d.point[0] + d.normal[0] * 0.8,
                            d.point[1] + d.normal[1] * 0.8,
                        ],
                    )? {
                        let key = a.key;
                        let kind = a.kind;
                        if let Some(id) = crowd.waiting_spawn(
                            graph, world, d.point, d.normal, wardrobe, protected, r, ready,
                        )? {
                            self.alighted[kind.index()] += 1;
                            self.sequence += 1;
                            if self.events.len() == MAX_EVENTS {
                                self.events.pop_front();
                            }
                            self.events.push_back(Event {
                                sequence: self.sequence,
                                action: "alighted",
                                kind,
                                person: id,
                                vehicle: Some(key),
                                stop: q.stop.key,
                                point: d.point,
                            });
                        } else {
                            self.pending = Some(Pending {
                                point: d.point,
                                normal: d.normal,
                                kind,
                                vehicle: key,
                                stop: q.stop.key,
                            });
                        }
                    }
                    q.leaving -= 1;
                    q.leave_at = self.clock + 0.5 + r() * 0.7;
                }
                let mut boarding = false;
                let mut wi = 0;
                while wi < q.waiters.len() {
                    let x = &q.waiters[wi];
                    if x.on != Some(a.key) {
                        wi += 1;
                        continue;
                    }
                    let Some(p) = crowd.waiting_person(x.id) else {
                        wi += 1;
                        continue;
                    };
                    let d = a
                        .doors
                        .iter()
                        .min_by(|a, b| {
                            (a.point[0] - p.point[0])
                                .hypot(a.point[1] - p.point[1])
                                .total_cmp(
                                    &(b.point[0] - p.point[0]).hypot(b.point[1] - p.point[1]),
                                )
                        })
                        .unwrap();
                    let distance = (d.point[0] - p.point[0]).hypot(d.point[1] - p.point[1]);
                    if distance < 0.6 {
                        // Reserve the place before retiring a real identity.
                        // A second queue must not oversubscribe the last seat.
                        if let Vehicle::Tram(id)=a.key {
                            let mut permit=true;
                            tram(TramEvent::Board(id,&mut permit));
                            if !permit {wi+=1; continue;}
                        }
                        let x = q.waiters.remove(wi);
                        q.spots[x.spot].taken = false;
                        ensure!(crowd.retire(x.id), "boarded real crowd identity");
                        self.boarded[a.kind.index()] += 1;
                        let event = Event {
                            sequence: self.sequence + 1,
                            action: "boarded",
                            kind: a.kind,
                            person: x.id,
                            vehicle: Some(a.key),
                            stop: q.stop.key,
                            point: p.point,
                        };
                        self.sequence += 1;
                        if self.events.len() == MAX_EVENTS {
                            self.events.pop_front();
                        }
                        self.events.push_back(event);
                        continue;
                    }
                    crowd.waiting_move(
                        x.id,
                        Hold {
                            key: sop_core::crowd::HoldKey::ORDINARY,
                            serial: x.serial,
                            x: d.point[0],
                            y: d.point[1],
                            heading: (-d.normal[1]).atan2(-d.normal[0]),
                        },
                    )?;
                    boarding = true;
                    wi += 1;
                }
                let elapsed = self.clock - q.arrived;
                let busy = exchange_busy(boarding, q.leaving, elapsed);
                if let Some((id, done)) = &mut self.mine
                    && a.key == Vehicle::Bus(*id) && !busy && elapsed > 3.
                {
                    *done = true;
                }
                if busy {
                    match a.key {
                        Vehicle::Bus(id) if self.mine.is_none_or(|m|m.0!=id)=>traffic.hold_waiting_bus(id)?,
                        Vehicle::Bus(_)=>{},
                        Vehicle::Tram(id) => {
                            tram(TramEvent::Hold(id));
                        }
                        Vehicle::Funicular(_) => {}
                    }
                }
            }
            if self.clock > q.want_at {
                if q.spots.is_empty() {
                    q.spots = Self::spots(&q.stop, world, r)?
                }
                q.want = Self::wanted(&q, field, clock, r)?;
                q.want_at = self.clock
                    + if q.spots.is_empty() {
                        2.
                    } else {
                        20. + r() * 20.
                    };
            }
            if q.waiters.len() < q.want && self.clock > q.next {
                let hidden = offscreen(q.stop.point[0], q.stop.point[1]);
                self.bring(&mut q, world, crowd, r, offscreen, hidden)?;
                q.next = self.clock + if hidden { 0.5 } else { 6. + r() * 14. };
            }
            if let Some(wi) = q
                .waiters
                .iter()
                .position(|x| x.on.is_none() && (x.reference.is_none() || !q.stop.open || self.clock - x.since > x.patience))
            {
                let x = q.waiters.remove(wi);
                q.spots[x.spot].taken = false;
                let person = crowd.waiting_person(x.id);
                if let Some(p) = person
                    && crowd.waiting_release(
                        graph,
                        world,
                        x.id,
                        x.serial,
                        offscreen(p.point[0], p.point[1]),
                        r,
                    )?
                {
                    self.released += 1;
                    self.event("released", q.stop.key.kind, x.id, None, q.stop.key, p.point);
                }
            }
            self.queues.insert(qi, q);
            qi += 1;
        }
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        let bytes=self._memory.as_ref().map_or(0,GraphMemory::bytes);
        #[cfg(not(target_arch="wasm32"))]let bytes=bytes+self.tram_memory.as_ref().map_or(0,GraphMemory::bytes);
        serde_json::json!({"profile":"native_known_shared_stop_waiting8","ready":self.frame>0&&self.error.is_none()&&self.overflow==0,"epoch":self.epoch,"clock":self.clock,"steps":self.frame,"queue_limit":MAX_QUEUES,"tram_catalog":self.tram_signs.len(),"catalogue_refresh_seconds":0.25,"stop_centre":self.discovery.centre,"stop_reach":self.discovery.reach,"person_limit":MAX_PEOPLE,"graph_bytes":bytes,"overflow":self.overflow,"capacity_refusals":self.capacity_refusals,"degraded":self.overflow>0,"error":self.error,"boarded":self.boarded,"alighted":self.alighted,"released":self.released,"pending_alighter":self.pending.is_some(),"player_bus":self.mine,"events":self.events,"queues":self.queues.iter().map(|q|serde_json::json!({"key":q.stop.key,"name":q.stop.name,"platform":q.stop.platform,"point":q.stop.point,"refs":q.stop.refs,"want":q.want,"spots":q.spots.len(),"vehicle":q.at,"leaving":q.leaving,"people":q.waiters.iter().map(|w|serde_json::json!({"id":w.id,"hold":w.serial,"reference":q.stop.destination(w).map_or("",String::as_str),"on":w.on})).collect::<Vec<_>>()})).collect::<Vec<_>>(),"gaps":["full_global_crowd_population","live_tram_sign_appearance","player_tram_journey"]})
    }
}

#[cfg(not(target_arch="wasm32"))]
const _:()=assert!(State::LAYOUT.covered_by(budget::Layout::UPPER));

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    #[ignore="requires Praha, the original TramStops input and combined Canvas bank"]
    fn all_tram_platforms_match_source_and_both_picture_families_fit() -> Result<()> {
        use sop_world::{asset_hash::sha256,models::{stop_bank,stop_signs::Expected},timetables::buses::{Routes,Stops}};
        use std::{fs::read,path::PathBuf,sync::{Arc,atomic::AtomicBool}};
        let path=|key|PathBuf::from(std::env::var_os(key).unwrap());
        let data=path("SOP_NATIVE_DATA");
        let index=Arc::new(sop_world::MapIndex::decode(&read(data.join("index.json"))?)?);
        let raw=read(data.join("lines.json"))?;
        let document=sop_world::timetables::parse_trams(&raw,Default::default())?;
        let lines=sop_world::tram_service::PreparedService::prepare_all(index,&document,&raw,
            &sop_core::network::GraphBudget::new(Default::default()),&||false)?;
        assert_eq!(lines.source_sha256,stop_bank::TRAM_CATALOG);
        let mut sites=State::tram_catalogue(&lines.lines)?;
        let source:serde_json::Value=serde_json::from_slice(&read(path("SOP_TRAM_DESCRIPTORS"))?)?;
        let rows=source["signs"].as_array().unwrap();
        assert_eq!(sites.len(),stop_bank::TRAM_SIGNS);
        assert_eq!(sites.len(),rows.len());
        let raw=read(data.join("buses.json"))?;
        let routes=Routes::decode(&raw)?;
        let mut stops=Stops::prepare(&routes);
        // Use the entire unplaced source catalogue as a density probe. The
        // padded prefetch cohort must not consume the visible slot budget.
        let points:Vec<_>=stops.stops.iter().map(|s|[s.x,s.y])
            .chain(sites.iter().map(|s|s.stop.point)).collect();
        for height in [50.,100.,400.,800.,1200.] {
            let radius=height*19_f64.to_radians().tan()*1_f64.hypot(1.5)+15.;
            let peak=points.iter().map(|&at|{
                let view=StopView::from_city((at,radius));
                points.iter().filter(|p|view.shows(p[0],p[1])).count()
            }).max().unwrap();
            eprintln!("Source platforms centred at all 3722 stops, height={height} peak={peak}");
            if height<=400. {assert!(peak<MAX_QUEUES);}
        }
        let dir=path("SOP_COMBINED_STOPS");
        let manifest=read(dir.join("stop-bank-v2.json"))?;
        let bank=stop_bank::Bank::decode(&manifest,Expected{catalog_sha256:sha256(&raw),routes:&routes,stops:&stops})?;
        assert_eq!(bank.bus_count(),3102);
        for (i,(s,row)) in sites.iter().zip(rows).enumerate(){
            let d=&row["descriptor"];
            let discovery = s.stop.clone();
            assert_eq!(discovery.refs.capacity(),discovery.refs.len());
            assert!(discovery.refs.len()<=lines.lines.len());
            assert_eq!(d["name"],s.stop.name,"platform {i}");
            assert_eq!(d["platform"].as_str(),s.stop.platform.as_deref(),"platform {i}");
            let mut refs=Vec::new();
            for r in d["routes"].as_array().unwrap(){
                let name=r["ref"].as_str().unwrap();
                if !refs.contains(&name){refs.push(name);}
            }
            assert_eq!(refs,s.stop.refs,"platform {i}");
            assert_eq!(bank.signs[bank.bus_count()+i].descriptor_sha256,row["descriptor_sha256"]);
        }
        let cancel=AtomicBool::new(false);
        let decode=|i|crate::native_stop_bank::read_image(&bank,&dir.join("stop-images-v2.bin"),i,&cancel);
        let [far,icon]=bank.tram_shared.unwrap();
        assert!(bank.template(decode(bank.distant)?,decode(bank.icon)?).is_err());
        let template=bank.template_with_trams(decode(bank.distant)?,decode(bank.icon)?,Some([decode(far)?,decode(icon)?]))?;
        assert_eq!(template.array_capacities(),Some([18,stop_bank::CITY_LABEL_SLOTS,2]));
        let plan=sop_render::stop_signs::plan(&template,&wgpu::Limits::default())?;
        assert!(plan.retained_textures>stop_bank::gpu_texture_bytes());
        for i in [0,3101,3102,3333,3721] {
            let sign=&bank.signs[i];
            assert_eq!(decode(sign.print)?.texture.rgba.len(),320*1024*4);
            assert_eq!(decode(sign.label)?.texture.rgba.len(),256*48*4);
        }
        // At a real stop, both page bounds and current sign membership
        // matter. The fixing must disappear exactly once on detachment.
        let centre=sites[162].stop.point;
        for sign in &mut sites {sign.placed=true;}
        for stop in &mut stops.stops {stop.placed=true;}
        let view=StopView::from_city((centre,250.));
        let platforms=crate::native_stop_bank::Platforms{buses:&stops,trams:&sites,view};
        let [x,y]=centre;
        let bounds=[x-300.,y-280.,x+280.,y+300.];
        let mut all=Vec::new();
        platforms.visit(|key,p,_|{all.push((key,p));Ok(())})?;
        assert!(all.windows(2).all(|pair|pair[0].0<pair[1].0));
        assert!(all.contains(&(3264,centre)));
        for detached in [None,Some(3264)] {
            let mut observed=Vec::new();
            crate::native_parking_context::platform_posts(platforms,bounds,|k|Ok(detached==Some(k)),|p|{
                assert_eq!(p.radius,0.25);
                observed.push(p.point);
                Ok(())
            })?;
            let expected=all.iter().filter(|(k,[a,b])|Some(*k)!=detached&&*a>=bounds[0]&&*b>=bounds[1]&&*a<=bounds[2]&&*b<=bounds[3]);
            assert!(observed.iter().copied().eq(expected.map(|v|v.1)));
            assert_eq!(observed.contains(&centre),detached.is_none());
        }
        assert!(crate::native_parking_context::platform_posts(platforms,bounds,
            |_|anyhow::bail!("retired physical owner"),|_|panic!("unvalidated post")).is_err());
        eprintln!("{} signs, {} GPU texture bytes",bank.signs.len(),plan.retained_textures);
        Ok(())
    }

    #[test]
    fn exchange_times_out_even_with_passengers_still_approaching() {
        for (boarding, leaving) in [(true, 0), (true, 2), (false, 1)] {
            assert!(exchange_busy(boarding, leaving, 24.999));
            assert!(!exchange_busy(boarding, leaving, 25.));
            assert!(!exchange_busy(boarding, leaving, 25.001));
        }
        assert!(!exchange_busy(false, 0, 0.));
    }

    #[test]
    fn repy_queue_keeps_the_day_and_night_lines_on_the_sign_but_recruits_for_live_cars() {
        let sign = Stop {
            key: Key { kind: Kind::Tram, id: 18432 },
            point: [-11932.3,630.4], angle: 0., name: "Sídliště Řepy".into(), platform: Some("C".into()),
            refs: vec!["9".into(),"99".into()], along: [-22.,3.], out: [0.4,2.6], both: false, many: 1., open: true,
        };
        let day = sign.tram_queue(|name| name == "9");
        let night = sign.tram_queue(|name| name == "99");
        assert_eq!(day.refs, ["9"]);
        assert_eq!(night.refs, ["99"]);
        assert!(day.open && night.open && !sign.tram_queue(|_| false).open);
        assert_eq!(sign.refs, ["9","99"]);
        assert_eq!(remap(Some(0), &day.refs, &night.refs), None);
        assert_eq!(remap(Some(1), &sign.refs, &night.refs), Some(0));
        assert_eq!(remap(Some(0), &night.refs, &sign.refs), Some(1));
        assert_eq!(remap(None, &night.refs, &sign.refs), None);
    }

    #[test]
    fn hidden_recruitment_consumes_source_attempts_and_stops_at_first_match() {
        for len in [0, 1, 4] {
            let people = &["a", "b", "c", "d"][..len];
            let mut draws = 0;
            let found = hidden_candidate(len, &mut || {
                draws += 1;
                if draws == 3 { 0.75 } else { 0. }
            }, |i| people.get(i).copied().filter(|s| *s == "d"));
            assert_eq!(found, (len == 4).then_some("d"));
            assert_eq!(draws, if len == 4 { 3 } else { 40 });
        }
    }

    #[test]
    #[cfg(not(target_arch="wasm32"))]
    fn repy_line_ten_alights_only_at_b_even_beside_line_nine_at_l() {
        use sop_core::trams::{Halt, Part, TramId};
        let mut state = State::default();
        for (id, letter, line, point) in [
            (18507, "L", "9", [-11995.8, 656.0]),
            (20574, "B", "10", [-11995.7, 661.6]),
        ] {
            state.admit_stop(Stop {
                key: Key { kind: Kind::Tram, id }, point, angle: 2.77,
                name: "Sídliště Řepy".into(), platform: Some(letter.into()),
                refs: vec![line.into()], along: [-22., 3.], out: [0.4, 2.6],
                both: false, many: 1., open: true,
            });
        }
        let p = Part { x: -11996.3, y: 659.1, angle: 2.77 };
        let halt = Halt { station: 44858.3, name: "Sídliště Řepy".into(),
            platform: Some("B".into()), dwell: 20., to: None };
        let mut car = Standing { off: true, key: Vehicle::Tram(TramId(138)),
            kind: Kind::Tram, reference: "10".into(), end: true, doors: vec![],
            point: [p.x,p.y], angle: p.angle, length: 31.1, station: None };
        assert!(state.stops.iter().all(|s| car.by(s)));
        car.station = state.platform_at(&p, &halt, "10");
        assert_eq!(car.station, Some(state.stops[1].key));
        assert!(car.by(&state.stops[1]));
        assert!(!car.by(&state.stops[0]));
        assert_eq!(state.platform_at(&p, &halt, "9"), None);
    }

    #[test]
    fn first_station_match_survives_more_than_64_observations_and_overlapping_signs(){
        let mut state=State::default();
        for id in 0..MAX_QUEUES {
            state.admit_stop(Stop{key:Key{kind:Kind::Tram,id},point:[id as f64*20.,0.],
                angle:0.,name:String::new(),platform:None,refs:vec![],along:[-11.,2.5],
                out:[0.5,3.2],both:false,many:1.,open:true});
        }
        let row=|id,x| Standing{off:true,key:Vehicle::Tram(sop_core::trams::TramId(id)),
            kind:Kind::Tram,reference:String::new(),end:false,doors:vec![],point:[x,0.],
            angle:0.,length:24.,station:None};
        // The duty vehicle at a shared sign must not collect the adjacent
        // queue even when the geometric pickup windows overlap.
        let mut manual=row(200,10.);
        manual.station=Some(state.stops[1].key);
        assert!(manual.by(&state.stops[1]));
        assert!(!manual.by(&state.stops[0]));
        for id in 0..100 {state.admit_standing(row(id,0.));}
        assert_eq!(state.standing.len(),1);
        state.admit_standing(row(100,10.));
        for id in 0..MAX_QUEUES {state.admit_standing(row(id as u64+101,id as f64*20.));}
        assert_eq!(state.standing.len(),MAX_QUEUES);
        for (i,s) in state.stops.iter().enumerate(){
            let expected=match i {0=>0,1=>100,_=>101+i as u64};
            assert_eq!(state.standing.iter().find(|a|a.by(s)).unwrap().key,Vehicle::Tram(sop_core::trams::TramId(expected)));
        }
        assert_eq!(state.overflow,0);
    }

    #[test]
    fn door_action_uses_live_queue_before_speed_and_waits_for_completed_exchange(){
        let mut state=State::default();
        let stop=Stop{key:Key{kind:Kind::Bus,id:4},point:[2.,1.],angle:0.,name:"Újezd".into(),
            platform:None,refs:vec![],along:[-11.,2.5],out:[0.5,3.2],both:false,many:1.,open:true};
        let lease_budget=sop_core::network::GraphBudget::new(Default::default());
        let pool=sop_core::city_identity::CityIds::new(&lease_budget,7).unwrap();
        let lease=pool.allocate().unwrap();
        let id=lease.id();
        let bus=sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Bus,None).unwrap();
        let mut car=sop_core::driving::Car::from_profile(bus,stop.point[0],stop.point[1],stop.angle).unwrap();
        car.vx=0.31;
        assert_eq!(state.driven_stop(&car),None);
        assert_eq!(state.toggle_driven_doors(id,&mut car),DoorAction::NoStop);
        state.queues.push(Queue{stop,spots:vec![],waiters:vec![],want:0,want_at:0.,next:0.,seen:0,at:None,arrived:0.,leaving:0,leave_at:0.});
        assert_eq!(state.driven_stop(&car),Some("Újezd"));
        assert_eq!(state.toggle_driven_doors(id,&mut car),DoorAction::Moving);
        car.vx=1.;
        assert_eq!(state.driven_stop(&car),None);
        car.vx=0.;
        car.h=std::f64::consts::PI;
        assert_eq!(state.driven_stop(&car),None);
        car.h=0.;
        car.vx=0.3;
        assert_eq!(state.toggle_driven_doors(id,&mut car),DoorAction::Opened("Újezd"));
        assert_eq!(car.door.unwrap()[6..],[1.45;2]);
        assert_eq!(state.toggle_driven_doors(id,&mut car),DoorAction::Closed);
        assert_eq!(car.door.unwrap()[6..],[0.;2]);
        state.mine=Some((id,true));
        assert_eq!(state.toggle_driven_doors(id,&mut car),DoorAction::Busy);
        assert_eq!(state.mine,Some((id,true)));
    }

    #[test]
    #[ignore="requires actual Praha buses.json; SOP_NATIVE_DATA"]
    fn actual_bus_waiting_catalogue_prepays_current_candidate_and_refusal(){
        let data=std::env::var_os("SOP_NATIVE_DATA").expect("actual Praha Source root");
        let raw=std::fs::read(std::path::Path::new(&data).join("buses.json")).unwrap();
        let routes=sop_world::timetables::buses::Routes::decode(&raw).unwrap();
        let mut stops=sop_world::timetables::buses::Stops::prepare(&routes);
        let mut sample=State::default();
        for s in &mut stops.stops {s.placed=true;}
        for at in [[-4112.579866,1420.586848],[0.,0.],[stops.stops[0].x,stops.stops[0].y]]{
            for radius in [55.,90.,200.,300.] {
                let view=StopView::from_city((at,radius));
                sample.begin_discovery(view);
                sample.discover_buses(&stops,&routes);
                assert!(sample.stops.iter().map(|s|s.key.id).eq(stops.stops.iter().enumerate()
                    .filter(|(_,s)|(s.x-at[0]).abs()<radius+60.&&(s.y-at[1]).abs()<radius+60.)
                    .map(|(i,_)|i)));
                assert_eq!(sample.overflow,0);
                for s in &sample.stops {
                    assert_eq!(s.refs.capacity(),stops.stops[s.key.id].lines.len());
                    let queue = s.clone();
                    assert_eq!(queue.refs.capacity(),queue.refs.len());
                }
            }
        }
        let v=StopView::from_city(([1.,-2.],90.));
        assert!(v.shows(150.,147.)&&!v.shows(151.,0.)&&!v.shows(0.,-152.));
        assert_eq!((routes.lines.len(),stops.stops.len()),(602,3102));
        let bytes=State::bus_bytes(&stops,&routes).unwrap();
        assert!(bytes>size_of::<State>()&&bytes<size_of::<State>()+2*1024*1024);
        let budget=sop_core::network::GraphBudget::new(sop_core::network::GraphLimits{bytes:bytes-1,..Default::default()});
        let before=budget.usage().bytes;
        assert!(State::new_buses(7,&budget,&stops,&routes).is_err());
        assert_eq!(budget.usage().bytes,before);
        let budget=sop_core::network::GraphBudget::new(sop_core::network::GraphLimits{bytes,..Default::default()});
        let state=State::new_buses(7,&budget,&stops,&routes).unwrap();
        assert_eq!(budget.usage().bytes,bytes);
        assert!(State::new_buses(8,&budget,&stops,&routes).is_err());
        assert_eq!((state.epoch,state.queues.len(),budget.usage().bytes),(7,0,bytes));
        drop(state);assert_eq!(budget.usage().bytes,0);
        let budget=sop_core::network::GraphBudget::new(sop_core::network::GraphLimits{bytes:2*bytes,..Default::default()});
        let current=State::new_buses(7,&budget,&stops,&routes).unwrap();
        let candidate=State::new_buses(8,&budget,&stops,&routes).unwrap();
        drop(candidate);assert_eq!((current.epoch,budget.usage().bytes),(7,bytes));
        drop(current);assert_eq!(budget.usage().bytes,0);
        eprintln!("actual bus queue Native quote={bytes}; Source602/3102; queues{MAX_QUEUES}/spots24/waiters10/events64; current+candidate={}",2*bytes);
    }
}
