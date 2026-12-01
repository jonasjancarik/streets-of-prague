//! Main-ready source Taxi scheduler/passenger/dialog owner. Native admission is
//! still separate. No runtime fallback invents a car, passenger or cargo state.
use crate::{
    native_crowd::NativeCrowd,
    native_mission_dialog as dialog, native_mission_hud as hud,
    native_mission_passenger::{self as passenger, ActualCar, NativeMissionPassenger, RenderReady},
    native_motion::Key,
};
use sop_app::persistence::preferences::Lang;
use sop_core::{
    crowd::Wardrobe,
    money::{MoneyEvent, Wallet},
    network::WalkGraph,
    play::Ground,
    taxi_mission::{
        self as core, Error, Event as CoreEvent, Host, Input, Outcome, PassengerStep, Places, Plan,
        Progress, Snapshot, State, Vehicle,
    },
    vehicle::FourWheelClass,
};
use std::sync::Arc;
const MAX_EVENTS: usize = 32;
// Core has a fixed sixteen-record output, plus at most one synchronous Earn.
const MAX_CALL_EVENTS: usize = 17;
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
}
pub struct Receipt<'a> {
    scope: &'a Scope,
    sequence: u64,
    events: &'a [RuntimeEvent],
    progress: Progress,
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
}
/// Must resolve the actual SAME live car body, even when it is no longer driven.
/// Unknown/missing body is a typed error, never a false burnt shortcut.
pub trait CargoLookup {
    fn burnt(&mut self, key: Key) -> Result<bool, Error>;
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
            busy: self.busy,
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
}
#[derive(Clone, Copy)]
struct View {
    me: [f64; 2],
    busy: bool,
    target: Option<[f64; 2]>,
}
pub struct NativeMissionRuntime {
    epoch: u64,
    scope: Scope,
    sequence: u64,
    awaiting: bool,
    events: Vec<RuntimeEvent>,
    scheduler: core::TaxiMission<Key, dialog::Lease>,
    passenger: NativeMissionPassenger,
    dialog: dialog::State,
    hud: hud::State,
    prepared: Option<dialog::Prepared>,
    lang: Lang,
    note: Option<hud::Note>,
    run: Option<u64>,
    view: Option<View>,
    fault: Option<Error>,
    last_error: Option<Error>,
}
fn ui(e: dialog::Error) -> Error {
    match e {
        dialog::Error::Busy => Error::Unready("mission dialog busy"),
        dialog::Error::Limit => Error::Limit("mission UI text/publication"),
        dialog::Error::Stale => Error::Invalid("stale mission dialog lease"),
        dialog::Error::Invalid => Error::Invalid("mission UI input"),
    }
}
fn active_step(s: Snapshot<Key>) -> Option<PassengerStep> {
    if s.state != State::On {
        return None;
    }
    let step = s.step?;
    let first = usize::from(s.steps == 3);
    if step < first {
        None
    } else if step == first {
        Some(PassengerStep::Pickup)
    } else {
        Some(PassengerStep::Dropoff)
    }
}
impl NativeMissionRuntime {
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
            awaiting: false,
            events,
            scheduler: core::TaxiMission::new(progress)?,
            passenger: NativeMissionPassenger::new(),
            dialog: Default::default(),
            hud: Default::default(),
            prepared: None,
            lang,
            note: None,
            run: None,
            view: None,
            fault: None,
            last_error: None,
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
    pub fn snapshot(&self) -> Snapshot<Key> {
        self.scheduler.snapshot()
    }
    pub fn progress(&self) -> Progress {
        self.scheduler.progress()
    }
    pub fn plan(&self) -> Option<&Plan> {
        self.scheduler.plan()
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
            .or(self.scheduler.fault())
            .or(self.passenger.fault())
    }
    pub fn dialog_active(&self) -> bool {
        self.dialog.active()
    }
    pub fn dialog_rows(&self) -> &[String; dialog::ROWS] {
        self.dialog.rows()
    }
    pub fn current_line(&self) -> Option<&dialog::Line> {
        self.dialog.current_line()
    }
    pub fn target(&self) -> Option<[f64; 2]> {
        self.view.and_then(|v| v.target)
    }
    pub fn demand(&self) -> Option<[f64; 2]> {
        self.scheduler.plan().map(|p| {
            self.passenger.demand(
                active_step(self.snapshot()).unwrap_or(PassengerStep::Pickup),
                p,
            )
        })
    }
    pub fn receipt(&self) -> Option<Receipt<'_>> {
        self.awaiting.then_some(Receipt {
            scope: &self.scope,
            sequence: self.sequence,
            events: &self.events,
            progress: self.progress(),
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
        self.sequence += 1;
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
        if !dt.is_finite() || dt < 0. || dt > 0.1 {
            return Err(Error::Invalid("mission actual dt"));
        }
        self.begin(c)?;
        let input = c.input();
        let mut earn = None;
        let result = {
            let mut host = Adapter {
                context: c,
                passenger: &mut self.passenger,
                dialog: &mut self.dialog,
                prepared: &mut self.prepared,
                lang: self.lang,
                earn: &mut earn,
            };
            self.scheduler.update(dt, input, &mut host, wallet)
        };
        self.finish(c, result, earn)
    }
    pub fn key<G: Ground>(
        &mut self,
        key: core::Key,
        c: &mut Context<'_, G>,
    ) -> Result<bool, Error> {
        self.begin(c)?;
        if self.dialog.active() {
            self.dialog.handle(dialog::Key::Other);
            // No Core call happened: do not replay its preceding owned batch.
            return self.refresh(c).map(|_| true);
        }
        let input = c.input();
        let mut earn = None;
        let result = {
            let mut host = Adapter {
                context: c,
                passenger: &mut self.passenger,
                dialog: &mut self.dialog,
                prepared: &mut self.prepared,
                lang: self.lang,
                earn: &mut earn,
            };
            self.scheduler.key(key, input, &mut host)
        };
        let consumed = result.as_ref().copied().unwrap_or(false);
        self.finish(c, result.map(|_| ()), earn)?;
        Ok(consumed)
    }
    pub fn stop<G: Ground>(&mut self, c: &mut Context<'_, G>) -> Result<(), Error> {
        self.end(c, None)
    }
    pub fn interrupted<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        wasted: bool,
    ) -> Result<(), Error> {
        self.end(c, Some(wasted))
    }
    fn end<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        interrupted: Option<bool>,
    ) -> Result<(), Error> {
        self.begin(c)?;
        let mut earn = None;
        let result = {
            let mut host = Adapter {
                context: c,
                passenger: &mut self.passenger,
                dialog: &mut self.dialog,
                prepared: &mut self.prepared,
                lang: self.lang,
                earn: &mut earn,
            };
            if let Some(wasted) = interrupted {
                self.scheduler.interrupted(&mut host, wasted)
            } else {
                self.scheduler.stop(&mut host)
            }
        };
        self.finish(c, result, earn)
    }
    fn finish<G: Ground>(
        &mut self,
        c: &mut Context<'_, G>,
        mut result: Result<(), Error>,
        mut earn: Option<RuntimeEvent>,
    ) -> Result<(), Error> {
        // Core Cargo occurs before Wallet.onEarn, even though its owned records
        // are borrowed after return. Insert the actual synchronous receipt at
        // that source boundary, not at the beginning of the copied event batch.
        for event in self.scheduler.events().copied() {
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
            self.run = None;
        }
        if self.scheduler.snapshot().note_left <= 0. {
            self.note = None
        }
        if let Err(e) = self.refresh(c)
            && result.is_ok()
        {
            result = Err(e)
        }
        self.last_error = result.err();
        if let Some(e) = self.last_error
            && (!matches!(e, Error::Unready(_))
                || self.scheduler.fault().is_some()
                || self.passenger.fault().is_some())
        {
            self.fault = Some(e)
        }
        result
    }
    fn refresh<G: Ground>(&mut self, c: &Context<'_, G>) -> Result<(), Error> {
        let target = if let (Some(step), Some(plan)) = (active_step(self.snapshot()), self.plan()) {
            self.passenger.step_at(step, plan, c.crowd)?
        } else {
            None
        };
        self.view = Some(View {
            me: c.me,
            busy: c.busy,
            target,
        });
        let s = self.snapshot();
        self.hud
            .rows(hud::Input {
                lang: self.lang,
                snapshot: &s,
                plan: self.scheduler.plan(),
                me: c.me,
                target,
                busy: c.busy,
                note: self.note,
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
        self.check(epoch)?;
        if next_epoch < epoch || self.passenger.reserved() || self.dialog.active() {
            return Err(Error::Invalid(
                "mission import requires complete source stop",
            ));
        }
        self.scheduler.replace_progress_after_stop(progress)?;
        self.epoch = next_epoch;
        self.scope = Scope(Arc::new(()));
        self.sequence = 0;
        self.events.clear();
        self.awaiting = false;
        self.last_error = None;
        self.run = None;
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
            "pay":v.pay,"bonus":v.bonus,"pickup_limit":v.pickup_limit,"dropoff_limit":v.dropoff_limit
        }));
        let current_line = self
            .current_line()
            .map(|v| serde_json::json!({"who":v.who,"name":v.name,"text":v.text}));
        serde_json::json!({"profile":"native_known_source_taxi_runtime","epoch":self.epoch,"sequence":self.sequence,"awaiting_receipt":self.awaiting,"state":state,"run":self.run,"step":s.step,"steps":s.steps,"left":s.left,"offer_left":s.offer_left,"away":s.away,"pay":s.pay,"cargo":s.cargo,"sure":s.sure,"note_left":s.note_left,"progress":{"done":p.done,"failed":p.failed,"earned":p.earned},"plan":plan,"target":self.target(),"demand":self.demand(),"dialog":self.dialog.status(),"current_line":current_line,"passenger":self.passenger.status(),"events":self.events.iter().map(|e|format!("{e:?}")).collect::<Vec<_>>(),"fault":self.fault().map(error_status),"last_error":self.last_error.map(error_status)})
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
struct Adapter<'a, 'b, G> {
    context: &'a mut Context<'b, G>,
    passenger: &'a mut NativeMissionPassenger,
    dialog: &'a mut dialog::State,
    prepared: &'a mut Option<dialog::Prepared>,
    lang: Lang,
    earn: &'a mut Option<RuntimeEvent>,
}
impl<G: Ground> Host<Key> for Adapter<'_, '_, G> {
    type Dialog = dialog::Lease;
    fn places(&mut self) -> Result<Arc<Places>, Error> {
        Ok(self.context.places.clone())
    }
    fn rng(&mut self) -> Result<f64, Error> {
        let v = (self.context.random)();
        if v.is_finite() && (0. ..1.).contains(&v) {
            Ok(v)
        } else {
            Err(Error::Invalid("actual mission RNG"))
        }
    }
    fn preflight_accept(&mut self, plan: &Plan, briefing: bool) -> Result<(), Error> {
        self.dialog.preflight_play().map_err(ui)?;
        let prepared = dialog::Prepared::taxi_text(plan, self.lang).map_err(ui)?;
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
    fn cargo_burnt(&mut self, key: Key) -> Result<bool, Error> {
        self.context.cargo.burnt(key)
    }
    fn begin_dialog(&mut self, run: u64, _: &Plan, lines: &[&str]) -> Result<Self::Dialog, Error> {
        if lines != core::BRIEFING {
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
