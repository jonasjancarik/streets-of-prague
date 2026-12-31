//! passengers.ts: real stop/door policy over NativeCrowd, not a person mover.
#[path="native_tram_destinations.rs"]
mod destinations;
use crate::native_crowd::NativeCrowd;
use anyhow::{Context,Result, ensure};
use sop_core::{
    city_identity::CityActorId,
    crowd::{State as PersonState, Wardrobe},
    network::{GraphBudget, GraphMemory, WalkGraph},
    play::Ground,
    trams::{HALF, Line, Part, Service, TramId},
};
use std::{collections::BTreeMap, mem::size_of, sync::Arc};
#[derive(Clone, Copy)]
struct Stop {
    name_key:u32,
    route: usize,
    halt: usize,
    part: Part,
}
pub struct Passengers {
    stops: Vec<Stop>,
    grid: BTreeMap<i64, Vec<usize>>,
    pub vehicle: Option<TramId>,
    pub on: usize,
    pub off: usize,
    queued_on: usize,
    destinations: destinations::Destinations,
    leaving: usize,
    timer: f64,
    spawn_t: f64,
    boarding: Vec<CityActorId>,
    pending: Option<Part>,
    pub next: Option<(usize, f64)>,
    pub at: Option<usize>,
    look_t: f64,
    step_dt: Option<f64>,
    open_requested: Option<TramId>,
    _memory: GraphMemory,
}
fn key(p: Part) -> i64 {
    (p.x / 50.).floor() as i64 * 131072 + (p.y / 50.).floor() as i64
}
const MAX_ON: usize = 8;
const WAVE: usize = 7;

fn alighters(aboard:usize,terminal:bool,draw:f64)->usize {
    if terminal {aboard} else {(1+(draw * WAVE as f64).floor() as usize).min(aboard)}
}

// passengers.ts filters, stable-sorts and slices at most MAX_ON people.
// Keep exactly that prefix in the prepaid boarding list before the RNG draw.
fn waiting_people(
    boarding: &mut Vec<CityActorId>,
    mid: Part,
    candidates: impl Iterator<Item = (CityActorId, [f64; 2], PersonState, bool)>,
) {
    boarding.clear();
    let mut distances = [f64::INFINITY; MAX_ON];
    for (id, point, state, free) in candidates {
        if !free || !matches!(state, PersonState::Walk | PersonState::Rejoin) { continue; }
        let d = (point[0] - mid.x).hypot(point[1] - mid.y);
        if d < 28. && d < distances[MAX_ON - 1] {
            let at = distances.partition_point(|&old| old <= d);
            distances.copy_within(at..MAX_ON - 1, at + 1);
            distances[at] = d;
            if boarding.len() == MAX_ON { boarding.pop(); }
            boarding.insert(at, id);
        }
    }
}

fn thresholds(service: &Service, v: &sop_core::trams::Actor) -> [Part; 6] {
    // Door centres in the 31.4 m 15T body bank. Other models use one
    // boarding point per section as before.
    let positions = [13.175, 7.375, 1.55, -1.95, -7.475, -13.275];
    let parts = if v.on_duty() { positions.map(|offset| service.path_at(v, v.station + offset)) }
        else { std::array::from_fn(|i| v.parts[i % 3]) };
    parts.map(|p| Part {
        x: p.x + p.angle.sin() * 1.6,
        y: p.y - p.angle.cos() * 1.6,
        angle: p.angle,
    })
}

/// Only pick up walk-ups from the platform apron. A radial search alone
/// recruits walkers across both tracks, in traffic or behind the car.
fn by_entrance(gates:&[Part;6], point:[f64;2], mask:u8)->bool {
    gates.iter().enumerate().any(|(i,g)|{
        if mask & (1<<i)==0 {return false;}
        let (s,c)=g.angle.sin_cos();
        let dx=point[0]-g.x;
        let dy=point[1]-g.y;
        let out=dx*s-dy*c;
        (-0.48..=4.6).contains(&out) && (dx*c+dy*s).abs()<=5.
    })
}

// Reservations are actual walkers already moving to an entrance. Do not
// let an independent stop queue take the last place from under them.
fn queue_space(load:sop_core::trams::t15::Load, approaching:usize, leaving:usize)->bool {
    load.free()>0 && load.free()+leaving>approaching
}

fn occupied(doors: &[Part; 6], crowd: &NativeCrowd) -> u8 {
    let mut mask = 0;
    for (_, [x, y], _, _) in crowd.tram_candidates() {
        for (i, p) in doors.iter().enumerate() {
            let (s, c) = p.angle.sin_cos();
            let (dx, dy) = (x - p.x, y - p.y);
            if (dx * c + dy * s).abs() < 0.83 && (dx * s - dy * c).abs() < 0.48 {
                mask |= 1 << i;
            }
        }
    }
    mask
}

impl Passengers {
    pub fn new(lines: &[Arc<Line>], budget: &GraphBudget) -> Result<Self> {
        let count = lines.iter().map(|l| l.halts.len()).sum::<usize>();
        let memory = budget.reserve_memory(
            size_of::<Self>() + count * (size_of::<Stop>() + 64) + MAX_ON * size_of::<CityActorId>(),
        )?;
        let mut stops: Vec<Stop> = Vec::with_capacity(count);
        let mut grid: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
        for (route, line) in lines.iter().enumerate() {
            for (halt, h) in line.halts.iter().enumerate() {
                let part = line.at(h.station);
                if stops.iter().any(|s| {
                    lines[s.route].halts[s.halt].name == h.name
                        && (s.part.x - part.x).hypot(s.part.y - part.y) <= 12.
                }) {
                    continue;
                }
                grid.entry(key(part)).or_default().push(stops.len());
                let name_key=stops.iter().find(|s|lines[s.route].halts[s.halt].name==h.name)
                    .map_or_else(||u32::try_from(stops.len()).map_err(anyhow::Error::from),|s|Ok(s.name_key))?;
                stops.push(Stop { name_key,route, halt, part });
            }
        }
        Ok(Self {
            stops,
            grid,
            vehicle: None,
            on: 0,
            off: 0,
            queued_on: 0,
            destinations: Default::default(),
            leaving: 0,
            timer: 0.,
            spawn_t: 0.,
            boarding: Vec::with_capacity(MAX_ON),
            pending: None,
            next: None,
            at: None,
            look_t: 0.,step_dt:None,open_requested:None,
            _memory: memory,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.stops.capacity() * size_of::<Stop>()
            + self.grid.len() * 64
            + self
                .grid
                .values()
                .map(|v| v.capacity() * size_of::<usize>())
                .sum::<usize>()
            + self.boarding.capacity() * size_of::<CityActorId>()
    }
    pub fn mission_stop<'a>(&self,service:&'a Service,index:usize)->Result<sop_core::tram_mission::Stop<'a>>{
        let stop=self.stops.get(index).context("actual tram mission stop")?;
        let name=&service.lines().get(stop.route).context("actual tram mission line")?.halts.get(stop.halt).context("actual tram mission halt")?.name;
        Ok(sop_core::tram_mission::Stop{key:stop.name_key,name,point:[stop.part.x,stop.part.y]})
    }
    fn facing_stop(&self, p: Part, r: f64) -> Option<usize> {
        // Source finds the first facing sign in i/j bucket and insertion order.
        for i in ((p.x - r) / 50.).floor() as i64..=((p.x + r) / 50.).floor() as i64 {
            for j in ((p.y - r) / 50.).floor() as i64..=((p.y + r) / 50.).floor() as i64 {
                if let Some(row) = self.grid.get(&(i * 131072 + j)) {
                    for &n in row {
                        let s = self.stops[n].part;
                        if (s.x - p.x).hypot(s.y - p.y) <= r && (s.angle - p.angle).cos() > 0.5 {
                            return Some(n);
                        }
                    }
                }
            }
        }
        None
    }
    pub fn at_vehicle(&self, service: &Service, id: TramId) -> Option<usize> {
        let v = service.actor(id)?;
        if v.on_duty() {
            let line = service.line_for(v);
            if line.stop_gap(v).abs() > 9. { return None; }
            // The sign index keeps one representative for coincident stops
            // across lines. Resolve the scheduled marker by the same rule as
            // new(), never by the approach direction or the current cab pose.
            let halt = &line.halts[v.halt];
            let p = line.at(halt.station);
            return self.stops.iter().position(|s| {
                service.lines()[s.route].halts[s.halt].name == halt.name
                    && (s.part.x - p.x).hypot(s.part.y - p.y) <= 12.
            });
        }
        let front = service.path_at(v, v.station + HALF);
        self.facing_stop(front, 9.)
    }
    pub fn ahead(&self, service: &Service, id: TramId) -> Option<(usize, f64)> {
        let v = service.actor(id)?;
        for d in (0..=350).step_by(10) {
            let p = service.path_at(v, v.station + HALF + d as f64);
            if let Some(n) = self.facing_stop(p, 7.)
            {
                return Some((n, d as f64));
            }
        }
        None
    }
    pub fn name<'a>(&self, service: &'a Service, n: usize) -> &'a str {
        let s = self.stops[n];
        &service.lines()[s.route].halts[s.halt].name
    }
    // Ride.leave clears the cab labels but preserves the Source look timer.
    pub(super) fn clear_stop_labels(&mut self) {
        self.at = None;
        self.next = None;
    }
    /// Keep using the actual six thresholds for the warning and beam.
    /// No driver command or door state is changed by a walker stepping back.
    pub(crate) fn door_warning(
        &self,
        service: &Service,
        active: Option<TramId>,
    ) -> Option<([Part; 6], u8)> {
        // close() releases the passenger exchange before the doors finish
        // moving. Keep warning walkers at the same car as occupied() while
        // the leaves close or reverse against a broken beam.
        let v = service.actor(active.or(self.vehicle)?)?;
        let run = v.manual.as_ref()?.duty.as_ref()?;
        if v.speed != 0. {
            return None;
        }
        let mask = if run.warning > 0. || run.closing > 0. {
            run.open_mask()
        } else {
            run.caution | run.obstructed
        };
        (mask != 0).then(|| (thresholds(service, v), mask))
    }
    /// Held stop waiters are excluded by NativeCrowd::tram_candidates.
    /// They share the six portals, load credit and counters with walk-ups.
    pub(crate) fn platform(&self,service:&Service,v:&sop_core::trams::Actor)->Option<([Part;6],u8)> {
        let d=v.manual.as_ref()?;
        let run=d.duty.as_ref()?;
        if self.vehicle!=Some(v.id) || !d.doors || run.exchanged || self.timer>=25.
            || service.trip().is_some_and(|t|t.active_for(v.id) && t.last==v.halt)
            || !queue_space(d.t15.as_ref()?.load,self.boarding.len(),self.leaving) {
            return None;
        }
        Some((thresholds(service,v),run.open_mask()))
    }
    pub(crate) fn board_waiter(&mut self,service:&mut Service,id:TramId)->bool {
        if self.vehicle!=Some(id) { return false; }
        let Some(v)=service.actor_mut(id) else {return false;};
        let Some(d)=v.manual.as_mut() else {return false;};
        if let Some(c)=d.t15.as_mut()
            && (!queue_space(c.load,self.boarding.len(),self.leaving) || !c.load.board()) {
            return false;
        }
        self.destinations.board();
        self.queued_on+=1;
        self.on+=1;
        true
    }
    pub(crate) fn open_pending(&self)->bool{self.open_requested.is_some()}
    pub fn open(
        &mut self,
        service: &mut Service,
        id: TramId,
        crowd: &mut NativeCrowd,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool> {
        if self.vehicle.is_some()
            || service
                .actor(id)
                .is_none_or(|v| v.speed > 0.3 || v.manual.is_none() ||
                    (v.on_duty() && (v.speed > 0. || v.manual.as_ref().is_some_and(|d|d.locked &&
                        !d.duty.as_ref().is_some_and(|run|run.exchanged && run.closing>0.)))))
            || self.at_vehicle(service, id).is_none()
        {
            return Ok(false);
        }
        // Reopening at the same platform must not create another group
        // of people or draw from the world RNG a second time.
        if let Some(d) = service.actor_mut(id).and_then(|v| v.manual.as_mut())
            && d.duty.as_ref().is_some_and(|run| run.exchanged) {
            self.vehicle = Some(id);
            self.open_requested = None;
            self.timer = 0.;
            self.leaving = 0;
            self.pending = None;
            self.step_dt = None;
            d.doors = true;
            d.locked = true;
            d.duty.as_mut().unwrap().begin_exchange();
            return Ok(true);
        }
        let v = service.actor(id).unwrap();
        let load = v.manual.as_ref().and_then(|d| d.t15.as_ref()).map(|c| c.load);
        let terminal=service.trip().is_some_and(|t|t.active_for(id) && t.last==v.halt);
        let aboard=load.map_or(WAVE, |l|l.aboard());
        let wave=aboard.min(WAVE);
        if crowd.tram_available()<wave || crowd.pending().is_some() {
            self.open_requested=Some(id);
            return Ok(false);
        }
        self.open_requested=None;
        let mid = v.parts[1];
        self.vehicle = Some(id);self.step_dt=None;
        self.on = 0;
        self.off = 0;
        self.timer = 0.;
        self.spawn_t = 0.;
        self.pending = None;
        self.queued_on=0;
        let here=service.trip().filter(|t|t.active_for(id)).map(|t|v.halt-t.first);
        let draw=random();
        self.leaving=self.destinations.arrive(here,draw)
            .unwrap_or_else(||alighters(aboard,terminal,draw));
        ensure!(self.destinations.aboard().is_none_or(|n|n==aboard),"platform and 15T passenger counts diverged");
        ensure!(self.leaving == 0 || crowd.reserve_tram_wave(self.leaving.min(WAVE)),"actual tram alighter wave capacity");
        let gates=thresholds(service,v);
        let run=v.manual.as_ref().and_then(|d|d.duty.as_ref());
        let mask=run.filter(|r|!r.demand).map_or(63,|r|r.selected());
        waiting_people(&mut self.boarding, mid, crowd.tram_candidates().filter(|(_,p,_,free)| {
            *free && (run.is_none() || by_entrance(&gates,*p,mask))
        }));
        let count = 1 + (random() * MAX_ON as f64).floor() as usize;
        // A booked alighter can free one space later during the stop.
        let places = load.map_or(MAX_ON, |l| l.free() + self.leaving);
        self.boarding.truncate(if terminal {0} else {count.min(places)});
        let d=service.actor_mut(id).unwrap().manual.as_mut().unwrap();
        d.doors=true;
        d.locked=true;
        if let Some(run)=&mut d.duty && run.demand {
            // No seat assignments are tracked. Spread alighters over the car,
            // then release the nearest entrance for each actual platform request.
            run.released=0;
            for i in 0..self.leaving {
                run.released |= 1 << ((i*5+2)%6);
            }
            for &id in &self.boarding {
                if let Some((person,_))=crowd.contact_person(id) {
                    let distance=|p:&Part|(p.x-person.x).hypot(p.y-person.y);
                    if let Some((i,_))=gates.iter().enumerate()
                        .min_by(|(_,a),(_,b)|distance(a).total_cmp(&distance(b))) {
                        run.released |= 1<<i;
                    }
                }
            }
        }
        if let Some(run)=&mut d.duty {run.begin_exchange();}
        Ok(true)
    }
    /// A release with no request can be withdrawn by the red button,
    /// the controller tip or a request for power. Never cancel an alighter
    /// credit or race the last part of automatic closure.
    pub(crate) fn cancel_unused(&mut self, service: &mut Service, crowd: &mut NativeCrowd) -> Result<bool> {
        if self.leaving != 0 || !self.boarding.is_empty() || self.pending.is_some() || self.step_dt.is_some() {
            return Ok(false);
        }
        let Some(d) = self.vehicle.and_then(|id|service.actor_mut(id)).and_then(|v|v.manual.as_mut())
            else {return Ok(false);};
        let Some(run) = &mut d.duty else {return Ok(false);};
        if !run.unused_release() {return Ok(false);}
        run.finish_exchange();
        d.locked = false;
        self.close(service, crowd)?;
        Ok(true)
    }
    pub fn close(&mut self, service: &mut Service, crowd: &mut NativeCrowd) -> Result<()> {
        for id in self.boarding.drain(..) {
            crowd.tram_release(id)?;
        }
        if let Some(v) = self.vehicle.and_then(|id| service.actor_mut(id))
            && let Some(d) = v.manual.as_mut()
        {
            d.doors = false;
        }
        self.vehicle = None;
        self.pending = None;self.step_dt=None;self.open_requested=None;
        crowd.tram_cancel_spawn();
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual shared Source passenger providers at its original phase"
    )]
    pub fn update(
        &mut self,
        service: &mut Service,
        active: Option<TramId>,
        crowd: &mut NativeCrowd,
        graph: &WalkGraph,
        world: &impl Ground,
        dt: f64,
        wardrobe: Wardrobe,
        protected: usize,
        queue_requests: u8,
        random: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut(&sop_core::crowd::Person) -> bool,
    ) -> Result<bool> {
        if let Some(id)=self.open_requested{
            if active!=Some(id)||!service.driven(id)||service.actor(id).is_none_or(|v|v.speed>0.3)||self.at_vehicle(service,id).is_none(){self.open_requested=None;}
            else {self.open(service,id,crowd,random)?;}
        }
        let obstruction = active.and_then(|id| service.actor(id))
            .filter(|v| v.manual.as_ref().and_then(|d| d.duty.as_ref()).is_some_and(|r| r.closing > 0. || (r.automatic && r.demand)))
            .map_or(0, |v| occupied(&thresholds(service, v), crowd));
        if let Some(id) = active.filter(|id| service.driven(*id))
            && let Some(d) = service.actor_mut(id).and_then(|v| v.manual.as_mut()) {
                d.locked = self.vehicle == Some(id);
                if let Some(run) = &mut d.duty {
                    if self.vehicle==Some(id) {run.platform_requests(queue_requests);}
                    if run.closing > 0. && self.step_dt.is_none() { run.advance_doors(dt, obstruction); }
                    d.locked |= run.closing > 0.;
                }
        }
        let Some(id) = self.vehicle else {
            self.look(service,active,dt);return Ok(true);
        };
        let v = service
            .actor(id)
            .ok_or_else(|| anyhow::anyhow!("actual open tram owner retired"))?;
        let duty = v.on_duty();
        let terminal=service.trip().is_some_and(|t|t.active_for(id) && t.last==v.halt);
        let gates = thresholds(service, v);
        let run=v.manual.as_ref().and_then(|d|d.duty.as_ref());
        let demand=run.is_some_and(|r|r.demand);
        let mask=run.map_or(7,|r|r.open_mask());
        let mut load = service.actor_mut(id).and_then(|v| v.manual.as_mut()?.t15.as_mut())
            .map(|c| &mut c.load);
        // Retain original portal numbers when only a subset is released.
        let mut portal=[0;6];
        let mut count=0;
        for i in 0..if duty {6} else {3} {
            if mask&(1<<i)!=0 {
                portal[count]=i;
                count+=1;
            }
        }
        ensure!(count>0 || self.leaving==0 && (self.boarding.is_empty() || self.timer>=25.), "passenger without a released entrance");
        let portal=&portal[..count];
        let mut reserved=queue_requests;
        if let Some(previous)=self.step_dt{ensure!(previous==dt,"actual tram door fixed credit");}
        else{self.timer += dt;self.spawn_t -= dt;self.step_dt=Some(dt);}
        if self.pending.is_some() || self.leaving > 0 && self.spawn_t <= 0. {
            let door = if let Some(p) = self.pending {
                p
            } else {
                // A terminus can empty a full car. Each published pedestrian
                // becomes part of the city before we request another bounded
                // batch of identities. Retry the same pending spawn only once.
                if self.off>0 && self.off.is_multiple_of(WAVE)
                    && !crowd.reserve_tram_wave(self.leaving.min(WAVE)) {
                    self.step_dt=None;
                    return Ok(true);
                }
                let interval=0.6+random()*0.6;
                self.spawn_t=if terminal {interval/portal.len().min(4) as f64}else{interval};
                // Use the portal assigned on release. Keep the same random
                // draw count for a wave, including a held/retried spawn.
                let pick = (random()*portal.len() as f64).floor() as usize;
                let index = if demand { (self.off*5+2)%6 } else { portal[pick] };
                let p=gates[index];
                self.pending = Some(p);
                p
            };
            if crowd
                .tram_alighter(
                    graph,
                    world,
                    [door.x, door.y],
                    door.angle,
                    wardrobe,
                    protected,
                    random,
                    ready,
                )?
                .is_some()
            {
                self.pending = None;
                if demand { reserved|=1<<((self.off*5+2)%6); }
                self.leaving -= 1;
                // A held spawn may be retried on this same fixed tick. Only
                // count the transfer when the identity is visible to the city.
                if let Some(l) = load.as_deref_mut() {
                    ensure!(l.alight(), "alighter from an empty 15T");
                }
                ensure!(self.destinations.alight(),"alighter without a due stop");
                self.off += 1;
            }else{return Ok(false);}
        }
        if demand {
            for j in self.off..self.off+self.leaving {reserved|=1<<((j*5+2)%6);}
        }
        let mut i = 0;
        while count>0 && i < self.boarding.len() {
            let person = self.boarding[i];
            let Some((passenger, _)) = crowd.contact_person(person) else {
                self.boarding.remove(i);
                continue;
            };
            let point = [passenger.x, passenger.y];
            if passenger.state == PersonState::Down {
                self.boarding.remove(i);
                continue;
            }
            let mut nearest=portal[0];
            let mut distance = f64::INFINITY;
            for &gate in portal {
                let d=gates[gate];
                let e = (d.x - point[0]).hypot(d.y - point[1]);
                if e < distance {
                    distance = e;
                    nearest=gate;
                }
            }
            let best=gates[nearest];
            // Even the far corner of the apron takes under four seconds
            // to walk. Let a blocked walk-up rejoin the street rather than
            // reserving an open pair from the far side of a fence.
            if duty && self.timer>=8. && distance>1.5 {
                crowd.tram_release(person)?;
                self.boarding.remove(i);
                continue;
            }
            if self.timer<25. || distance<1.1 {reserved |= 1<<nearest;}
            if distance < 1.1 {
                if load.as_ref().is_some_and(|l| l.free()==0) {
                    // Wait at the threshold until the alighter actually exits.
                    i += 1;
                    continue;
                }
                ensure!(crowd.retire(person), "actual manual tram boarded identity");
                if let Some(l) = load.as_deref_mut() {
                    ensure!(l.board(), "boarding a full 15T");
                }
                self.destinations.board();
                self.on += 1;
                self.boarding.remove(i);
                continue;
            }
            crowd.tram_flee(
                person,
                [
                    (best.x - point[0]) / distance * 1.8,
                    (best.y - point[1]) / distance * 1.8,
                ],
                2.,
            )?;
            i += 1;
        }
        if duty {
            let d = service.actor_mut(id).unwrap().manual.as_mut().unwrap();
            let run = d.duty.as_mut().unwrap();
            // Finish this movement credit only once, after a possible
            // held alighter has been published to the crowd. Unused portals
            // remain closed when demand is active with no requests.
            let done=self.leaving==0 && ((self.boarding.is_empty() && queue_requests==0) || self.timer>=25.);
            if run.automatic && run.demand && run.warning==0. {
                run.advance_automatic(dt,reserved,obstruction);
                if run.open_mask()==0 && self.timer>=3. && done {
                    run.finish_exchange();
                    self.close(service,crowd)?;
                }
            } else if run.advance_warning(dt) {
                // People within 1.1 m crossed above. After the ordinary
                // 25 s dwell cap, release distant or obstructed walkers
                // on the platform. Never discard an alighter in progress.
                if done {
                    run.finish_exchange();
                    self.close(service, crowd)?;
                } else {
                    run.warning = 3.;
                }
            }
        } else if (self.leaving == 0 && self.boarding.is_empty() && queue_requests==0 && self.timer > 3.)
            || self.timer > 25.
        {
            self.close(service, crowd)?;
        }
        self.step_dt=None;self.look(service,active,dt);Ok(true)
    }
    fn look(&mut self,service:&Service,active:Option<TramId>,dt:f64){
        if let Some(id)=active.filter(|id|service.driven(*id)){self.look_t-=dt;if self.look_t<0.{self.look_t=0.25;self.next=self.ahead(service,id);self.at=self.at_vehicle(service,id);}}
    }
    pub fn status(&self, service: &Service) -> serde_json::Value {
        serde_json::json!({"vehicle":self.vehicle,"doors":self.vehicle.is_some(),"on":self.on,"off":self.off,"queued_on":self.queued_on,"destinations":self.destinations.aboard(),"leaving":self.leaving,"timer":self.timer,"boarding":self.boarding,"pending":self.pending.is_some(),"fixed_credit":self.step_dt,"open_capacity_wait":self.open_requested,"at":self.at.map(|n|self.name(service,n)),"next":self.next.map(|(n,d)|serde_json::json!({"name":self.name(service,n),"distance":d}))})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::city_identity::CityIds;

    #[test]
    fn walk_up_stays_on_the_platform_side_of_a_released_entrance() {
        for angle in [0_f64,1.3,3.8,5.7] {
            let (s,c)=angle.sin_cos();
            let gates=std::array::from_fn(|i|Part{x:i as f64*6.*c,y:i as f64*6.*s,angle});
            let point=|along:f64,out:f64|[c*along+s*out,s*along-c*out];
            assert!(by_entrance(&gates,point(12.,2.),4));
            assert!(!by_entrance(&gates,point(12.,2.),1));
            assert!(!by_entrance(&gates,point(13.,-2.),63));
            assert!(!by_entrance(&gates,point(15.,10.),63));
            assert!(!by_entrance(&gates,point(-12.,1.),63));
        }
    }

    #[test]
    fn platform_queue_and_approaching_walkers_share_the_last_seat() {
        let mut load=sop_core::trams::t15::Load::default();
        while load.free()>1 {assert!(load.board());}
        assert!(!queue_space(load,1,0));
        assert!(queue_space(load,1,1));
        assert!(load.board());
        assert!(!queue_space(load,0,1));
        assert!(load.alight());
        assert!(queue_space(load,0,0));
    }

    #[test]
    fn line9_final_platform_alights_everyone_even_across_waves() {
        for aboard in 0..=200 {
            let mut left=alighters(aboard,true,0.12);
            assert_eq!(left,aboard);
            let mut on_street=0;
            while left>0 {
                let wave=left.min(WAVE);
                on_street+=wave;
                left-=wave;
            }
            assert_eq!(on_street,aboard);
            assert_eq!(alighters(aboard,false,0.99),aboard.min(WAVE));
            assert_eq!(alighters(aboard,false,0.),aboard.min(1));
        }
    }

    #[test]
    fn boarding_prefix_matches_source_stable_sort_for_every_draw() {
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 400).unwrap();
        let leases: Vec<_> = (0..400).map(|_| ids.allocate().unwrap()).collect();
        let mid = Part { x: -18., y: 7., angle: 0. };
        let mut boarding = Vec::with_capacity(MAX_ON);
        let capacity = boarding.capacity();
        for n in [400, 0, 3, 8, 24, 127, 399] {
            let people = leases.iter().take(n).enumerate().map(|(i, lease)| {
                let state = match i % 7 {
                    0 => PersonState::Down, 1 => PersonState::Hold, 2 => PersonState::Flee,
                    3 => PersonState::Rejoin, _ => PersonState::Walk,
                };
                let offset = ((i * 13) % 31) as f64;
                (lease.id(), [mid.x + if i % 2 == 0 { offset } else { -offset }, mid.y], state, i % 11 != 0)
            });
            waiting_people(&mut boarding, mid, people.clone());
            let mut reference: Vec<_> = people.filter_map(|(id, p, state, free)| {
                let d = (p[0] - mid.x).hypot(p[1] - mid.y);
                (free && matches!(state, PersonState::Walk | PersonState::Rejoin) && d < 28.).then_some((id, d))
            }).collect();
            reference.sort_by(|a, b| a.1.total_cmp(&b.1));
            for count in 1..=MAX_ON {
                assert!(boarding.iter().copied().take(count).eq(reference.iter().take(count).map(|p| p.0)));
            }
            assert_eq!(boarding.capacity(), capacity);
        }
    }

    #[test]
    fn sign_search_preserves_cell_order_facing_and_both_radii() {
        let budget = GraphBudget::new(Default::default());
        let mut p = Passengers::new(&[], &budget).unwrap();
        for x in [1., -2., -9., -7.] {
            let part = Part { x, y: 0., angle: if x == -2. { std::f64::consts::PI } else { 0. } };
            p.grid.entry(key(part)).or_default().push(p.stops.len());
            p.stops.push(Stop { name_key: 0, route: 0, halt: 0, part });
        }
        let front = Part { x: 0., y: 0., angle: 0. };
        assert_eq!(p.facing_stop(front, 9.), Some(2));
        assert_eq!(p.facing_stop(front, 7.), Some(3));
        assert_eq!(p.facing_stop(front, 6.), Some(0));
        assert_eq!(p.facing_stop(front, 0.5), None);
    }
}
