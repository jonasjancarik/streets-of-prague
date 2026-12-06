//! Browser car radio owner: the shared Source Radio controller
//! (`sop_app::sound::radio`, Source src/radio.ts) on the page's one audio
//! context, with Source's `radio` intent and `radio-preferences` policy and
//! the actual occupied car lifetime key. The page (`browser/radio.mjs`) is
//! only the media adapter: it performs the effects this owner queues (an
//! <audio> element per stream through MediaElementSource into the existing
//! radio bus, the speaker filters, static and gain automation) and reports
//! media events back, stamped with the page context generation, the
//! controller identity and the stream generation. A stamp that is not one of
//! the current controller's streams is counted and ignored, so a cancelled or
//! stale element can never reach a later owner or audio context.
//!
//! Station draws are Source's `Math.random` (supplied by the host), never the
//! gameplay stream. Retained structures (the per-car station memory, the
//! effect queue) and the page's static noise buffer are paid from the Source
//! cache before allocation; the browser's own media buffering is not bounded
//! by this page and is reported as such.
use anyhow::{Context, Result, anyhow, ensure};
use sop_app::persistence::{
    Storage,
    preferences::{self, PersistenceOutcome},
    radio_preferences::{self, Policy, RadioPreferences, ResourceError},
};
use sop_app::sound::radio::{
    self as source, Budget, Command, ContextFrame, Controller, Effect, Linger, MediaEvent,
    Owner as Car, StreamToken, UnitRandom,
};
use sop_world::{
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::cell::RefCell;

/// Current browser primary car union, Original and one old-epoch linger.
/// Parked logical cohorts are not yet a browser producer; they need a census
/// prepayment before entering this host, not silent eviction of live history.
pub const MAX_CARS: usize = 1024 + 1 + 1; // admitted primary + Original + old-epoch linger
/// Six whole Source actions between page drains (each reserves 48 effects).
pub const QUEUE: usize = 6 * Budget::ACTION.effects as usize;
/// Private codec layout: Box<RawValue>, Vec<u16>, and allocation headers. Vec
/// growth can retain less than twice the bounded blocked-string count; all raw
/// bytes/UTF-16 units together are bounded by the 64KiB input/encoded document.
const POLICY_BYTES: usize = std::mem::size_of::<RadioPreferences>()
    + 2 * radio_preferences::MAX_BLOCKED
        * (std::mem::size_of::<Box<serde_json::value::RawValue>>()
            + std::mem::size_of::<Vec<u16>>()
            + 4 * std::mem::size_of::<usize>())
    + 4 * radio_preferences::MAX_BYTES
    + radio_preferences::MAX_LISTENERS * std::mem::size_of::<radio_preferences::ListenerId>();
/// Old+candidate codec ownership, raw copy/UTF-16 parsing and encoded write.
const PREFERENCE_RESERVE: usize = 2 * POLICY_BYTES + 6 * radio_preferences::MAX_BYTES;
// Six numeric Values per row plus its outer Array value, allocation headers,
// and simultaneous bounded numeric JSON text (32 bytes/number). The table,
// policy view and small diagnostic strings use the remaining 16KiB.
const WIRE_BYTES: usize = QUEUE
    * (7 * std::mem::size_of::<serde_json::Value>()
        + 4 * std::mem::size_of::<usize>()
        + 6 * 32
        + 16)
    + 16 * 1024;
/// The page's Source noiseBuffer for the loading static: two seconds of mono
/// f32 at the 44.1 kHz context the shared graphs require.
pub const STATIC_NOISE_BYTES: usize = 2 * 44_100 * 4;
const RATE: f64 = 44_100.;

/// Page media event codes (`radio.mjs` EVENT).
pub mod event {
    pub const PLAYING: u8 = 0;
    pub const ERROR: u8 = 1;
    /// The element paused (hold, end of data): Source reads `el.paused`.
    pub const PAUSE: u8 = 2;
    /// play() was refused by the browser's autoplay policy (NotAllowedError).
    pub const REJECTED: u8 = 3;
    /// A refused element started after a later trusted gesture.
    pub const RESUMED: u8 = 4;
}
/// Page effect row kinds: `[kind, context, generation, index, at, level]`.
pub mod row {
    pub const OPEN: u8 = 0;
    pub const CLOSE: u8 = 1;
    pub const PLAY: u8 = 2;
    pub const OUTPUT: u8 = 3;
    pub const GAIN: u8 = 4;
    pub const STATIC_START: u8 = 5;
    pub const STATIC_STOP: u8 = 6;
    pub const FAIL: u8 = 7;
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    kind: u8,
    context: usize,
    generation: u64,
    index: u8,
    at: f64,
    level: f64,
}
/// Mirror of one page element for Source's `el.paused` read.
#[derive(Clone, Copy, Debug)]
struct Media {
    stream: StreamToken,
    paused: bool,
    blocked: bool,
}
struct Session {
    controller: Controller,
    /// The page's audio context generation this controller belongs to.
    page: u32,
    media: [Option<Media>; 2],
    last: ContextFrame,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
struct Stats {
    attaches: u64,
    detaches: u64,
    commands: u64,
    refused: u64,
    stale_media: u64,
    playing: u64,
    media_errors: u64,
    pauses: u64,
    rejected_plays: u64,
    resumed: u64,
    warm: u64,
    warm_unavailable: u64,
    evicted_cars: u64,
    fails: u64,
}
/// The actual near-car query (Source main.ts warm). None where the host has
/// no complete query: no Warm call is made then, never a guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CarKey {
    pub epoch: u64,
    pub actor: sop_app::road_motion::Key,
}
#[derive(Clone, Copy, Debug)]
struct Memory {
    source: CarKey,
    owner: Car,
}
#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub near: bool,
    /// The actual lingering car's own gap, independently of the occupied car.
    pub near_linger: bool,
}
/// One render frame (Source Sound.update radio calls, then main.ts warm).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub page: u32,
    pub time: f64,
    pub dt: f64,
    /// The context runs and play is not held (pause, hidden page, holds).
    pub running: bool,
    /// Source sound preference.
    pub on: bool,
    /// Stored Source radio bus volume.
    pub volume: f64,
    /// The player drives (any vehicle); `four_wheel`: not a bike/motorbike.
    pub driving: bool,
    pub four_wheel: bool,
    /// The occupied car's lifetime key.
    pub key: u64,
    pub near: Option<Near>,
}

/// Source radio-preferences read: a storage failure or absent value is the
/// default policy (Source catch); an oversized/over-deep value is refused.
#[derive(Clone, Copy, Debug)]
pub enum PolicyReadError {
    Unavailable,
    Limit,
}
pub trait PolicyStorage: Storage {
    fn read_radio_policy(&self) -> std::result::Result<Option<String>, PolicyReadError>;
}
fn load_preferences(store: &impl PolicyStorage) -> Result<RadioPreferences> {
    match store.read_radio_policy() {
        Ok(Some(raw)) => {
            RadioPreferences::parse(&raw).map_err(|e| anyhow!("radio preferences: {e:?}"))
        }
        Ok(None) | Err(PolicyReadError::Unavailable) => Ok(RadioPreferences::default()),
        Err(PolicyReadError::Limit) => Err(anyhow!("radio preferences exceed bounded copy")),
    }
}
fn frame_at(time: f64) -> Result<ContextFrame> {
    ensure!(time.is_finite() && time >= 0., "invalid audio context time");
    ContextFrame::new((time * RATE).round() as u64).context("audio context time range")
}

struct Host<'a, S> {
    now: ContextFrame,
    random: &'a mut dyn FnMut() -> UnitRandom,
    queue: &'a mut Vec<Row>,
    media: &'a mut [Option<Media>; 2],
    cars: &'a mut Vec<Memory>,
    store: &'a mut S,
    intent: &'a mut Option<bool>,
    persistence: &'a mut Option<PersistenceOutcome>,
    failed: &'a mut Option<usize>,
    fails: &'a mut u64,
}
impl<S> Host<'_, S> {
    fn push(&mut self, kind: u8, stream: Option<StreamToken>, at: f64, level: f64) {
        // Admission reserved a whole action's effects; never grow the queue.
        assert!(
            self.queue.len() < self.queue.capacity(),
            "reserved radio effect queue"
        );
        self.queue.push(Row {
            kind,
            context: stream.map_or(0, |s| s.context()),
            generation: stream.map_or(0, |s| s.generation()),
            index: stream.map_or(0, |s| s.index() as u8),
            at,
            level,
        });
    }
    fn mirror(&mut self, stream: StreamToken) -> Option<&mut Media> {
        self.media.iter_mut().flatten().find(|m| m.stream == stream)
    }
}
impl<S: Storage> source::Effects for Host<'_, S> {
    type Permit = ();
    fn reserve(&mut self, budget: Budget) -> Result<(), ResourceError> {
        if self.queue.capacity() - self.queue.len() < usize::from(budget.effects) {
            return Err(ResourceError::Full);
        }
        Ok(())
    }
    fn clock(&mut self, _: &mut ()) -> ContextFrame {
        self.now
    }
    fn random(&mut self, _: &mut ()) -> UnitRandom {
        (self.random)()
    }
    fn emit(&mut self, _: &mut (), effect: Effect) {
        match effect {
            Effect::OwnerStation { key, index } => {
                if let Some(car) = self.cars.iter_mut().find(|c| c.owner.key == key) {
                    car.owner.remembered = Some(index);
                } else {
                    panic!("OwnerStation lacks its authenticated radio reference");
                }
            }
            Effect::Open { stream } => {
                let slot = self
                    .media
                    .iter_mut()
                    .find(|m| m.is_none())
                    .expect("source tuned/linger maximum two streams");
                *slot = Some(Media {
                    stream,
                    paused: true,
                    blocked: false,
                });
                self.push(row::OPEN, Some(stream), 0., 0.);
            }
            Effect::Close { stream } => {
                for m in self.media.iter_mut() {
                    if m.is_some_and(|m| m.stream == stream) {
                        *m = None;
                    }
                }
                self.push(row::CLOSE, Some(stream), 0., 0.);
            }
            Effect::Play { stream } => {
                // HTMLMediaElement.play() clears `paused` at once unless the
                // browser refuses it; a refusal is reported back (REJECTED).
                if let Some(m) = self.mirror(stream)
                    && !m.blocked
                {
                    m.paused = false;
                }
                self.push(row::PLAY, Some(stream), 0., 0.);
            }
            Effect::Output { at, level } => self.push(row::OUTPUT, None, at.seconds(), level),
            Effect::StreamGain { stream, at, level } => {
                self.push(row::GAIN, Some(stream), at.seconds(), level)
            }
            Effect::StaticStart { voice, at } => {
                self.push(row::STATIC_START, None, at.seconds(), 0.);
                let last = self.queue.last_mut().expect("pushed row");
                last.context = voice.context();
                last.generation = voice.generation();
            }
            Effect::StaticStop { voice, at } => {
                self.push(row::STATIC_STOP, None, at.seconds(), 0.);
                let last = self.queue.last_mut().expect("pushed row");
                last.context = voice.context();
                last.generation = voice.generation();
            }
            Effect::Fail { index } => {
                *self.failed = Some(index);
                *self.fails += 1;
                self.push(row::FAIL, None, 0., 0.);
                self.queue.last_mut().expect("pushed row").index = index as u8;
            }
        }
    }
    fn save_intent(&mut self, _: &mut (), on: bool) -> bool {
        *self.intent = Some(on);
        let outcome = preferences::save_radio_intent(on, self.store);
        *self.persistence = Some(outcome);
        outcome != PersistenceOutcome::Failed
    }
    fn radio_intent(&mut self, _: &mut ()) -> bool {
        preferences::radio_intent(self.store)
    }
    fn paused(&mut self, _: &mut (), stream: StreamToken) -> bool {
        // A browser-refused element waits for the next trusted gesture (the
        // page retries it then), so a held refusal is not replayed per frame.
        self.mirror(stream).is_some_and(|m| m.paused && !m.blocked)
    }
}

// Two synchronous borrows of the SAME storage owner: shared codec writes
// between controller preflight and its once-only listener commit. No await or
// JS callback can replace the controller inside this transaction.
struct PolicyStore<'a, 'b, S>(&'a RefCell<&'b mut S>);
impl<S: Storage> Storage for PolicyStore<'_, '_, S> {
    type Error = S::Error;
    fn length(&self) -> std::result::Result<usize, S::Error> {
        self.0.borrow().length()
    }
    fn key(&self, n: usize) -> std::result::Result<Option<String>, S::Error> {
        self.0.borrow().key(n)
    }
    fn get_item(&self, key: &str) -> std::result::Result<Option<String>, S::Error> {
        self.0.borrow().get_item(key)
    }
    fn set_item(&mut self, key: &str, value: &str) -> std::result::Result<(), S::Error> {
        self.0.borrow_mut().set_item(key, value)
    }
    fn remove_item(&mut self, key: &str) -> std::result::Result<(), S::Error> {
        self.0.borrow_mut().remove_item(key)
    }
}
struct PolicyHost<'a, 'b, S> {
    radio: &'a mut Radio,
    store: &'a RefCell<&'b mut S>,
    random: &'a mut dyn FnMut() -> UnitRandom,
}
impl<S: Storage> radio_preferences::PolicyEffects for PolicyHost<'_, '_, S> {
    type Permit = Option<source::PreparedAction<()>>;
    fn prepare_change(
        &mut self,
        policy: Policy,
        listeners: &[radio_preferences::ListenerId],
    ) -> std::result::Result<Self::Permit, ResourceError> {
        let Some(s) = self.radio.session.as_mut() else {
            assert!(listeners.is_empty());
            return Ok(None);
        };
        assert_eq!(
            listeners,
            &[radio_preferences::ListenerId(s.controller.context() as u64)]
        );
        let mut store = PolicyStore(self.store);
        let mut host = Host {
            now: s.last,
            random: self.random,
            queue: &mut self.radio.queue,
            media: &mut s.media,
            cars: &mut self.radio.cars,
            store: &mut store,
            intent: &mut self.radio.intent,
            persistence: &mut self.radio.persistence,
            failed: &mut self.radio.failed,
            fails: &mut self.radio.stats.fails,
        };
        s.controller
            .prepare(Command::PolicyChanged(policy), &mut host)
            .map(Some)
            .map_err(|e| match e {
                source::Error::Resource(e) => e,
                source::Error::Invalid => ResourceError::Generation,
            })
    }
    fn notify(
        &mut self,
        permit: &mut Self::Permit,
        listener: radio_preferences::ListenerId,
        _policy: Policy,
    ) {
        let s = self
            .radio
            .session
            .as_mut()
            .expect("prepared policy controller");
        assert_eq!(
            listener,
            radio_preferences::ListenerId(s.controller.context() as u64)
        );
        let mut store = PolicyStore(self.store);
        let mut host = Host {
            now: s.last,
            random: self.random,
            queue: &mut self.radio.queue,
            media: &mut s.media,
            cars: &mut self.radio.cars,
            store: &mut store,
            intent: &mut self.radio.intent,
            persistence: &mut self.radio.persistence,
            failed: &mut self.radio.failed,
            fails: &mut self.radio.stats.fails,
        };
        s.controller.commit(
            permit.take().expect("one prepared policy notification"),
            &mut host,
        );
        self.radio.stats.commands += 1;
    }
}
#[derive(Default)]
pub struct Radio {
    session: Option<Session>,
    cars: Vec<Memory>,
    queue: Vec<Row>,
    /// Source car.radio of the loaded save for the occupied car lifetime
    /// (native Remembered::source_value), until an actual OwnerStation write.
    restored: Option<(CarKey, i32)>,
    charge: Option<TemporaryCpu>,
    preferences: Option<RadioPreferences>,
    policy_persistence: Option<PersistenceOutcome>,
    next_reference: u64,
    now: f64,
    intent: Option<bool>,
    persistence: Option<PersistenceOutcome>,
    failed: Option<usize>,
    stats: Stats,
    refusal: Option<String>,
    last_error: Option<String>,
}
impl Radio {
    pub fn prepare_policy_ui(
        &mut self,
        cache: Option<&Cache<PreparedTile>>,
        store: &impl PolicyStorage,
    ) -> Result<()> {
        self.ensure_preferences(
            cache.context("radio settings require the Source tile cache admission")?,
            store,
        )
    }
    pub fn edit_policy<S: PolicyStorage>(
        &mut self,
        cache: Option<&Cache<PreparedTile>>,
        change: radio_preferences::Change<'_>,
        store: &mut S,
        random: &mut dyn FnMut() -> UnitRandom,
    ) -> Result<()> {
        let cache = cache.context("radio settings require the Source tile cache admission")?;
        self.ensure_preferences(cache, store)?;
        let _cold = cache
            .reserve_temporary_cpu(PREFERENCE_RESERVE)
            .context("radio policy old/candidate edit credit")?;
        let mut prefs = self.preferences.take().expect("paid policy");
        let storage = RefCell::new(store);
        let mut writer = PolicyStore(&storage);
        let mut effects = PolicyHost {
            radio: self,
            store: &storage,
            random,
        };
        let result = prefs.edit(change, &mut writer, &mut effects);
        self.preferences = Some(prefs);
        self.policy_persistence = Some(result.map_err(|e| anyhow!("radio policy refused: {e:?}"))?);
        Ok(())
    }
    pub fn policy_view(&self) -> serde_json::Value {
        let policy = self.preferences.as_ref().map(RadioPreferences::policy);
        serde_json::json!({"ready":policy.is_some(),"allowed":policy.map(|p|p.allowed),"distribution":policy.map(|p|if p.distribution==radio_preferences::Distribution::Audience{"audience"}else{"random"}),"stations":source::STATIONS.iter().map(|s|serde_json::json!({"id":s.id,"name":s.name})).collect::<Vec<_>>(),"persistence":self.policy_persistence.map(|p|format!("{p:?}"))})
    }
    /// Retained owner payload plus the page's static noise buffer.
    pub fn invoice() -> usize {
        std::mem::size_of::<Session>()
            + MAX_CARS * std::mem::size_of::<Memory>()
            + QUEUE * std::mem::size_of::<Row>()
            + STATIC_NOISE_BYTES
            + POLICY_BYTES
            + WIRE_BYTES
    }
    /// The actual same-Cache loan, including the paid page-side noise bank.
    /// Host ledger attribution must follow this owner through attach/detach.
    pub fn bytes(&self) -> usize {
        self.charge.as_ref().map_or(0, TemporaryCpu::bytes)
    }
    fn retained_bytes(&self) -> usize {
        self.session
            .as_ref()
            .map_or(0, |_| std::mem::size_of::<Session>())
            + self.cars.capacity() * std::mem::size_of::<Memory>()
            + self.queue.capacity() * std::mem::size_of::<Row>()
            + self
                .preferences
                .as_ref()
                .map_or(0, RadioPreferences::retained_bytes)
    }
    /// Source Sound.start constructs the Radio with the context: one owner
    /// for page audio context `page`. Paid from the Source cache before any
    /// owned allocation; the stored policy is parsed under a transient credit.
    /// Returns the authentic station table and the owner's identity.
    pub fn attach<S: PolicyStorage>(
        &mut self,
        cache: Option<&Cache<PreparedTile>>,
        page: u32,
        time: f64,
        streaming: bool,
        store: &mut S,
        random: &mut dyn FnMut() -> UnitRandom,
    ) -> Result<serde_json::Value> {
        if let Some(s) = &self.session {
            if s.page == page {
                return Ok(self.table());
            }
            let old = s.page;
            self.detach(old);
        }
        let result = self.construct(cache, page, time, streaming, store, random);
        match &result {
            Ok(()) => {
                self.refusal = None;
                self.stats.attaches += 1;
            }
            Err(e) => self.refusal = Some(format!("{e:#}")),
        }
        result.map(|()| self.table())
    }
    fn construct<S: PolicyStorage>(
        &mut self,
        cache: Option<&Cache<PreparedTile>>,
        page: u32,
        time: f64,
        streaming: bool,
        store: &mut S,
        random: &mut dyn FnMut() -> UnitRandom,
    ) -> Result<()> {
        ensure!(page > 0, "radio page context generation");
        let now = frame_at(time)?;
        let cache = cache.context("car radio requires the Source tile cache admission")?;
        self.ensure_preferences(cache, store)?;
        let policy = self
            .preferences
            .as_ref()
            .expect("paid radio preferences")
            .policy();
        let saved = preferences::radio_intent(store);
        let mut media = [None; 2];
        let mut host = Host {
            now,
            random,
            queue: &mut self.queue,
            media: &mut media,
            cars: &mut self.cars,
            store,
            intent: &mut self.intent,
            persistence: &mut self.persistence,
            failed: &mut self.failed,
            fails: &mut self.stats.fails,
        };
        let mut controller = Controller::new(saved, policy, &mut host)
            .map_err(|e| anyhow!("radio constructor: {e:?}"))?;
        controller
            .apply(Command::SetStreaming(streaming), &mut host)
            .map_err(|e| anyhow!("radio initial streaming: {e:?}"))?;
        *host.intent = Some(saved);
        self.preferences
            .as_mut()
            .expect("paid radio preferences")
            .register(radio_preferences::ListenerId(controller.context() as u64))
            .map_err(|e| anyhow!("radio policy listener: {e:?}"))?;
        self.session = Some(Session {
            controller,
            page,
            media,
            last: now,
        });
        self.now = time;
        Ok(())
    }
    fn ensure_preferences(
        &mut self,
        cache: &Cache<PreparedTile>,
        store: &impl PolicyStorage,
    ) -> Result<()> {
        if self.charge.is_none() {
            let bound = Self::invoice();
            let charge = cache
                .reserve_temporary_cpu(bound)
                .with_context(|| format!("car radio CPU admission ({bound} B)"))?;
            ensure!(cache.owns_temporary_cpu(&charge), "car radio loan owner");
            let mut cars = Vec::new();
            let mut queue = Vec::new();
            cars.try_reserve_exact(MAX_CARS)
                .map_err(|e| anyhow!("car radio station memory: {e}"))?;
            queue
                .try_reserve_exact(QUEUE)
                .map_err(|e| anyhow!("car radio effect queue: {e}"))?;
            self.cars = cars;
            self.queue = queue;
            self.charge = Some(charge);
        }
        if self.preferences.is_none() {
            let _cold = cache
                .reserve_temporary_cpu(PREFERENCE_RESERVE)
                .context("car radio preference parse credit")?;
            let prefs = load_preferences(store)?;
            ensure!(
                prefs.retained_bytes() <= POLICY_BYTES,
                "radio policy actual retained bound"
            );
            self.preferences = Some(prefs);
        }
        Ok(())
    }
    /// The page closed context `page` and every element of it: the owner and
    /// its undelivered effects go. Car stations (Source car.radio) stay.
    pub fn detach(&mut self, page: u32) {
        if self.session.as_ref().is_some_and(|s| s.page == page) {
            if let (Some(prefs), Some(session)) = (&mut self.preferences, &self.session) {
                prefs.unregister(radio_preferences::ListenerId(
                    session.controller.context() as u64
                ));
            }
            self.session = None;
            self.queue.clear();
            self.stats.detaches += 1;
        }
    }
    /// A loaded save / new scene: the old car lifetimes end. Entries the live
    /// owner still holds (current car, lingering car) stay until it moves.
    pub fn begin_epoch(&mut self) {
        let keep = self.session.as_ref().map(|s| {
            (
                s.controller.owner().map(|o| o.key),
                s.controller.lingering().map(|l| l.key),
            )
        });
        self.cars.retain(|c| {
            keep.is_some_and(|(o, l)| Some(c.owner.key) == o || Some(c.owner.key) == l)
        });
        self.restored = None;
    }
    /// Source load: `car.radio` of the restored occupied car (native
    /// Remembered::source_value; an invalid number selects on entry).
    pub fn restore(&mut self, key: CarKey, value: Option<i32>) {
        self.restored = value.map(|v| (key, v));
    }
    fn remembered_seed(&self, key: u64) -> Option<i32> {
        let row = self.cars.iter().find(|c| c.owner.key == key)?;
        self.written(row.source).or_else(|| {
            self.restored
                .filter(|(k, _)| *k == row.source)
                .map(|(_, v)| v)
        })
    }
    /// Only actual OwnerStation writes (the Source value of car.radio to save).
    pub fn written(&self, key: CarKey) -> Option<i32> {
        let row = self.cars.iter().find(|c| c.source == key)?;
        self.session
            .as_ref()
            .and_then(|s| s.controller.owner())
            .filter(|o| o.key == row.owner.key)
            .and_then(|o| o.remembered)
            .or(row.owner.remembered)
    }
    pub fn lingering(&self) -> Option<Linger> {
        self.session.as_ref().and_then(|s| s.controller.lingering())
    }
    /// Source `sound.radioOn` getter while a Radio exists: a station is tuned.
    pub fn tuned(&self) -> Option<bool> {
        self.session
            .as_ref()
            .map(|s| s.controller.station().is_some())
    }
    pub fn station(&self) -> Option<&'static source::Station> {
        self.session.as_ref().and_then(|s| s.controller.station())
    }
    pub fn station_index(&self) -> i32 {
        self.session
            .as_ref()
            .map_or(-1, |s| s.controller.station_index())
    }
    pub fn persistence(&self) -> Option<PersistenceOutcome> {
        self.persistence
    }
    /// One Source command at page time `time` (None: the latest frame time).
    pub fn command<S: Storage>(
        &mut self,
        mut command: Command,
        time: Option<f64>,
        store: &mut S,
        random: &mut dyn FnMut() -> UnitRandom,
    ) -> Result<source::Receipt> {
        ensure!(
            self.session.is_some(),
            "no car radio owner (sound has not started)"
        );
        if let Some(t) = time {
            frame_at(t)?;
            self.now = t;
        }
        if let Command::Update {
            owner: Some(ref mut car),
            ..
        } = command
        {
            car.remembered = self.remembered_seed(car.key);
            ensure!(
                self.cars.iter().any(|c| c.owner.key == car.key),
                "actual radio owner reference absent"
            );
        }
        let Self {
            session,
            cars,
            queue,
            now,
            intent,
            persistence,
            failed,
            stats,
            ..
        } = self;
        let s = session.as_mut().expect("checked radio owner");
        let at = frame_at(*now)?.max(s.last);
        s.last = at;
        let mut host = Host {
            now: at,
            random,
            queue,
            media: &mut s.media,
            cars,
            store,
            intent,
            persistence,
            failed,
            fails: &mut stats.fails,
        };
        match s.controller.apply(command, &mut host) {
            Ok(receipt) => {
                stats.commands += 1;
                Ok(receipt)
            }
            Err(e) => {
                stats.refused += 1;
                Err(anyhow!("radio command refused: {e:?}"))
            }
        }
    }
    /// Resolve only in the existing paid station-memory rows. No actor is
    /// issued here; Controller references cannot alias a fresh city namespace.
    pub fn reference(&mut self, source: CarKey, retired: Option<CarKey>) -> Result<u64> {
        if let Some(row) = self.cars.iter().find(|c| c.source == source) {
            return Ok(row.owner.key);
        }
        if self.cars.len() == MAX_CARS
            && let Some(retired) = retired
            && let Some(at) = self
                .cars
                .iter()
                .position(|c| c.source == retired && !self.held(c.owner.key))
        {
            self.cars.remove(at);
            self.stats.evicted_cars += 1;
        }
        ensure!(
            self.cars.len() < MAX_CARS && self.cars.len() < self.cars.capacity(),
            "complete admitted radio car memory capacity"
        );
        let key = self
            .next_reference
            .checked_add(1)
            .context("radio reference exhausted")?;
        self.next_reference = key;
        self.cars.push(Memory {
            source,
            owner: Car {
                key,
                remembered: None,
            },
        });
        Ok(key)
    }
    pub fn source_for_reference(&self, key: u64) -> Option<CarKey> {
        self.cars
            .iter()
            .find(|r| r.owner.key == key)
            .map(|r| r.source)
    }
    pub fn retirable(&self) -> impl Iterator<Item = CarKey> + '_ {
        self.cars
            .iter()
            .filter(|r| !self.held(r.owner.key))
            .map(|r| r.source)
    }
    fn held(&self, key: u64) -> bool {
        self.session.as_ref().is_some_and(|s| {
            s.controller.owner().is_some_and(|o| o.key == key)
                || s.controller.lingering().is_some_and(|l| l.key == key)
        })
    }
    pub fn full(&self) -> bool {
        self.cars.len() == MAX_CARS
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One authentic page/context/stream media-event transaction; all stamp fields are checked before effects"
    )]
    pub fn media<S: Storage>(
        &mut self,
        page: u32,
        context: usize,
        generation: u64,
        kind: u8,
        time: f64,
        store: &mut S,
        random: &mut dyn FnMut() -> UnitRandom,
    ) -> Result<()> {
        ensure!(kind <= event::RESUMED, "unknown radio media event");
        let Some(s) = self
            .session
            .as_mut()
            .filter(|s| s.page == page && s.controller.context() == context)
        else {
            self.stats.stale_media += 1;
            return Ok(());
        };
        let Some(stream) = s
            .controller
            .streams()
            .find(|t| t.generation() == generation)
        else {
            self.stats.stale_media += 1;
            return Ok(());
        };
        let m = s
            .media
            .iter_mut()
            .flatten()
            .find(|m| m.stream == stream)
            .context("radio media mirror")?;
        let event = match kind {
            event::PLAYING => {
                m.paused = false;
                m.blocked = false;
                self.stats.playing += 1;
                MediaEvent::Playing
            }
            event::ERROR => {
                self.stats.media_errors += 1;
                MediaEvent::Error
            }
            event::PAUSE => {
                m.paused = true;
                self.stats.pauses += 1;
                return Ok(());
            }
            event::REJECTED => {
                m.paused = true;
                m.blocked = true;
                self.stats.rejected_plays += 1;
                return Ok(());
            }
            _ => {
                m.paused = false;
                m.blocked = false;
                self.stats.resumed += 1;
                return Ok(());
            }
        };
        self.command(Command::Media { stream, event }, Some(time), store, random)
            .map(|_| ())
    }
    /// Source Sound.update radio calls then main.ts warm, once per render
    /// frame of context `page`. A refused per-frame command (an undrained
    /// queue) is recorded; the next frame states the same inputs again.
    pub fn frame<S: Storage>(
        &mut self,
        f: Frame,
        store: &mut S,
        random: &mut dyn FnMut() -> UnitRandom,
    ) -> Result<()> {
        if !self.session.as_ref().is_some_and(|s| s.page == f.page) {
            return Ok(());
        }
        ensure!(f.dt.is_finite() && f.dt >= 0., "invalid radio frame dt");
        frame_at(f.time)?;
        self.now = f.time;
        let streaming = f.running && f.on && f.volume > 0.;
        let mut run = |radio: &mut Self, c: Command| {
            if let Err(e) = radio.command(c, None, store, random) {
                radio.last_error = Some(format!("{e:#}"));
            }
        };
        run(&mut *self, Command::SetStreaming(streaming));
        run(
            &mut *self,
            Command::Update {
                want: f.running && f.on && f.driving && f.four_wheel,
                owner: (f.driving && f.four_wheel).then_some(Car {
                    key: f.key,
                    remembered: None,
                }),
            },
        );
        match f.near {
            Some(n) => {
                let near_linger = n.near_linger;
                run(
                    &mut *self,
                    Command::Warm {
                        near: n.near,
                        dt: f.dt,
                        near_linger,
                    },
                );
                self.stats.warm += 1;
            }
            None => self.stats.warm_unavailable += 1,
        }
        Ok(())
    }
    /// The queued effects for the page, in commit order; the queue empties.
    pub fn take(&mut self) -> serde_json::Value {
        let rows: Vec<_> = self
            .queue
            .iter()
            .map(|r| serde_json::json!([r.kind, r.context, r.generation, r.index, r.at, r.level]))
            .collect();
        self.queue.clear();
        serde_json::Value::Array(rows)
    }
    fn table(&self) -> serde_json::Value {
        serde_json::json!({
            "context": self.session.as_ref().map(|s| s.controller.context()),
            "stations": source::STATIONS.iter().map(|s| serde_json::json!({"id":s.id,"name":s.name,"url":s.url})).collect::<Vec<_>>(),
            "noise_bytes": STATIC_NOISE_BYTES,
            "queue": QUEUE,
        })
    }
    pub fn status(&self) -> serde_json::Value {
        let c = self.session.as_ref().map(|s| &s.controller);
        serde_json::json!({
            "owner": if c.is_some() { "installed" } else if self.refusal.is_some() { "refused" } else { "awaiting_sound_start" },
            "refusal": self.refusal,
            "page": self.session.as_ref().map(|s| s.page),
            "context": c.map(|c| c.context()),
            "station": c.and_then(|c| c.station()).map(|s| s.name),
            "station_id": c.and_then(|c| c.station()).map(|s| s.id),
            "station_index": self.station_index(),
            "intent": self.intent,
            "persistence": self.persistence.map(|p| format!("{p:?}")),
            "want": c.map(|c| c.wants_audio()),
            "streaming": c.map(|c| c.streaming()),
            "warm": c.map(|c| c.warm()),
            "output_level": c.map(|c| c.output_level()),
            "loading_static": c.map(|c| c.has_loading_static()),
            "owner_key": c.and_then(|c| c.owner()).map(|o| o.key),
            "lingering": c.and_then(|c| c.lingering()).map(|l| serde_json::json!({"key":l.key,"index":l.index,"away":l.away})),
            "streams": self.session.as_ref().map(|s| s.media.iter().flatten().map(|m| serde_json::json!({"generation":m.stream.generation(),"index":m.stream.index(),"paused":m.paused,"blocked":m.blocked})).collect::<Vec<_>>()),
            "cars": self.cars.len(),
            "restored": self.restored.map(|(key, value)| serde_json::json!({"key":key,"value":value})),
            "failed_station": self.failed,
            "pending_effects": self.queue.len(),
            "stats": self.stats,
            "last_error": self.last_error,
            "retained_bytes": self.retained_bytes(),
            "page_noise_bytes": STATIC_NOISE_BYTES,
            "cpu_charge": self.charge.as_ref().map(TemporaryCpu::bytes),
            "invoice": Self::invoice(),
            "preference_retained_bound":POLICY_BYTES,
            "preference_edit_temporary_bound":PREFERENCE_RESERVE,
            "policy":self.policy_view(),
            "car_capacity":MAX_CARS,
            "logical_scope":"current browser primary1024 plus Original and old-epoch linger; future parked cohort requires census funding",
            "media_buffering": "browser_managed_unbounded_by_page",
        })
    }
}
