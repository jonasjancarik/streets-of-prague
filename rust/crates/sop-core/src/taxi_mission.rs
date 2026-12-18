//! Source missions.ts scheduler over genuine job hosts. This is not a passenger/booking
//! implementation. A real host must supply dialog and passenger step consumers;
//! their absence is Unready, never a successful imaginary passenger.
use crate::{
    interaction::distance,
    money::{MoneyEvent, Wallet, js_round},
};
use std::{mem::size_of, sync::Arc};

pub const MAX_PLACES: usize = 4096;
pub const MAX_SNAPSHOT_BYTES: usize = 1024 * 1024 - 16 * 1024;
pub const MAX_WORK: usize = 100_000;
const MAX_EVENTS: usize = 16;
pub const TITLE: &str = "Taxi fare";
pub const OFFER: &str = "Someone at {from} wants a ride to {to}.";
pub const CONTACT: (&str, &str) = ("driver", "Taxi dispatch");
pub const BRIEFING: [&str; 2] = [
    "So you’ve got one of our cars. Fine. Then you drive for us.",
    "Pick the fare up at {from} and take them to {to}. What the meter says is yours. Most of it.",
];
pub const COURIER_BRIEFING: [&str; 2] = [
    "New here? Doesn’t matter. Fofr delivers anything, anywhere, and nobody asks how.",
    "Pick the parcel up at {from} and get it to {to}. On foot, by bike, by car: your business. Late is ours.",
];
pub const FOOT_COURIER_BRIEFING: [&str; 1] =
    ["The green arrow marks the sender. Once you have the parcel, follow it to the recipient."];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Tram,
    Taxi,
    Ambulance,
    Fire,
    Courier,
    Tour,
    Fetch,
    Wreck,
    Getaway,
}
impl Family {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Tram => "tram",
            Self::Taxi => "taxi",
            Self::Ambulance => "ambulance",
            Self::Fire => "fire",
            Self::Courier => "courier",
            Self::Tour => "tour",
            Self::Fetch => "fetch",
            Self::Wreck => "wreck",
            Self::Getaway => "getaway",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Unready(&'static str),
    Invalid(&'static str),
    Limit(&'static str),
    Faulted,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Debug)]
pub struct Place {
    pub name: String,
    pub x: f64,
    pub y: f64,
}
#[derive(Debug)]
pub struct Places {
    items: Vec<Place>,
    bytes: usize,
}
impl Places {
    /// Complete ordered source places, not a truncated local approximation.
    pub fn new(items: Vec<Place>) -> Result<Arc<Self>, Error> {
        if items.len() > MAX_PLACES {
            return Err(Error::Limit("complete places count"));
        }
        let mut bytes = size_of::<Self>() + 64;
        bytes = bytes
            .checked_add(
                items
                    .capacity()
                    .checked_mul(size_of::<Place>())
                    .ok_or(Error::Limit("places capacity"))?,
            )
            .ok_or(Error::Limit("places bytes"))?;
        for p in &items {
            if !point([p.x, p.y]) {
                return Err(Error::Invalid("place coordinates"));
            }
            bytes = bytes
                .checked_add(p.name.capacity())
                .ok_or(Error::Limit("place names"))?;
        }
        if bytes > MAX_SNAPSHOT_BYTES {
            return Err(Error::Limit("complete places bytes"));
        }
        Ok(Arc::new(Self { items, bytes }))
    }
    pub fn items(&self) -> &[Place] {
        &self.items
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vehicle {
    Taxi,
    Fire,
    Ambulance,
    Tram,
}
#[derive(Clone, Copy, Debug)]
pub struct Car<K> {
    pub key: K,
}
#[derive(Clone, Copy, Debug)]
pub struct Input<K> {
    pub me: [f64; 2],
    pub vehicle: Option<Vehicle>,
    pub car: Option<Car<K>>,
    pub busy: bool,
    pub allowed: bool,
}
#[derive(Clone, Debug)]
pub(crate) struct Selected {
    places: Arc<Places>,
    index: usize,
}
impl Selected {
    pub(crate) fn get(&self) -> &Place {
        &self.places.items[self.index]
    }
    pub(crate) fn places_bytes(&self) -> usize {
        self.places.retained_bytes()
    }
}
#[derive(Debug)]
enum Recipe {
    Tram { anchor: Place, serve: crate::tram_mission::Serve },
    Places { from: Selected, to: Selected },
    Pedestrian(crate::foot_courier::Walk),
    Tour(crate::tour_mission::TourPlan),
}
#[derive(Debug)]
pub struct Plan {
    family: Family,
    recipe: Recipe,
    pub pay: f64,
    pub bonus: f64,
    pub pickup_limit: f64,
    pub dropoff_limit: f64,
}
impl Plan {
    pub fn family(&self) -> Family {
        self.family
    }
    pub const fn required_vehicle(&self)->Option<Vehicle>{match self.family{Family::Tram=>Some(Vehicle::Tram),Family::Taxi=>Some(Vehicle::Taxi),Family::Ambulance=>Some(Vehicle::Ambulance),Family::Fire=>Some(Vehicle::Fire),_=>None}}
    pub fn dropoff_radius(&self)->f64{if self.family==Family::Ambulance{30.}else{14.}}
    pub fn from(&self) -> &Place {
        match &self.recipe {
            Recipe::Tram { anchor,.. } => anchor,
            Recipe::Places { from, .. } => from.get(),
            Recipe::Pedestrian(w) => w.sender(),
            Recipe::Tour(t) => t.from(),
        }
    }
    pub fn to(&self) -> &Place {
        match &self.recipe {
            Recipe::Tram { anchor,.. } => anchor,
            Recipe::Places { to, .. } => to.get(),
            Recipe::Pedestrian(w) => w.recipient(),
            Recipe::Tour(t) => t.from(),
        }
    }
    pub fn pedestrian(&self) -> Option<&crate::foot_courier::Walk> {
        match &self.recipe {
            Recipe::Pedestrian(w) => Some(w),
            _ => None,
        }
    }
    pub fn tour(&self) -> Option<&crate::tour_mission::TourPlan> {
        match &self.recipe {
            Recipe::Tour(t) => Some(t),
            _ => None,
        }
    }
    pub fn tram(&self)->Option<&crate::tram_mission::Serve>{match &self.recipe{Recipe::Tram{serve,..}=>Some(serve),_=>None}}
    pub fn step_count(&self) -> usize {
        if self.family==Family::Getaway {3}else if matches!(self.family,Family::Wreck|Family::Fire|Family::Tram) {1}else if self.tour().is_some() { 5 } else { 2 }
    }
    pub fn step(&self, index: usize) -> Option<MissionStep> {
        if self.family==Family::Tram{return (index==0).then_some(MissionStep::Serve);}
        if self.family==Family::Getaway { return match index { 0=>Some(MissionStep::Passenger(PassengerStep::Pickup)), 1=>Some(MissionStep::Lose), 2=>Some(MissionStep::Passenger(PassengerStep::Dropoff)), _=>None }; }
        if self.family==Family::Fire{return (index==0).then_some(MissionStep::PutOut);}
        if self.family==Family::Wreck{return (index==0).then_some(MissionStep::Wreck);}
        if self.tour().is_some() {
            match index {
                0 => Some(MissionStep::Passenger(PassengerStep::Pickup)),
                1..=3 => Some(MissionStep::Pass(index)),
                4 => Some(MissionStep::Passenger(PassengerStep::Dropoff)),
                _ => None,
            }
        } else if self.family == Family::Fetch {
            match index {
                0 => Some(MissionStep::Fetch(FetchStep::Take)),
                1 => Some(MissionStep::Fetch(FetchStep::Bring)),
                _ => None,
            }
        } else {
            match index {
                0 => Some(MissionStep::Passenger(PassengerStep::Pickup)),
                1 => Some(MissionStep::Passenger(PassengerStep::Dropoff)),
                _ => None,
            }
        }
    }
    pub fn at(&self, index: usize) -> Option<&Place> {
        match self.step(index)? {
            MissionStep::Passenger(PassengerStep::Pickup) => Some(self.from()),
            MissionStep::Passenger(PassengerStep::Dropoff) => Some(self.to()),
            MissionStep::Pass(n) => Some(self.tour()?.sights()[n - 1]),
            MissionStep::Fetch(FetchStep::Take) => Some(self.from()),
            MissionStep::Fetch(FetchStep::Bring) => Some(self.to()),
            MissionStep::Wreck|MissionStep::PutOut=>Some(self.from()),
            MissionStep::Lose=>None,
            MissionStep::Serve=>self.tram()?.target(),
        }
    }
    pub fn briefing(&self) -> &[&str] {
        match (self.family, self.pedestrian().is_some()) {
            (Family::Tram,_)=>&crate::tram_mission::BRIEFING,
            (Family::Taxi, _) => &BRIEFING,
            (Family::Ambulance,_)=>&crate::ambulance_mission::BRIEFING,
            (Family::Fire,_)=>&crate::fire_mission::BRIEFING,
            (Family::Courier, false) => &COURIER_BRIEFING,
            (Family::Courier, true) => &FOOT_COURIER_BRIEFING,
            (Family::Tour, _) => &crate::tour_mission::BRIEFING,
            (Family::Fetch, _) => &crate::fetch_mission::BRIEFING,
            (Family::Wreck,_)=>&crate::wreck_mission::BRIEFING,
            (Family::Getaway,_)=>&["Bit of a misunderstanding at the bar. The police didn’t see the funny side.","Pick me up at {from}. They’ll be on us straight away: lose them, then drop me at {to}. Not before."],
        }
    }
    pub fn retained_bytes(&self) -> usize {
        match &self.recipe {
            Recipe::Tram {anchor,serve}=>anchor.name.capacity()+serve.retained_bytes(),
            Recipe::Places { from, to } => from.places.bytes + to.places.bytes,
            Recipe::Pedestrian(w) => w.retained_bytes(),
            Recipe::Tour(t) => t.retained_bytes(),
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Progress {
    pub done: f64,
    pub failed: f64,
    pub earned: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassengerStep {
    Pickup,
    Dropoff,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchStep {
    Take,
    Bring,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FetchOutcome<K> {
    Pending,
    Done { cargo: Option<K>, pay: Option<f64> },
    Failed(Failure),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionStep {
    Serve,
    Passenger(PassengerStep),
    Pass(usize),
    Fetch(FetchStep),
    Wreck,
    PutOut,
    Lose,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    PassengerKnocked,
    HandoffInterrupted,
    CarWreck,
    FireExploded,
    Away,
    Timeout,
    Wasted,
    Busted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome<K> {
    Pending,
    Done { cargo: Option<K> },
    Failed(Failure),
}
/// No default implementations: production acceptance requires actual consumers.
/// Passenger methods must implement source pickUp/dropOff using the same real
/// Crowd/Car owners. They must not move/board a second player or invent actors.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FireOutcome {Pending,Arrived,Done,Failed(Failure)}
pub trait Host<K: Copy + Eq> {
    type Dialog;
    fn tram(&self)->Result<Option<crate::tram_mission::Observation<'_>>,Error>{Ok(None)}
    fn fire_preflight(&mut self)->Result<(),Error>{Err(Error::Unready("actual Fire job owner"))}
    fn fire_tick(&mut self,_run:u64,_plan:&Plan,_dt:f64)->Result<FireOutcome,Error>{Err(Error::Unready("actual Fire job target"))}
    fn fire_end(&mut self,_run:u64)->Result<(),Error>{Err(Error::Unready("actual Fire job cleanup"))}
    fn places(&mut self) -> Result<Arc<Places>, Error>;
    /// Complete ordered in-map Source hospital catalogue; empty enables the genuine fallback.
    fn hospitals(&mut self)->Result<Arc<Places>,Error>{Err(Error::Unready("actual ambulance hospitals"))}
    fn rng(&mut self) -> Result<f64, Error>;
    /// Actual Source Standing used only for the no-needs definition order.
    fn pubs_standing(&mut self) -> Result<f64, Error> {
        Err(Error::Unready("no-needs job standing"))
    }
    /// Preflight the genuine requested Courier branch. Legacy hosts authorize
    /// only classic here; native Foot Eye must prove its real required inputs.
    fn classic_courier(&mut self) -> Result<(), Error> {
        Err(Error::Unready("classic courier input"))
    }
    /// Full ordered source sightings and required native consumers, before turn
    /// mutation. Legacy hosts remain explicitly Tour-closed.
    fn tour_preflight(&mut self) -> Result<(), Error> {
        Err(Error::Unready("Tour inputs and consumers"))
    }
    /// Existing real body/mark/cargo provider and actual required consumers.
    /// Legacy hosts remain Fetch-closed before ordinary turn/RNG mutation.
    fn getaway_preflight(&mut self)->Result<(),Error>{Err(Error::Unready("Getaway actual police owner"))}
    fn wanted(&mut self,_stars:u8)->Result<(),Error>{Err(Error::Unready("Getaway wanted owner"))}
    fn police_lost(&mut self)->Result<bool,Error>{Err(Error::Unready("Getaway actual stars"))}
    fn wreck_preflight(&mut self)->Result<(),Error>{self.fetch_preflight()}
    fn wreck_tick(&mut self,_run:u64,_plan:&Plan,_dt:f64)->Result<Outcome<K>,Error>{Err(Error::Unready("Wreck actual car provider"))}
    fn fetch_preflight(&mut self) -> Result<(), Error> {
        Err(Error::Unready("Fetch actual body provider"))
    }
    fn fetch_tick(
        &mut self,
        _run: u64,
        _step: FetchStep,
        _plan: &Plan,
        _dt: f64,
    ) -> Result<FetchOutcome<K>, Error> {
        Err(Error::Unready("Fetch actual body provider"))
    }
    /// Clear only mission mark/protection. Source never deletes the delivered car.
    fn fetch_end(&mut self, _run: u64) -> Result<(), Error> {
        Err(Error::Unready("Fetch mark cleanup"))
    }
    fn sights(&mut self) -> Result<Arc<Places>, Error> {
        Err(Error::Unready("actual Tour sights"))
    }
    /// Legacy classic-only hosts preserve their explicit omitted foot branch.
    /// A native Foot host must override this with the actual planner: unavailable
    /// inputs are Err, while a genuine complete null preserves Source fallback.
    fn courier_walk(&mut self) -> Result<Option<crate::foot_courier::Walk>, Error> {
        Ok(None)
    }
    fn courier_tick(
        &mut self,
        _run: u64,
        _step: PassengerStep,
        _plan: &Plan,
    ) -> Result<bool, Error> {
        Err(Error::Unready("courier carry consumer"))
    }
    fn courier_end(&mut self, _run: u64, _step: PassengerStep) -> Result<(), Error> {
        Err(Error::Unready("courier carry cleanup"))
    }
    fn courier_outcome(
        &mut self,
        run: u64,
        step: PassengerStep,
        plan: &Plan,
    ) -> Result<Outcome<K>, Error> {
        self.courier_tick(run, step, plan).map(|done| {
            if done {
                Outcome::Done { cargo: None }
            } else {
                Outcome::Pending
            }
        })
    }
    fn courier_plan_end(
        &mut self,
        run: u64,
        step: PassengerStep,
        _plan: &Plan,
    ) -> Result<(), Error> {
        self.courier_end(run, step)
    }
    /// Prove dialog/passenger/reward consumers before accepting/mutating a run.
    fn preflight_accept(&mut self, plan: &Plan, briefing: bool) -> Result<(), Error>;
    fn cargo_burnt(&mut self, key: K) -> Result<bool, Error>;
    /// Actual source lines with plan variables, not a timer or inferred text.
    fn begin_dialog(
        &mut self,
        run: u64,
        plan: &Plan,
        lines: &[&str],
    ) -> Result<Self::Dialog, Error>;
    fn dialog_finished(&mut self, dialog: &Self::Dialog) -> Result<bool, Error>;
    /// Equivalent to talk.end: cancel only if still pending/active.
    fn end_dialog(&mut self, dialog: Self::Dialog) -> Result<(), Error>;
    fn passenger_tick(
        &mut self,
        run: u64,
        step: PassengerStep,
        plan: &Plan,
        cargo: Option<K>,
        dt: f64,
    ) -> Result<Outcome<K>, Error>;
    /// Called in source step order on stop, for every begun passenger step.
    fn passenger_end(&mut self, run: u64, step: PassengerStep) -> Result<(), Error>;
    /// Source Wallet.onEarn observes already-mutated wallet BEFORE job progress.
    fn on_earn(&mut self, wallet: &Wallet, event: MoneyEvent<'_>, progress_before: Progress);
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event<K> {
    TramBegun,
    TramDone {paid:f64},
    Offered,
    OfferCleared,
    Started { run: u64, briefing: bool },
    StepBegun(PassengerStep),
    PassBegun { ordinal: usize },
    FetchBegun(FetchStep),
    WreckBegun,
    FireBegun,
    EscapeBegun { stars:u8 },
    Cargo(Option<K>),
    NoWork,
    GiveUpWarning,
    GaveUp,
    Failed(Failure),
    BannerFailed(Failure),
    BannerDone { paid: f64 },
    Done { paid: f64, taxi_rep: f64 },
    CourierDone { paid: f64, courier_rep: f64 },
    AmbulanceDone { paid:f64 },
    FireDone { paid:f64 },
    TourDone { paid: f64, taxi_rep: f64 },
    FetchDone { paid: f64, pubs_rep: f64 },
    WreckDone { paid:f64,pubs_rep:f64 },
    GetawayDone { paid:f64,pubs_rep:f64 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    J,
    K,
    /// Source main.ts direct launch. Does not advance the J/K offer rotation.
    Start(Family),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Offer,
    On,
}
#[derive(Clone, Copy, Debug)]
pub struct Snapshot<K> {
    pub state: State,
    pub offer_left: Option<f64>,
    pub step: Option<usize>,
    pub steps: usize,
    pub left: Option<f64>,
    pub away: f64,
    pub pay: f64,
    pub cargo: Option<K>,
    pub sure: f64,
    pub note_left: f64,
}
struct Run<K, D> {
    id: u64,
    plan: Plan,
    briefing: bool,
    dialog: Option<D>,
    step: usize,
    cargo: Option<K>,
    away: f64,
    left: Option<f64>,
    limit: f64,
    spare: [f64; 2],
    spare_len: usize,
}
pub struct TaxiMission<K: Copy + Eq, D> {
    pub auto: bool,
    free: f64,
    first_free_job: Option<bool>,
    progress: Progress,
    offer: Option<(Plan, f64)>,
    run: Option<Run<K, D>>,
    was_in: Option<Vehicle>,
    in_for: f64,
    asked_in: bool,
    next: Option<(Family,f64)>,
    sure: f64,
    note_left: f64,
    serial: u64,
    events: [Option<Event<K>>; MAX_EVENTS],
    event_len: usize,
    fault: Option<Error>,
    ambulance_done:Option<f64>,
    fire_done:Option<f64>,
    tram_done:Option<f64>,
    courier_done: Option<f64>,
    tour_done: Option<f64>,
    fetch_done: Option<f64>,
    wreck_done:Option<f64>,
    getaway_done:Option<f64>,
    turn: u64,
}
fn point(p: [f64; 2]) -> bool {
    p.into_iter()
        .all(|v| v.is_finite() && v.abs() <= 10_000_000.)
}
impl<K: Copy + Eq, D> TaxiMission<K, D> {
    pub fn new(progress: Progress) -> Result<Self, Error> {
        if size_of::<Self>() > 32 * 1024 {
            return Err(Error::Limit("mission key/dialog representation"));
        }
        // save.ts accepts signed finite progress. New job payments remain nonnegative.
        if [progress.done, progress.failed, progress.earned]
            .into_iter()
            .any(|v| !v.is_finite())
        {
            return Err(Error::Invalid("job progress"));
        }
        Ok(Self {
            auto: true,
            free: 0.,
            first_free_job: None,
            progress,
            offer: None,
            run: None,
            was_in: None,
            in_for: 0.,
            asked_in: false,
            next: None,
            sure: 0.,
            note_left: 0.,
            serial: 0,
            events: [None; MAX_EVENTS],
            event_len: 0,
            fault: None,
            ambulance_done:None,
            fire_done:None,
            tram_done:None,
            courier_done: None,
            tour_done: None,
            fetch_done: None,
            wreck_done:None,
            getaway_done:None,
            turn: 0,
        })
    }
    pub fn progress(&self) -> Progress {
        self.progress
    }
    /// Add manual classic Courier to this SAME source scheduler. Legacy new()
    /// stays Taxi-only. Unprompted offers require separate genuine stars/full
    /// source-counter input, and are not enabled by this bounded capability.
    pub fn enable_classic_courier_after_stop(&mut self, done: f64) -> Result<(), Error> {
        self.replace_classic_courier_after_stop(Some(done))
    }
    /// Actual imported capability: None keeps an unsupported unowned raw
    /// Courier counter outside the native scope, without inventing zero or
    /// reconstructing Source's asked-in/next/definition-turn clocks.
    pub fn replace_classic_courier_after_stop(&mut self, done: Option<f64>) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        if self.plan().is_some() || done.is_some_and(|done| !done.is_finite()) {
            return Err(Error::Invalid(
                "courier enable requires stopped valid progress",
            ));
        }
        self.courier_done = done;
        Ok(())
    }
    pub fn replace_ambulance_after_stop(&mut self,done:Option<f64>)->Result<(),Error>{
        if self.fault.is_some(){return Err(Error::Faulted);}
        if self.plan().is_some()||done.is_some_and(|v|!v.is_finite()){return Err(Error::Invalid("Ambulance seed requires stopped valid progress"));}
        self.ambulance_done=done;Ok(())
    }
    pub fn ambulance_done(&self)->Option<f64>{self.ambulance_done}
    pub fn replace_fire_after_stop(&mut self,done:Option<f64>)->Result<(),Error>{if self.plan().is_some()||done.is_some_and(|v|!v.is_finite()){return Err(Error::Invalid("Fire seed requires stopped valid progress"));}self.fire_done=done;Ok(())}
    pub fn fire_done(&self)->Option<f64>{self.fire_done}
    pub fn tram_done(&self)->Option<f64>{self.tram_done}
    pub fn replace_tram_after_stop(&mut self,done:Option<f64>)->Result<(),Error>{if self.plan().is_some()||done.is_some_and(|v|!v.is_finite()){return Err(Error::Invalid("Tram seed requires stopped valid progress"));}self.tram_done=done;Ok(())}
    pub fn courier_done(&self) -> Option<f64> {
        self.courier_done
    }
    pub fn replace_tour_after_stop(&mut self, done: Option<f64>) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        if self.plan().is_some() || done.is_some_and(|v| !v.is_finite()) {
            return Err(Error::Invalid(
                "Tour enable requires stopped valid progress",
            ));
        }
        self.tour_done = done;
        Ok(())
    }
    pub fn tour_done(&self) -> Option<f64> {
        self.tour_done
    }
    pub fn replace_fetch_after_stop(&mut self, done: Option<f64>) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        if self.plan().is_some() || done.is_some_and(|v| !v.is_finite()) {
            return Err(Error::Invalid(
                "Fetch enable requires stopped valid progress",
            ));
        }
        self.fetch_done = done;
        Ok(())
    }
    pub fn fetch_done(&self) -> Option<f64> {
        self.fetch_done
    }
    pub fn replace_wreck_after_stop(&mut self, done: Option<f64>) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        if self.plan().is_some() || done.is_some_and(|v| !v.is_finite()) {
            return Err(Error::Invalid(
                "Wreck enable requires stopped valid progress",
            ));
        }
        self.wreck_done = done;
        Ok(())
    }
    pub fn replace_getaway_after_stop(&mut self, done:Option<f64>)->Result<(),Error>{
        if self.fault.is_some(){return Err(Error::Faulted);}
        if self.plan().is_some()||done.is_some_and(|v|!v.is_finite()){return Err(Error::Invalid("Getaway seed requires stopped valid progress"));}
        self.getaway_done=done; Ok(())
    }
    pub fn getaway_done(&self)->Option<f64>{self.getaway_done}
    pub fn wreck_done(&self) -> Option<f64> {
        self.wreck_done
    }
    fn done_for(&self, family: Family) -> f64 {
        match family {
            Family::Tram=>self.tram_done.unwrap_or(0.),
            Family::Taxi => self.progress.done,
            Family::Ambulance=>self.ambulance_done.unwrap_or(0.),
            Family::Fire=>self.fire_done.unwrap_or(0.),
            Family::Courier => self.courier_done.expect("admitted courier family"),
            Family::Tour => self.tour_done.expect("admitted Tour family"),
            Family::Fetch => self.fetch_done.expect("admitted Fetch family"),
            Family::Wreck=>self.wreck_done.expect("admitted Wreck family"),
            Family::Getaway=>self.getaway_done.expect("admitted Getaway family"),
        }
    }
    /// Source resume calls stop(), then replaces saved progress on the existing
    /// Missions owner. It does NOT reset wasIn/askedIn/next or persist a run.
    pub fn replace_progress_after_stop(&mut self, progress: Progress) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        if self.run.is_some() || self.offer.is_some() {
            return Err(Error::Invalid("progress replacement requires source stop"));
        }
        if [progress.done, progress.failed, progress.earned]
            .into_iter()
            .any(|v| !v.is_finite())
        {
            return Err(Error::Invalid("job progress"));
        }
        self.progress = progress;
        Ok(())
    }
    /// None while wanted or outside a host with actual mission history.
    pub fn set_free_job_context(&mut self, first: Option<bool>) {
        self.first_free_job = first;
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
    }
    pub fn events(&self) -> impl Iterator<Item = &Event<K>> {
        self.events[..self.event_len].iter().flatten()
    }
    pub fn plan(&self) -> Option<&Plan> {
        self.run
            .as_ref()
            .map(|r| &r.plan)
            .or_else(|| self.offer.as_ref().map(|v| &v.0))
    }
    pub fn snapshot(&self) -> Snapshot<K> {
        let r = self.run.as_ref();
        Snapshot {
            state: if r.is_some() {
                State::On
            } else if self.offer.is_some() {
                State::Offer
            } else {
                State::Idle
            },
            offer_left: self.offer.as_ref().map(|v| v.1),
            step: r.map(|v| v.step),
            steps: r.map_or(0, |v| v.plan.step_count() + usize::from(v.briefing)),
            left: r.and_then(|v| v.left),
            away: r.map_or(0., |v| v.away),
            pay: r.map_or_else(
                || self.offer.as_ref().map_or(0., |v| v.0.pay),
                |v| v.plan.pay,
            ),
            cargo: r.and_then(|v| v.cargo),
            sure: self.sure,
            note_left: self.note_left,
        }
    }
    pub fn active_step(&self) -> Option<MissionStep> {
        let r = self.run.as_ref()?;
        r.plan.step(r.step.checked_sub(usize::from(r.briefing))?)
    }
    pub fn target(&self) -> Option<&Place> {
        let r = self.run.as_ref()?;
        r.plan.at(r.step.checked_sub(usize::from(r.briefing))?)
    }
    /// Conservative logical bound: at most two snapshots per plan, one current
    /// plan plus one replacement candidate; no per-update dynamic event buffer.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.plan().map_or(0, Plan::retained_bytes)
    }
    fn begin_call(&mut self, input: Input<K>) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        if !point(input.me) {
            return Err(Error::Invalid("mission player coordinates"));
        }
        self.events.fill(None);
        self.event_len = 0;
        Ok(())
    }
    fn emit(&mut self, e: Event<K>) -> Result<(), Error> {
        if self.event_len == MAX_EVENTS {
            return Err(Error::Limit("mission events"));
        }
        self.events[self.event_len] = Some(e);
        self.event_len += 1;
        Ok(())
    }
    fn guard(&mut self, r: Result<(), Error>) -> Result<(), Error> {
        if let Err(e) = r {
            self.fault = Some(e);
            Err(e)
        } else {
            Ok(())
        }
    }
    pub fn update<H: Host<K, Dialog = D>>(
        &mut self,
        dt: f64,
        input: Input<K>,
        host: &mut H,
        wallet: &mut Wallet,
    ) -> Result<(), Error> {
        if !dt.is_finite() || dt < 0. || !(self.in_for + dt).is_finite() {
            return Err(Error::Invalid("mission dt"));
        }
        self.begin_call(input)?;
        let r = self.update_inner(dt, input, host, wallet);
        self.guard(r)
    }
    fn update_inner<H: Host<K, Dialog = D>>(
        &mut self,
        dt: f64,
        input: Input<K>,
        host: &mut H,
        wallet: &mut Wallet,
    ) -> Result<(), Error> {
        if self.note_left > 0. {
            self.note_left = (self.note_left - dt).max(0.)
        }
        if self.sure > 0. {
            self.sure -= dt
        }
        if input.vehicle != self.was_in {
            self.was_in = input.vehicle;
            self.in_for = 0.;
            self.asked_in = false
        }
        self.in_for += dt;
        if let Some((plan, left)) = &mut self.offer {
            *left -= dt;
            if *left <= 0. || plan.required_vehicle().is_some_and(|v|input.vehicle!=Some(v))
            {
                self.offer = None;
                self.emit(Event::OfferCleared)?
            }
            return Ok(());
        }
        if self.run.is_none() {
            if !self.auto || input.busy {
                return Ok(());
            }
            if let Some((family,t)) = &mut self.next {
                *t -= dt;
                if *t <= 0. {
                    let family=*family;self.next=None;
                    if input.vehicle == Some(match family{Family::Tram=>Vehicle::Tram,Family::Ambulance=>Vehicle::Ambulance,Family::Fire=>Vehicle::Fire,_=>Vehicle::Taxi}) {
                        self.propose(input, host, true, family)?
                    }
                    return Ok(());
                }
            }
            if (input.vehicle==Some(Vehicle::Tram)&&self.tram_done.is_some()||input.vehicle==Some(Vehicle::Taxi)||input.vehicle==Some(Vehicle::Ambulance)&&self.ambulance_done.is_some()||input.vehicle==Some(Vehicle::Fire)&&self.fire_done.is_some()) && !self.asked_in && self.in_for > 2.5 {
                let family=match input.vehicle{Some(Vehicle::Tram)=>Family::Tram,Some(Vehicle::Ambulance)=>Family::Ambulance,Some(Vehicle::Fire)=>Family::Fire,_=>Family::Taxi};
                self.asked_in = true;
                self.propose(input, host, true, family)?;
                return Ok(());
            }
            // missions.ts idle branch. Ordinary cars do not count as a job
            // vehicle. The only unprompted definition in jobs.ts is Courier.
            if input.vehicle.is_none() && self.courier_done.is_some()
                && let Some(first) = self.first_free_job
            {
                self.free += dt;
                if input.allowed && self.free > if first { 105. } else { 420. } {
                    let turn = self.turn.checked_add(1).ok_or(Error::Limit("mission definition turn"))?;
                    // Wait for real foot coverage before the first random draw.
                    match host.classic_courier() {
                        Err(Error::Unready(_)) => return Ok(()),
                        result => result?,
                    }
                    self.free = 0.;
                    self.turn = turn;
                    self.propose(input, host, true, Family::Courier)?;
                }
            }
            return Ok(());
        }
        let r = self.run.as_mut().expect("checked run");
        // The cargo may be a different live body after the player changes cars.
        if let Some(key) = r.cargo
            && host.cargo_burnt(key)?
        {
            return self.fail(Failure::CarWreck, host, true);
        }
        let out = r.cargo.map_or(
            r.plan.required_vehicle().is_some_and(|v|input.vehicle!=Some(v)),
            |key| input.car.is_none_or(|c| c.key != key),
        );
        r.away = if out { r.away + dt } else { 0. };
        if r.away > 20. {
            return self.fail(Failure::Away, host, true);
        }
        if let Some(left) = &mut r.left {
            *left -= dt;
            if *left <= 0. {
                return self.fail(Failure::Timeout, host, true);
            }
        }
        let briefing = r.briefing && r.step == 0;
        let outcome = if briefing {
            if host.dialog_finished(
                r.dialog
                    .as_ref()
                    .ok_or(Error::Invalid("missing dialog lease"))?,
            )? {
                Outcome::Done { cargo: r.cargo }
            } else {
                Outcome::Pending
            }
        } else {
            let index = r.step - usize::from(r.briefing);
            match r
                .plan
                .step(index)
                .ok_or(Error::Invalid("actual mission step"))?
            {
                MissionStep::Passenger(step) => match r.plan.family {
                    Family::Taxi | Family::Ambulance | Family::Tour | Family::Getaway => {
                        host.passenger_tick(r.id, step, &r.plan, r.cargo, dt)?
                    }
                    Family::Courier => host.courier_outcome(r.id, step, &r.plan)?,
                    Family::Tram|Family::Fetch|Family::Wreck|Family::Fire => return Err(Error::Invalid("car-only passenger step")),
                },
                MissionStep::Serve=>{
                    let observation=host.tram()?;
                    let Recipe::Tram{serve,..}=&mut r.plan.recipe else{return Err(Error::Invalid("actual Tram recipe"));};
                    let tick=serve.tick(observation)?;
                    if tick.closed{r.plan.pay+=tick.pay;r.left=Some(crate::tram_mission::LIMIT);r.limit=crate::tram_mission::LIMIT;}
                    if tick.done{Outcome::Done{cargo:None}}else{Outcome::Pending}
                },
                MissionStep::PutOut=>match host.fire_tick(r.id,&r.plan,dt)?{
                    FireOutcome::Pending=>Outcome::Pending,
                    FireOutcome::Arrived=>{if let Some(left)=r.left.take()&&r.limit>0.{r.spare[r.spare_len]=(left/r.limit).max(0.);r.spare_len+=1;}Outcome::Pending},
                    FireOutcome::Done=>Outcome::Done{cargo:None},FireOutcome::Failed(why)=>Outcome::Failed(why),
                },
                MissionStep::Lose=>if host.police_lost()?{Outcome::Done{cargo:r.cargo}}else{Outcome::Pending},
                MissionStep::Wreck=>match host.wreck_tick(r.id,&r.plan,dt)?{Outcome::Done{cargo:Some(_)}=>return Err(Error::Invalid("Wreck has no passenger cargo")),other=>other},
                MissionStep::Fetch(step) => match host.fetch_tick(r.id, step, &r.plan, dt)? {
                    FetchOutcome::Pending => Outcome::Pending,
                    FetchOutcome::Failed(why) => Outcome::Failed(why),
                    FetchOutcome::Done { cargo, pay } => {
                        if match step {
                            FetchStep::Take => cargo.is_none() || pay.is_some(),
                            FetchStep::Bring => cargo.is_some() || pay.is_none(),
                        } {
                            return Err(Error::Invalid("Fetch source take/bring result"));
                        }
                        if let Some(pay) = pay {
                            if !pay.is_finite() || pay < 0. {
                                return Err(Error::Invalid("Fetch adjusted actual pay"));
                            }
                            r.plan.pay = pay;
                        }
                        Outcome::Done { cargo }
                    }
                },
                MissionStep::Pass(_) => {
                    let at = r
                        .plan
                        .at(index)
                        .ok_or(Error::Invalid("actual Tour sight"))?;
                    if r.cargo.is_some()
                        && input.car.is_some_and(|c| Some(c.key) == r.cargo)
                        && distance(input.me[0] - at.x, input.me[1] - at.y) < 90.
                    {
                        Outcome::Done { cargo: r.cargo }
                    } else {
                        Outcome::Pending
                    }
                }
            }
        };
        match outcome {
            Outcome::Pending => Ok(()),
            Outcome::Failed(why) => self.fail(why, host, true),
            Outcome::Done { cargo } => {
                if cargo != r.cargo {
                    r.cargo = cargo;
                    self.emit(Event::Cargo(cargo))?
                }
                let r = self.run.as_mut().expect("run");
                if r.limit > 0.
                    && let Some(left) = r.left
                {
                    r.spare[r.spare_len] = (left / r.limit).max(0.);
                    r.spare_len += 1;
                }
                r.step += 1;
                if r.step == r.plan.step_count() + usize::from(r.briefing) {
                    self.finish(host, wallet)
                } else {
                    self.begin_step(host)
                }
            }
        }
    }
    pub fn key<H: Host<K, Dialog = D>>(
        &mut self,
        key: Key,
        input: Input<K>,
        host: &mut H,
    ) -> Result<bool, Error> {
        self.begin_call(input)?;
        if let Key::Start(family) = key {
            return self.launch(family, input, host);
        }
        // Partial save progress can restrict the supported definitions.
        if self.courier_done.is_none()
            && self.run.is_none()
            && input.vehicle != Some(Vehicle::Taxi)
            && !(input.vehicle==Some(Vehicle::Ambulance)&&self.ambulance_done.is_some())
            && !(input.vehicle==Some(Vehicle::Fire)&&self.fire_done.is_some())
            && !(input.vehicle==Some(Vehicle::Tram)&&self.tram_done.is_some())
            && key == Key::J
        {
            return Err(Error::Unready("other job definitions"));
        }
        if self.courier_done.is_none()
            && key == Key::K
            && self.offer.is_some()
            && input.vehicle != Some(Vehicle::Taxi)
            && !(input.vehicle==Some(Vehicle::Ambulance)&&self.ambulance_done.is_some())
            && !(input.vehicle==Some(Vehicle::Fire)&&self.fire_done.is_some())
            && !(input.vehicle==Some(Vehicle::Tram)&&self.tram_done.is_some())
        {
            return Err(Error::Unready("other job definitions"));
        }
        if key == Key::J
            && let Some((plan, _)) = &self.offer
        {
            host.preflight_accept(plan, self.done_for(plan.family) == 0.)?;
            self.serial
                .checked_add(1)
                .ok_or(Error::Limit("mission run serial"))?;
        }
        if (key == Key::J && self.offer.is_none() && self.run.is_none())
            || (key == Key::K && self.offer.is_some())
        {
            self.ask_family(input, host)?;
            self.turn
                .checked_add(1)
                .ok_or(Error::Limit("mission definition turn"))?;
        }
        let r = self.key_inner(key, input, host);
        match r {
            Ok(v) => Ok(v),
            Err(e) => {
                self.fault = Some(e);
                Err(e)
            }
        }
    }
    fn start_plan<H: Host<K, Dialog = D>>(&mut self, plan: Plan, host: &mut H) -> Result<(), Error> {
        let briefing = self.done_for(plan.family) == 0.;
        let id = self
            .serial
            .checked_add(1)
            .ok_or(Error::Limit("mission run serial"))?;
        self.serial = id;
        self.note_left = 0.;
        self.sure = 0.;
        self.run = Some(Run {
            id,
            plan,
            briefing,
            dialog: None,
            step: 0,
            cargo: None,
            away: 0.,
            left: None,
            limit: 0.,
            spare: [0.; 2],
            spare_len: 0,
        });
        if briefing {
            let plan = &self.run.as_ref().expect("run").plan;
            let lines = plan.briefing();
            let dialog = host.begin_dialog(id, plan, lines)?;
            self.run.as_mut().expect("run").dialog = Some(dialog);
        }
        self.emit(Event::Started { run: id, briefing })?;
        if !briefing {
            self.begin_step(host)?
        }
        Ok(())
    }

    /// The launch request is admitted only on a fresh stopped scheduler.
    /// Source invokes def.plan directly, even outside the corresponding car.
    fn launch<H: Host<K, Dialog = D>>(
        &mut self, family: Family, input: Input<K>, host: &mut H,
    ) -> Result<bool, Error> {
        if self.offer.is_some() || self.run.is_some() {
            return Err(Error::Invalid("launch mission requires idle scheduler"));
        }
        match family {
            Family::Taxi => {}
            Family::Tram if self.tram_done.is_some() => {}
            Family::Courier if self.courier_done.is_some() => host.classic_courier()?,
            Family::Tour if self.tour_done.is_some() => host.tour_preflight()?,
            Family::Fetch if self.fetch_done.is_some() => host.fetch_preflight()?,
            Family::Wreck if self.wreck_done.is_some() => host.wreck_preflight()?,
            Family::Getaway if self.getaway_done.is_some() => host.getaway_preflight()?,
            Family::Fire if self.fire_done.is_some() => {}
            Family::Ambulance if self.ambulance_done.is_some() => {}
            _ => return Err(Error::Unready("saved launch job counter")),
        }
        self.serial.checked_add(1).ok_or(Error::Limit("mission run serial"))?;
        let plan = if family == Family::Tram {
            tram_plan(input.me, crate::tram_mission::Serve::for_launch(host.tram()?)?)
        } else {
            let Some(plan) = make_plan(input.me, host, family)? else {return Ok(false);};
            plan
        };
        host.preflight_accept(&plan, self.done_for(family) == 0.)?;
        let result = self.start_plan(plan, host);
        self.guard(result)?;
        Ok(true)
    }
    fn key_inner<H: Host<K, Dialog = D>>(
        &mut self,
        key: Key,
        input: Input<K>,
        host: &mut H,
    ) -> Result<bool, Error> {
        if key == Key::K {
            if self.offer.is_none() {
                return Ok(false);
            }
            // Source decline clears the current offer then ask() makes a new plan.
            self.offer = None;
            let family = self.ask_family(input, host)?;
            self.turn += 1;
            self.propose(input, host, false, family)?;
            return Ok(true);
        }
        if let Some((plan, _)) = self.offer.take() {
            self.start_plan(plan, host)?;
        } else if self.run.is_some() {
            if self.sure > 0. {
                self.stop_inner(host)?;
                self.note_left = 6.;
                self.emit(Event::GaveUp)?
            } else {
                self.sure = 4.;
                self.emit(Event::GiveUpWarning)?
            }
        } else {
            let family = self.ask_family(input, host)?;
            self.turn += 1;
            self.propose(input, host, false, family)?
        }
        Ok(true)
    }
    fn ask_family<H: Host<K, Dialog = D>>(
        &self,
        input: Input<K>,
        host: &mut H,
    ) -> Result<Family, Error> {
        match input.vehicle {
            Some(Vehicle::Taxi) => Ok(Family::Taxi),
            Some(Vehicle::Tram) if self.tram_done.is_some()=>{host.tram()?.ok_or(Error::Unready("actual driven tram"))?.validate()?;Ok(Family::Tram)},
            Some(Vehicle::Ambulance) if self.ambulance_done.is_some()=>{host.hospitals()?;Ok(Family::Ambulance)},
            Some(Vehicle::Fire) if self.fire_done.is_some()=>{host.fire_preflight()?;Ok(Family::Fire)},
            None if self.courier_done.is_some() => {
                let rep = host.pubs_standing()?;
                if !rep.is_finite() {
                    return Err(Error::Invalid("actual job standing"));
                }
                let count = 3 + u64::from(rep >= 4.) + u64::from(rep >= 8.);
                match self.turn % count {
                    0 => {
                        host.classic_courier()?;
                        Ok(Family::Courier)
                    }
                    1 if self.tour_done.is_some() => {
                        host.tour_preflight()?;
                        Ok(Family::Tour)
                    }
                    1 => Err(Error::Unready("source next job: sightseeing tour")),
                    2 if self.fetch_done.is_some() => {
                        host.fetch_preflight()?;
                        Ok(Family::Fetch)
                    }
                    2 => Err(Error::Unready("source next job: bring a car")),
                    3 if self.wreck_done.is_some()=>{host.wreck_preflight()?;Ok(Family::Wreck)}
                    3 => Err(Error::Unready("source next job: settle a debt")),
                    4 if self.getaway_done.is_some()=>{host.getaway_preflight()?;Ok(Family::Getaway)}
                    _ => Err(Error::Unready("source next job: getaway")),
                }
            }
            _ => Err(Error::Unready("other job definitions")),
        }
    }
    fn propose<H: Host<K, Dialog = D>>(
        &mut self,
        input: Input<K>,
        host: &mut H,
        quiet: bool,
        family: Family,
    ) -> Result<(), Error> {
        let plan = if input.allowed {
            make_plan(input.me, host, family)?
        } else {
            None
        };
        if let Some(plan) = plan {
            self.offer = Some((plan, 20.));
            self.note_left = 0.;
            self.emit(Event::Offered)
        } else {
            if !quiet {
                self.note_left = 6.;
                self.emit(Event::NoWork)?
            }
            Ok(())
        }
    }
    fn begin_step<H:Host<K,Dialog=D>>(&mut self,host:&mut H) -> Result<(), Error> {
        let r = self.run.as_mut().expect("run");
        let step = r
            .plan
            .step(r.step - usize::from(r.briefing))
            .ok_or(Error::Invalid("actual mission step"))?;
        r.limit = match step {
            MissionStep::Passenger(PassengerStep::Pickup) => r.plan.pickup_limit,
            MissionStep::Passenger(PassengerStep::Dropoff) => r.plan.dropoff_limit,
            MissionStep::Pass(_) => 0.,
            MissionStep::Fetch(FetchStep::Take) => r.plan.pickup_limit,
            MissionStep::Fetch(FetchStep::Bring) => r.plan.dropoff_limit,
            MissionStep::Wreck|MissionStep::PutOut=>r.plan.pickup_limit,
            MissionStep::Lose=>{host.wanted(2)?;0.},
            MissionStep::Serve=>crate::tram_mission::LIMIT,
        };
        r.left = (r.limit > 0.).then_some(r.limit);
        self.emit(match step {
            MissionStep::Passenger(p) => Event::StepBegun(p),
            MissionStep::Pass(ordinal) => Event::PassBegun { ordinal },
            MissionStep::Fetch(step) => Event::FetchBegun(step),
            MissionStep::Wreck=>Event::WreckBegun,
            MissionStep::PutOut=>Event::FireBegun,
            MissionStep::Lose=>Event::EscapeBegun{stars:2},
            MissionStep::Serve=>Event::TramBegun,
        })
    }
    fn stop_inner<H: Host<K, Dialog = D>>(&mut self, host: &mut H) -> Result<(), Error> {
        if let Some(r) = &mut self.run {
            if let Some(dialog) = r.dialog.take() {
                host.end_dialog(dialog)?
            }
            if r.plan.family==Family::Fire{host.fire_end(r.id)?;}
            if matches!(r.plan.family,Family::Fetch|Family::Wreck) {
                host.fetch_end(r.id)?;
            }
            let count = if r.briefing { r.step } else { r.step + 1 }.min(r.plan.step_count());
            for i in 0..count {
                let Some(MissionStep::Passenger(step)) = r.plan.step(i) else {
                    continue;
                };
                match r.plan.family {
                    Family::Taxi | Family::Ambulance | Family::Tour | Family::Getaway => host.passenger_end(r.id, step)?,
                    Family::Courier => host.courier_plan_end(r.id, step, &r.plan)?,
                    Family::Tram|Family::Fetch|Family::Wreck|Family::Fire => return Err(Error::Invalid("car-only passenger cleanup")),
                }
            }
        }
        self.run = None;
        self.offer = None;
        self.sure = 0.;
        Ok(())
    }
    pub fn stop<H: Host<K, Dialog = D>>(&mut self, host: &mut H) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        self.events.fill(None);
        self.event_len = 0;
        let r = self.stop_inner(host);
        self.guard(r)
    }
    /// Source wasted/busted reset offers and fail an active run without a banner.
    pub fn interrupted<H: Host<K, Dialog = D>>(
        &mut self,
        host: &mut H,
        wasted: bool,
    ) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        self.events.fill(None);
        self.event_len = 0;
        let r = if self.run.is_some() {
            self.fail(
                if wasted {
                    Failure::Wasted
                } else {
                    Failure::Busted
                },
                host,
                false,
            )
        } else {
            self.offer = None;
            Ok(())
        };
        self.guard(r)
    }
    fn fail<H: Host<K, Dialog = D>>(
        &mut self,
        why: Failure,
        host: &mut H,
        banner: bool,
    ) -> Result<(), Error> {
        self.stop_inner(host)?;
        self.progress.failed += 1.;
        self.note_left = 6.;
        if banner {
            self.emit(Event::BannerFailed(why))?
        }
        self.emit(Event::Failed(why))
    }
    fn finish<H: Host<K, Dialog = D>>(
        &mut self,
        host: &mut H,
        wallet: &mut Wallet,
    ) -> Result<(), Error> {
        let r = self.run.as_ref().expect("run");
        let spare = if r.spare_len == 0 {
            0.
        } else {
            r.spare[..r.spare_len].iter().sum::<f64>() / r.spare_len as f64
        };
        let paid = js_round(r.plan.pay + r.plan.bonus * spare);
        let family = r.plan.family;
        self.stop_inner(host)?;
        let progress_before = self.progress;
        wallet.give_with(paid, family.id(), |w, e| {
            host.on_earn(w, e, progress_before)
        });
        match family {
            Family::Tram=>*self.tram_done.as_mut().expect("Tram admission")+=1.,
            Family::Taxi => self.progress.done += 1.,
            Family::Ambulance=>*self.ambulance_done.as_mut().expect("Ambulance admission")+=1.,
            Family::Fire=>*self.fire_done.as_mut().expect("Fire admission")+=1.,
            Family::Courier => *self.courier_done.as_mut().expect("courier admission") += 1.,
            Family::Tour => *self.tour_done.as_mut().expect("Tour admission") += 1.,
            Family::Fetch => *self.fetch_done.as_mut().expect("Fetch admission") += 1.,
            Family::Wreck=>*self.wreck_done.as_mut().expect("Wreck admission")+=1.,
            Family::Getaway=>*self.getaway_done.as_mut().expect("Getaway admission")+=1.,
        }
        self.progress.earned += paid;
        self.note_left = 6.;
        self.emit(Event::BannerDone { paid })?;
        match family {
            Family::Taxi => {
                self.emit(Event::Done { paid, taxi_rep: 4. })?;
                self.next = Some((Family::Taxi,4.));
            }
            Family::Tram=>{self.emit(Event::TramDone{paid})?;self.next=Some((Family::Tram,4.));}
            Family::Ambulance=>{self.emit(Event::AmbulanceDone{paid})?;self.next=Some((Family::Ambulance,4.));}
            Family::Fire=>{self.emit(Event::FireDone{paid})?;self.next=Some((Family::Fire,4.));}
            Family::Courier => self.emit(Event::CourierDone {
                paid,
                courier_rep: 4.,
            })?,
            Family::Tour => self.emit(Event::TourDone { paid, taxi_rep: 3. })?,
            Family::Fetch => self.emit(Event::FetchDone { paid, pubs_rep: 4. })?,
            Family::Wreck=>self.emit(Event::WreckDone{paid,pubs_rep:5.})?,
            Family::Getaway=>self.emit(Event::GetawayDone{paid,pubs_rep:8.})?,
        }
        Ok(())
    }
}
/// Source goTo tick predicate only; the host applies its real carry mutation
/// synchronously after true, never a passenger or a fabricated stopped car.
pub fn courier_go_to(
    me: [f64; 2],
    spot: &Place,
    occupied_speed: Option<f64>,
) -> Result<bool, Error> {
    if !point(me)
        || !point([spot.x, spot.y])
        || occupied_speed.is_some_and(|s| !s.is_finite() || s < 0.)
    {
        return Err(Error::Invalid("actual courier goTo input"));
    }
    Ok(distance(me[0] - spot.x, me[1] - spot.y) <= 12. && occupied_speed.is_none_or(|s| s <= 1.2))
}
pub(crate) fn select<K: Copy + Eq, H: Host<K>>(
    host: &mut H,
    from: [f64; 2],
    min: f64,
    max: f64,
    not: Option<&str>,
    work: &mut usize,
) -> Result<Option<Selected>, Error> {
    let places = host.places()?;
    let mut ring = 0usize;
    let mut best = None;
    let mut best_off = f64::INFINITY;
    for (i, p) in places.items.iter().enumerate() {
        *work += 1;
        if *work > MAX_WORK {
            return Err(Error::Limit("mission planning work"));
        }
        let d = distance(p.x - from[0], p.y - from[1]);
        if Some(p.name.as_str()) == not || d <= 80. {
            continue;
        }
        if d >= min && d <= max {
            ring += 1
        }
        let off = if d < min { min - d } else { d - max };
        if off < best_off {
            best = Some(i);
            best_off = off
        }
    }
    let index = if ring == 0 {
        best
    } else {
        let roll = host.rng()?;
        if !roll.is_finite() || !(0. ..1.).contains(&roll) {
            return Err(Error::Invalid("mission RNG"));
        }
        let mut nth = (roll * ring as f64).floor() as usize;
        let mut found = None;
        for (i, p) in places.items.iter().enumerate() {
            *work += 1;
            if *work > MAX_WORK {
                return Err(Error::Limit("mission planning work"));
            }
            let d = distance(p.x - from[0], p.y - from[1]);
            if Some(p.name.as_str()) != not && d > 80. && d >= min && d <= max {
                if nth == 0 {
                    found = Some(i);
                    break;
                }
                nth -= 1
            }
        }
        found
    };
    Ok(index.map(|index| Selected { places, index }))
}
fn tram_plan(me: [f64; 2], serve: crate::tram_mission::Serve) -> Plan {
    Plan {
        family: Family::Tram,
        recipe: Recipe::Tram {
            anchor: Place { name: "Tram shift".into(), x: me[0], y: me[1] },
            serve,
        },
        pay: 0.,
        bonus: 0.,
        pickup_limit: crate::tram_mission::LIMIT,
        dropoff_limit: 0.,
    }
}

fn make_plan<K: Copy + Eq, H: Host<K>>(
    me: [f64; 2],
    host: &mut H,
    family: Family,
) -> Result<Option<Plan>, Error> {
    if family==Family::Tram {
        let Some(observation)=host.tram()? else{return Ok(None);};
        let serve=crate::tram_mission::Serve::new(observation)?;
        return Ok(Some(tram_plan(me, serve)));
    }
    if family == Family::Tour {
        let sights = host.sights()?;
        return crate::tour_mission::plan(me, host, sights).map(|p| {
            p.map(|tour| Plan {
                family,
                pay: tour.pay,
                bonus: tour.bonus,
                pickup_limit: tour.pickup_limit,
                dropoff_limit: tour.return_limit,
                recipe: Recipe::Tour(tour),
            })
        });
    }
    if family == Family::Courier
        && let Some(walk) = host.courier_walk()?
    {
        let d = walk.distance();
        let pay = js_round((90. + d / 1000. * 220.) / 10.) * 10.;
        return Ok(Some(Plan {
            family,
            recipe: Recipe::Pedestrian(walk),
            pay,
            bonus: js_round(pay * 0.5 / 10.) * 10.,
            pickup_limit: 120.,
            dropoff_limit: 90. + (d / 1.4).ceil(),
        }));
    }
    if family==Family::Fire{
        host.fire_preflight()?;let mut work=0;
        let Some(from)=select(host,me,300.,800.,None,&mut work)?else{return Ok(None);};
        let limit=crate::fire_mission::limit(me,[from.get().x,from.get().y])?;
        return Ok(Some(Plan{family,recipe:Recipe::Places{to:from.clone(),from},pay:400.,bonus:300.,pickup_limit:limit,dropoff_limit:0.}));
    }
    if family==Family::Ambulance {
        let hospitals=host.hospitals()?;
        let mut work=0;
        let Some(from)=select(host,me,150.,600.,None,&mut work)?else{return Ok(None);};
        let a=from.get();let mut nearest=None;let mut best=f64::INFINITY;
        for (index,h) in hospitals.items().iter().enumerate(){work+=1;if work>MAX_WORK{return Err(Error::Limit("ambulance hospital work"));}let d=distance(h.x-a.x,h.y-a.y);if d>150.&&d<best{best=d;nearest=Some(index);}}
        let to=if let Some(index)=nearest{Selected{places:hospitals,index}}else{let Some(to)=select(host,[a.x,a.y],400.,1500.,Some(&a.name),&mut work)?else{return Ok(None);};to};
        let terms=crate::ambulance_mission::terms(me,[a.x,a.y],[to.get().x,to.get().y])?;
        return Ok(Some(Plan{family,recipe:Recipe::Places{from,to},pay:terms.pay,bonus:terms.bonus,pickup_limit:terms.pickup_limit,dropoff_limit:terms.dropoff_limit}));
    }
    let mut work = 0;
    let Some(from) = select(
        host,
        me,
        if family==Family::Wreck{250.}else if matches!(family,Family::Fetch|Family::Getaway) { 150. } else { 120. },
        match family {
            Family::Taxi => 450.,
            Family::Fetch => 600.,
            Family::Wreck=>900.,
            Family::Getaway=>500.,
            _ => 500.,
        },
        None,
        &mut work,
    )?
    else {
        return Ok(None);
    };
    let a = from.get();
    if family==Family::Wreck{let pickup_limit=crate::wreck_mission::limit(me,[a.x,a.y])?;return Ok(Some(Plan{family,recipe:Recipe::Places{to:from.clone(),from},pay:600.,bonus:250.,pickup_limit,dropoff_limit:0.}));}
    let Some(to) = select(
        host,
        [a.x, a.y],
        match family {
            Family::Taxi => 400.,
            Family::Fetch => 500.,
            Family::Getaway=>600.,
            _ => 350.,
        },
        match family {
            Family::Taxi => 1500.,
            Family::Fetch => 1600.,
            Family::Getaway=>2000.,
            _ => 1200.,
        },
        Some(&a.name),
        &mut work,
    )?
    else {
        return Ok(None);
    };
    let d = distance(a.x - to.get().x, a.y - to.get().y);
    let (pickup_limit, dropoff_limit, pay, bonus) = match family {
        Family::Taxi => (
            js_round(60. + distance(me[0] - a.x, me[1] - a.y) * 1.3 / 6.),
            js_round(45. + d * 1.3 / 6.),
            js_round((60. + d * 1.3 / 1000. * 36.) / 10.) * 10.,
            80.,
        ),
        Family::Courier => {
            let pay = js_round((90. + d * 1.3 / 1000. * 220.) / 10.) * 10.;
            (
                js_round(90. + distance(me[0] - a.x, me[1] - a.y) * 1.3 / 3.5),
                js_round(60. + d * 1.3 / 3.5),
                pay,
                js_round(pay * 0.5 / 10.) * 10.,
            )
        }
        Family::Fetch => {
            let terms = crate::fetch_mission::terms(me, [a.x, a.y], [to.get().x, to.get().y])?;
            (
                terms.pickup_limit,
                terms.delivery_limit,
                terms.pay,
                terms.bonus,
            )
        }
        Family::Getaway=>(js_round(60.+distance(me[0]-a.x,me[1]-a.y)*1.3/6.),js_round(60.+d*1.3/6.),800.,200.),
        Family::Tram|Family::Ambulance|Family::Fire=>unreachable!("service job uses its Source recipe"),
        Family::Tour => unreachable!("Tour uses its real round recipe"),
        Family::Wreck=>unreachable!("Wreck uses its single selected place"),
    };
    Ok(Some(Plan {
        family,
        pickup_limit,
        dropoff_limit,
        pay,
        bonus,
        recipe: Recipe::Places { from, to },
    }))
}

#[cfg(test)]
mod tests;
