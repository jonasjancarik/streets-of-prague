//! Main-ready Source jobs scheduler/passenger/dialog owner. Native admission is
//! still separate. No runtime fallback invents a car, passenger or cargo state.
use crate::{
    native_crowd::NativeCrowd,
    native_mission_dialog as dialog,
    native_mission_fetch::{self as fetch, NativeMissionFetch},
    native_mission_handoff::{self as handoff, Availability, NativeMissionHandoff},
    native_mission_hud as hud,
    native_mission_passenger::{self as passenger, ActualCar, NativeMissionPassenger, RenderReady},
    native_mission_tour::NativeMissionTour,
    native_motion::Key,
};
use sop_app::persistence::preferences::Lang;
use sop_core::{
    crowd::Wardrobe,
    driving::cycle::bags::{BagColour, Carried},
    money::{MoneyEvent, Wallet},
    network::WalkGraph,
    play::{Game, Ground},
    taxi_mission::{
        self as core, Error, Event as CoreEvent, Host, Input, Outcome, PassengerStep, Places, Plan,
        Progress, Snapshot, State, Vehicle,
    },
    vehicle::FourWheelClass,
};
use std::sync::Arc;
const MAX_EVENTS: usize = 32;
const HOSPITAL_BYTES:usize=4096;
/// One immutable actual-map catalogue, including its escaping Graph credit.
/// Runtime retains this owner through every plan/cancel/rebind; no global registry.
pub struct Hospitals {
    places:Arc<Places>, map:std::sync::Weak<sop_world::MapIndex>,
    _memory:sop_core::network::GraphMemory,
}
impl Hospitals {
    pub fn prepare(index:&Arc<sop_world::MapIndex>,budget:&sop_core::network::GraphBudget)->Result<Arc<Self>,Error>{
        let memory=budget.reserve_memory(HOSPITAL_BYTES).map_err(|_|Error::Unready("ambulance hospital credit"))?;
        let [w,s,e,n]=index.bbox_wgs84.ok_or(Error::Unready("ambulance actual map geography"))?;
        let projection=index.projection().map_err(|_|Error::Invalid("ambulance actual map projection"))?;
        let mut items=Vec::with_capacity(sop_app::recovery::HOSPITALS.len());
        for ([lon,lat],name) in sop_app::recovery::HOSPITALS {
            if lon>w&&lon<e&&lat>s&&lat<n {let [x,y]=projection.to_local(lon,lat).map_err(|_|Error::Invalid("ambulance hospital projection"))?;items.push(core::Place{name:name.to_owned(),x,y});}
        }
        let places=Places::new(items)?;
        if places.retained_bytes()+std::mem::size_of::<Self>()+16+512>HOSPITAL_BYTES{return Err(Error::Limit("ambulance catalogue/header/phase invoice"));}
        Ok(Arc::new(Self{places,map:Arc::downgrade(index),_memory:memory}))
    }
    pub fn items(&self)->&[core::Place]{self.places.items()}
    pub fn retained_bytes(&self)->usize{self.places.retained_bytes()+std::mem::size_of::<Self>()+16}
    pub fn owns(&self,index:&Arc<sop_world::MapIndex>)->bool{self.map.upgrade().is_some_and(|m|Arc::ptr_eq(&m,index))}
}
// Core16 +synchronous Earn +at most two actual Courier carry callbacks.
const MAX_CALL_EVENTS: usize = 19;
pub trait CarryReady {
    /// Actual orange Foot+Ground resources and ordinary interaction consumer.
    /// New-accept proof only; retained accepted jobs keep their CPU owner on GPU loss.
    fn preflight(&mut self, colour: BagColour) -> Result<(), Error>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourierMode {
    Classic,
    SourceFootEye,
}
#[derive(Clone, Copy)]
pub struct TourResources<'a> {
    pub sights: &'a Arc<Places>,
}
pub struct Courier<'a> {
    pub carried: &'a mut Carried,
    pub ready: &'a mut dyn CarryReady,
    pub mode: CourierMode,
    pub pubs_standing: f64,
}
#[derive(Clone, Copy)]
pub struct Foot<'a> {
    pub navigation: &'a crate::navigation::Navigation,
    pub coverage: &'a sop_world::streaming::Coverage,
    pub game: &'a Game,
}
#[derive(Clone, Debug)]
pub struct Scope(Arc<()>);
impl Scope {
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
#[derive(Clone, Copy, Debug)]
pub enum RuntimeEvent {
    Core(CoreEvent<Key>),
    /// Instrumentation only: Source Wallet.onEarn is null in the actual host.
    Earn {
        amount: f64,
        balance: f64,
        progress_before: Progress,
    },
    Carry {
        carried: Option<BagColour>,
        parcel: bool,
        back: Option<BagColour>,
    },
}
pub struct Receipt<'a> {
    scope: &'a Scope,
    sequence: u64,
    events: &'a [RuntimeEvent],
    progress: Progress,
    courier_done: Option<f64>,
    tour_done: Option<f64>,
    fetch_done: Option<f64>,
    wreck_done: Option<f64>,
    getaway_done: Option<f64>,
    ambulance_done:Option<f64>,
    fire_done:Option<f64>,
    tram_done:Option<f64>,
}
impl<'a> Receipt<'a> {
    pub fn scope(&self) -> &Scope {
        self.scope
    }
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
    pub fn events(&self) -> &[RuntimeEvent] {
        self.events
    }
    pub fn core_events(&self) -> impl Iterator<Item = &CoreEvent<Key>> {
        self.events.iter().filter_map(|e| {
            if let RuntimeEvent::Core(v) = e {
                Some(v)
            } else {
                None
            }
        })
    }
    pub fn progress(&self) -> Progress {
        self.progress
    }
    pub fn courier_done(&self) -> Option<f64> {
        self.courier_done
    }
    pub fn tour_done(&self) -> Option<f64> {
        self.tour_done
    }
    pub fn fetch_done(&self) -> Option<f64> {
        self.fetch_done
    }
    pub fn wreck_done(&self) -> Option<f64> { self.wreck_done }
    pub fn getaway_done(&self)->Option<f64>{self.getaway_done}
    pub fn ambulance_done(&self)->Option<f64>{self.ambulance_done}
    pub fn fire_done(&self)->Option<f64>{self.fire_done}
    pub fn tram_done(&self)->Option<f64>{self.tram_done}
}
/// Must resolve the actual SAME live car body, even when it is no longer driven.
/// Unknown/missing body is a typed error, never a false burnt shortcut.
pub trait CargoLookup {
    // A bus or ferry passenger may receive a call, but cannot meet a sender.
    fn offer_busy(&self) -> Option<bool> { None }
    fn tram(&self)->Option<sop_core::tram_mission::Observation<'_>>{None}
    fn wanted_ready(&self)->bool{false}
    fn request_wanted(&mut self,_stars:u8)->Result<(),Error>{Err(Error::Unready("actual wanted owner"))}
    fn police_lost(&self)->Result<bool,Error>{Err(Error::Unready("actual wanted owner"))}
    fn burnt(&mut self, key: Key) -> Result<bool, Error>;
    fn fire_ready(&self)->bool{false}
    fn fire_tick(&mut self,_fire:&mut crate::native_mission_fire::NativeMissionFire,_run:u64,_plan:&Plan,_me:[f64;2],_random:&mut dyn FnMut()->f64)->Result<core::FireOutcome,Error>{Err(Error::Unready("actual Fire call provider"))}
    fn fire_end(&mut self,_fire:&mut crate::native_mission_fire::NativeMissionFire,_run:u64)->Result<(),Error>{Err(Error::Unready("actual Fire call cleanup"))}
    fn fetch_ready(&self)->bool{false}
    fn fetch_tick(&mut self,_fetch:&mut NativeMissionFetch,_run:u64,_step:core::FetchStep,_plan:&Plan,_me:[f64;2],_random:&mut dyn FnMut()->f64)->Result<core::FetchOutcome<Key>,Error>{Err(Error::Unready("actual mission car owner"))}

}
pub struct Context<'a, G> {
    pub epoch: u64,
    pub ground: &'a G,
    pub graph: &'a WalkGraph,
    pub crowd: &'a mut NativeCrowd,
    pub me: [f64; 2],
    pub car: Option<ActualCar<'a>>,
    pub vehicle: Option<Vehicle>,
    pub busy: bool,
    pub allowed: bool,
    pub wardrobe: Wardrobe,
    pub random: &'a mut dyn FnMut() -> f64,
    pub render: &'a mut dyn RenderReady,
    pub protected_ejections: Result<usize, Error>,
    pub places: &'a Arc<Places>,
    pub cargo: &'a mut dyn CargoLookup,
}
impl<G> Context<'_, G> {
    fn input(&self) -> Input<Key> {
        Input {
            me: self.me,
            vehicle: self.vehicle,
            car: self.car.as_ref().map(|c| core::Car { key: c.key }),
            busy: self.cargo.offer_busy().unwrap_or(self.busy),
            allowed: self.allowed,
        }
    }
    fn passenger(&mut self) -> passenger::Context<'_, G> {
        passenger::Context {
            graph: self.graph,
            ground: self.ground,
            crowd: self.crowd,
            me: self.me,
            car: self.car.as_ref().map(|a| ActualCar {
                key: a.key,
                car: a.car,
            }),
            wardrobe: self.wardrobe,
            random: self.random,
            render: self.render,
        }
    }
    fn handoff<'a>(&'a mut self, game: &'a Game) -> handoff::Context<'a, G> {
        handoff::Context {
            me:self.me,
            graph: self.graph,
            ground: self.ground,
            crowd: self.crowd,
            game,
            busy: self.busy,
            wardrobe: self.wardrobe,
            random: self.random,
            render: self.render,
            protected: self.protected_ejections,
        }
    }
}
#[derive(Clone, Copy)]
struct View {
    me: [f64; 2],
    car_speed: Option<f64>,
    tram:Option<sop_core::trams::TramId>,
    busy: bool,
    handoff_blocked: bool,
    target: Option<[f64; 2]>,
    handoff: Option<Availability>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum JobBanner {
    Done(core::Family, f64),
    Failed(core::Failure),
}

pub struct NativeMissionRuntime {
    banner: Option<JobBanner>,
    epoch: u64,
    scope: Scope,
    sequence: u64,
    card_sequence: u64,
    awaiting: bool,
    events: Vec<RuntimeEvent>,
    scheduler: core::TaxiMission<Key, dialog::Lease>,
    passenger: NativeMissionPassenger,
    handoff: NativeMissionHandoff,
    tour: NativeMissionTour,
    fetch: NativeMissionFetch,
    fire_job:crate::native_mission_fire::NativeMissionFire,
    dialog: dialog::State,
    hud: hud::State,
    prepared: Option<dialog::Prepared>,
    lang: Lang,
    note: Option<hud::Note>,
    run: Option<u64>,
    view: Option<View>,
    fault: Option<Error>,
    last_error: Option<Error>,
    hospitals:Option<Arc<Hospitals>>,
}
fn ui(e: dialog::Error) -> Error {
    match e {
        dialog::Error::Busy => Error::Unready("mission dialog busy"),
        dialog::Error::Limit => Error::Limit("mission UI text/publication"),
        dialog::Error::Stale => Error::Invalid("stale mission dialog lease"),
        dialog::Error::Invalid => Error::Invalid("mission UI input"),
    }
}
fn prompt(availability: Option<Availability>) -> Option<hud::Handoff> {
    availability.filter(|a| a.near && !a.exchanged).map(|a| {
        if a.pickup {
            hud::Handoff::TakeParcel
        } else {
            hud::Handoff::HandOverParcel
        }
    })
}
impl NativeMissionRuntime {
    pub fn set_automatic(&mut self, enabled: bool) { self.scheduler.auto = enabled; }
    /// Keep the exact search query resident only after the Source proximity
    /// and existing-car tests. Both the scene and CPU street readers need it.
    pub fn car_placement_bounds(&self) -> Result<Option<[[f64; 2]; 2]>, core::Error> {
        let target = if self.scheduler.active_step() == Some(core::MissionStep::PutOut) {
            self.fire_job.at.filter(|_| self.fire_job.mark.is_none()
                && matches!(self.fire_job.hold, Some("placement_loading" | "spawn_posts_unavailable")))
        } else {
            self.fetch.spawn_target()
        };
        target.map(sop_core::mission_car::bounds).transpose()
    }
    pub fn new_with_activities(
        epoch: u64,
        progress: Progress,
        courier_done: Option<f64>,
        tour_done: Option<f64>,
        lang: Lang,
    ) -> Result<Self, Error> {
        let mut runtime = Self::new(epoch, progress, lang)?;
        runtime
            .scheduler
            .replace_classic_courier_after_stop(courier_done)?;
        runtime.scheduler.replace_tour_after_stop(tour_done)?;
        Ok(runtime)
    }
    fn require_fetch(&self, present: bool) -> Result<(), Error> {
        if !present
            && self
                .plan()
                .is_some_and(|p| matches!(p.family(), core::Family::Fetch | core::Family::Wreck))
        {
            Err(Error::Unready("actual existing-car Fetch provider"))
        } else {
            Ok(())
        }
    }
    pub fn new_with_work(
        epoch: u64,
        progress: Progress,
        courier_done: Option<f64>,
        tour_done: Option<f64>,
        fetch_done: Option<f64>,
        lang: Lang,
    ) -> Result<Self, Error> {
        let mut runtime =
            Self::new_with_activities(epoch, progress, courier_done, tour_done, lang)?;
        runtime.scheduler.replace_fetch_after_stop(fetch_done)?;
        Ok(runtime)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One borrowed actual frame with the same mission owners"
    )]
    pub fn update_with_work<G: Ground>(
        &mut self,
        dt: f64,
        c: &mut Context<'_, G>,
        wallet: &mut Wallet,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
        tour: Option<TourResources<'_>>,
        cars: &dyn fetch::Cars,
    ) -> Result<(), Error> {
        self.update_impl(dt, c, wallet, Some(courier), Some(foot), tour, Some(cars))
    }
    #[allow(clippy::too_many_arguments,reason="Same Source activity owners, with actual mutable car ownership")]
    pub fn update_with_owned_work<G:Ground>(&mut self,dt:f64,c:&mut Context<'_,G>,wallet:&mut Wallet,courier:&mut Courier<'_>,foot:Foot<'_>,tour:Option<TourResources<'_>>)->Result<(),Error>{self.update_impl(dt,c,wallet,Some(courier),Some(foot),tour,None)}
    pub fn key_with_owned_work<G:Ground>(&mut self,key:core::Key,c:&mut Context<'_,G>,courier:&mut Courier<'_>,foot:Foot<'_>,tour:Option<TourResources<'_>>)->Result<bool,Error>{self.key_impl(key,c,Some(courier),Some(foot),tour,None)}
    pub fn stop_with_owned_work<G:Ground>(&mut self,c:&mut Context<'_,G>,courier:&mut Courier<'_>,foot:Foot<'_>,tour:Option<TourResources<'_>>)->Result<(),Error>{self.end(c,None,Some(courier),Some(foot),tour,None)}
    pub fn interrupted_with_owned_work<G:Ground>(&mut self,c:&mut Context<'_,G>,wasted:bool,courier:&mut Courier<'_>,foot:Foot<'_>,tour:Option<TourResources<'_>>)->Result<(),Error>{self.end(c,Some(wasted),Some(courier),Some(foot),tour,None)}
    pub fn key_with_work<G: Ground>(
        &mut self,
        key: core::Key,
        c: &mut Context<'_, G>,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
        tour: Option<TourResources<'_>>,
        cars: &dyn fetch::Cars,
    ) -> Result<bool, Error> {
        self.key_impl(key, c, Some(courier), Some(foot), tour, Some(cars))
    }
    pub fn stop_with_work<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
        tour: Option<TourResources<'_>>,
        cars: &dyn fetch::Cars,
    ) -> Result<(), Error> {
        self.end(c, None, Some(courier), Some(foot), tour, Some(cars))
    }
    pub fn interrupted_with_work<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        wasted: bool,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
        tour: Option<TourResources<'_>>,
        cars: &dyn fetch::Cars,
    ) -> Result<(), Error> {
        self.end(c, Some(wasted), Some(courier), Some(foot), tour, Some(cars))
    }
    fn require_tour(&self, present: bool) -> Result<(), Error> {
        if !present && self.plan().is_some_and(|p| p.tour().is_some()) {
            Err(Error::Unready("actual Tour sources and meeting consumer"))
        } else {
            Ok(())
        }
    }
    pub fn update_with_activities<G: Ground>(
        &mut self,
        dt: f64,
        c: &mut Context<'_, G>,
        wallet: &mut Wallet,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
        tour: TourResources<'_>,
    ) -> Result<(), Error> {
        self.update_impl(dt, c, wallet, Some(courier), Some(foot), Some(tour), None)
    }
    pub fn key_with_activities<G: Ground>(
        &mut self,
        key: core::Key,
        c: &mut Context<'_, G>,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
        tour: TourResources<'_>,
    ) -> Result<bool, Error> {
        self.key_impl(key, c, Some(courier), Some(foot), Some(tour), None)
    }
    pub fn stop_with_activities<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
        tour: TourResources<'_>,
    ) -> Result<(), Error> {
        self.end(c, None, Some(courier), Some(foot), Some(tour), None)
    }
    pub fn interrupted_with_activities<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        wasted: bool,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
        tour: TourResources<'_>,
    ) -> Result<(), Error> {
        self.end(c, Some(wasted), Some(courier), Some(foot), Some(tour), None)
    }
    pub fn new_with_courier(
        epoch: u64,
        progress: Progress,
        courier_done: f64,
        lang: Lang,
    ) -> Result<Self, Error> {
        let mut runtime = Self::new(epoch, progress, lang)?;
        runtime
            .scheduler
            .enable_classic_courier_after_stop(courier_done)?;
        Ok(runtime)
    }
    pub fn new(epoch: u64, progress: Progress, lang: Lang) -> Result<Self, Error> {
        let mut events = Vec::new();
        events
            .try_reserve_exact(MAX_EVENTS)
            .map_err(|_| Error::Limit("mission runtime output allocation"))?;
        if events.capacity() > MAX_EVENTS * 2 {
            return Err(Error::Limit("mission runtime output capacity"));
        }
        Ok(Self {
            epoch,
            scope: Scope(Arc::new(())),
            sequence: 0,
            card_sequence: 0,
            awaiting: false,
            events,
            scheduler: core::TaxiMission::new(progress)?,
            passenger: NativeMissionPassenger::new(),
            handoff: NativeMissionHandoff::new(),
            tour: NativeMissionTour::default(),
            fetch: NativeMissionFetch::default(),
            fire_job:Default::default(),
            dialog: Default::default(),
            hud: Default::default(),
            prepared: None,
            lang,
            banner: None,
            note: None,
            run: None,
            view: None,
            fault: None,
            last_error: None,
            hospitals:None,
        })
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn scope(&self) -> &Scope {
        &self.scope
    }
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
    fn passenger_step(&self) -> Option<PassengerStep> {
        match self.scheduler.active_step() {
            Some(core::MissionStep::Passenger(p)) => Some(p),
            _ => None,
        }
    }
    pub fn tour_done(&self) -> Option<f64> {
        self.scheduler.tour_done()
    }
    pub fn fetch_done(&self) -> Option<f64> {
        self.scheduler.fetch_done()
    }
    pub fn wreck_done(&self) -> Option<f64> { self.scheduler.wreck_done() }
    pub fn getaway_done(&self)->Option<f64>{self.scheduler.getaway_done()}
    pub fn replace_getaway_after_stop(&mut self,done:Option<f64>)->Result<(),Error>{
        if self.sequence!=0||self.awaiting{return Err(Error::Invalid("Getaway seed requires fresh stopped scope"));}
        self.scheduler.replace_getaway_after_stop(done)
    }
    pub fn replace_ambulance_after_stop(&mut self,done:Option<f64>,hospitals:Option<Arc<Hospitals>>)->Result<(),Error>{
        if self.sequence!=0||self.awaiting||done.is_some()&&hospitals.is_none(){return Err(Error::Invalid("Ambulance seed requires fresh stopped actual catalogue"));}
        self.scheduler.replace_ambulance_after_stop(done)?;self.hospitals=hospitals;Ok(())
    }
    /// Initial App progress exists before the async live map. This records the
    /// owned counter only; every actual Ambulance call still requires hospitals.
    pub(crate) fn stage_ambulance_counter_after_stop(&mut self,done:Option<f64>)->Result<(),Error>{
        if self.sequence!=0||self.awaiting||self.hospitals.is_some(){return Err(Error::Invalid("counter-only Ambulance seed requires unbound fresh scope"));}
        self.scheduler.replace_ambulance_after_stop(done)
    }
    pub fn ambulance_done(&self)->Option<f64>{self.scheduler.ambulance_done()}
    pub fn fire_done(&self)->Option<f64>{self.scheduler.fire_done()}
    pub fn tram_done(&self)->Option<f64>{self.scheduler.tram_done()}
    pub fn enable_tram_after_stop(&mut self,done:Option<f64>)->Result<(),Error>{if self.sequence!=0||self.awaiting{return Err(Error::Invalid("Tram seed requires fresh stopped scope"));}self.scheduler.replace_tram_after_stop(done)}
    pub(crate) fn stage_fire_counter_after_stop(&mut self,done:Option<f64>)->Result<(),Error>{if self.sequence!=0||self.awaiting||self.fire_job.credit.is_some(){return Err(Error::Invalid("counter-only Fire seed requires unbound fresh scope"));}self.scheduler.replace_fire_after_stop(done)}
    pub fn replace_fire_after_stop(&mut self,done:Option<f64>,credit:Option<Arc<crate::native_mission_fire::Credit>>)->Result<(),Error>{if self.sequence!=0||self.awaiting||self.fire_job.mark.is_some()||done.is_some()&&credit.is_none(){return Err(Error::Invalid("Fire seed needs fresh stopped paid scope"));}self.scheduler.replace_fire_after_stop(done)?;self.fire_job.credit=credit;Ok(())}
    pub fn replace_wreck_after_stop(&mut self, done: Option<f64>) -> Result<(), Error> {
        if self.sequence != 0 || self.awaiting { return Err(Error::Invalid("Wreck seed requires fresh stopped scope")); }
        self.scheduler.replace_wreck_after_stop(done)
    }
    pub fn marked_source_car(&self)->Option<Key>{self.fetch.mark().or(self.fire_job.mark)}
    pub fn references_source_car(&self,key:Key)->bool{self.owns_fetch_car(key)||self.snapshot().cargo==Some(key)}
    pub fn owns_fetch_car(&self, key: Key) -> bool {
        self.fetch.owns(key)||self.fire_job.owns(key)
    }
    // A held click may span many ticks, but cannot follow a reroll or
    // change from accepting work to abandoning it.
    pub fn job_tone(&self) -> Option<sop_render::JobTone> {
        let s = self.snapshot();
        match s.state {
            State::On => {
                let late = s.left.is_some_and(|left| left < 20.);
                let away = s.away > 1.;
                (late || away).then_some(sop_render::JobTone::Running {late, away})
            }
            State::Idle if s.note_left > 0. => Some(sop_render::JobTone::Note {
                success: matches!(self.note?, hud::Note::Done { .. }),
            }),
            _ => None,
        }
    }
    pub fn occupied_job_rows(&self) -> [bool; hud::ROWS] {
        self.hud.occupied_rows()
    }
    pub(super) fn input_card(&self) -> (u64, State, bool) {
        let s = self.snapshot();
        (self.card_sequence, s.state, s.sure > 0.)
    }
    pub fn pointer_card(&self) -> Option<(u64,bool)> {
        let s=self.snapshot();
        let available=s.state!=State::Idle || (s.note_left<=0. && self.view.is_some_and(|v|!v.busy));
        (available && !self.dialog_active()).then_some((self.card_sequence.wrapping_mul(2) | u64::from(s.state==State::Idle),s.sure>0.))
    }
    pub fn card_device(&mut self, touch:bool, pad:bool) {
        self.hud.set_device(touch,pad);
    }
    pub(crate) fn set_free_job_context(&mut self, first: Option<bool>) {
        self.scheduler.set_free_job_context(first);
    }
    pub fn snapshot(&self) -> Snapshot<Key> {
        self.scheduler.snapshot()
    }
    pub fn progress(&self) -> Progress {
        self.scheduler.progress()
    }
    pub fn courier_done(&self) -> Option<f64> {
        self.scheduler.courier_done()
    }
    pub(crate) fn take_banner(&mut self) -> Option<JobBanner> {
        self.banner.take()
    }
    pub fn plan(&self) -> Option<&Plan> {
        self.scheduler.plan()
    }
    pub fn owns_handoff(&self) -> bool {
        self.handoff.owns()
    }
    pub fn has_pedestrian_handoff(&self) -> bool {
        self.passenger_step().is_some() && self.plan().is_some_and(|p| p.pedestrian().is_some())
    }
    /// Source Satnav's walkJob uses the SAME cached handoff label eligibility,
    /// not parcel completion or a second per-frame world/proximity query.
    pub fn navigation_handoff_ready(&self)->Option<bool>{
        self.has_pedestrian_handoff().then(||self.handoff_prompt().is_some())
    }
    pub fn handoff_prompt(&self) -> Option<hud::Handoff> {
        prompt(self.view.and_then(|v| v.handoff)).filter(|_| self.has_pedestrian_handoff())
    }
    pub fn handoff_available(
        &self,
        game: &Game,
        ground: &impl Ground,
        crowd: &NativeCrowd,
    ) -> Result<Option<Availability>, Error> {
        let (Some(step), Some(plan)) = (self.passenger_step(), self.plan()) else {
            return Ok(None);
        };
        if plan.pedestrian().is_none() {
            return Ok(None);
        }
        self.handoff
            .availability(
                step,
                plan,
                game,
                ground,
                crowd,
                game.paused || self.dialog.active() || self.view.is_some_and(|v| v.handoff_blocked),
            )
            .map(Some)
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
            .or(self.scheduler.fault())
            .or(self.passenger.fault())
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn preview_dialog(&mut self, epoch:u64) -> Result<(), Error> {
        self.check(epoch)?;
        if self.snapshot().state != State::Idle { return Err(Error::Unready("mission already active")); }
        self.dialog.preview(self.lang).map_err(ui)
    }
    pub fn dialog_active(&self) -> bool {
        self.dialog.active()
    }
    pub fn dialog_rows(&self) -> &[String; dialog::ROWS] {
        self.dialog.rows()
    }
    pub fn picture_matches(&self,key:&dialog::PictureKey)->bool{self.dialog.picture_matches(key)}
    pub fn picture_key(&self)->Option<dialog::PictureKey>{self.dialog.picture_key()}
    pub fn current_line(&self) -> Option<&dialog::Line> {
        self.dialog.current_line()
    }
    fn fetch_target(&self) -> Option<[f64; 2]> {
        let plan = self.plan().filter(|p| matches!(p.family(), core::Family::Fetch | core::Family::Wreck | core::Family::Fire))?;
        if plan.family()==core::Family::Fire{return Some([plan.from().x,plan.from().y]);}
        match self.scheduler.active_step() {
            Some(core::MissionStep::Fetch(core::FetchStep::Take) | core::MissionStep::Wreck) => {
                self.fetch.at().or(Some([plan.from().x, plan.from().y]))
            }
            Some(core::MissionStep::Fetch(core::FetchStep::Bring)) => {
                Some([plan.to().x, plan.to().y])
            }
            _ => None,
        }
    }
    pub fn target(&self) -> Option<[f64; 2]> {
        self.view.and_then(|v| v.target)
    }
    pub fn demand(&self) -> Option<[f64; 2]> {
        self.scheduler.plan().map(|p| {
            if p.family()==core::Family::Tram{return self.target().unwrap_or_else(||self.view.map_or([p.from().x,p.from().y],|v|v.me));}
            if p.family()==core::Family::Getaway && self.scheduler.active_step()==Some(core::MissionStep::Lose){return self.view.map_or([p.from().x,p.from().y],|v|v.me); }
            if p.tour().is_some() {
                if let Some(point) = self.tour.demand() {
                    return point;
                }
                return match self.scheduler.active_step() {
                    Some(core::MissionStep::Pass(_)) => {
                        let at = self.scheduler.target().expect("actual Tour sight");
                        [at.x, at.y]
                    }
                    Some(core::MissionStep::Passenger(step)) => {
                        self.passenger.demand_at(step, self.tour.at(p.from()))
                    }
                    Some(core::MissionStep::Fetch(_) | core::MissionStep::Wreck | core::MissionStep::PutOut | core::MissionStep::Lose | core::MissionStep::Serve) | None => [p.from().x, p.from().y],
                };
            }
            if p.family()==core::Family::Fire{return self.fire_job.target().unwrap_or([p.from().x,p.from().y]);}
            if matches!(p.family(), core::Family::Fetch | core::Family::Wreck) {
                return self.fetch_target().unwrap_or([p.from().x, p.from().y]);
            }
            if p.family() == core::Family::Courier {
                let point = if self.passenger_step() == Some(PassengerStep::Dropoff) {
                    p.to()
                } else {
                    p.from()
                };
                return [point.x, point.y];
            }
            self.passenger
                .demand(self.passenger_step().unwrap_or(PassengerStep::Pickup), p)
        })
    }
    pub fn receipt(&self) -> Option<Receipt<'_>> {
        self.awaiting.then_some(Receipt {
            scope: &self.scope,
            sequence: self.sequence,
            events: &self.events,
            progress: self.progress(),
            courier_done: self.courier_done(),
            tour_done: self.tour_done(),
            fetch_done: self.fetch_done(),
            wreck_done: self.wreck_done(),
            getaway_done: self.getaway_done(),
            ambulance_done:self.ambulance_done(),
            fire_done:self.fire_done(),
            tram_done:self.tram_done(),
        })
    }
    pub fn acknowledge(&mut self, scope: &Scope, sequence: u64) -> Result<(), Error> {
        if !scope.same(&self.scope) || !self.awaiting || sequence != self.sequence {
            return Err(Error::Invalid("stale/foreign mission acknowledgement"));
        }
        self.events.clear();
        self.awaiting = false;
        Ok(())
    }
    fn check(&self, epoch: u64) -> Result<(), Error> {
        if epoch != self.epoch {
            return Err(Error::Invalid("stale mission scene epoch"));
        }
        if self.fault().is_some() {
            return Err(Error::Faulted);
        }
        if self.awaiting {
            return Err(Error::Unready(
                "mission receipt must be consumed/acknowledged",
            ));
        }
        self.sequence
            .checked_add(1)
            .ok_or(Error::Limit("mission receipt sequence"))?;
        if !self.events.is_empty() || self.events.capacity() < MAX_CALL_EVENTS {
            return Err(Error::Limit("mission fixed output preflight"));
        }
        Ok(())
    }
    fn begin<G>(&mut self, c: &Context<'_, G>) -> Result<(), Error> {
        self.check(c.epoch)?;
        if !c
            .me
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= 10_000_000.)
        {
            return Err(Error::Invalid("mission actual player position"));
        }
        if c.vehicle == Some(Vehicle::Taxi)
            && c.car.as_ref().is_none_or(|a| {
                a.car
                    .four_wheel()
                    .is_none_or(|f| f.class != FourWheelClass::Taxi)
            })
        {
            return Err(Error::Invalid("Taxi role needs actual occupied Taxi body"));
        }
        if c.vehicle==Some(Vehicle::Ambulance){
            if self.scheduler.ambulance_done().is_some()&&self.hospitals.as_ref().is_none_or(|h|h.map.upgrade().is_none()){return Err(Error::Unready("ambulance job Source counter/catalogue"));}
            if c.car.as_ref().is_none_or(|a|!matches!(a.key,Key::City(_))||!sop_core::traffic::CityVehicle::supported_ambulance_body(a.car)){return Err(Error::Invalid("Ambulance job needs actual occupied canonical ambulance"));}
        }
        if c.vehicle==Some(Vehicle::Fire)&&c.car.as_ref().is_none_or(|a|!matches!(a.key,Key::City(_))||!sop_core::traffic::CityVehicle::supported_fire_body(a.car)){return Err(Error::Invalid("Fire job needs actual occupied canonical engine"));}
        self.sequence += 1;
        self.banner = None;
        self.awaiting = true;
        self.last_error = None;
        Ok(())
    }
    pub fn update<G: Ground>(
        &mut self,
        dt: f64,
        c: &mut Context<'_, G>,
        wallet: &mut Wallet,
    ) -> Result<(), Error> {
        self.update_impl(dt, c, wallet, None, None, None, None)
    }
    pub fn update_with_courier<G: Ground>(
        &mut self,
        dt: f64,
        c: &mut Context<'_, G>,
        wallet: &mut Wallet,
        courier: &mut Courier<'_>,
    ) -> Result<(), Error> {
        self.update_impl(dt, c, wallet, Some(courier), None, None, None)
    }
    pub fn update_with_foot_courier<G: Ground>(
        &mut self,
        dt: f64,
        c: &mut Context<'_, G>,
        wallet: &mut Wallet,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
    ) -> Result<(), Error> {
        self.update_impl(dt, c, wallet, Some(courier), Some(foot), None, None)
    }
    fn require_foot(&self, present: bool) -> Result<(), Error> {
        if !present
            && (self.handoff.owns() || self.plan().is_some_and(|p| p.pedestrian().is_some()))
        {
            return Err(Error::Unready("actual pedestrian Courier frame/navigation"));
        }
        Ok(())
    }
    fn require_courier(&self, present: bool) -> Result<(), Error> {
        if !present
            && self
                .plan()
                .is_some_and(|p| p.family() == core::Family::Courier)
        {
            return Err(Error::Unready(
                "shared carried owner required for active courier",
            ));
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)] // optional genuine providers preserve the existing public wrappers
    fn update_impl<G: Ground>(
        &mut self,
        dt: f64,
        c: &mut Context<'_, G>,
        wallet: &mut Wallet,
        courier: Option<&mut Courier<'_>>,
        foot: Option<Foot<'_>>,
        tour_resources: Option<TourResources<'_>>,
        fetch_cars: Option<&dyn fetch::Cars>,
    ) -> Result<(), Error> {
        if !dt.is_finite() || dt < 0. || dt > 0.1 {
            return Err(Error::Invalid("mission actual dt"));
        }
        self.require_courier(courier.is_some())?;
        self.require_foot(foot.is_some())?;
        self.require_tour(tour_resources.is_some())?;
        self.require_fetch(fetch_cars.is_some()||c.cargo.fetch_ready())?;
        self.begin(c)?;
        let input = c.input();
        // Source stops the run before notifying the player, losing the title.
        let family = self.plan().map(Plan::family);
        let mut earn = None;
        let result = {
            let mut host = Adapter {
                hospitals:self.hospitals.as_ref().map(|h|&h.places),
                context: c,
                passenger: &mut self.passenger,
                handoff: &mut self.handoff,
                foot,
                foot_prepared: None,
                tour: &mut self.tour,
                tour_resources,
                fetch: &mut self.fetch,
            fire_job:&mut self.fire_job,
                fetch_cars,
                dialog: &mut self.dialog,
                prepared: &mut self.prepared,
                lang: self.lang,
                earn: &mut earn,
                courier,
                events: &mut self.events,
            };
            self.scheduler.update(dt, input, &mut host, wallet)
        };
        self.finish(c, result, earn, foot)?;
        // Only actual banner events count. The six-second card also covers
        // silent failures (hospital/arrest), refusal and giving up.
        for event in self.scheduler.events() {
            match *event {
                CoreEvent::BannerDone { paid } => {
                    let job = family.ok_or(Error::Invalid("completion without job"))?;
                    self.banner = Some(JobBanner::Done(job, paid));
                }
                CoreEvent::BannerFailed(reason) => self.banner = Some(JobBanner::Failed(reason)),
                _ => {}
            }
        }
        Ok(())
    }
    pub fn key<G: Ground>(
        &mut self,
        key: core::Key,
        c: &mut Context<'_, G>,
    ) -> Result<bool, Error> {
        self.key_impl(key, c, None, None, None, None)
    }
    pub fn key_with_courier<G: Ground>(
        &mut self,
        key: core::Key,
        c: &mut Context<'_, G>,
        courier: &mut Courier<'_>,
    ) -> Result<bool, Error> {
        self.key_impl(key, c, Some(courier), None, None, None)
    }
    pub fn key_with_foot_courier<G: Ground>(
        &mut self,
        key: core::Key,
        c: &mut Context<'_, G>,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
    ) -> Result<bool, Error> {
        self.key_impl(key, c, Some(courier), Some(foot), None, None)
    }
    fn key_impl<G: Ground>(
        &mut self,
        key: core::Key,
        c: &mut Context<'_, G>,
        courier: Option<&mut Courier<'_>>,
        foot: Option<Foot<'_>>,
        tour_resources: Option<TourResources<'_>>,
        fetch_cars: Option<&dyn fetch::Cars>,
    ) -> Result<bool, Error> {
        self.require_courier(courier.is_some())?;
        self.require_foot(foot.is_some())?;
        self.require_tour(tour_resources.is_some())?;
        self.require_fetch(fetch_cars.is_some()||c.cargo.fetch_ready())?;
        if key == core::Key::J
            && self.snapshot().state == State::On
            && self.snapshot().sure > 0.
            && self.handoff.owns()
        {
            let game = foot
                .ok_or(Error::Unready("actual handoff cleanup frame"))?
                .game;
            self.handoff.preflight_end(&mut c.handoff(game))?;
        }
        if key==core::Key::J&&self.plan().is_none()&&c.vehicle==Some(Vehicle::Ambulance)&&self.scheduler.ambulance_done().is_none(){self.last_error=Some(Error::Unready("saved Ambulance job counter unavailable"));return Err(self.last_error.unwrap());}
        if key==core::Key::J&&self.plan().is_none()&&c.vehicle==Some(Vehicle::Fire)&&self.scheduler.fire_done().is_none(){self.last_error=Some(Error::Unready("saved Fire job counter unavailable"));return Err(self.last_error.unwrap());}
        if key==core::Key::J&&self.plan().is_none()&&c.vehicle==Some(Vehicle::Tram)&&self.scheduler.tram_done().is_none(){self.last_error=Some(Error::Unready("saved Tram job counter unavailable"));return Err(self.last_error.unwrap());}
        self.begin(c)?;
        if self.dialog.active() {
            self.dialog.handle(dialog::Key::Other);
            // No Core call happened: do not replay its preceding owned batch.
            return self.refresh(c, foot).map(|_| true);
        }
        let input = c.input();
        let mut earn = None;
        let result = {
            let mut host = Adapter {
                hospitals:self.hospitals.as_ref().map(|h|&h.places),
                context: c,
                passenger: &mut self.passenger,
                handoff: &mut self.handoff,
                foot,
                foot_prepared: None,
                tour: &mut self.tour,
                tour_resources,
                fetch: &mut self.fetch,
            fire_job:&mut self.fire_job,
                fetch_cars,
                dialog: &mut self.dialog,
                prepared: &mut self.prepared,
                lang: self.lang,
                earn: &mut earn,
                courier,
                events: &mut self.events,
            };
            self.scheduler.key(key, input, &mut host)
        };
        let consumed = result.as_ref().copied().unwrap_or(false);
        self.finish(c, result.map(|_| ()), earn, foot)?;
        Ok(consumed)
    }
    pub fn exchange_with_courier<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
    ) -> Result<bool, Error> {
        self.check(c.epoch)?;
        let Some(step) = self.passenger_step() else {
            return Ok(false);
        };
        let Some(plan) = self.scheduler.plan().filter(|p| p.pedestrian().is_some()) else {
            return Ok(false);
        };
        if !self
            .handoff
            .availability(step, plan, foot.game, c.ground, c.crowd, c.busy)?
            .near
        {
            return Ok(false);
        }
        let run = self
            .run
            .ok_or(Error::Invalid("active handoff run absent"))?;
        self.begin(c)?;
        let before = self.handoff.exchanged(step);
        let mut result = {
            let plan = self
                .scheduler
                .plan()
                .ok_or(Error::Invalid("active handoff plan absent"))?;
            self.handoff
                .exchange(run, step, plan, &mut c.handoff(foot.game), courier.carried)
        };
        if self.handoff.exchanged(step) != before {
            self.events.push(RuntimeEvent::Carry {
                carried: courier.carried.carried(),
                parcel: courier.carried.parcel(),
                back: courier.carried.back(),
            });
        }
        // E did not call Core: never copy/replay its preceding event batch.
        if let Err(error) = self.refresh(c, Some(foot))
            && result.is_ok()
        {
            result = Err(error);
        }
        self.last_error = result.as_ref().err().copied();
        if let Some(error) = self.last_error {
            self.fault = Some(error);
        }
        result
    }
    pub fn stop<G: Ground>(&mut self, c: &mut Context<'_, G>) -> Result<(), Error> {
        self.end(c, None, None, None, None, None)
    }
    pub fn stop_with_courier<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        courier: &mut Courier<'_>,
    ) -> Result<(), Error> {
        self.end(c, None, Some(courier), None, None, None)
    }
    pub fn stop_with_foot_courier<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
    ) -> Result<(), Error> {
        self.end(c, None, Some(courier), Some(foot), None, None)
    }
    pub fn interrupted<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        wasted: bool,
    ) -> Result<(), Error> {
        self.end(c, Some(wasted), None, None, None, None)
    }
    pub fn interrupted_with_courier<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        wasted: bool,
        courier: &mut Courier<'_>,
    ) -> Result<(), Error> {
        self.end(c, Some(wasted), Some(courier), None, None, None)
    }
    pub fn interrupted_with_foot_courier<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        wasted: bool,
        courier: &mut Courier<'_>,
        foot: Foot<'_>,
    ) -> Result<(), Error> {
        self.end(c, Some(wasted), Some(courier), Some(foot), None, None)
    }
    fn end<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        interrupted: Option<bool>,
        courier: Option<&mut Courier<'_>>,
        foot: Option<Foot<'_>>,
        tour_resources: Option<TourResources<'_>>,
        fetch_cars: Option<&dyn fetch::Cars>,
    ) -> Result<(), Error> {
        self.require_courier(courier.is_some())?;
        self.require_foot(foot.is_some())?;
        self.require_tour(tour_resources.is_some())?;
        self.require_fetch(fetch_cars.is_some()||c.cargo.fetch_ready())?;
        if self.handoff.owns() {
            let game = foot
                .ok_or(Error::Unready("actual handoff cleanup frame"))?
                .game;
            self.handoff.preflight_end(&mut c.handoff(game))?;
        }
        self.begin(c)?;
        let mut earn = None;
        let result = {
            let mut host = Adapter {
                hospitals:self.hospitals.as_ref().map(|h|&h.places),
                context: c,
                passenger: &mut self.passenger,
                handoff: &mut self.handoff,
                foot,
                foot_prepared: None,
                tour: &mut self.tour,
                tour_resources,
                fetch: &mut self.fetch,
            fire_job:&mut self.fire_job,
                fetch_cars,
                dialog: &mut self.dialog,
                prepared: &mut self.prepared,
                lang: self.lang,
                earn: &mut earn,
                courier,
                events: &mut self.events,
            };
            if let Some(wasted) = interrupted {
                self.scheduler.interrupted(&mut host, wasted)
            } else {
                self.scheduler.stop(&mut host)
            }
        };
        self.finish(c, result, earn, foot)
    }
    fn finish<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        mut result: Result<(), Error>,
        mut earn: Option<RuntimeEvent>,
        foot: Option<Foot<'_>>,
    ) -> Result<(), Error> {
        // Core Cargo occurs before Wallet.onEarn, even though its owned records
        // are borrowed after return. Insert the actual synchronous receipt at
        // that source boundary, not at the beginning of the copied event batch.
        for event in self.scheduler.events().copied() {
            if matches!(event, CoreEvent::Offered | CoreEvent::Started { .. }) {
                self.card_sequence = self.sequence;
            }
            if let CoreEvent::Started { run, .. } = event {
                self.run = Some(run);
            }
            if matches!(event, CoreEvent::BannerDone { .. })
                && let Some(e) = earn.take()
            {
                self.events.push(e)
            }
            if let Some(n) = hud::Note::from_event(&event) {
                self.note = Some(n)
            }
            self.events.push(RuntimeEvent::Core(event));
        }
        if earn.is_some() {
            result = Err(Error::Invalid(
                "earn receipt without source completion boundary",
            ))
        }
        if self.events.len() > MAX_EVENTS {
            result = Err(Error::Limit("mission runtime event bound"))
        }
        if result.is_ok()
            && self.scheduler.snapshot().state != State::On
            && self.passenger.reserved()
        {
            result = self.passenger.release(c.crowd);
        }
        if self.scheduler.snapshot().state != State::On {
            if result.is_ok() && self.handoff.owns() {
                result = self.handoff.release(c.crowd);
            }
            if result.is_ok() {
                self.tour.reset();
            }
            self.run = None;
        }
        if self.scheduler.snapshot().note_left <= 0. {
            self.note = None
        }
        if let Err(e) = self.refresh(c, foot)
            && result.is_ok()
        {
            result = Err(e)
        }
        self.last_error = result.err();
        if let Some(e) = self.last_error
            && (!matches!(e, Error::Unready(_))
                || self.scheduler.fault().is_some()
                || self.passenger.fault().is_some()
                || self.handoff.owns() && self.snapshot().state != State::On)
        {
            self.fault = Some(e)
        }
        result
    }
    fn refresh<G: Ground>(
        &mut self,
        c: &Context<'_, G>,
        foot: Option<Foot<'_>>,
    ) -> Result<(), Error> {
        let target = if self.plan().is_some_and(|p|p.family()==core::Family::Tram){self.scheduler.target().map(|p|[p.x,p.y])}else if self.plan().is_some_and(|p|p.family()==core::Family::Fire){self.fire_job.target().or_else(||self.plan().map(|p|[p.from().x,p.from().y]))}else if self
            .plan()
            .is_some_and(|p| matches!(p.family(), core::Family::Fetch | core::Family::Wreck))
        {
            self.fetch_target()
        } else if self.plan().is_some_and(|p| p.tour().is_some()) {
            let plan = self.plan().expect("actual Tour plan");
            match self.scheduler.active_step() {
                Some(core::MissionStep::Pass(_)) => self.scheduler.target().map(|p| [p.x, p.y]),
                Some(core::MissionStep::Passenger(step)) => {
                    self.passenger
                        .step_at_point(step, self.tour.at(plan.from()), c.crowd)?
                }
                Some(core::MissionStep::Fetch(_) | core::MissionStep::Wreck | core::MissionStep::PutOut | core::MissionStep::Lose | core::MissionStep::Serve) | None => None,
            }
        } else if let (Some(step), Some(plan)) = (self.passenger_step(), self.plan()) {
            if plan.family() == core::Family::Courier {
                let p = if step == PassengerStep::Pickup {
                    plan.from()
                } else {
                    plan.to()
                };
                Some([p.x, p.y])
            } else {
                self.passenger.step_at(step, plan, c.crowd)?
            }
        } else {
            None
        };
        let offer_busy = c.cargo.offer_busy().unwrap_or(c.busy);
        self.view = Some(View {
            me: c.me,
            car_speed: c.car.as_ref().map(|a| a.car.speed()),
            tram:c.cargo.tram().map(|t|t.vehicle),
            busy: offer_busy,
            handoff_blocked: c.busy,
            target,
            handoff: if let (Some(step), Some(plan)) = (self.passenger_step(), self.plan()) {
                if plan.pedestrian().is_some() {
                    let foot = foot.ok_or(Error::Unready("actual handoff frame"))?;
                    Some(
                        self.handoff
                            .availability(step, plan, foot.game, c.ground, c.crowd, c.busy)?,
                    )
                } else {
                    None
                }
            } else {
                None
            },
        });
        let s = self.snapshot();
        self.hud
            .rows(hud::Input {
                lang: self.lang,
                snapshot: &s,
                plan: self.scheduler.plan(),
                me: c.me,
                target,
                busy: offer_busy,
                note: self.note,
                handoff: prompt(self.view.and_then(|v| v.handoff)),
                fetch_marked: self.fetch.mark().is_some()||self.fire_job.mark.is_some(),
            })
            .map_err(ui)?;
        Ok(())
    }
    pub fn rows(&mut self) -> Result<&[String; hud::ROWS], Error> {
        let v = self
            .view
            .ok_or(Error::Unready("mission actual frame not sampled"))?;
        let s = self.snapshot();
        self.hud
            .rows(hud::Input {
                lang: self.lang,
                snapshot: &s,
                plan: self.scheduler.plan(),
                me: v.me,
                target: v.target,
                busy: v.busy,
                note: self.note,
                handoff: prompt(v.handoff),
                fetch_marked: self.fetch.mark().is_some()||self.fire_job.mark.is_some(),
            })
            .map_err(ui)
    }
    /// Main calls this before gameplay controls while a real dialog is active.
    /// Non-advancing keys are consumed too; no timer acknowledges the briefing.
    pub fn handle_dialog(&mut self, epoch: u64, key: dialog::Key) -> Result<bool, Error> {
        self.check(epoch)?;
        if !self.dialog.active() {
            return Ok(false);
        }
        self.sequence += 1;
        self.banner = None;
        self.awaiting = true;
        self.last_error = None;
        Ok(self.dialog.handle(key))
    }
    pub fn set_language(&mut self, epoch: u64, lang: Lang) -> Result<(), Error> {
        self.check(epoch)?;
        self.lang = lang;
        self.dialog.set_language(lang);
        Ok(())
    }
    /// Validate a presentation/body epoch change without importing saved data.
    /// The caller must complete source stop and observe/ack its last receipt.
    pub(crate) fn preflight_rebind_after_stop(
        &self,
        epoch: u64,
        next_epoch: u64,
    ) -> Result<(), Error> {
        self.check(epoch)?;
        if next_epoch <= epoch
            || self.snapshot().state != State::Idle
            || self.passenger.reserved()
            || self.handoff.owns()
            || self.fetch.mark().is_some()
            || self.dialog.active()
        {
            return Err(Error::Invalid(
                "mission epoch rebind requires complete source stop",
            ));
        }
        Ok(())
    }
    /// Host coordinates this with the existing progress projection. Unlike an
    /// import, it never replaces counters or the source scheduler/auto clocks.
    pub(crate) fn rebind_after_stop(
        &mut self,
        epoch: u64,
        next_epoch: u64,
    ) -> Result<Scope, Error> {
        self.preflight_rebind_after_stop(epoch, next_epoch)?;
        let scope = Scope(Arc::new(()));
        self.epoch = next_epoch;
        self.scope = scope.clone();
        self.sequence = 0;
        self.last_error = None;
        self.run = None;
        self.prepared = None;
        self.handoff = NativeMissionHandoff::new();
        self.tour.reset();
        self.fetch.reset();
        // Source stop has already cleared the target. Keep its actual sampled
        // view for an existing completion note until the next real frame; no
        // new player position or timer is invented at the reset boundary.
        Ok(scope)
    }
    /// Source stop+import on the same controller preserves askedIn/next clocks.
    /// New saved progress belongs to a fresh sealed projection scope, receipt0.
    pub fn replace_progress_after_stop(
        &mut self,
        epoch: u64,
        next_epoch: u64,
        progress: Progress,
    ) -> Result<(), Error> {
        if self.courier_done().is_some()
            || self.tour_done().is_some()
            || self.fetch_done().is_some()
        {
            return Err(Error::Unready(
                "Courier scope requires complete owned progress import",
            ));
        }
        self.replace_progress_impl(epoch, next_epoch, progress, None, None, None)
    }
    pub fn replace_progress_with_courier_after_stop(
        &mut self,
        epoch: u64,
        next_epoch: u64,
        progress: Progress,
        courier_done: Option<f64>,
    ) -> Result<(), Error> {
        if self.tour_done().is_some() || self.fetch_done().is_some() {
            return Err(Error::Unready(
                "Tour scope requires complete owned progress import",
            ));
        }
        self.replace_progress_impl(epoch, next_epoch, progress, courier_done, None, None)
    }
    pub fn replace_progress_with_activities_after_stop(
        &mut self,
        epoch: u64,
        next_epoch: u64,
        progress: Progress,
        courier_done: Option<f64>,
        tour_done: Option<f64>,
    ) -> Result<(), Error> {
        if self.fetch_done().is_some() {
            return Err(Error::Unready(
                "Fetch scope requires complete owned progress import",
            ));
        }
        self.replace_progress_impl(epoch, next_epoch, progress, courier_done, tour_done, None)
    }
    pub fn replace_progress_with_work_after_stop(
        &mut self,
        epoch: u64,
        next_epoch: u64,
        progress: Progress,
        courier_done: Option<f64>,
        tour_done: Option<f64>,
        fetch_done: Option<f64>,
    ) -> Result<(), Error> {
        self.replace_progress_impl(
            epoch,
            next_epoch,
            progress,
            courier_done,
            tour_done,
            fetch_done,
        )
    }
    fn replace_progress_impl(
        &mut self,
        epoch: u64,
        next_epoch: u64,
        progress: Progress,
        courier_done: Option<f64>,
        tour_done: Option<f64>,
        fetch_done: Option<f64>,
    ) -> Result<(), Error> {
        self.check(epoch)?;
        if fetch_done.is_some_and(|v| !v.is_finite() || v < 0.) {
            return Err(Error::Invalid("owned Fetch progress"));
        }
        if next_epoch < epoch
            || self.passenger.reserved()
            || self.handoff.owns()
            || self.fetch.mark().is_some()
            || self.dialog.active()
        {
            return Err(Error::Invalid(
                "mission import requires complete source stop",
            ));
        }
        if tour_done.is_some_and(|v| !v.is_finite() || v < 0.) {
            return Err(Error::Invalid("owned Tour progress"));
        }
        if courier_done.is_some_and(|v| !v.is_finite() || v < 0.) {
            return Err(Error::Invalid("owned courier progress"));
        }
        self.scheduler.replace_progress_after_stop(progress)?;
        self.scheduler
            .replace_classic_courier_after_stop(courier_done)?;
        self.scheduler.replace_tour_after_stop(tour_done)?;
        self.scheduler.replace_fetch_after_stop(fetch_done)?;
        self.epoch = next_epoch;
        self.scope = Scope(Arc::new(()));
        self.sequence = 0;
        self.banner = None;
        self.events.clear();
        self.awaiting = false;
        self.last_error = None;
        self.run = None;
        self.handoff = NativeMissionHandoff::new();
        self.tour.reset();
        self.fetch.reset();
        Ok(())
    }
    /// Whole scene replacement only, including a fused old source execution.
    /// Root must discard the old Crowd/World as the actual scene commits.
    pub fn abandon_epoch(&mut self, epoch: u64, crowd: &mut NativeCrowd) -> Result<(), Error> {
        if epoch != self.epoch {
            return Err(Error::Invalid("stale mission teardown epoch"));
        }
        if self.awaiting {
            return Err(Error::Unready(
                "mission receipt must precede epoch teardown",
            ));
        }
        self.passenger.reset_epoch(crowd)?;
        self.handoff.reset_epoch(crowd)?;
        self.tour.reset();
        self.fetch.reset();
        self.dialog = Default::default();
        self.prepared = None;
        self.view = None;
        self.fault = Some(Error::Faulted);
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        let s = self.snapshot();
        let p = self.progress();
        let state = match s.state {
            State::Idle => "idle",
            State::Offer => "offer",
            State::On => "on",
        };
        let plan = self.plan().map(|v| serde_json::json!({
            "from":{"name":v.from().name,"x":v.from().x,"y":v.from().y},
            "to":{"name":v.to().name,"x":v.to().x,"y":v.to().y},
            "pay":v.pay,"bonus":v.bonus,"pickup_limit":v.pickup_limit,"dropoff_limit":v.dropoff_limit,"dropoff_radius":v.dropoff_radius(),
            "recipe":if v.family()==core::Family::Getaway{"getaway"}else if v.family()==core::Family::Wreck{"wreck"}else if v.family()==core::Family::Fetch{"fetch"}else if v.tour().is_some(){"tour"}else if v.pedestrian().is_some(){"pedestrian"}else{"classic"},
            "sights":v.tour().map(|t|t.sights().map(|p|serde_json::json!({"name":p.name,"x":p.x,"y":p.y}))),
            "distance":v.pedestrian().map(|walk|walk.distance())
        }));
        let current_line = self
            .current_line()
            .map(|v| serde_json::json!({"who":v.who,"name":v.name,"text":v.text,"objective":v.objective}));
        serde_json::json!({"profile":"native_known_source_taxi_runtime","id":self.plan().map(|p|p.family().id()),"epoch":self.epoch,"sequence":self.sequence,"awaiting_receipt":self.awaiting,"state":state,"run":self.run,"step":s.step,"steps":s.steps,"left":s.left,"offer_left":s.offer_left,"away":s.away,"pay":s.pay,"cargo":s.cargo,"sure":s.sure,"note_left":s.note_left,"progress":{"done":p.done,"failed":p.failed,"earned":p.earned,"courier_done":self.courier_done(),"tour_done":self.tour_done(),"fetch_done":self.fetch_done(),"wreck_done":self.wreck_done(),"getaway_done":self.getaway_done(),"ambulance_done":self.ambulance_done(),"fire_done":self.fire_done(),"tram_done":self.tram_done()},"plan":plan,"ambulance_hospitals":self.hospitals.as_ref().map(|h|serde_json::json!({"count":h.items().len(),"bytes":h.retained_bytes(),"reserved":HOSPITAL_BYTES})),"target":self.target(),"demand":self.demand(),"me":self.view.map(|v|v.me),"car_speed":self.view.and_then(|v|v.car_speed),"tram_vehicle":self.view.and_then(|v|v.tram),"tram_shift":self.plan().and_then(Plan::tram).map(|t|serde_json::json!({"served":t.served,"open":t.open.is_some(),"next":t.target().map(|p|&p.name)})),"dialog":self.dialog.status(),"current_line":current_line,"passenger":self.passenger.status(),"handoff":self.view.and_then(|v|v.handoff),"handoff_owner":self.handoff.status(),"tour":self.tour.status(),"fetch":self.fetch.status(),"fire_job":self.fire_job.status(),"pass_ordinal":match self.scheduler.active_step(){Some(core::MissionStep::Pass(n))=>Some(n),_=>None},"events":self.events.iter().map(|e|format!("{e:?}")).collect::<Vec<_>>(),"fault":self.fault().map(error_status),"last_error":self.last_error.map(error_status)})
    }
}
fn error_status(e: Error) -> serde_json::Value {
    let (kind, reason) = match e {
        Error::Unready(v) => ("unready", Some(v)),
        Error::Invalid(v) => ("invalid", Some(v)),
        Error::Limit(v) => ("limit", Some(v)),
        Error::Faulted => ("faulted", None),
    };
    serde_json::json!({"kind":kind,"reason":reason})
}
struct Adapter<'a, 'b, 'c, G> {
    context: &'a mut Context<'b, G>,
    hospitals:Option<&'a Arc<Places>>,
    passenger: &'a mut NativeMissionPassenger,
    handoff: &'a mut NativeMissionHandoff,
    foot: Option<Foot<'a>>,
    foot_prepared: Option<crate::native_foot_courier::Prepared<'a, G>>,
    tour: &'a mut NativeMissionTour,
    tour_resources: Option<TourResources<'a>>,
    fetch: &'a mut NativeMissionFetch,
    fire_job:&'a mut crate::native_mission_fire::NativeMissionFire,
    fetch_cars: Option<&'a dyn fetch::Cars>,
    dialog: &'a mut dialog::State,
    prepared: &'a mut Option<dialog::Prepared>,
    lang: Lang,
    earn: &'a mut Option<RuntimeEvent>,
    courier: Option<&'a mut Courier<'c>>,
    events: &'a mut Vec<RuntimeEvent>,
}
impl<G> Adapter<'_, '_, '_, G> {
    fn carry(&mut self, colour: Option<BagColour>) -> Result<(), Error> {
        if self.events.len() == MAX_EVENTS {
            return Err(Error::Limit("actual carry output"));
        }
        let c = self
            .courier
            .as_mut()
            .ok_or(Error::Unready("shared carried owner"))?;
        c.carried.carry(colour);
        self.events.push(RuntimeEvent::Carry {
            carried: c.carried.carried(),
            parcel: c.carried.parcel(),
            back: c.carried.back(),
        });
        Ok(())
    }
}
impl<G: Ground> Host<Key> for Adapter<'_, '_, '_, G> {
    type Dialog = dialog::Lease;
    fn tram(&self)->Result<Option<sop_core::tram_mission::Observation<'_>>,Error>{Ok(self.context.cargo.tram())}
    fn places(&mut self) -> Result<Arc<Places>, Error> {
        Ok(self.context.places.clone())
    }
    fn hospitals(&mut self)->Result<Arc<Places>,Error>{self.hospitals.cloned().ok_or(Error::Unready("actual ambulance hospitals"))}
    fn rng(&mut self) -> Result<f64, Error> {
        let v = (self.context.random)();
        if v.is_finite() && (0. ..1.).contains(&v) {
            Ok(v)
        } else {
            Err(Error::Invalid("actual mission RNG"))
        }
    }
    fn pubs_standing(&mut self) -> Result<f64, Error> {
        self.courier
            .as_ref()
            .map(|c| c.pubs_standing)
            .ok_or(Error::Unready("actual source Standing for courier ask"))
    }
    fn classic_courier(&mut self) -> Result<(), Error> {
        let c = self
            .courier
            .as_ref()
            .ok_or(Error::Unready("classic courier inputs"))?;
        if !self.context.busy && c.mode == CourierMode::SourceFootEye && self.foot_prepared.is_none() {
            let foot = self
                .foot
                .ok_or(Error::Unready("Source pedestrian Eye courier handoff"))?;
            // Core invokes this family seam before changing its definition
            // turn. Missing owners must be refused here, before any RNG.
            self.foot_prepared = Some(crate::native_foot_courier::prepare(
                foot.navigation,
                foot.coverage,
                self.context.ground,
                foot.game,
            )?);
        }
        Ok(())
    }
    fn fetch_preflight(&mut self) -> Result<(), Error> {
        if self.fetch_cars.is_none()&&!self.context.cargo.fetch_ready(){return Err(Error::Unready("actual mission car provider"));}
        Ok(())
    }
    fn fetch_tick(
        &mut self,
        run: u64,
        step: core::FetchStep,
        plan: &Plan,
        _dt: f64,
    ) -> Result<core::FetchOutcome<Key>, Error> {
        if let Some(cars)=self.fetch_cars{
            self.fetch.tick(run,step,plan,self.context.me,self.context.ground,cars)
        }else{
            self.context.cargo.fetch_tick(self.fetch,run,step,plan,self.context.me,self.context.random)
        }
    }
    fn getaway_preflight(&mut self)->Result<(),Error>{if !self.context.cargo.wanted_ready(){return Err(Error::Unready("actual Getaway wanted owner"));} Ok(())}
    fn wanted(&mut self,stars:u8)->Result<(),Error>{self.context.cargo.request_wanted(stars)}
    fn police_lost(&mut self)->Result<bool,Error>{self.context.cargo.police_lost()}
    fn wreck_tick(&mut self, run: u64, plan: &Plan, dt: f64) -> Result<core::Outcome<Key>, Error> {
        Ok(match self.fetch_tick(run, core::FetchStep::Take, plan, dt)? {
            core::FetchOutcome::Pending => core::Outcome::Pending,
            core::FetchOutcome::Done { cargo: None, pay: None } => core::Outcome::Done { cargo: None },
            core::FetchOutcome::Done { .. } => return Err(Error::Invalid("Wreck has no cargo or damage-pay override")),
            core::FetchOutcome::Failed(failure) => core::Outcome::Failed(failure),
        })
    }
    fn fetch_end(&mut self, run: u64) -> Result<(), Error> {
        self.fetch.end(run)
    }
    fn tour_preflight(&mut self) -> Result<(), Error> {
        let resources = self
            .tour_resources
            .ok_or(Error::Unready("actual Tour sights"))?;
        if resources.sights.items().len() > sop_core::tour_mission::MAX_SIGHTS {
            return Err(Error::Limit("complete Tour sights"));
        }
        self.foot
            .ok_or(Error::Unready("actual Tour meeting navigation"))?;
        Ok(())
    }
    fn sights(&mut self) -> Result<Arc<Places>, Error> {
        Ok(self
            .tour_resources
            .ok_or(Error::Unready("actual Tour sights"))?
            .sights
            .clone())
    }
    fn courier_walk(&mut self) -> Result<Option<sop_core::foot_courier::Walk>, Error> {
        let courier = self
            .courier
            .as_ref()
            .ok_or(Error::Unready("actual Courier inputs"))?;
        if self.context.busy || courier.mode == CourierMode::Classic {
            return Ok(None);
        }
        self.foot_prepared
            .take()
            .ok_or(Error::Unready("foot Courier pre-key snapshot"))?
            .plan(self.context.random)
    }
    fn courier_outcome(
        &mut self,
        run: u64,
        step: PassengerStep,
        plan: &Plan,
    ) -> Result<Outcome<Key>, Error> {
        if plan.pedestrian().is_some() {
            let game = self
                .foot
                .ok_or(Error::Unready("actual handoff frame"))?
                .game;
            self.handoff
                .tick(run, step, plan, &mut self.context.handoff(game))
        } else {
            self.courier_tick(run, step, plan).map(|done| {
                if done {
                    Outcome::Done { cargo: None }
                } else {
                    Outcome::Pending
                }
            })
        }
    }
    fn courier_plan_end(
        &mut self,
        run: u64,
        step: PassengerStep,
        plan: &Plan,
    ) -> Result<(), Error> {
        if plan.pedestrian().is_none() {
            return self.courier_end(run, step);
        }
        let game = self
            .foot
            .ok_or(Error::Unready("actual handoff cleanup frame"))?
            .game;
        let courier = self
            .courier
            .as_mut()
            .ok_or(Error::Unready("shared parcel owner"))?;
        let callback = step == PassengerStep::Pickup && self.handoff.exchanged(step);
        let before = *courier.carried;
        let result =
            self.handoff
                .end_step(run, step, &mut self.context.handoff(game), courier.carried);
        if (result.is_ok() && callback) || *courier.carried != before {
            self.events.push(RuntimeEvent::Carry {
                carried: courier.carried.carried(),
                parcel: courier.carried.parcel(),
                back: courier.carried.back(),
            });
        }
        result
    }
    fn courier_tick(&mut self, _run: u64, step: PassengerStep, plan: &Plan) -> Result<bool, Error> {
        let spot = if step == PassengerStep::Pickup {
            plan.from()
        } else {
            plan.to()
        };
        if !core::courier_go_to(
            self.context.me,
            spot,
            self.context.car.as_ref().map(|a| a.car.speed()),
        )? {
            return Ok(false);
        }
        self.carry((step == PassengerStep::Pickup).then_some(BagColour::Parcel))?;
        Ok(true)
    }
    fn courier_end(&mut self, _run: u64, step: PassengerStep) -> Result<(), Error> {
        if step == PassengerStep::Pickup {
            self.carry(None)?;
        }
        Ok(())
    }
    fn preflight_accept(&mut self, plan: &Plan, briefing: bool) -> Result<(), Error> {
        self.dialog.preflight_play().map_err(ui)?;
        let prepared = dialog::Prepared::job_text(plan, self.lang).map_err(ui)?;
        if plan.family() == core::Family::Courier {
            // The private recipe survives later view/vehicle changes.
            self.courier
                .as_mut()
                .ok_or(Error::Unready("shared carried owner"))?
                .ready
                .preflight(BagColour::Parcel)?;
            if plan.pedestrian().is_some() {
                let game = self
                    .foot
                    .ok_or(Error::Unready("actual handoff admission frame"))?
                    .game;
                self.handoff
                    .reserve(plan, &mut self.context.handoff(game))?;
            }
            *self.prepared = briefing.then_some(prepared);
            return Ok(());
        }
        if plan.family()==core::Family::Fire{self.fire_preflight()?;*self.prepared=briefing.then_some(prepared);return Ok(());}
        if plan.family() == core::Family::Tram {
            // Direct launches may start on foot. Ordinary offers still need a cab.
            if let Some(tram) = self.tram()? {
                tram.validate()?;
            } else if plan.tram().is_none_or(|serve| serve.bound()) {
                return Err(Error::Unready("actual driven tram"));
            }
            *self.prepared = briefing.then_some(prepared);
            return Ok(());
        }
        if matches!(plan.family(), core::Family::Fetch | core::Family::Wreck) {
            self.fetch_preflight()?;
            *self.prepared = briefing.then_some(prepared);
            return Ok(());
        }
        if plan.family()==core::Family::Getaway {self.getaway_preflight()?;}
        // No actor/lease mutation until all cold UI and actual obligations pass.
        let protected = self.context.protected_ejections?;
        *self.prepared = briefing.then_some(prepared);
        self.passenger.reserve(
            self.context.crowd,
            self.context.graph,
            protected,
            self.context.render,
        )
    }
    fn fire_preflight(&mut self)->Result<(),Error>{if self.fire_job.credit.is_some()&&self.context.cargo.fire_ready(){Ok(())}else{Err(Error::Unready("actual Fire call effects/resources"))}}
    fn fire_tick(&mut self,run:u64,plan:&Plan,_dt:f64)->Result<core::FireOutcome,Error>{self.context.cargo.fire_tick(self.fire_job,run,plan,self.context.me,self.context.random)}
    fn fire_end(&mut self,run:u64)->Result<(),Error>{self.context.cargo.fire_end(self.fire_job,run)}
    fn cargo_burnt(&mut self, key: Key) -> Result<bool, Error> {
        self.context.cargo.burnt(key)
    }
    fn begin_dialog(
        &mut self,
        run: u64,
        plan: &Plan,
        lines: &[&str],
    ) -> Result<Self::Dialog, Error> {
        if lines != plan.briefing() {
            return Err(Error::Invalid("foreign source briefing"));
        }
        let prepared = self
            .prepared
            .take()
            .ok_or(Error::Unready("source briefing text not prepared"))?
            .bind_run(run)
            .map_err(ui)?;
        self.dialog.play(prepared).map_err(ui)
    }
    fn dialog_finished(&mut self, d: &Self::Dialog) -> Result<bool, Error> {
        Ok(self.dialog.completion(d).map_err(ui)? != dialog::Completion::Pending)
    }
    fn end_dialog(&mut self, d: Self::Dialog) -> Result<(), Error> {
        self.dialog.end(d).map_err(ui)?;
        Ok(())
    }
    fn passenger_tick(
        &mut self,
        run: u64,
        step: PassengerStep,
        plan: &Plan,
        cargo: Option<Key>,
        dt: f64,
    ) -> Result<Outcome<Key>, Error> {
        if plan.tour().is_some() {
            let foot = self
                .foot
                .ok_or(Error::Unready("actual Tour meeting navigation"))?;
            let at = match self.tour.meeting(
                run,
                plan,
                self.context.me,
                foot.navigation,
                foot.coverage,
                self.context.ground,
            ) {
                Ok(at) => at,
                Err(Error::Unready(_)) => return Ok(Outcome::Pending),
                Err(e) => return Err(e),
            };
            return self
                .passenger
                .tick_at(run, step, at, cargo, dt, &mut self.context.passenger());
        }
        self.passenger
            .tick(run, step, plan, cargo, dt, &mut self.context.passenger())
    }
    fn passenger_end(&mut self, run: u64, step: PassengerStep) -> Result<(), Error> {
        self.passenger
            .end_step(run, step, &mut self.context.passenger())
    }
    fn on_earn(&mut self, w: &Wallet, e: MoneyEvent<'_>, p: Progress) {
        *self.earn = Some(RuntimeEvent::Earn {
            amount: e.amount,
            balance: w.balance,
            progress_before: p,
        })
    }
}

#[cfg(test)]
#[path="native_mission_runtime_ambulance_tests.rs"]
mod ambulance_tests;
