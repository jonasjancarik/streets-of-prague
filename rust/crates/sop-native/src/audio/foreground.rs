//! Source direct foreground bus graph. Full mixer/ANC/duck/compressor qualification
//! is separate. No recorded engine/rolling replacement and no guessed events.
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
};

const RATE: f64 = 44_100.0;
const TABLE: usize = 16_384;
const MAX_ENGINES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineKind {
    Petrol,
    Diesel,
    ThreeCylinder,
    Van,
    Flat6,
    V8,
    Electric,
    Moto,
    SilentBike,
}
/// Same variant-before-type lookup as Sound.update. Unknown keys have the actual
/// PETROL fallback; known but unimplemented voices stay explicitly unsupported.
pub fn engine_kind(car_type: &str, variant: Option<&str>) -> EngineKind {
    let lookup = |s| match s {
        "diesel" => Some(EngineKind::Diesel),
        "threecyl" => Some(EngineKind::ThreeCylinder),
        "van" => Some(EngineKind::Van),
        "flat6" => Some(EngineKind::Flat6),
        "v8" => Some(EngineKind::V8),
        "electric" => Some(EngineKind::Electric),
        "moto" => Some(EngineKind::Moto),
        "bike" => Some(EngineKind::SilentBike),
        _ => None,
    };
    variant
        .and_then(lookup)
        .or_else(|| lookup(car_type))
        .unwrap_or(EngineKind::Petrol)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Asphalt,
    Setts,
    Pavers,
    Pavement,
}
impl Surface {
    fn rumble(self) -> f64 {
        match self {
            Self::Asphalt => 0.0,
            Self::Setts => 1.0,
            Self::Pavers => 0.45,
            Self::Pavement => 0.6,
        }
    }
    pub fn from_tag(tag: Option<&str>) -> Self {
        match tag {
            Some("sett" | "cobblestone" | "unhewn_cobblestone") => Self::Setts,
            Some("paving_stones") => Self::Pavers,
            _ => Self::Asphalt,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct CarInput {
    /// Opaque car lifetime identity, unrelated to its model or position.
    pub key: u64,
    pub kind: EngineKind,
    pub vmax: f64,
    pub forward_speed: f64,
    pub speed: f64,
    pub lateral_slip: f64,
    pub two_wheels: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// Actual source render dt, before gameplay/ride scale, including zero.
    pub source_dt: f64,
    pub actor: Option<CarInput>,
    pub throttle: f64,
    pub surface: Option<Surface>,
    pub wet: Option<f64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    UnsupportedVoice,
    MissingSurface,
    Full,
    UnsupportedEffects,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Drive {
    pub gear: usize,
    pub shift: f64,
    pub blip: f64,
    pub load: f64,
    pub rpm: f64,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Targets {
    pub hz: f64,
    pub depth: f64,
    pub tone: f64,
    pub level: f64,
    pub settle: f64,
}
impl Drive {
    fn update(&mut self, car: CarInput, dt: f64, throttle: f64) -> Targets {
        let v = car.forward_speed.abs();
        let load = if car.forward_speed < 0.5 && throttle < 0.0 {
            -throttle
        } else {
            throttle.clamp(0.0, 1.0)
        };
        let hard = car.forward_speed > 0.5 && throttle < -0.5;
        let gears = [0.25, 0.42, 0.6, 0.8, 1.02];
        let revs =
            |g: usize| 850.0 + (6200.0 - 850.0) * (v / (gears[g] * car.vmax)).clamp(0.0, 1.0);
        self.load += (load - self.load) * (dt / 0.3).min(1.0);
        let up = 850.0 + (6200.0 - 850.0) * (0.28 + (0.6 - 0.28) * self.load);
        if self.gear < 4 && revs(self.gear) > up {
            self.gear += 1;
            self.shift = 0.18;
        } else if !hard
            && self.gear > 0
            && revs(self.gear) < 850.0 * 1.9
            && revs(self.gear - 1) < up * 0.9
        {
            self.gear -= 1;
            if v > 2.0 {
                self.blip = 0.25;
            }
        }
        self.shift = (self.shift - dt).max(0.0);
        self.blip = (self.blip - dt).max(0.0);
        let kick = 0.5 * (self.blip / 0.25);
        let mut rpm = revs(self.gear);
        let declutched = hard && rpm < 850.0 * 1.25;
        if declutched {
            rpm = 850.0;
        }
        if self.gear == 0 {
            rpm = rpm.max(850.0 + load * 500.0);
        }
        rpm *= 1.0 + 0.12 * kick;
        self.rpm = rpm;
        let pull = if self.shift > 0.0 {
            0.1
        } else {
            load.max(kick * 0.7)
        };
        let hz = (rpm / 60.0) * 4.0 / 2.0;
        Targets {
            hz,
            depth: hz * 0.006,
            tone: 120.0 + hz * 1.2 + pull * 80.0,
            level: 0.014 + pull * 0.004 + (rpm / 6200.0) * 0.004,
            settle: if declutched { 0.2 } else { 0.06 },
        }
    }
}
pub fn squeal(actor: Option<CarInput>, surface: Option<Surface>) -> Result<f64, Error> {
    let Some(car) = actor else { return Ok(0.0) };
    let surface = surface.ok_or(Error::MissingSurface)?;
    Ok(if car.two_wheels { 0.35 } else { 1.0 }
        * ((car.lateral_slip - 2.5) / 5.0).clamp(0.0, 1.0)
        * (1.0 - 0.6 * surface.rumble())
        * 0.4)
}
#[derive(Clone, Copy)]
pub(super) struct Command {
    pub key: Option<u64>,
    pub start: bool,
    pub targets: Targets,
    pub squeal: f64,
}
#[derive(Clone, Copy, Default)]
pub struct Model {
    key: Option<u64>,
    pub drive: Drive,
}
impl Model {
    pub(super) fn prepare(&mut self, frame: Frame) -> Result<Command, Error> {
        if !frame.source_dt.is_finite()
            || !(0.0..=0.05).contains(&frame.source_dt)
            || !frame.throttle.is_finite()
            || !(-1.0..=1.0).contains(&frame.throttle)
            || frame
                .wet
                .is_some_and(|w| !w.is_finite() || !(0.0..=1.0).contains(&w))
        {
            return Err(Error::Invalid);
        }
        if let Some(c) = frame.actor {
            if ![c.vmax, c.forward_speed, c.speed, c.lateral_slip]
                .iter()
                .all(|v| v.is_finite())
                || c.vmax <= 0.0
                || c.speed < 0.0
                || c.lateral_slip < 0.0
            {
                return Err(Error::Invalid);
            }
            if !matches!(c.kind, EngineKind::Petrol | EngineKind::SilentBike) {
                return Err(Error::UnsupportedVoice);
            }
        }
        // Source zero hiss/rumble means wetness never affects an audible branch.
        let squeal = squeal(frame.actor, frame.surface).unwrap_or(0.0);
        let key = frame
            .actor
            .filter(|c| c.kind != EngineKind::SilentBike)
            .map(|c| c.key);
        let start = key.is_some() && key != self.key;
        let mut targets = Targets::default();
        if let Some(car) = frame.actor.filter(|c| c.kind != EngineKind::SilentBike) {
            if start {
                self.drive = Drive::default();
                self.drive.update(car, 0.0, 0.0);
            }
            targets = self.drive.update(car, frame.source_dt, frame.throttle);
        }
        self.key = key;
        Ok(Command {
            key,
            start,
            targets,
            squeal,
        })
    }
}

#[derive(Clone, Copy, Default)]
struct Coeff {
    b: [f64; 3],
    a: [f64; 2],
}
impl Coeff {
    fn low(hz: f64, q_db: f64) -> Self {
        let w = 2.0 * std::f64::consts::PI * hz / RATE;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * 10.0f64.powf(q_db / 20.0));
        let a0 = 1.0 + alpha;
        let b = (1.0 - cos) / 2.0 / a0;
        Self {
            b: [b, 2.0 * b, b],
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
        }
    }
    fn band(hz: f64, q: f64) -> Self {
        let w = 2.0 * std::f64::consts::PI * hz / RATE;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b: [alpha / a0, 0.0, -alpha / a0],
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Filter {
    z: [f64; 2],
}
impl Filter {
    fn sample(&mut self, x: f64, c: Coeff) -> f64 {
        let y = c.b[0] * x + self.z[0];
        self.z[0] = c.b[1] * x - c.a[0] * y + self.z[1];
        self.z[1] = c.b[2] * x - c.a[1] * y;
        y
    }
}
pub(super) struct Prepared {
    noise: Vec<f32>,
    wave: Vec<f32>,
    curve: [f32; 1024],
    tones: Vec<Coeff>,
    slow: Coeff,
    band: [Coeff; 2],
}
impl Prepared {
    pub fn new(seed: u64) -> Self {
        let mut seed = seed.clamp(1, 2147483646);
        let noise = (0..88200)
            .map(|_| {
                seed = seed * 16807 % 2147483647;
                (seed as f64 / 2147483647.0 * 2.0 - 1.0) as f32
            })
            .collect();
        // Source createPeriodicWave defaults to fixed peak normalization.
        let mut wave: Vec<f64> = (0..TABLE)
            .map(|i| {
                let p = i as f64 / TABLE as f64 * 2.0 * std::f64::consts::PI;
                p.sin()
                    + f64::from(0.18f32) * (2.0 * p).sin()
                    + f64::from(0.03f32) * (3.0 * p).sin()
            })
            .collect();
        let peak = wave.iter().map(|v| v.abs()).fold(0.0, f64::max);
        for v in &mut wave {
            *v /= peak;
        }
        Self {
            noise,
            wave: wave.into_iter().map(|v| v as f32).collect(),
            curve: std::array::from_fn(|i| {
                (((i as f64 / 1023.0 * 2.0 - 1.0) * 0.3).tanh() / 0.3f64.tanh()) as f32
            }),
            tones: (0..=TABLE)
                .map(|i| Coeff::low(i as f64 / TABLE as f64 * RATE / 2.0, 0.9))
                .collect(),
            slow: Coeff::low(25.0, 0.7),
            band: [Coeff::band(1900.0, 12.0), Coeff::band(1900.0, 6.0)],
        }
    }
    fn noise(&self, phase: f64) -> f64 {
        let i = phase as usize;
        let k = phase - i as f64;
        f64::from(self.noise[i % self.noise.len()]) * (1.0 - k)
            + f64::from(self.noise[(i + 1) % self.noise.len()]) * k
    }
    fn wave(&self, phase: f64) -> f64 {
        let p = phase * TABLE as f64;
        let i = p as usize;
        let k = p - i as f64;
        f64::from(self.wave[i % TABLE]) * (1.0 - k) + f64::from(self.wave[(i + 1) % TABLE]) * k
    }
    fn shape(&self, x: f64) -> f64 {
        let p = (x.clamp(-1.0, 1.0) + 1.0) * 0.5 * 1023.0;
        let i = p as usize;
        let k = p - i as f64;
        f64::from(self.curve[i]) * (1.0 - k) + f64::from(self.curve[(i + 1).min(1023)]) * k
    }
    fn tone(&self, hz: f64) -> Coeff {
        let p = hz.clamp(0.0, RATE / 2.0) * TABLE as f64 / (RATE / 2.0);
        let i = (p as usize).min(TABLE - 1);
        let k = p - i as f64;
        let a = self.tones[i];
        let b = self.tones[i + 1];
        Coeff {
            b: std::array::from_fn(|j| a.b[j] * (1.0 - k) + b.b[j] * k),
            a: std::array::from_fn(|j| a.a[j] * (1.0 - k) + b.a[j] * k),
        }
    }
}
#[derive(Clone, Copy)]
struct Envelope {
    value: f64,
    target: f64,
    alpha: f64,
}
impl Envelope {
    fn new(value: f64) -> Self {
        Self {
            value,
            target: value,
            alpha: 0.0,
        }
    }
    fn target(&mut self, value: f64, tau: f64) {
        self.target = value;
        self.alpha = 1.0 - (-1.0 / (tau * RATE)).exp();
    }
    fn sample(&mut self) -> f64 {
        let v = self.value;
        self.value += (self.target - self.value) * self.alpha;
        v
    }
}
#[derive(Clone, Copy)]
struct Engine {
    key: u64,
    phase: f64,
    noise: f64,
    slow: Filter,
    tone_filter: Filter,
    hz: Envelope,
    depth: Envelope,
    tone: Envelope,
    level: Envelope,
    remaining: Option<usize>,
}
impl Engine {
    fn new(key: u64) -> Self {
        Self {
            key,
            phase: 0.0,
            noise: 0.0,
            slow: Filter::default(),
            tone_filter: Filter::default(),
            hz: Envelope::new(440.0),
            depth: Envelope::new(1.0),
            tone: Envelope::new(400.0),
            level: Envelope::new(0.0),
            remaining: None,
        }
    }
    fn update(&mut self, t: Targets) {
        self.hz.target(t.hz, t.settle);
        self.depth.target(t.depth, 0.2);
        self.tone.target(t.tone, 0.06);
        self.level.target(t.level, 0.1);
    }
    fn stop(&mut self) {
        self.level.target(0.0, 0.08);
        self.remaining = Some((RATE * 0.6) as usize);
    }
    fn sample(&mut self, p: &Prepared) -> Option<f64> {
        if self.remaining == Some(0) {
            return None;
        }
        if let Some(n) = &mut self.remaining {
            *n -= 1;
        }
        let wobble = self.slow.sample(p.noise(self.noise), p.slow);
        self.noise = (self.noise + 1.0) % p.noise.len() as f64;
        let x = p.shape(p.wave(self.phase));
        self.phase =
            (self.phase + (self.hz.sample() + wobble * self.depth.sample()) / RATE).rem_euclid(1.0);
        Some(self.tone_filter.sample(x, p.tone(self.tone.sample())) * self.level.sample())
    }
}
pub(super) struct Dsp {
    prepared: Arc<Prepared>,
    engines: [Option<Engine>; MAX_ENGINES],
    key: Option<u64>,
    noise: f64,
    squeal: Envelope,
    bands: [Filter; 2],
    pub overflow: u64,
}

const CAPACITY: usize = 64;
const WORDS: usize = 9;
struct Queue {
    slots: [[AtomicU64; WORDS]; CAPACITY],
    head: AtomicUsize,
    tail: AtomicUsize,
}
impl Queue {
    fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU64::new(0))),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }
    fn push(&self, words: [u64; WORDS]) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        if tail.wrapping_sub(self.head.load(Ordering::Acquire)) >= CAPACITY {
            return false;
        }
        for (slot, value) in self.slots[tail % CAPACITY].iter().zip(words) {
            slot.store(value, Ordering::Relaxed);
        }
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }
    fn pop(&self) -> Option<[u64; WORDS]> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        let words = self.slots[head % CAPACITY]
            .each_ref()
            .map(|v| v.load(Ordering::Relaxed));
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(words)
    }
}
struct Shared {
    queue: Queue,
    generation: AtomicU64,
    running: AtomicBool,
    on: AtomicBool,
    paused: AtomicBool,
    quiet: AtomicBool,
    effects_ready: AtomicBool,
    engine_volume: AtomicU32,
    tyre_volume: AtomicU32,
    full: AtomicU64,
    voice_full: AtomicU64,
    reset_needed: AtomicBool,
    invalid: AtomicU64,
    unsupported: AtomicU64,
}
impl Shared {
    fn new() -> Self {
        Self {
            queue: Queue::new(),
            generation: AtomicU64::new(0),
            running: AtomicBool::new(false),
            on: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            quiet: AtomicBool::new(false),
            effects_ready: AtomicBool::new(true),
            engine_volume: AtomicU32::new(1.0f32.to_bits()),
            tyre_volume: AtomicU32::new(1.0f32.to_bits()),
            full: AtomicU64::new(0),
            voice_full: AtomicU64::new(0),
            reset_needed: AtomicBool::new(false),
            invalid: AtomicU64::new(0),
            unsupported: AtomicU64::new(0),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submission {
    Queued { tyres_ready: bool },
    Held,
    Rejected(Error),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub queue_full: u64,
    pub voice_full: u64,
    pub invalid: u64,
    pub unsupported: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct Qualification {
    pub petrol_direct_bus: bool,
    pub tyre_squeal: bool,
    pub other_engines: bool,
    pub anc: bool,
    pub duck: bool,
    pub global_compressor: bool,
}
/// Control-thread producer, not Clone. No asset/source identities are inferred.
pub struct Foreground {
    shared: Arc<Shared>,
    // Sound drops its device sink first. Retain prepared buffers on the owner
    // through shutdown, so steady callback work never retires their final Arc.
    _prepared: Arc<Prepared>,
    model: Model,
    epoch: u64,
}
impl Foreground {
    pub(super) fn new(seed: u64) -> (Self, Mixer) {
        let shared = Arc::new(Shared::new());
        let prepared = Arc::new(Prepared::new(seed));
        let mixer = Mixer::new(shared.clone(), prepared.clone());
        (
            Self {
                shared,
                _prepared: prepared,
                model: Model::default(),
                epoch: 0,
            },
            mixer,
        )
    }
    pub fn qualification() -> Qualification {
        Qualification {
            petrol_direct_bus: true,
            tyre_squeal: true,
            other_engines: false,
            anc: false,
            duck: false,
            global_compressor: false,
        }
    }
    pub fn set_state(&self, gate: sop_app::sound::Gate, quiet: bool) {
        self.shared
            .running
            .store(gate.running && gate.playing, Ordering::Relaxed);
        self.shared.on.store(gate.on, Ordering::Relaxed);
        self.shared.quiet.store(quiet, Ordering::Relaxed);
    }
    pub fn set_paused(&self, paused: bool) {
        self.shared.paused.store(paused, Ordering::Relaxed);
    }
    pub fn begin_epoch(&mut self, epoch: u64) {
        if self.epoch != epoch {
            self.epoch = epoch;
            self.invalidate();
        }
    }
    fn invalidate(&mut self) {
        self.model = Model::default();
        self.shared.generation.fetch_add(1, Ordering::Release);
    }
    /// Direct source buses only. Unsupported effects explicitly silence this graph
    /// until a qualified direct-bus request is supplied; never scalar ANC fakes.
    pub fn set_mix(&self, engine: f32, tyres: f32, anc: bool, duck: f32) -> Result<(), Error> {
        if !engine.is_finite()
            || !tyres.is_finite()
            || !(0.0..=2.0).contains(&engine)
            || !(0.0..=2.0).contains(&tyres)
        {
            return Err(Error::Invalid);
        }
        if anc || duck != 1.0 {
            self.shared.effects_ready.store(false, Ordering::Relaxed);
            return Err(Error::UnsupportedEffects);
        }
        self.shared
            .engine_volume
            .store(engine.to_bits(), Ordering::Relaxed);
        self.shared
            .tyre_volume
            .store(tyres.to_bits(), Ordering::Relaxed);
        self.shared.effects_ready.store(true, Ordering::Relaxed);
        Ok(())
    }
    pub fn submit(&mut self, frame: Frame) -> Submission {
        if !self.shared.running.load(Ordering::Relaxed)
            || self.shared.paused.load(Ordering::Relaxed)
            || !self.shared.on.load(Ordering::Relaxed)
        {
            return Submission::Held;
        }
        if !self.shared.effects_ready.load(Ordering::Relaxed) {
            return Submission::Rejected(Error::UnsupportedEffects);
        }
        if self.shared.reset_needed.swap(false, Ordering::AcqRel) {
            self.invalidate();
            return Submission::Rejected(Error::Full);
        }
        let mut model = self.model;
        let command = match model.prepare(frame) {
            Ok(c) => c,
            Err(e) => {
                match e {
                    Error::UnsupportedVoice => {
                        self.shared.unsupported.fetch_add(1, Ordering::Relaxed);
                    }
                    _ => {
                        self.shared.invalid.fetch_add(1, Ordering::Relaxed);
                    }
                }
                self.invalidate();
                return Submission::Rejected(e);
            }
        };
        let t = command.targets;
        let words = [
            self.shared.generation.load(Ordering::Acquire),
            command.key.unwrap_or(0),
            u64::from(command.key.is_some()) | (u64::from(command.start) << 1),
            t.hz.to_bits(),
            t.depth.to_bits(),
            t.tone.to_bits(),
            t.level.to_bits(),
            t.settle.to_bits(),
            command.squeal.to_bits(),
        ];
        if !self.shared.queue.push(words) {
            self.shared.full.fetch_add(1, Ordering::Relaxed);
            self.invalidate();
            return Submission::Rejected(Error::Full);
        }
        self.model = model;
        Submission::Queued {
            tyres_ready: frame.actor.is_none() || frame.surface.is_some(),
        }
    }
    pub fn stats(&self) -> Stats {
        Stats {
            queue_full: self.shared.full.load(Ordering::Relaxed),
            voice_full: self.shared.voice_full.load(Ordering::Relaxed),
            invalid: self.shared.invalid.load(Ordering::Relaxed),
            unsupported: self.shared.unsupported.load(Ordering::Relaxed),
        }
    }
}
pub(super) struct Mixer {
    shared: Arc<Shared>,
    dsp: Dsp,
    generation: u64,
    block: usize,
    master: Envelope,
    last_on: bool,
    last_quiet: bool,
    bus: [Envelope; 2],
    pub frames: u64,
}
impl Mixer {
    fn new(shared: Arc<Shared>, prepared: Arc<Prepared>) -> Self {
        Self {
            shared,
            dsp: Dsp::new(prepared),
            generation: 0,
            block: 0,
            master: Envelope::new(0.8),
            last_on: true,
            last_quiet: false,
            bus: [Envelope::new(1.0); 2],
            frames: 0,
        }
    }
    pub fn sample(&mut self) -> f32 {
        let generation = self.shared.generation.load(Ordering::Acquire);
        if generation != self.generation {
            self.dsp.reset();
            self.generation = generation;
            self.block = 0;
        }
        if !self.shared.running.load(Ordering::Relaxed)
            || self.shared.paused.load(Ordering::Relaxed)
        {
            return 0.0;
        }
        if self.block == 0 {
            for _ in 0..CAPACITY {
                let Some(w) = self.shared.queue.pop() else {
                    break;
                };
                if w[0] != generation {
                    continue;
                }
                let before = self.dsp.overflow;
                self.dsp.command(Command {
                    key: (w[2] & 1 != 0).then_some(w[1]),
                    start: w[2] & 2 != 0,
                    targets: Targets {
                        hz: f64::from_bits(w[3]),
                        depth: f64::from_bits(w[4]),
                        tone: f64::from_bits(w[5]),
                        level: f64::from_bits(w[6]),
                        settle: f64::from_bits(w[7]),
                    },
                    squeal: f64::from_bits(w[8]),
                });
                if self.dsp.overflow != before {
                    self.shared.voice_full.fetch_add(1, Ordering::Relaxed);
                    self.shared.reset_needed.store(true, Ordering::Release);
                }
            }
            let on = self.shared.on.load(Ordering::Relaxed);
            let quiet = self.shared.quiet.load(Ordering::Relaxed);
            let target = if on && !quiet { 0.8 } else { 0.0 };
            if target != self.master.target || on != self.last_on || quiet != self.last_quiet {
                self.master.target(target, if on { 0.2 } else { 0.05 });
            }
            self.last_on = on;
            self.last_quiet = quiet;
            for (i, volume) in [&self.shared.engine_volume, &self.shared.tyre_volume]
                .into_iter()
                .enumerate()
            {
                let target = f64::from(f32::from_bits(volume.load(Ordering::Relaxed)));
                if target != self.bus[i].target {
                    self.bus[i].target(target, 0.05);
                }
            }
        }
        self.block = (self.block + 1) % 128;
        self.frames = self.frames.wrapping_add(1);
        let x = self.dsp.sample();
        let value =
            (x[0] * self.bus[0].sample() + x[1] * self.bus[1].sample()) * self.master.sample();
        if self.shared.effects_ready.load(Ordering::Relaxed) {
            value as f32
        } else {
            0.0
        }
    }
}
impl Dsp {
    pub fn new(prepared: Arc<Prepared>) -> Self {
        Self {
            prepared,
            engines: [None; MAX_ENGINES],
            key: None,
            noise: 0.0,
            squeal: Envelope::new(0.0),
            bands: [Filter::default(); 2],
            overflow: 0,
        }
    }
    pub fn command(&mut self, c: Command) {
        if self.key != c.key {
            for e in self
                .engines
                .iter_mut()
                .flatten()
                .filter(|e| Some(e.key) == self.key && e.remaining.is_none())
            {
                e.stop();
            }
            self.key = c.key;
        }
        if c.start {
            if let Some(slot) = self.engines.iter_mut().find(|s| s.is_none()) {
                *slot = Some(Engine::new(c.key.unwrap()));
            } else {
                self.overflow += 1;
            }
        }
        if let Some(e) = self
            .engines
            .iter_mut()
            .flatten()
            .find(|e| Some(e.key) == c.key && e.remaining.is_none())
        {
            e.update(c.targets);
        }
        self.squeal.target(c.squeal, 0.04);
    }
    pub fn sample(&mut self) -> [f64; 2] {
        let mut engine = 0.0;
        for slot in &mut self.engines {
            if let Some(e) = slot {
                if let Some(x) = e.sample(&self.prepared) {
                    engine += x
                } else {
                    *slot = None;
                }
            }
        }
        let mut tyre = self.prepared.noise(self.noise);
        self.noise = (self.noise + 1.3) % self.prepared.noise.len() as f64;
        for i in 0..2 {
            tyre = self.bands[i].sample(tyre, self.prepared.band[i]);
        }
        [engine, tyre * self.squeal.sample()]
    }
    pub fn reset(&mut self) {
        self.engines.fill(None);
        self.key = None;
        self.squeal = Envelope::new(0.0);
        self.bands = [Filter::default(); 2];
        self.noise = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    fn fixture() -> Value {
        serde_json::from_slice(include_bytes!("../../../../tests/fixtures/foreground.json"))
            .unwrap()
    }
    fn n(v: &Value) -> f64 {
        v.as_f64().unwrap()
    }
    fn surface(v: &Value) -> Surface {
        match v.as_str().unwrap() {
            "asphalt" => Surface::Asphalt,
            "setts" => Surface::Setts,
            "pavers" => Surface::Pavers,
            "pavement" => Surface::Pavement,
            _ => panic!(),
        }
    }
    fn frame(v: &Value) -> Frame {
        let c = &v["car"];
        Frame {
            source_dt: n(&v["dt"]),
            throttle: n(&v["throttle"]),
            surface: Some(surface(&v["surface"])),
            wet: Some(n(&v["wet"])),
            actor: (!c.is_null()).then(|| CarInput {
                key: c["key"].as_u64().unwrap(),
                kind: EngineKind::Petrol,
                vmax: n(&c["vmax"]),
                forward_speed: n(&c["forward"]),
                speed: n(&c["speed"]),
                lateral_slip: n(&c["slip"]),
                two_wheels: c["two"].as_bool().unwrap(),
            }),
        }
    }
    #[test]
    fn actual_source_drivetrain_targets_and_zero_roll_paths() {
        for case in fixture()["logs"].as_array().unwrap() {
            let mut model = Model::default();
            for step in case["steps"].as_array().unwrap() {
                let command = model.prepare(frame(&step["input"])).unwrap();
                if step["drive"].is_object() {
                    let d = &step["drive"];
                    assert_eq!(model.drive.gear, d["gear"].as_u64().unwrap() as usize);
                    for (actual, key) in [
                        (model.drive.shift, "shift"),
                        (model.drive.blip, "blip"),
                        (model.drive.load, "load"),
                        (model.drive.rpm, "rpm"),
                    ] {
                        assert_eq!(
                            actual.to_bits(),
                            n(&d[key]).to_bits(),
                            "{} {key}",
                            case["name"]
                        );
                    }
                    let e = &step["engine"];
                    for (actual, key) in [
                        (command.targets.hz, "hz"),
                        (command.targets.depth, "depth"),
                        (command.targets.tone, "tone"),
                        (command.targets.level, "level"),
                    ] {
                        assert_eq!(
                            actual.to_bits(),
                            n(&e[key]["value"]).to_bits(),
                            "{} {key}",
                            case["name"]
                        );
                    }
                }
                assert_eq!(
                    command.squeal.to_bits(),
                    n(&step["tyres"]["squeal"]["value"]).to_bits()
                );
                assert_eq!(n(&step["tyres"]["hiss"]["value"]), 0.0);
                assert_eq!(n(&step["tyres"]["rumble"]["value"]), 0.0);
            }
        }
        for c in fixture()["tyre_cases"].as_array().unwrap() {
            let car = CarInput {
                key: 0,
                kind: EngineKind::Petrol,
                vmax: 36.0,
                forward_speed: 0.0,
                speed: 10.0,
                lateral_slip: n(&c["slip"]),
                two_wheels: c["two"].as_bool().unwrap(),
            };
            assert_eq!(
                squeal(Some(car), Some(surface(&c["surface"])))
                    .unwrap()
                    .to_bits(),
                n(&c["squeal"]).to_bits()
            );
            assert_eq!(n(&c["hiss"]), 0.0);
            assert_eq!(n(&c["rumble"]), 0.0);
        }
    }
    #[test]
    fn offline_direct_bus_pcm_no_device() {
        let prepared = Arc::new(Prepared::new(7));
        for case in fixture()["logs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["name"] != "gears")
        {
            let mut model = Model::default();
            let mut dsp = Dsp::new(prepared.clone());
            let mut at = 0;
            let mut pcm = Vec::new();
            let steps = case["steps"].as_array().unwrap();
            for i in 0..(n(&case["seconds"]) * RATE) as usize {
                while at < steps.len() && i as f64 >= n(&steps[at]["input"]["time"]) * RATE {
                    dsp.command(model.prepare(frame(&steps[at]["input"])).unwrap());
                    at += 1;
                }
                let x = dsp.sample();
                pcm.push((x[0] + x[1]) as f32);
            }
            assert!(pcm.iter().all(|x| x.is_finite()));
            if let Ok(dir) = std::env::var("SOP_FOREGROUND_PROBE_DIR") {
                let dir = std::path::Path::new(&dir);
                std::fs::create_dir_all(dir).unwrap();
                std::fs::write(
                    dir.join(format!("native-{}.f32", case["name"].as_str().unwrap())),
                    pcm.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(),
                )
                .unwrap();
            }
        }
    }
    fn input() -> Frame {
        Frame {
            source_dt: 0.05,
            actor: Some(CarInput {
                key: 1,
                kind: EngineKind::Petrol,
                vmax: 36.0,
                forward_speed: 6.0,
                speed: 6.0,
                lateral_slip: 5.0,
                two_wheels: false,
            }),
            throttle: 0.5,
            surface: Some(Surface::Asphalt),
            wet: None,
        }
    }
    fn gate(on: bool) -> sop_app::sound::Gate {
        sop_app::sound::Gate {
            running: true,
            on,
            playing: true,
        }
    }
    #[test]
    fn source_identity_lookup_and_explicit_admission_gates() {
        assert_eq!(engine_kind("hatch", None), EngineKind::Petrol);
        assert_eq!(engine_kind("van", Some("hatch")), EngineKind::Van);
        assert_eq!(engine_kind("hatch", Some("diesel")), EngineKind::Diesel);
        assert_eq!(engine_kind("bike", None), EngineKind::SilentBike);
        assert_eq!(
            Surface::from_tag(Some("unhewn_cobblestone")),
            Surface::Setts
        );
        let (mut host, mut mixer) = Foreground::new(7);
        assert_eq!(host.submit(input()), Submission::Held);
        host.set_state(gate(true), false);
        assert_eq!(
            host.submit(Frame {
                surface: None,
                ..input()
            }),
            Submission::Queued { tyres_ready: false }
        );
        for _ in 0..4410 {
            mixer.sample();
        }
        assert!(
            mixer
                .dsp
                .engines
                .iter()
                .flatten()
                .any(|e| e.level.value > 0.0)
        );
        assert_eq!(mixer.dsp.squeal.target, 0.0);
        let mut bad = input();
        bad.actor.as_mut().unwrap().kind = EngineKind::Electric;
        assert_eq!(
            host.submit(bad),
            Submission::Rejected(Error::UnsupportedVoice)
        );
        assert_eq!(mixer.sample(), 0.0);
        assert!(mixer.dsp.engines.iter().all(Option::is_none));
        assert_eq!(host.stats().unsupported, 1);
        for bad in [
            Frame {
                source_dt: 0.051,
                ..input()
            },
            Frame {
                throttle: f64::NAN,
                ..input()
            },
            Frame {
                wet: Some(1.01),
                ..input()
            },
        ] {
            assert_eq!(host.submit(bad), Submission::Rejected(Error::Invalid));
        }
        let mut bad = input();
        bad.actor.as_mut().unwrap().vmax = 0.0;
        assert_eq!(host.submit(bad), Submission::Rejected(Error::Invalid));
        assert_eq!(host.stats().invalid, 4);
        assert_eq!(
            host.set_mix(1.0, 1.0, true, 1.0),
            Err(Error::UnsupportedEffects)
        );
        assert_eq!(
            host.submit(input()),
            Submission::Rejected(Error::UnsupportedEffects)
        );
        assert_eq!(
            host.set_mix(1.0, 1.0, false, 0.9),
            Err(Error::UnsupportedEffects)
        );
        assert_eq!(host.set_mix(f32::NAN, 1.0, false, 1.0), Err(Error::Invalid));
        assert_eq!(host.set_mix(1.0, 1.0, false, 1.0), Ok(()));
        assert!(matches!(host.submit(input()), Submission::Queued { .. }));
        assert!(!Foreground::qualification().global_compressor);
        let q = Foreground::qualification();
        assert!(q.petrol_direct_bus && q.tyre_squeal && !q.other_engines && !q.anc && !q.duck);
    }
    #[test]
    fn mute_keeps_audio_clock_and_drivetrain_hold_freezes_and_epochs_clear() {
        let (mut host, mut mixer) = Foreground::new(7);
        host.set_state(gate(true), false);
        host.submit(input());
        for _ in 0..4410 {
            mixer.sample();
        }
        let drive = host.model.drive;
        let frames = mixer.frames;
        let phase = mixer.dsp.engines.iter().flatten().next().unwrap().phase;
        host.set_state(gate(false), false);
        assert_eq!(
            host.submit(Frame {
                actor: None,
                ..input()
            }),
            Submission::Held
        );
        for _ in 0..4410 {
            mixer.sample();
        }
        assert_eq!(host.model.drive.gear, drive.gear);
        assert_eq!(host.model.drive.rpm, drive.rpm);
        assert_eq!(mixer.frames, frames + 4410);
        assert_ne!(
            mixer.dsp.engines.iter().flatten().next().unwrap().phase,
            phase
        );
        assert!(mixer.master.value < 0.12);
        host.set_paused(true);
        let frames = mixer.frames;
        let noise = mixer.dsp.noise;
        for _ in 0..4410 {
            assert_eq!(mixer.sample(), 0.0);
        }
        assert_eq!(mixer.frames, frames);
        assert_eq!(mixer.dsp.noise, noise);
        host.set_paused(false);
        host.set_state(gate(true), false);
        host.submit(Frame {
            actor: None,
            ..input()
        });
        for _ in 0..(44100.0 * 0.61) as usize {
            mixer.sample();
        }
        assert!(mixer.dsp.engines.iter().all(Option::is_none));
        host.submit(input());
        mixer.sample();
        host.begin_epoch(1);
        assert_eq!(mixer.sample(), 0.0);
        assert!(mixer.dsp.engines.iter().all(Option::is_none));
    }
    #[test]
    fn bounded_foreground_queue_wrap_thread_integrity_overload_and_no_callback_allocations() {
        let q = Arc::new(Queue::new());
        q.head.store(usize::MAX - 3, Ordering::Relaxed);
        q.tail.store(usize::MAX - 3, Ordering::Relaxed);
        let producer = q.clone();
        let thread = std::thread::spawn(move || {
            for i in 0..10000u64 {
                while !producer.push([i; WORDS]) {
                    std::thread::yield_now();
                }
            }
        });
        for i in 0..10000u64 {
            let words = loop {
                if let Some(w) = q.pop() {
                    break w;
                }
                std::thread::yield_now();
            };
            assert_eq!(words, [i; WORDS]);
        }
        thread.join().unwrap();
        let (mut host, mut mixer) = Foreground::new(7);
        host.set_state(gate(true), false);
        for _ in 0..CAPACITY {
            assert!(matches!(host.submit(input()), Submission::Queued { .. }));
        }
        assert_eq!(host.submit(input()), Submission::Rejected(Error::Full));
        assert_eq!(host.stats().queue_full, 1);
        mixer.sample();
        assert!(mixer.dsp.engines.iter().all(Option::is_none));
        for i in 0..MAX_ENGINES + 1 {
            let mut f = input();
            f.actor.as_mut().unwrap().key = i as u64;
            host.submit(f);
        }
        for _ in 0..128 {
            mixer.sample();
        }
        assert_eq!(host.stats().voice_full, 1);
        assert_eq!(host.submit(input()), Submission::Rejected(Error::Full));
        mixer.sample();
        super::super::oneshot::audit_allocations(|| {
            for i in 0..8192 {
                if i % 512 == 0 {
                    std::hint::black_box(host.submit(input()));
                }
                std::hint::black_box(mixer.sample());
            }
            host.set_state(gate(false), false);
            for _ in 0..128 {
                std::hint::black_box(mixer.sample());
            }
            host.set_paused(true);
            std::hint::black_box(mixer.sample());
            host.begin_epoch(2);
            std::hint::black_box(mixer.sample());
        });
        let weak = Arc::downgrade(&host.shared);
        drop(host);
        assert!(weak.upgrade().is_some());
        drop(mixer);
        assert!(weak.upgrade().is_none());
    }
}
