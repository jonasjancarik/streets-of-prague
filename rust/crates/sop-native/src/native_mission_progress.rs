//! Exactly-once projection of the real native mission runtime into source saves.
//! No Wallet, gameplay, clock, JSON or file effects occur here.
use super::{
    native_mission_runtime::{NativeMissionRuntime, Receipt, Scope},
    saves::mission::{Capture, Changed, Faction, Seed, Standing},
};
use sop_core::taxi_mission::{Event, Progress};
use std::fmt;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Foreign,
    Stale,
    Gap,
    Invalid,
    Limit,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Foreign => "mission receipt belongs to a different source scene",
            Self::Stale => "mission receipt is older than the observed state",
            Self::Gap => "mission receipts must be observed in order",
            Self::Invalid => "mission receipt does not match the owned source progress",
            Self::Limit => "mission receipt exceeds the bounded native contract",
        })
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed {
    Applied,
    Duplicate,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub sequence: u64,
    pub dirty: bool,
    pub done: f64,
    pub failed: f64,
    pub earned: f64,
    pub courier_done: Option<f64>,
    pub tour_done: Option<f64>,
    pub fetch_done: Option<f64>,
    pub wreck_done: Option<f64>,
    pub getaway_done: Option<f64>,
    pub ambulance_done:Option<f64>,
    pub fire_done:Option<f64>,
    pub tram_done:Option<f64>,
    pub taxis: f64,
    pub couriers: f64,
    pub pubs: f64,
}
pub struct State {
    job_events:[u32;2],
    had_done_keys: bool,
    scope: Scope,
    sequence: u64,
    progress: Progress,
    standing: Standing,
    changed: Changed,
    courier_done: Option<f64>,
    tour_done: Option<f64>,
    fetch_done: Option<f64>,
    wreck_done: Option<f64>,
    getaway_done: Option<f64>,
    ambulance_done:Option<f64>,
    fire_done:Option<f64>,
    tram_done:Option<f64>,
}
/// A checked mutable projection borrow prevents changes between validation and
/// the same synchronous runtime rotation. Dropping it refuses without mutation.
pub(crate) struct Rebind<'a>(&'a mut State);
impl Rebind<'_> {
    pub(crate) fn commit(self, scope: Scope) {
        self.0.scope = scope;
        self.0.sequence = 0;
    }
}
impl State {
    /// Bind the worker-prepared imported/fresh projection to the actual Runtime
    /// scope before its first mutation. Imported progress requires a fresh seed;
    /// an ordinary reset rebinds this owner and retains all cumulative changes.
    pub fn new(seed: Seed, scope: Scope) -> Self {
        Self {
            scope,
            sequence: 0,
            job_events:[0;2],
            had_done_keys: seed.has_done_keys(),
            progress: seed.progress(),
            standing: seed.standing(),
            changed: Changed::default(),
            courier_done: None,
            tour_done: None,
            fetch_done: None,
            wreck_done: None,
            getaway_done: None,
            ambulance_done:None,
            fire_done:None,
            tram_done:None,
        }
    }
    pub(crate) fn first_job(&self) -> bool {
        !self.had_done_keys && self.progress.failed == 0. && !self.changed.earned
    }
    pub fn new_with_courier(seed: Seed, scope: Scope) -> Result<Self, Error> {
        let done = seed.courier_done().map_err(|_| Error::Invalid)?;
        let mut state = Self::new(seed, scope);
        state.courier_done = Some(done);
        Ok(state)
    }
    pub fn new_with_activities(seed: Seed, scope: Scope) -> Self {
        let mut state = Self::new(seed, scope);
        state.courier_done = seed.courier_done().ok();
        state.tour_done = seed.tour_done().ok();
        state
    }
    pub fn new_with_work(seed: Seed, scope: Scope) -> Self {
        let mut state = Self::new_with_activities(seed, scope);
        state.fetch_done = seed.fetch_done().ok();
        state
    }
    pub fn new_with_pub_work(seed: Seed, scope: Scope) -> Self {
        let mut state = Self::new_with_work(seed, scope);
        state.wreck_done = seed.wreck_done().ok();
        state.getaway_done=seed.getaway_done().ok();

        state
    }
    pub fn new_with_service_work(seed:Seed,scope:Scope)->Self{let mut state=Self::new_with_pub_work(seed,scope);state.ambulance_done=seed.ambulance_done().ok();state.fire_done=seed.fire_done().ok();state.tram_done=seed.tram_done().ok();state}
    pub fn fetch_done(&self) -> Option<f64> {
        self.fetch_done
    }
    pub fn tour_done(&self) -> Option<f64> {
        self.tour_done
    }
    pub fn courier_done(&self) -> Option<f64> {
        self.courier_done
    }
    pub fn progress(&self) -> Progress {
        self.progress
    }
    pub fn standing(&self) -> Standing {
        self.standing
    }
    pub fn status(&self) -> Status {
        Status {
            sequence: self.sequence,
            dirty: self.changed.any(),
            done: self.progress.done,
            failed: self.progress.failed,
            earned: self.progress.earned,
            courier_done: self.courier_done,
            tour_done: self.tour_done,
            fetch_done: self.fetch_done,
            wreck_done: self.wreck_done,
            getaway_done: self.getaway_done,
            ambulance_done:self.ambulance_done,
            fire_done:self.fire_done,
            tram_done:self.tram_done,
            taxis: self.standing.of(Faction::Taxis),
            couriers: self.standing.of(Faction::Couriers),
            pubs: self.standing.of(Faction::Pubs),
        }
    }
    /// Copy scalar dirty ownership, never clear it on an asynchronous save ack.
    /// Newer changes therefore survive an older in-flight write or failed write.
    pub fn capture(&self) -> Option<Capture> {
        Capture::observed_with_work(
            self.progress,
            self.standing,
            self.changed,
            self.courier_done,
            self.tour_done,
            self.fetch_done,
        ).map(|capture| capture.with_wreck(self.wreck_done).with_getaway(self.getaway_done).with_ambulance(self.ambulance_done).with_fire(self.fire_done).with_tram(self.tram_done))
    }
    pub(crate) fn prepare_rebind(
        &mut self,
        runtime: &NativeMissionRuntime,
    ) -> Result<Rebind<'_>, Error> {
        if !self.scope.same(runtime.scope()) {
            return Err(Error::Foreign);
        }
        if self.sequence < runtime.sequence() {
            return Err(Error::Gap);
        }
        if self.sequence > runtime.sequence() {
            return Err(Error::Stale);
        }
        let current = runtime.progress();
        if self.courier_done != runtime.courier_done()
            || self.tour_done != runtime.tour_done()
            || self.fetch_done != runtime.fetch_done()
            || self.wreck_done != runtime.wreck_done()
            || self.getaway_done != runtime.getaway_done()
            || self.ambulance_done!=runtime.ambulance_done()
            || self.fire_done!=runtime.fire_done()
            || self.tram_done!=runtime.tram_done()
        {
            return Err(Error::Invalid);
        }
        if [
            self.progress.done,
            self.progress.failed,
            self.progress.earned,
        ] != [current.done, current.failed, current.earned]
        {
            return Err(Error::Invalid);
        }
        Ok(Rebind(self))
    }
    // Drain on the presentation thread. Imported progress and duplicate
    // receipts must never count as jobs just played in this session.
    pub(crate) fn take_job_events(&mut self)->[u32;2]{std::mem::take(&mut self.job_events)}
    pub fn observe(&mut self, receipt: &Receipt<'_>) -> Result<Observed, Error> {
        if !self.scope.same(receipt.scope()) {
            return Err(Error::Foreign);
        }
        let observed=self.observe_work(
            receipt.sequence(),
            receipt.progress(),
            Some(receipt.courier_done()),
            Some(receipt.tour_done()),
            Some(receipt.fetch_done()),
            Some(receipt.wreck_done()),
            Some(receipt.getaway_done()),
            Some(receipt.ambulance_done()),
            Some(receipt.fire_done()),
            Some(receipt.tram_done()),
            receipt.core_events(),
        )?;
        if observed==Observed::Applied {
            for event in receipt.core_events(){
                let slot=match event {
                    Event::Failed(_)|Event::GaveUp=>1,
                    Event::Done{..}|Event::CourierDone{..}|Event::AmbulanceDone{..}|
                    Event::FireDone{..}|Event::TourDone{..}|Event::FetchDone{..}|
                    Event::WreckDone{..}|Event::GetawayDone{..}|Event::TramDone{..}=>0,
                    _=>continue,
                };
                self.job_events[slot]=self.job_events[slot].saturating_add(1);
            }
        }
        Ok(observed)
    }
    #[cfg(test)]
    fn observe_events<'a, K: 'a>(
        &mut self,
        sequence: u64,
        after: Progress,
        events: impl IntoIterator<Item = &'a Event<K>>,
    ) -> Result<Observed, Error> {
        self.observe_full(sequence, after, None, events)
    }
    fn observe_full<'a, K: 'a>(
        &mut self,
        sequence: u64,
        after: Progress,
        after_courier: Option<Option<f64>>,
        events: impl IntoIterator<Item = &'a Event<K>>,
    ) -> Result<Observed, Error> {
        self.observe_activities(sequence, after, after_courier, None, events)
    }
    fn observe_activities<'a, K: 'a>(
        &mut self,
        sequence: u64,
        after: Progress,
        after_courier: Option<Option<f64>>,
        after_tour: Option<Option<f64>>,
        events: impl IntoIterator<Item = &'a Event<K>>,
    ) -> Result<Observed, Error> {
        self.observe_work(sequence, after, after_courier, after_tour, None, None, None, None, None, None, events)
    }
    #[allow(clippy::too_many_arguments, reason = "One scoped receipt carries the owned Source family counters")]
    fn observe_work<'a, K: 'a>(
        &mut self,
        sequence: u64,
        after: Progress,
        after_courier: Option<Option<f64>>,
        after_tour: Option<Option<f64>>,
        after_fetch: Option<Option<f64>>,
        after_wreck: Option<Option<f64>>,
        after_getaway: Option<Option<f64>>,
        after_ambulance:Option<Option<f64>>,
        after_fire:Option<Option<f64>>,
        after_tram:Option<Option<f64>>,
        events: impl IntoIterator<Item = &'a Event<K>>,
    ) -> Result<Observed, Error> {
        if sequence == 0 {
            return Err(Error::Invalid);
        }
        if sequence == self.sequence {
            return Ok(Observed::Duplicate);
        }
        if sequence < self.sequence {
            return Err(Error::Stale);
        }
        if sequence != self.sequence.checked_add(1).ok_or(Error::Limit)? {
            return Err(Error::Gap);
        }
        let mut progress = self.progress;
        let mut standing = self.standing;
        let mut changed = self.changed;
        let mut courier_done = self.courier_done;
        let mut tour_done = self.tour_done;
        let mut fetch_done = self.fetch_done;
        let mut wreck_done = self.wreck_done;
        let mut getaway_done=self.getaway_done;
        let mut ambulance_done=self.ambulance_done;
        let mut fire_done=self.fire_done;
        let mut tram_done=self.tram_done;
        for (i, event) in events.into_iter().enumerate() {
            if i >= 32 {
                return Err(Error::Limit);
            }
            match *event {
                Event::Failed(_) => {
                    progress.failed += 1.;
                    changed.failed = true;
                }
                Event::Done { paid, taxi_rep } => {
                    if !paid.is_finite() || paid < 0. || taxi_rep != 4. {
                        return Err(Error::Invalid);
                    }
                    progress.done += 1.;
                    progress.earned += paid;
                    standing.taxi_done(taxi_rep);
                    changed.done = true;
                    changed.earned = true;
                    changed.standing = true;
                }
                Event::CourierDone { paid, courier_rep } => {
                    if !paid.is_finite() || paid < 0. || courier_rep != 4. {
                        return Err(Error::Invalid);
                    }
                    let done = courier_done.as_mut().ok_or(Error::Invalid)?;
                    *done += 1.;
                    progress.earned += paid;
                    standing.courier_done(courier_rep);
                    changed.courier_done = true;
                    changed.earned = true;
                    changed.standing = true;
                }
                Event::TourDone { paid, taxi_rep } => {
                    if !paid.is_finite() || paid < 0. || taxi_rep != 3. {
                        return Err(Error::Invalid);
                    }
                    *tour_done.as_mut().ok_or(Error::Invalid)? += 1.;
                    progress.earned += paid;
                    standing.taxi_done(taxi_rep);
                    changed.tour_done = true;
                    changed.earned = true;
                    changed.standing = true;
                }
                Event::FireDone{paid}=>{if !paid.is_finite()||paid<0.{return Err(Error::Invalid);}*fire_done.as_mut().ok_or(Error::Invalid)?+=1.;progress.earned+=paid;changed.fire_done=true;changed.earned=true;}
                Event::TramDone{paid}=>{if !paid.is_finite()||paid<0.{return Err(Error::Invalid);}*tram_done.as_mut().ok_or(Error::Invalid)?+=1.;progress.earned+=paid;changed.tram_done=true;changed.earned=true;}
                Event::AmbulanceDone{paid}=>{
                    if !paid.is_finite()||paid<0.{return Err(Error::Invalid);}
                    *ambulance_done.as_mut().ok_or(Error::Invalid)?+=1.;progress.earned+=paid;changed.ambulance_done=true;changed.earned=true;
                }
                Event::GetawayDone{paid,pubs_rep}=>{
                    if !paid.is_finite()||paid<0.||pubs_rep!=8.{return Err(Error::Invalid);}
                    *getaway_done.as_mut().ok_or(Error::Invalid)?+=1.;progress.earned+=paid;standing.fetch_done(pubs_rep);changed.getaway_done=true;changed.earned=true;changed.pubs=true;
                }
                Event::WreckDone { paid, pubs_rep } => {
                    if !paid.is_finite() || paid < 0. || pubs_rep != 5. { return Err(Error::Invalid); }
                    *wreck_done.as_mut().ok_or(Error::Invalid)? += 1.;
                    progress.earned += paid;
                    standing.fetch_done(pubs_rep);
                    changed.wreck_done = true;
                    changed.earned = true;
                    changed.pubs = true;
                }
                Event::FetchDone { paid, pubs_rep } => {
                    if !paid.is_finite() || paid < 0. || pubs_rep != 4. {
                        return Err(Error::Invalid);
                    }
                    *fetch_done.as_mut().ok_or(Error::Invalid)? += 1.;
                    progress.earned += paid;
                    standing.fetch_done(pubs_rep);
                    changed.fetch_done = true;
                    changed.earned = true;
                    changed.pubs = true;
                }
                // GaveUp/NoWork do not increment failed; Earn/Wallet mutations
                // belong to Core/runtime and Banner* duplicates are not awards.
                _ => {}
            }
        }
        if [after.done, after.failed, after.earned]
            .into_iter()
            .any(|n| !n.is_finite())
            || progress.done != after.done
            || progress.failed != after.failed
            || progress.earned != after.earned
            || after_courier.is_some_and(|expected| expected != courier_done)
            || after_tour.is_some_and(|expected| expected != tour_done)
            || after_fetch.is_some_and(|expected| expected != fetch_done)
            || after_wreck.is_some_and(|expected| expected != wreck_done)
            || after_getaway.is_some_and(|expected|expected!=getaway_done)
            || after_ambulance.is_some_and(|expected|expected!=ambulance_done)
            || after_fire.is_some_and(|expected|expected!=fire_done)
            || after_tram.is_some_and(|expected|expected!=tram_done)
        {
            return Err(Error::Invalid);
        }
        self.progress = progress;
        self.standing = standing;
        self.changed = changed;
        self.courier_done = courier_done;
        self.tour_done = tour_done;
        self.fetch_done = fetch_done;
        self.wreck_done = wreck_done;
        self.getaway_done=getaway_done;
        self.ambulance_done=ambulance_done;
        self.fire_done=fire_done;
        self.tram_done=tram_done;
        self.sequence = sequence;
        Ok(Observed::Applied)
    }
}
#[cfg(test)]
#[path = "native_mission_progress/tests.rs"]
mod tests;
