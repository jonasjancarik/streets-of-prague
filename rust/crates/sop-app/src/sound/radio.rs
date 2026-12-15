//! Synchronous source Radio controller. No media, decoder, DSP or actor producer.
use crate::persistence::radio_preferences::{Distribution, Policy, ResourceError};
use std::sync::atomic::{AtomicUsize, Ordering};
static NEXT_CONTEXT: AtomicUsize = AtomicUsize::new(1);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Station {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
}
pub const STATIONS: [Station; 10] = [
    Station {
        id: "wave",
        name: "ČRo Wave",
        url: "https://rozhlas.stream/wave_mp3_128.mp3",
    },
    Station {
        id: "beat",
        name: "Radio Beat",
        url: "https://icecast2.play.cz/radiobeat128.mp3",
    },
    Station {
        id: "hit80",
        name: "Hitrádio Osmdesátka",
        url: "https://ice.abradio.cz/hit80128.mp3",
    },
    Station {
        id: "hit90",
        name: "Hitrádio Devadesátka",
        url: "https://ice.abradio.cz/hit90128.mp3",
    },
    Station {
        id: "oldies",
        name: "Oldies Rádio",
        url: "https://ice.abradio.cz/oldiesradio128.mp3",
    },
    Station {
        id: "kiss",
        name: "Kiss",
        url: "https://icecast4.play.cz/kiss128.mp3",
    },
    Station {
        id: "evropa2",
        name: "Evropa 2",
        url: "https://ice.actve.net/fm-evropa2-128",
    },
    Station {
        id: "casrock",
        name: "Čas Rock",
        url: "https://icecast6.play.cz/casrock128.mp3",
    },
    Station {
        id: "vltava",
        name: "ČRo Vltava",
        url: "https://icecast5.play.cz/cro3-128.mp3",
    },
    Station {
        id: "paradise",
        name: "Radio Paradise",
        url: "https://stream.radioparadise.com/mp3-128",
    },
];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitRandom(f64);
impl UnitRandom {
    pub fn new(v: f64) -> Option<Self> {
        (v.is_finite() && (0. ..1.).contains(&v)).then_some(Self(v))
    }
    pub fn value(self) -> f64 {
        self.0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContextFrame(u64);
impl ContextFrame {
    pub fn new(v: u64) -> Option<Self> {
        (v <= 1u64 << 53).then_some(Self(v))
    }
    pub fn frames(self) -> u64 {
        self.0
    }
    pub fn seconds(self) -> f64 {
        self.0 as f64 / 44100.
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamToken {
    context: usize,
    index: u8,
    generation: u64,
}
impl StreamToken {
    pub fn context(self) -> usize {
        self.context
    }
    pub fn index(self) -> usize {
        self.index as usize
    }
    pub fn generation(self) -> u64 {
        self.generation
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaticToken {
    context: usize,
    generation: u64,
}
impl StaticToken {
    pub fn context(self) -> usize {
        self.context
    }
    pub fn generation(self) -> u64 {
        self.generation
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    pub key: u64,
    pub remembered: Option<i32>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Linger {
    pub key: u64,
    pub index: i32,
    pub away: f64,
}
#[derive(Clone, Copy, Debug)]
pub enum MediaEvent {
    Playing,
    Error,
}
#[derive(Clone, Copy, Debug)]
pub enum Command {
    Next,
    Prev,
    Pick(i32),
    Set(bool),
    SetStreaming(bool),
    Update {
        want: bool,
        owner: Option<Owner>,
    },
    Warm {
        near: bool,
        dt: f64,
        near_linger: bool,
    },
    PolicyChanged(Policy),
    Media {
        stream: StreamToken,
        event: MediaEvent,
    },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    OwnerStation {
        key: u64,
        index: i32,
    },
    Open {
        stream: StreamToken,
    },
    Close {
        stream: StreamToken,
    },
    Play {
        stream: StreamToken,
    },
    Output {
        at: ContextFrame,
        level: f64,
    },
    StreamGain {
        stream: StreamToken,
        at: ContextFrame,
        level: f64,
    },
    StaticStart {
        voice: StaticToken,
        at: ContextFrame,
    },
    StaticStop {
        voice: StaticToken,
        at: ContextFrame,
    },
    Fail {
        index: usize,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub effects: u16,
    pub owner_writes: u8,
    pub intent_writes: u8,
    pub closes: u8,
    pub opens: u8,
    pub static_starts: u8,
    pub static_stops: u8,
    pub clock_reads: u8,
    pub random_draws: u8,
}
impl Budget {
    pub const ACTION: Self = Self {
        effects: 48,
        owner_writes: 2,
        intent_writes: 2,
        closes: 2,
        opens: 1,
        static_starts: 1,
        static_stops: 1,
        clock_reads: 3,
        random_draws: 2,
    };
    pub const CONSTRUCTOR: Self = Self {
        effects: 0,
        owner_writes: 0,
        intent_writes: 0,
        closes: 0,
        opens: 0,
        static_starts: 0,
        static_stops: 0,
        clock_reads: 0,
        random_draws: 1,
    };
}
/// reserve must own complete fixed capacity. All later methods are synchronous
/// and infallible after admission; providers cannot throw/reenter this owner.
/// Real media error notifications are later source Media events, not commit
/// errors. A bare rejected play promise remains source-ignored.
pub trait Effects {
    type Permit;
    fn reserve(&mut self, budget: Budget) -> Result<Self::Permit, ResourceError>;
    fn clock(&mut self, permit: &mut Self::Permit) -> ContextFrame;
    fn random(&mut self, permit: &mut Self::Permit) -> UnitRandom;
    fn emit(&mut self, permit: &mut Self::Permit, effect: Effect);
    fn save_intent(&mut self, permit: &mut Self::Permit, on: bool) -> bool;
    fn radio_intent(&mut self, permit: &mut Self::Permit) -> bool;
    fn paused(&mut self, permit: &mut Self::Permit, stream: StreamToken) -> bool;
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Receipt {
    pub effects: u16,
    pub persistence_failures: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Resource(ResourceError),
}
/// Non-clone, private command/permit/revision: no post-store capacity retry.
pub struct PreparedAction<P> {
    command: Command,
    revision: u64,
    permit: P,
    identity: usize,
}
struct Io<'a, E: Effects> {
    effects: &'a mut E,
    permit: E::Permit,
    receipt: Receipt,
    last: ContextFrame,
}
impl<E: Effects> Io<'_, E> {
    fn now(&mut self) -> ContextFrame {
        let at = self.effects.clock(&mut self.permit);
        assert!(
            at >= self.last,
            "source context provider moved backwards after admission"
        );
        self.last = at;
        at
    }
    fn random(&mut self) -> UnitRandom {
        self.effects.random(&mut self.permit)
    }
    fn emit(&mut self, e: Effect) {
        self.receipt.effects += 1;
        assert!(
            self.receipt.effects <= Budget::ACTION.effects,
            "reserved source effects exceeded bound"
        );
        self.effects.emit(&mut self.permit, e);
    }
    fn save(&mut self, on: bool) {
        if !self.effects.save_intent(&mut self.permit, on) {
            self.receipt.persistence_failures += 1;
        }
    }
    fn saved(&mut self) -> bool {
        self.effects.radio_intent(&mut self.permit)
    }
    fn paused(&mut self, s: StreamToken) -> bool {
        self.effects.paused(&mut self.permit, s)
    }
}
pub fn select_station(policy: Policy, not: i32, random: UnitRandom) -> i32 {
    let avoid = policy.distribution == Distribution::Random
        && (0..10).any(|i| i != not && policy.allows(i));
    let pool = |i: usize| policy.allowed[i] && (!avoid || i as i32 != not);
    let mut ticket = random.0
        * (0..10)
            .filter(|&i| pool(i))
            .map(|i| policy.weight(i))
            .sum::<f64>();
    let mut last = -1;
    for i in (0..10).filter(|&i| pool(i)) {
        last = i as i32;
        ticket -= policy.weight(i);
        if ticket < 0. {
            return i as i32;
        }
    }
    last
}
pub struct Controller {
    identity: usize,
    policy: Policy,
    distribution: Distribution,
    tuned: i32,
    want: bool,
    streaming: bool,
    output: f64,
    away: f64,
    warm: bool,
    owner: Option<Owner>,
    linger: Option<Linger>,
    streams: [Option<StreamToken>; 2],
    static_voice: Option<StaticToken>,
    next_stream: u64,
    next_static: u64,
    revision: u64,
    last: ContextFrame,
}
impl Controller {
    pub fn new(
        saved_intent: bool,
        policy: Policy,
        effects: &mut impl Effects,
    ) -> Result<Self, ResourceError> {
        let identity = NEXT_CONTEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| ResourceError::Generation)?;
        let mut permit = effects.reserve(Budget::CONSTRUCTOR)?;
        let tuned = if saved_intent {
            select_station(policy, -1, effects.random(&mut permit))
        } else {
            -1
        };
        Ok(Self {
            identity,
            policy,
            distribution: policy.distribution,
            tuned,
            want: false,
            streaming: true,
            output: 0.,
            away: 0.,
            warm: false,
            owner: None,
            linger: None,
            streams: [None; 2],
            static_voice: None,
            next_stream: 1,
            next_static: 1,
            revision: 0,
            last: ContextFrame(0),
        })
    }
    pub fn prepare<E: Effects>(
        &self,
        command: Command,
        effects: &mut E,
    ) -> Result<PreparedAction<E::Permit>, Error> {
        if matches!(command,Command::Warm{dt,..}if !dt.is_finite()||dt<0.) {
            return Err(Error::Invalid);
        }
        if self.next_stream == u64::MAX || self.next_static == u64::MAX || self.revision == u64::MAX
        {
            return Err(Error::Resource(ResourceError::Generation));
        }
        let permit = effects
            .reserve(self.demand(command))
            .map_err(Error::Resource)?;
        Ok(PreparedAction {
            command,
            revision: self.revision,
            permit,
            identity: self.identity,
        })
    }
    pub fn apply<E: Effects>(
        &mut self,
        command: Command,
        effects: &mut E,
    ) -> Result<Receipt, Error> {
        let p = self.prepare(command, effects)?;
        Ok(self.commit(p, effects))
    }
    pub fn commit<E: Effects>(
        &mut self,
        prepared: PreparedAction<E::Permit>,
        effects: &mut E,
    ) -> Receipt {
        assert!(
            prepared.identity == self.identity,
            "source radio reservation belongs to another controller"
        );
        assert_eq!(
            prepared.revision, self.revision,
            "stale/reentrant source radio reservation"
        );
        self.revision += 1;
        let mut io = Io {
            effects,
            permit: prepared.permit,
            receipt: Receipt::default(),
            last: self.last,
        };
        self.run(prepared.command, &mut io);
        self.last = io.last;
        io.receipt
    }
    fn select(&self, not: i32, io: &mut Io<'_, impl Effects>) -> i32 {
        select_station(self.policy, not, io.random())
    }
    fn write_owner(&mut self, index: i32, io: &mut Io<'_, impl Effects>) {
        if let Some(o) = &mut self.owner {
            o.remembered = Some(index);
            io.emit(Effect::OwnerStation { key: o.key, index });
        }
    }
    fn end_static(&mut self, io: &mut Io<'_, impl Effects>) {
        if let Some(voice) = self.static_voice.take() {
            let at = io.now();
            io.emit(Effect::StaticStop { voice, at });
        }
    }
    fn start_static(&mut self, io: &mut Io<'_, impl Effects>) {
        self.end_static(io);
        let at = io.now();
        let voice = StaticToken {
            context: self.identity,
            generation: self.next_static,
        };
        self.next_static += 1;
        self.static_voice = Some(voice);
        io.emit(Effect::StaticStart { voice, at });
    }
    fn tune(&mut self, index: i32, io: &mut Io<'_, impl Effects>) {
        self.tuned = index;
        if index < 0 {
            self.linger = None;
        }
        self.write_owner(index, io);
        io.save(index >= 0);
        self.end_static(io);
        self.sync(io);
    }
    fn close(&mut self, stream: StreamToken, io: &mut Io<'_, impl Effects>) {
        if stream.index as i32 == self.tuned {
            self.end_static(io);
        }
        io.emit(Effect::Close { stream });
        let i = self
            .streams
            .iter()
            .position(|s| *s == Some(stream))
            .expect("actual source stream");
        self.streams[i..].rotate_left(1);
        self.streams[1] = None;
    }
    fn open(&mut self, index: i32, with_static: bool, io: &mut Io<'_, impl Effects>) {
        let stream = StreamToken {
            context: self.identity,
            index: index as u8,
            generation: self.next_stream,
        };
        self.next_stream += 1;
        io.emit(Effect::Open { stream });
        let slot = self
            .streams
            .iter_mut()
            .find(|s| s.is_none())
            .expect("source tuned/linger maximum two streams");
        *slot = Some(stream);
        if with_static {
            self.start_static(io);
        }
        io.emit(Effect::Play { stream });
    }
    fn sync(&mut self, io: &mut Io<'_, impl Effects>) {
        let active = self.streaming && self.tuned >= 0;
        let keep = |i: i32| {
            active
                && self.policy.allows(i)
                && ((i == self.tuned && (self.want || self.warm))
                    || self.linger.is_some_and(|l| l.index == i))
        };
        let old = self.streams;
        let close: [bool; 2] = old.map(|s| s.is_some_and(|s| !keep(s.index as i32)));
        let keep_tuned = self.tuned >= 0 && keep(self.tuned);
        let at = io.now();
        let level = if active && self.want { 0.14 } else { 0. };
        if level != self.output {
            self.output = level;
            io.emit(Effect::Output { at, level });
        }
        if !active || !self.want {
            self.end_static(io);
        }
        for (i, s) in old.into_iter().enumerate() {
            if close[i] {
                self.close(s.unwrap(), io);
            }
        }
        if keep_tuned
            && !self
                .streams
                .iter()
                .flatten()
                .any(|s| s.index as i32 == self.tuned)
        {
            self.open(self.tuned, self.want, io);
        }
        for stream in self.streams.into_iter().flatten() {
            let audible = stream.index as i32 == self.tuned && self.want;
            io.emit(Effect::StreamGain {
                stream,
                at,
                level: if audible { 1. } else { 0. },
            });
            if audible && io.paused(stream) {
                io.emit(Effect::Play { stream });
            }
        }
    }
    fn run(&mut self, command: Command, io: &mut Io<'_, impl Effects>) {
        match command {
            Command::Next => {
                let index = (self.tuned + 1..10)
                    .find(|&i| self.policy.allows(i))
                    .unwrap_or(-1);
                self.tune(index, io);
            }
            Command::Prev => {
                let from = if self.tuned < 0 { 9 } else { self.tuned - 1 };
                let index = (0..=from)
                    .rev()
                    .find(|&i| self.policy.allows(i))
                    .unwrap_or(-1);
                self.tune(index, io);
            }
            Command::Pick(index) => {
                if (index == -1 || self.policy.allows(index)) && index != self.tuned {
                    self.tune(index, io);
                }
            }
            Command::Set(on) => {
                if on != (self.tuned >= 0) {
                    let index = if on { self.select(-1, io) } else { -1 };
                    self.tune(index, io);
                }
                io.save(on);
            }
            Command::SetStreaming(enabled) => {
                if enabled != self.streaming {
                    self.streaming = enabled;
                    self.sync(io);
                }
            }
            Command::Update { want, owner } => {
                let owner = if want { owner } else { None };
                let moved = self.owner.map(|o| o.key) != owner.map(|o| o.key);
                if !moved && want == self.want {
                    return;
                }
                if moved {
                    if let Some(old) = self.owner {
                        if self.tuned >= 0 {
                            self.linger = Some(Linger {
                                key: old.key,
                                index: self.tuned,
                                away: 0.,
                            });
                        }
                        self.tuned = if self.tuned >= 0 {
                            self.select(self.tuned, io)
                        } else {
                            -1
                        };
                    }
                    if let Some(mut owner) = owner {
                        if let Some(index) = owner.remembered {
                            self.tuned = if index == -1 || self.policy.allows(index) {
                                index
                            } else {
                                self.select(-1, io)
                            };
                        } else {
                            owner.remembered = Some(self.tuned);
                            io.emit(Effect::OwnerStation {
                                key: owner.key,
                                index: self.tuned,
                            });
                        }
                        owner.remembered = Some(self.tuned);
                        io.emit(Effect::OwnerStation {
                            key: owner.key,
                            index: self.tuned,
                        });
                        if self.linger.is_some_and(|l| l.key == owner.key) {
                            self.linger = None;
                        }
                        self.owner = Some(owner);
                    } else {
                        self.owner = None;
                    }
                }
                self.want = want;
                self.sync(io);
            }
            Command::Warm {
                near,
                dt,
                near_linger,
            } => {
                if let Some(l) = &mut self.linger {
                    if near_linger {
                        l.away = 0.;
                    } else {
                        l.away += dt;
                        if l.away > 60. {
                            self.linger = None;
                        }
                    }
                }
                if near {
                    self.away = 0.;
                    self.warm = true;
                } else {
                    self.away += dt;
                    if self.away > 20. {
                        self.warm = false;
                    }
                }
                self.sync(io);
            }
            Command::PolicyChanged(policy) => {
                self.policy = policy;
                let changed = self.distribution != policy.distribution;
                self.distribution = policy.distribution;
                if self.linger.is_some_and(|l| !policy.allows(l.index)) {
                    self.linger = None;
                }
                if (self.tuned >= 0
                    && (!policy.allows(self.tuned) || (changed && self.owner.is_none())))
                    || (self.tuned < 0 && io.saved())
                {
                    self.tuned = self.select(-1, io);
                    self.write_owner(self.tuned, io);
                }
                self.sync(io);
            }
            Command::Media { stream, event } => {
                if self.streams.contains(&Some(stream)) && stream.index as i32 == self.tuned {
                    self.end_static(io);
                    if matches!(event, MediaEvent::Error) && self.want {
                        io.emit(Effect::Fail {
                            index: stream.index(),
                        });
                    }
                }
            }
        }
    }
    pub fn station_index(&self) -> i32 {
        self.tuned
    }
    /// Source controller lifetime domain; never persisted or inferred from actors.
    pub fn context(&self) -> usize {
        self.identity
    }
    fn demand(&self, command: Command) -> Budget {
        let mut b = Budget::ACTION;
        let want = if let Command::Update { want, .. } = command {
            want
        } else {
            self.want
        };
        if !want {
            b.static_starts = 0;
        }
        if !self.streaming && !matches!(command, Command::SetStreaming(true)) {
            b.opens = 0;
            b.static_starts = 0;
        }
        let no_open = match command {
            Command::Set(false) | Command::SetStreaming(false) | Command::Media { .. } => true,
            Command::Set(true) => self.tuned >= 0,
            Command::Pick(i) => i < 0 || i == self.tuned || !self.policy.allows(i),
            Command::Next => !(self.tuned + 1..10).any(|i| self.policy.allows(i)),
            Command::Prev => !(0..=if self.tuned < 0 { 9 } else { self.tuned - 1 })
                .any(|i| self.policy.allows(i)),
            _ => false,
        };
        if no_open {
            b.opens = 0;
            b.static_starts = 0;
        }
        // Successful sync always installs a wanted/current stream. Warm changes
        // only grace periods; with false want it can open warm media, not static.
        if matches!(command, Command::Warm { .. }) {
            b.static_starts = 0;
        }
        b
    }
    pub fn station(&self) -> Option<&'static Station> {
        usize::try_from(self.tuned)
            .ok()
            .and_then(|i| STATIONS.get(i))
    }
    pub fn allows_station(&self, index: i32) -> bool {
        self.policy.allows(index)
    }
    /// Retire the host's whole car namespace between commands. Keep the two
    /// previous references distinct until the normal Update and Warm actions
    /// release them. Neither token is a car in the replacement namespace.
    pub fn detach_car_namespace(&mut self, retired_owner: u64, retired_linger: u64) {
        assert_ne!(retired_owner, retired_linger);
        if let Some(owner) = &mut self.owner { owner.key = retired_owner; }
        if let Some(linger) = &mut self.linger { linger.key = retired_linger; }
        self.revision = self.revision.saturating_add(1);
    }
    pub fn owner(&self) -> Option<Owner> {
        self.owner
    }
    pub fn lingering(&self) -> Option<Linger> {
        self.linger
    }
    pub fn streams(&self) -> impl Iterator<Item = StreamToken> + '_ {
        self.streams.into_iter().flatten()
    }
    pub fn wants_audio(&self) -> bool {
        self.want
    }
    pub fn streaming(&self) -> bool {
        self.streaming
    }
    pub fn warm(&self) -> bool {
        self.warm
    }
    pub fn away(&self) -> f64 {
        self.away
    }
    pub fn output_level(&self) -> f64 {
        self.output
    }
    pub fn has_loading_static(&self) -> bool {
        self.static_voice.is_some()
    }
}
