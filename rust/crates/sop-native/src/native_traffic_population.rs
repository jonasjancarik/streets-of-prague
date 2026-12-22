//! Linear post-contact population phase; legacy step wrappers execute it inline.
use super::*;
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Meta {
    sequence: u64,
    dt: f64,
    clock: f64,
    density: Density,
    graph: usize,
    edges: usize,
}
impl Meta {
    pub(super) fn new(graph: &DriveGraph, frame: &Frame<'_>, sequence: u64) -> Self {
        Self {
            sequence,
            dt: frame.dt,
            clock: frame.clock,
            density: frame.density,
            graph: std::ptr::from_ref(graph) as usize,
            edges: graph.edges().len(),
        }
    }
}
/// Genuine existing Source lifeT trigger. No public constructor or second timer.
#[allow(
    dead_code,
    reason = "Additive actual life receipt is consumed by the shared-bike host"
)]
pub(crate) enum BusRefill{Complete(Option<CityActorId>),Pending}
#[cfg(target_arch="wasm32")]
pub(crate) type BusRefillFn<'a>=dyn FnMut(&mut Traffic,&mut dyn FnMut()->f64,&mut dyn FnMut(f64,f64)->bool,usize)->Result<BusRefill,NetworkError>+'a;
#[cfg(not(target_arch="wasm32"))]
pub(crate) type BusRefillFn<'a>=dyn FnMut(&mut Traffic,&mut dyn FnMut()->f64,&mut dyn FnMut(f64,f64)->bool,usize,Option<(&CityLife,[f64;2])>)->Result<BusRefill,NetworkError>+'a;
pub(crate) type BeforeLifeFn<'a>=dyn FnMut(&CityLife,&mut Traffic,&mut dyn FnMut()->f64,usize)->Result<bool,NetworkError>+'a;
pub struct CityLife {
    pub(super) sequence: u64,
    pub(super) clock: f64,
}
#[allow(
    dead_code,
    reason = "Additive actual life receipt is consumed by the shared-bike host"
)]
impl CityLife {
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
    pub fn clock(&self) -> f64 {
        self.clock
    }
}
/// Dropping an unfinished token leaves the Traffic owner pending, preventing a
/// second controller/RNG step. Whole-scene retirement may drop both together.
#[must_use]
pub struct Population {
    owner: Arc<()>,
    meta: Meta,
}
#[must_use]
#[allow(
    dead_code,
    reason = "The shared-bike host opts into this additive phase after readiness"
)]
pub struct DeferredStep {
    receipt: Receipt,
    population: Option<Population>,
}
#[allow(
    dead_code,
    reason = "The shared-bike host opts into this additive phase after readiness"
)]
impl DeferredStep {
    pub fn receipt(&self) -> Receipt {
        self.receipt
    }
    pub fn take_population(&mut self) -> Option<Population> {
        self.population.take()
    }
}
impl NativeTraffic {
    /// The existing Source life/refill boundary, read before any Source RNG or
    /// sole solve so browser metadata preparation cannot seal an incomplete node.
    #[cfg(target_arch="wasm32")]
    pub(crate) fn bus_selection_due(&self,dt:f64)->bool{
        self.bus_refill_pending || self.batch.is_none()
            && (self.life_t-dt<0. || self.population_life || self.population_before_life)
    }
    pub(crate) fn population_edit_ready(&self)->bool{
        self.fault.is_none() && self.initialized && self.initial_complete() && self.batch.is_none() && self.pending.is_none() && self.pending_population.is_none() && !self.bus_refill_pending
    }
    /// A retained Population is the sole authority to keep the preceding
    /// picture while genuine retire/refill/life callbacks are unpublished.
    /// This does not resolve old picture IDs against the partially changed
    /// live roster, or authorize any simulation/contact use of those pictures.
    pub(crate) fn check_population_picture(&self, population: &Population, dt: f64) -> Result<(), NetworkError> {
        if let Some(error) = self.fault { return Err(error); }
        if !Arc::ptr_eq(&self.population_owner, &population.owner)
            || self.pending_population != Some(population.meta)
            || self.steps != population.meta.sequence
            || dt != population.meta.dt
            || !dt.is_finite() || dt <= 0.
        {
            return Err(NetworkError::Invalid("stale native population picture owner"));
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn step_owned_with_vehicles_deferred(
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
    ) -> Result<DeferredStep, NetworkError> {
        if self.pending_population.is_some() {
            return Err(NetworkError::Invalid("unfinished native population phase"));
        }
        self.defer_population = true;
        let result = self.step_owned_with_vehicles(
            graph, world, frame, bodies, people, random, admission, ready, hosts,
        );
        self.defer_population = false;
        let receipt = result?;
        let population = self.pending_population.map(|meta| Population {
            owner: self.population_owner.clone(),
            meta,
        });
        Ok(DeferredStep {
            receipt,
            population,
        })
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn finish_population(
        &mut self,
        population: Population,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        on_city_life: impl FnOnce(&CityLife, &mut dyn FnMut() -> f64) -> Result<(), NetworkError>,
    ) -> Result<Receipt, NetworkError> {
        if !Arc::ptr_eq(&self.population_owner, &population.owner) {
            return Err(NetworkError::Invalid("foreign native population owner"));
        }
        self.check(frame)?;
        let m = population.meta;
        if self
            .pending_population
            .is_none_or(|p| p.sequence != m.sequence)
            || self.steps != m.sequence
            || frame.dt != m.dt
            || frame.clock != m.clock
            || frame.density != m.density
            || std::ptr::from_ref(graph) as usize != m.graph
            || graph.edges().len() != m.edges
        {
            return Err(NetworkError::Invalid("stale native population inputs"));
        }
        let mut readiness = Readiness::Vehicles { admission, ready, support:None };
        readiness.validate()?;
        let mut receipt = Receipt {
            updated: true,
            ..Default::default()
        };
        let result = self.advance_population(
            graph,
            world,
            frame,
            random,
            &mut readiness,
            &mut receipt,
            on_city_life,
        );
        self.latch(result)?;
        self.pending_population = None;
        Ok(receipt)
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub(crate) fn finish_population_with_sources(
        &mut self,
        population: Population,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        on_city_life: impl FnOnce(&CityLife, &mut dyn FnMut() -> f64) -> Result<(), NetworkError>,
        mut on_bus_refill:Option<&mut BusRefillFn<'_>>,
        on_retired:&mut dyn FnMut(CityVehicle)->Result<(),NetworkError>,
    ) -> Result<Receipt, NetworkError> {
        if !Arc::ptr_eq(&self.population_owner, &population.owner) {
            return Err(NetworkError::Invalid("foreign native population owner"));
        }
        self.check(frame)?;
        let m = population.meta;
        if self
            .pending_population
            .is_none_or(|p| p.sequence != m.sequence)
            || self.steps != m.sequence
            || frame.dt != m.dt
            || frame.clock != m.clock
            || frame.density != m.density
            || std::ptr::from_ref(graph) as usize != m.graph
            || graph.edges().len() != m.edges
        {
            return Err(NetworkError::Invalid("stale native population inputs"));
        }
        let mut readiness = Readiness::Vehicles { admission, ready, support:None };
        readiness.validate()?;
        let mut receipt = Receipt {
            updated: true,
            ..Default::default()
        };
        let result = self.advance_population_with_sources(
            graph,
            world,
            frame,
            random,
            &mut readiness,
            &mut receipt,
            on_city_life,
            &mut on_bus_refill,
            on_retired,
        );
        self.latch(result)?;
        self.pending_population = None;
        Ok(receipt)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_population_polling(
        &mut self,
        population: Population,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        on_city_life: &mut impl FnMut(&CityLife, &mut dyn FnMut() -> f64, &mut NativeTraffic) -> Result<bool, NetworkError>,
        mut on_bus_refill:Option<&mut BusRefillFn<'_>>,
        on_retired:&mut dyn FnMut(CityVehicle)->Result<(),NetworkError>,
        before_life:&mut Option<&mut BeforeLifeFn<'_>>,
    ) -> Result<Option<Population>, NetworkError> {
        if !Arc::ptr_eq(&self.population_owner, &population.owner) {
            return Err(NetworkError::Invalid("foreign native population owner"));
        }
        self.check(frame)?;
        let m = population.meta;
        if self
            .pending_population
            .is_none_or(|p| p.sequence != m.sequence)
            || self.steps != m.sequence
            || frame.dt != m.dt
            || frame.clock != m.clock
            || frame.density != m.density
            || std::ptr::from_ref(graph) as usize != m.graph
            || graph.edges().len() != m.edges
        {
            return Err(NetworkError::Invalid("stale native population inputs"));
        }
        let mut readiness = Readiness::Vehicles { admission, ready, support:None };
        readiness.validate()?;
        let mut receipt = Receipt {
            updated: true,
            ..Default::default()
        };
        let result = self.advance_population_polling(
            graph,
            world,
            frame,
            random,
            &mut readiness,
            &mut receipt,
            on_city_life,
            &mut on_bus_refill,
            on_retired,
            before_life,
        );
        if !self.latch(result)? {return Ok(Some(population));}
        self.pending_population = None;
        Ok(None)
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub(crate) fn finish_population_with_buses(
        &mut self,
        population: Population,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        on_city_life: impl FnOnce(&CityLife, &mut dyn FnMut() -> f64) -> Result<(), NetworkError>,
        on_bus_refill:&mut BusRefillFn<'_>,
    ) -> Result<Receipt, NetworkError> {
        if !Arc::ptr_eq(&self.population_owner, &population.owner) {
            return Err(NetworkError::Invalid("foreign native population owner"));
        }
        self.check(frame)?;
        let m = population.meta;
        if self
            .pending_population
            .is_none_or(|p| p.sequence != m.sequence)
            || self.steps != m.sequence
            || frame.dt != m.dt
            || frame.clock != m.clock
            || frame.density != m.density
            || std::ptr::from_ref(graph) as usize != m.graph
            || graph.edges().len() != m.edges
        {
            return Err(NetworkError::Invalid("stale native population inputs"));
        }
        let mut readiness = Readiness::Vehicles { admission, ready, support:None };
        readiness.validate()?;
        let mut receipt = Receipt {
            updated: true,
            ..Default::default()
        };
        let result = self.advance_population_with_bus(
            graph,
            world,
            frame,
            random,
            &mut readiness,
            &mut receipt,
            on_city_life,
            &mut Some(on_bus_refill),
        );
        self.latch(result)?;
        self.pending_population = None;
        Ok(receipt)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn advance_population(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut Readiness<'_>,
        receipt: &mut Receipt,
        on_city_life: impl FnOnce(&CityLife, &mut dyn FnMut() -> f64) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        self.advance_population_with_bus(graph,world,frame,random,ready,receipt,on_city_life,&mut None)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn advance_population_with_bus(&mut self,graph:&DriveGraph,world:&impl Ground,frame:&mut Frame<'_>,random:&mut dyn FnMut()->f64,ready:&mut Readiness<'_>,receipt:&mut Receipt,on_city_life:impl FnOnce(&CityLife,&mut dyn FnMut()->f64)->Result<(),NetworkError>,on_bus_refill:&mut Option<&mut BusRefillFn<'_>>)->Result<(),NetworkError>{self.advance_population_with_sources(graph,world,frame,random,ready,receipt,on_city_life,on_bus_refill,&mut|vehicle|{drop(vehicle);Ok(())})}
    #[allow(clippy::too_many_arguments)]
    pub(super) fn advance_population_with_sources(&mut self,graph:&DriveGraph,world:&impl Ground,frame:&mut Frame<'_>,random:&mut dyn FnMut()->f64,ready:&mut Readiness<'_>,receipt:&mut Receipt,on_city_life:impl FnOnce(&CityLife,&mut dyn FnMut()->f64)->Result<(),NetworkError>,on_bus_refill:&mut Option<&mut BusRefillFn<'_>>,on_retired:&mut dyn FnMut(CityVehicle)->Result<(),NetworkError>)->Result<(),NetworkError>{
        let mut once=Some(on_city_life);
        self.advance_population_polling(graph,world,frame,random,ready,receipt,&mut|life,random,_traffic|{once.take().ok_or(NetworkError::Invalid("replayed immediate city life"))?(life,random)?;Ok(true)},on_bus_refill,on_retired,&mut None).and_then(|done|if done{Ok(())}else{Err(NetworkError::Invalid("immediate life consumer held"))})
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn advance_population_polling(&mut self,graph:&DriveGraph,world:&impl Ground,frame:&mut Frame<'_>,random:&mut dyn FnMut()->f64,ready:&mut Readiness<'_>,receipt:&mut Receipt,on_city_life:&mut impl FnMut(&CityLife,&mut dyn FnMut()->f64,&mut NativeTraffic)->Result<bool,NetworkError>,on_bus_refill:&mut Option<&mut BusRefillFn<'_>>,on_retired:&mut dyn FnMut(CityVehicle)->Result<(),NetworkError>,before_life:&mut Option<&mut BeforeLifeFn<'_>>)->Result<bool,NetworkError>{
        let player = frame.actor();
        // main.ts runs the half-second city pass independently of ordinary
        // vehicle replenishment. Keep an interrupted refill in its own slot:
        // a bus waiting on remote road receipts must not stop pedestrians,
        // bikes or the retirement checks for already admitted vehicles.
        // Initial placement still owns the original uninterrupted sequence.
        let refilling = cfg!(windows) && self.batch.as_ref()
            .is_some_and(|b| matches!(b.kind, BatchKind::Refill));
        if self.batch.is_none() || refilling {
            if !self.population_life&&!self.population_before_life {self.life_t -= frame.dt;}
            if self.life_t < 0. || self.population_life||self.population_before_life {
                if !self.population_life {
                if !self.population_before_life{self.life_t = 0.5;self.life_rounds += 1;self.population_before_life=true;}
                // Preflight immutable receipts before any irreversible life callback.
                // A waiting poll cannot replay retirements or sample an empty graph.
                #[cfg(not(target_arch="wasm32"))]
                let country = if let Candidates::City(_, share, _) = &mut frame.edges {
                    let Some(value) = share()? else { return Ok(false); };
                    value
                } else { 1. };
                let life=CityLife{sequence:self.steps,clock:frame.clock};
                #[cfg(not(target_arch="wasm32"))]
                // The scheduled dispatcher shares the pending bus owner.
                // Finish that exact selection before making another one.
                if !self.bus_refill_pending && let Some(callback) = on_bus_refill.as_deref_mut() {
                    let [x, y] = player;
                    let mut avoid = |px, py| {
                        (frame.offscreen)(px, py)
                            && sop_core::buses::life_spot(world, [x, y], [px, py], 25.)
                    };
                    loop {
                        let protected = self.mounted_riders()
                            + self.external_bodies.iter().filter(|b| b.mounted_rider).count();
                        if self.events.len() == self.limits.events {
                            return Err(NetworkError::Limit("scheduled bus event capacity"));
                        }
                        match callback(&mut self.traffic, random, &mut avoid, protected, Some((&life, [x, y])))? {
                            BusRefill::Pending => return Ok(false),
                            BusRefill::Complete(None) => break,
                            BusRefill::Complete(Some(id)) => {
                                self.event(Event::Spawned(id))?;
                                receipt.spawned += 1;
                            }
                        }
                    }
                }
                let used=self.external_bodies.len()+self.traffic.agents().len();let available=1024usize.saturating_sub(used);
                if let Some(before)=before_life.as_deref_mut()&& !before(&life,&mut self.traffic,random,available)?{return Ok(false);}
                self.population_before_life=false;
                let [x, y] = player;
                self.retire.clear();
                for a in self.traffic.agents() {
                    if held(&self.held_mask, a.vehicle().id())&&(!self.bus_navigation.as_ref().is_some_and(|b|b.holds(a.vehicle().id()))||!traffic_footprint_ready(world,&a.vehicle().car)) {
                        continue;
                    }
                    let c = &a.vehicle().car;
                    if !a.hired()&&(a.source_state().jam > 30.
                        || a.bus().is_some_and(|b|b.lost)
                        || distance(c.x - x, c.y - y) > LIFE_RADIUS * 1.3)
                        && (frame.offscreen)(c.x, c.y)
                    {
                        self.retire.push((a.vehicle().id(), Recycle::JamOrDistance));
                    }
                }
                for i in 0..self.retire.len() {
                    let (id, reason) = self.retire[i];
                    self.recycle(id, reason, receipt,on_retired)?;
                }
                #[cfg(not(target_arch="wasm32"))]
                { self.country_share = country; }
                self.wanted = self.target(frame.clock, Density {
                country: frame.density.country * self.country_share, ..frame.density
            })?;
                let mut surplus = self.agents().len().saturating_sub(self.wanted).min(3);
                self.retire.clear();
                for a in self.traffic.agents() {
                    if held(&self.held_mask, a.vehicle().id()) {
                        continue;
                    }
                    if surplus == 0 {
                        break;
                    }
                    let c = &a.vehicle().car;
                    if a.hired()||matches!(c.logical_key(), "bus" | "minibus" | "police" | "garbage")
                        || !(frame.offscreen)(c.x, c.y)
                    {
                        continue;
                    }
                    self.retire.push((a.vehicle().id(), Recycle::Surplus));
                    surplus -= 1;
                }
                for i in 0..self.retire.len() {
                    let (id, reason) = self.retire[i];
                    self.recycle(id, reason, receipt,on_retired)?;
                }
                self.population_life=true;
                }
                let life = CityLife {
                    sequence: self.steps,
                    clock: frame.clock,
                };
                if !on_city_life(&life,random,self)? {return Ok(false);}
                self.population_life=false;
            }
        }
        if self.batch.is_some() {
            if self.bus_refill_pending && !self.run_bus_refill(world, frame, random, receipt, on_bus_refill)? {
                return Ok(true);
            }
            self.continue_batch(graph, world, frame, random, ready, receipt)?;
        } else {
            self.spawn_t -= frame.dt;
            self.wanted = self.target(frame.clock, Density {
                country: frame.density.country * self.country_share, ..frame.density
            })?;
            if self.spawn_t < 0. && self.agents().len() < self.wanted {
                self.spawn_t = 0.25;
                self.refill_rounds += 1;
                self.batch = Some(Batch {
                    kind: BatchKind::Refill,
                    remaining: 10,
                    selection:None,
                });
                if on_bus_refill.is_some(){self.bus_refill_pending=true;if !self.run_bus_refill(world,frame,random,receipt,on_bus_refill)?{return Ok(true);}}
                self.continue_batch(graph, world, frame, random, ready, receipt)?;
            }
        }
        let mask = &self.held_mask;
        let support = self.traffic
            .track_support_guarded(world, &mut |a| !held(mask, a.vehicle().id()));
        support.inspect_err(|error| {
            for a in self.traffic.agents() {
                let v = a.vehicle();
                if !held(mask, v.id()) && !world.ready(v.car.x, v.car.y) {
                    tracing::error!(?error,id=?v.id(),x=v.car.x,y=v.car.y,
                        height=?v.support.height,level=?v.support.level,
                        r2=v.car.external_motion.is_some(),
                        "deferred population lost actual Source support");
                }
            }
        })?;

        Ok(true)
    }
}

impl NativeTraffic{
 pub(super) fn run_bus_refill(&mut self,world:&impl Ground,frame:&mut Frame<'_>,random:&mut dyn FnMut()->f64,receipt:&mut Receipt,callback:&mut Option<&mut BusRefillFn<'_>>)->Result<bool,NetworkError>{
  let callback=callback.as_mut().ok_or(NetworkError::Invalid("pending bus refill needs its actual consumer"))?;
  if self.events.len()==self.limits.events{return Err(NetworkError::Limit("bus refill native event capacity"));}
  let at=frame.actor();
  let mut avoid=|px,py| (frame.offscreen)(px,py) && sop_core::buses::life_spot(world,at,[px,py],40.);
  let protected=self.mounted_riders()+self.external_bodies.iter().filter(|b|b.mounted_rider).count();
  #[cfg(target_arch="wasm32")]
  let outcome = callback(&mut self.traffic,random,&mut avoid,protected)?;
  #[cfg(not(target_arch="wasm32"))]
  let outcome = callback(&mut self.traffic,random,&mut avoid,protected,None)?;
  match outcome{BusRefill::Pending=>Ok(false),BusRefill::Complete(id)=>{if let Some(id)=id{let a=self.traffic.agents().iter().find(|a|a.vehicle().id()==id&&a.bus().is_some()).ok_or(NetworkError::Invalid("bus refill actual adopted agent"))?;if !world.ready(a.vehicle().car.x,a.vehicle().car.y){return Err(NetworkError::Invalid("bus refill support changed after admission"));}self.event(Event::Spawned(id))?;receipt.spawned+=1;}self.bus_refill_pending=false;Ok(true)}}
 }
}
