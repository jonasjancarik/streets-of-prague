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

/// Remembered car stations (native live radio bound).
pub const MAX_CARS: usize = 1025;
/// Six whole Source actions between page drains (each reserves 48 effects).
pub const QUEUE: usize = 6 * Budget::ACTION.effects as usize;
/// Transient credit while the stored policy is parsed (native reserve).
const PREFERENCE_RESERVE: usize = 512 * 1024;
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
#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub near: bool,
    /// The walker's gap to the car that owns a lingering station, if that
    /// car is the queried one (Source `lc.gap(walker) < 30`).
    pub gap: f64,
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
fn load_policy(store: &impl Storage) -> Result<Policy> {
    match store.get_item(radio_preferences::KEY) {
        Ok(Some(raw)) => RadioPreferences::parse(&raw)
            .map(|p| p.policy())
            .map_err(|e| anyhow!("radio preferences: {e:?}")),
        Ok(None) | Err(_) => Ok(Policy::default()),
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
    cars: &'a mut Vec<Car>,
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
                if let Some(car) = self.cars.iter_mut().find(|c| c.key == key) {
                    car.remembered = Some(index);
                } else {
                    // The caller evicted an entry before a full admission.
                    assert!(self.cars.len() < self.cars.capacity(), "reserved car memory");
                    self.cars.push(Car {
                        key,
                        remembered: Some(index),
                    });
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

#[derive(Default)]
pub struct Radio {
    session: Option<Session>,
    cars: Vec<Car>,
    queue: Vec<Row>,
    /// Source car.radio of the loaded save for the occupied car lifetime
    /// (native Remembered::source_value), until an actual OwnerStation write.
    restored: Option<(u64, i32)>,
    charge: Option<TemporaryCpu>,
    now: f64,
    intent: Option<bool>,
    persistence: Option<PersistenceOutcome>,
    failed: Option<usize>,
    stats: Stats,
    refusal: Option<String>,
    last_error: Option<String>,
}
impl Radio {
    /// Retained owner payload plus the page's static noise buffer.
    pub fn invoice() -> usize {
        std::mem::size_of::<Session>()
            + MAX_CARS * std::mem::size_of::<Car>()
            + QUEUE * std::mem::size_of::<Row>()
            + STATIC_NOISE_BYTES
    }
    fn retained_bytes(&self) -> usize {
        self.session.as_ref().map_or(0, |_| std::mem::size_of::<Session>())
            + self.cars.capacity() * std::mem::size_of::<Car>()
            + self.queue.capacity() * std::mem::size_of::<Row>()
    }
    /// Source Sound.start constructs the Radio with the context: one owner
    /// for page audio context `page`. Paid from the Source cache before any
    /// owned allocation; the stored policy is parsed under a transient credit.
    /// Returns the authentic station table and the owner's identity.
    pub fn attach<S: Storage>(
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
    fn construct<S: Storage>(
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
        if self.charge.is_none() {
            let bound = Self::invoice();
            let charge = cache
                .reserve_temporary_cpu(bound)
                .with_context(|| format!("car radio CPU admission ({bound} B)"))?;
            ensure!(cache.owns_temporary_cpu(&charge), "car radio loan owner");
            self.cars
                .try_reserve_exact(MAX_CARS)
                .map_err(|e| anyhow!("car radio station memory: {e}"))?;
            self.queue
                .try_reserve_exact(QUEUE)
                .map_err(|e| anyhow!("car radio effect queue: {e}"))?;
            self.charge = Some(charge);
        }
        let policy = {
            let _cold = cache
                .reserve_temporary_cpu(PREFERENCE_RESERVE)
                .context("car radio preference parse credit")?;
            load_policy(store)?
        };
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
        // Source Sound.start: setStreaming(on && !hidden && volume > 0).
        controller
            .apply(Command::SetStreaming(streaming), &mut host)
            .map_err(|e| anyhow!("radio initial streaming: {e:?}"))?;
        *host.intent = Some(saved);
        self.session = Some(Session {
            controller,
            page,
            media,
            last: now,
        });
        self.now = time;
        Ok(())
    }
    /// The page closed context `page` and every element of it: the owner and
    /// its undelivered effects go. Car stations (Source car.radio) stay.
    pub fn detach(&mut self, page: u32) {
        if self.session.as_ref().is_some_and(|s| s.page == page) {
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
        self.cars
            .retain(|c| keep.is_some_and(|(o, l)| Some(c.key) == o || Some(c.key) == l));
        self.restored = None;
    }
    /// Source load: `car.radio` of the restored occupied car (native
    /// Remembered::source_value; an invalid number selects on entry).
    pub fn restore(&mut self, key: u64, value: Option<i32>) {
        self.restored = value.map(|v| (key, v));
    }
    fn remembered_seed(&self, key: u64) -> Option<i32> {
        self.written(key)
            .or_else(|| self.restored.filter(|(k, _)| *k == key).map(|(_, v)| v))
    }
    /// Only actual OwnerStation writes (the Source value of car.radio to save).
    pub fn written(&self, key: u64) -> Option<i32> {
        self.session
            .as_ref()
            .and_then(|s| s.controller.owner())
            .filter(|o| o.key == key)
            .and_then(|o| o.remembered)
            .or_else(|| self.cars.iter().find(|c| c.key == key).and_then(|c| c.remembered))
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
        ensure!(self.session.is_some(), "no car radio owner (sound has not started)");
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
            self.make_room(car.key);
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
    /// Full car memory: forget the oldest entry the owner does not hold.
    fn make_room(&mut self, key: u64) {
        if self.cars.len() < MAX_CARS || self.cars.iter().any(|c| c.key == key) {
            return;
        }
        let s = self.session.as_ref().map(|s| &s.controller);
        let held = |k: u64| {
            s.is_some_and(|c| {
                c.owner().is_some_and(|o| o.key == k) || c.lingering().is_some_and(|l| l.key == k)
            })
        };
        if let Some(at) = self.cars.iter().position(|c| !held(c.key)) {
            self.cars.remove(at);
            self.stats.evicted_cars += 1;
        }
    }
    /// A page media event for (page context, controller, stream generation).
    /// Anything but a current stream of the current controller is stale.
    #[allow(clippy::too_many_arguments, reason = "Complete page media stamp")]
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
        let Some(stream) = s.controller.streams().find(|t| t.generation() == generation) else {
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
        if !f.running || !f.on {
            run(&mut *self, Command::Update { want: false, owner: None });
        }
        run(
            &mut *self,
            Command::Update {
                want: f.running && f.on && f.driving && f.four_wheel,
                owner: f.driving.then_some(Car {
                    key: f.key,
                    remembered: None,
                }),
            },
        );
        match f.near {
            Some(n) => {
                let near_linger = self.lingering().is_some_and(|l| l.key == f.key && n.gap < 30.);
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
            "media_buffering": "browser_managed_unbounded_by_page",
        })
    }
}
