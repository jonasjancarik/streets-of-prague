//! Source direct foreground bus graph. Full mixer/ANC/duck/compressor qualification
//! is separate. No recorded engine/rolling replacement and no guessed events.
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
};

const RATE: f64 = 44_100.0;
const TABLE: usize = 16_384;
const MAX_ENGINES: usize = 16;
// Explicit so the browser host can compile this same file through #[path].
#[path = "foreground/specs.rs"]
mod specs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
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
/// PETROL fallback; test-only RECORDED/SPORTY are never gameplay selections.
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
impl Frame {
    /// Source Sound.update inputs from the shared Game, once per render update
    /// (native and browser hosts). `key` is the actual car lifetime; `dt` is
    /// the render dt before ride scale. Surface and wetness stay unknown here:
    /// a real source surface query is required, and source fallback asphalt
    /// is not evidence that the selected-level road input is ready.
    pub fn from_game(game: &sop_core::play::Game, throttle: f64, key: u64, dt: f64) -> Self {
        let c = &game.car;
        Self {
            source_dt: dt.clamp(0., 0.05),
            actor: (game.driving && c.burnt != Some(true)).then(|| CarInput {
                key,
                kind: engine_kind(
                    c.logical_key(),
                    c.four_wheel()
                        .and_then(|s| s.variant.as_ref())
                        .map(|v| v.id.as_str()),
                ),
                vmax: c.vmax(),
                forward_speed: c.forward(),
                speed: c.speed(),
                lateral_slip: (c.vx * c.h.sin() - c.vy * c.h.cos()).abs(),
                two_wheels: c.two_wheel().is_some(),
            }),
            throttle,
            surface: None,
            wet: None,
        }
    }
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
    pub roar_hz: f64,
    pub roar_gain: f64,
    pub avas_pitch: f64,
    pub avas_pulse: f64,
    pub avas_gain: f64,
}
impl Drive {
    fn update(&mut self, car: CarInput, kind: EngineKind, dt: f64, throttle: f64) -> Targets {
        let spec = specs::get(kind).expect("admitted source engine kind");
        let voice = spec.voice;
        let v = car.forward_speed.abs();
        let load = if car.forward_speed < 0.5 && throttle < 0.0 {
            -throttle
        } else {
            throttle.clamp(0.0, 1.0)
        };
        let hard = car.forward_speed > 0.5 && throttle < -0.5;
        let gears = spec.gears;
        let revs = |g: usize| {
            spec.idle + (spec.redline - spec.idle) * (v / (gears[g] * car.vmax)).clamp(0.0, 1.0)
        };
        self.load += (load - self.load) * (dt / 0.3).min(1.0);
        let up = spec.idle
            + (spec.redline - spec.idle)
                * (voice.shift[0] + (voice.shift[1] - voice.shift[0]) * self.load);
        if self.gear < gears.len() - 1 && revs(self.gear) > up {
            self.gear += 1;
            self.shift = 0.18;
        } else if !hard
            && self.gear > 0
            && revs(self.gear) < spec.idle * 1.9
            && revs(self.gear - 1) < up * 0.9
        {
            self.gear -= 1;
            if v > 2.0 {
                self.blip = 0.25;
            }
        }
        self.shift = (self.shift - dt).max(0.0);
        self.blip = (self.blip - dt).max(0.0);
        let kick = voice.blip * (self.blip / 0.25);
        let mut rpm = revs(self.gear);
        let declutched = hard && rpm < spec.idle * 1.25;
        if declutched {
            rpm = spec.idle;
        }
        if self.gear == 0 {
            rpm = rpm.max(spec.idle + load * voice.clutch);
        }
        rpm *= 1.0 + 0.12 * kick;
        self.rpm = rpm;
        let pull = if self.shift > 0.0 {
            0.1
        } else {
            load.max(kick * 0.7)
        };
        let hz = (rpm / 60.0) * spec.cylinders / 2.0;
        let (avas_pitch, avas_pulse, avas_gain) =
            voice.avas.map_or((0.0, 0.0, 0.0), |[level, base, _]| {
                let kmh = car.forward_speed.abs() * 3.6;
                (
                    base * (1.0 + kmh.min(30.0) * 0.01),
                    1.2 + kmh.min(30.0) * 0.08,
                    level * ((30.0 - kmh) / (30.0 - 20.0)).clamp(0.0, 1.0),
                )
            });
        Targets {
            hz,
            depth: hz * spec.rough,
            tone: voice.tone[0] + hz * voice.tone[1] + pull * voice.tone[2],
            level: voice.level[0] + pull * voice.level[1] + (rpm / spec.redline) * voice.level[2],
            settle: if declutched { 0.2 } else { 0.06 },
            roar_hz: hz * voice.roar[2],
            roar_gain: voice.roar[0] + pull * voice.roar[1],
            avas_pitch,
            avas_pulse,
            avas_gain,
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
    pub kind: Option<EngineKind>,
}
#[derive(Clone, Copy, Default)]
pub struct Model {
    key: Option<u64>,
    kind: Option<EngineKind>,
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
        if frame.actor.is_some_and(|c| {
            ![c.vmax, c.forward_speed, c.speed, c.lateral_slip]
                .iter()
                .all(|v| v.is_finite())
                || c.vmax <= 0.0
                || c.speed < 0.0
                || c.lateral_slip < 0.0
        }) {
            return Err(Error::Invalid);
        }
        // Source zero hiss/rumble means wetness never affects an audible branch.
        let squeal = squeal(frame.actor, frame.surface).unwrap_or(0.0);
        let key = frame.actor.map(|c| c.key);
        if key != self.key {
            self.kind = None;
            self.drive = Drive::default();
        }
        let start = frame
            .actor
            .is_some_and(|c| self.kind.is_none() && specs::get(c.kind).is_some());
        let mut targets = Targets::default();
        if let Some(car) = frame.actor {
            if start {
                self.kind = Some(car.kind);
                self.drive.update(car, car.kind, 0.0, 0.0);
            }
            if let Some(kind) = self.kind {
                targets = self
                    .drive
                    .update(car, kind, frame.source_dt, frame.throttle);
            }
        }
        self.key = key;
        Ok(Command {
            key: self.kind.and(key),
            start,
            targets,
            squeal,
            kind: self.kind,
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
    noise: Arc<[f32]>,
    wave: [Vec<f32>; 8],
    curve: [[f32; 1024]; 8],
    sine: Vec<f32>,
    tones: Vec<Coeff>,
    roars: Vec<Coeff>,
    hum: Coeff,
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
            .collect::<Arc<[f32]>>();
        Self::with_noise(noise)
    }
    fn with_noise(noise: Arc<[f32]>) -> Self {
        // Source createPeriodicWave defaults to fixed peak normalization.
        let wave = std::array::from_fn(|kind| {
            let mut wave: Vec<f64> = (0..TABLE)
                .map(|i| {
                    let p = i as f64 / TABLE as f64 * 2.0 * std::f64::consts::PI;
                    specs::ALL[kind]
                        .voice
                        .harmonics
                        .iter()
                        .enumerate()
                        .map(|(k, &v)| f64::from(v as f32) * (k as f64 * p).sin())
                        .sum()
                })
                .collect();
            let peak = wave.iter().map(|v| v.abs()).fold(0.0, f64::max);
            for v in &mut wave {
                *v /= peak;
            }
            wave.into_iter().map(|v| v as f32).collect()
        });
        Self {
            noise,
            wave,
            curve: std::array::from_fn(|kind| {
                std::array::from_fn(|i| {
                    let drive = specs::ALL[kind].voice.drive;
                    (((i as f64 / 1023.0 * 2.0 - 1.0) * drive).tanh() / drive.tanh()) as f32
                })
            }),
            sine: (0..TABLE)
                .map(|i| (i as f64 / TABLE as f64 * 2.0 * std::f64::consts::PI).sin() as f32)
                .collect(),
            tones: (0..=TABLE)
                .map(|i| Coeff::low(i as f64 / TABLE as f64 * RATE / 2.0, 0.9))
                .collect(),
            roars: (0..=TABLE)
                .map(|i| Coeff::band(i as f64 / TABLE as f64 * RATE / 2.0, 1.2))
                .collect(),
            hum: Coeff::low(900.0, 0.5),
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
    fn lookup(wave: &[f32], phase: f64) -> f64 {
        let p = phase * TABLE as f64;
        let i = p as usize;
        let k = p - i as f64;
        f64::from(wave[i % TABLE]) * (1.0 - k) + f64::from(wave[(i + 1) % TABLE]) * k
    }
    fn wave(&self, kind: EngineKind, phase: f64) -> f64 {
        Self::lookup(&self.wave[kind as usize], phase)
    }
    fn sine(&self, phase: f64) -> f64 {
        Self::lookup(&self.sine, phase)
    }
    fn shape(&self, kind: EngineKind, x: f64) -> f64 {
        let p = (x.clamp(-1.0, 1.0) + 1.0) * 0.5 * 1023.0;
        let i = p as usize;
        let k = p - i as f64;
        let curve = &self.curve[kind as usize];
        f64::from(curve[i]) * (1.0 - k) + f64::from(curve[(i + 1).min(1023)]) * k
    }
    fn interpolate(table: &[Coeff], hz: f64) -> Coeff {
        let p = hz.clamp(0.0, RATE / 2.0) * TABLE as f64 / (RATE / 2.0);
        let i = (p as usize).min(TABLE - 1);
        let k = p - i as f64;
        let a = table[i];
        let b = table[i + 1];
        Coeff {
            b: std::array::from_fn(|j| a.b[j] * (1.0 - k) + b.b[j] * k),
            a: std::array::from_fn(|j| a.a[j] * (1.0 - k) + b.a[j] * k),
        }
    }
    fn tone(&self, hz: f64) -> Coeff {
        Self::interpolate(&self.tones, hz)
    }
    fn roar(&self, hz: f64) -> Coeff {
        Self::interpolate(&self.roars, hz)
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
struct Avas {
    phase: [f64; 6],
    hz: [Envelope; 6],
    pulse_phase: f64,
    pulse_hz: Envelope,
    pulse_depth: Envelope,
    swell: Envelope,
    level: Envelope,
    filter: Filter,
}
const AVAS_NOTES: [(f64, f64); 6] = [
    (1.0, 1.0),
    (1.004, 0.7),
    (1.5, 0.5),
    (1.497, 0.3),
    (2.003, 0.3),
    (3.0, 0.06),
];
impl Avas {
    fn new() -> Self {
        Self {
            phase: [0.0; 6],
            hz: [Envelope::new(440.0); 6],
            pulse_phase: 0.0,
            pulse_hz: Envelope::new(440.0),
            pulse_depth: Envelope::new(0.0),
            swell: Envelope::new(1.0),
            level: Envelope::new(0.0),
            filter: Filter::default(),
        }
    }
    fn update(&mut self, t: Targets, depth: f64) {
        for (i, (ratio, _)) in AVAS_NOTES.into_iter().enumerate() {
            self.hz[i].target(t.avas_pitch * ratio, 0.06);
        }
        self.pulse_hz.target(t.avas_pulse, 0.2);
        self.pulse_depth.target(depth / 2.0, 0.06);
        self.swell.target(1.0 - depth / 2.0, 0.06);
        self.level.target(t.avas_gain, 0.1);
    }
    fn sample(&mut self, p: &Prepared) -> f64 {
        let mut x = 0.0;
        for (i, (_, level)) in AVAS_NOTES.into_iter().enumerate() {
            x += p.sine(self.phase[i]) * level;
            self.phase[i] = (self.phase[i] + self.hz[i].sample() / RATE).rem_euclid(1.0);
        }
        let pulse = p.sine(self.pulse_phase);
        self.pulse_phase = (self.pulse_phase + self.pulse_hz.sample() / RATE).rem_euclid(1.0);
        self.filter.sample(
            x * self.level.sample() * (self.swell.sample() + pulse * self.pulse_depth.sample()),
            p.hum,
        )
    }
}
#[derive(Clone, Copy)]
struct Engine {
    key: u64,
    kind: EngineKind,
    phase: f64,
    sub_phase: f64,
    noise: f64,
    slow: Filter,
    tone_filter: Filter,
    roar_filter: Filter,
    hz: Envelope,
    sub_hz: Envelope,
    depth: Envelope,
    tone: Envelope,
    level: Envelope,
    roar_hz: Envelope,
    roar_gain: Envelope,
    avas: Option<Avas>,
    remaining: Option<usize>,
}
impl Engine {
    fn new(key: u64, kind: EngineKind) -> Self {
        Self {
            key,
            kind,
            phase: 0.0,
            sub_phase: 0.0,
            noise: 0.0,
            slow: Filter::default(),
            tone_filter: Filter::default(),
            roar_filter: Filter::default(),
            hz: Envelope::new(440.0),
            sub_hz: Envelope::new(440.0),
            depth: Envelope::new(1.0),
            tone: Envelope::new(400.0),
            level: Envelope::new(0.0),
            roar_hz: Envelope::new(300.0),
            roar_gain: Envelope::new(0.0),
            avas: (kind == EngineKind::Electric).then(Avas::new),
            remaining: None,
        }
    }
    fn update(&mut self, t: Targets) {
        self.hz.target(t.hz, t.settle);
        self.sub_hz.target(t.hz / 2.0, t.settle);
        self.depth.target(t.depth, 0.2);
        self.tone.target(t.tone, 0.06);
        self.level.target(t.level, 0.1);
        self.roar_hz.target(t.roar_hz, 0.06);
        self.roar_gain.target(t.roar_gain, 0.06);
        if let Some(a) = &mut self.avas {
            a.update(t, specs::get(self.kind).unwrap().voice.avas.unwrap()[2]);
        }
    }
    fn stop(&mut self) {
        self.level.target(0.0, 0.08);
        if let Some(a) = &mut self.avas {
            a.level.target(0.0, 0.08);
        }
        self.remaining = Some((RATE * 0.6) as usize);
    }
    fn sample(&mut self, p: &Prepared) -> Option<f64> {
        if self.remaining == Some(0) {
            return None;
        }
        if let Some(n) = &mut self.remaining {
            *n -= 1;
        }
        let noise = p.noise(self.noise);
        let wobble = self.slow.sample(noise, p.slow) * self.depth.sample();
        self.noise = (self.noise + 1.0) % p.noise.len() as f64;
        let voice = specs::get(self.kind).expect("admitted source engine").voice;
        let triangle = if self.sub_phase < 0.25 {
            4.0 * self.sub_phase
        } else if self.sub_phase < 0.75 {
            2.0 - 4.0 * self.sub_phase
        } else {
            4.0 * self.sub_phase - 4.0
        };
        let x = p.shape(
            self.kind,
            p.wave(self.kind, self.phase) + triangle * voice.sub,
        );
        self.phase = (self.phase + (self.hz.sample() + wobble) / RATE).rem_euclid(1.0);
        self.sub_phase = (self.sub_phase + (self.sub_hz.sample() + wobble) / RATE).rem_euclid(1.0);
        let intake = if voice.roar[0] == 0.0 && voice.roar[1] == 0.0 {
            0.0
        } else {
            self.roar_filter
                .sample(noise, p.roar(self.roar_hz.sample()))
                * self.roar_gain.sample()
        };
        let main = self
            .tone_filter
            .sample(x + intake, p.tone(self.tone.sample()))
            * self.level.sample();
        Some(main + self.avas.as_mut().map_or(0.0, |a| a.sample(p)))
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
const WORDS: usize = 14;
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
    playing: AtomicBool,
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
            playing: AtomicBool::new(false),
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
    pub(super) fn noise(&self) -> Arc<[f32]> {
        self._prepared.noise.clone()
    }
    pub(super) fn new(seed: u64) -> (Self, Mixer) {
        Self::from_prepared(Prepared::new(seed))
    }
    pub(super) fn new_with_noise(noise: Arc<[f32]>) -> Result<(Self, Mixer), Error> {
        if noise.len() != 88200 || noise.iter().any(|v| !v.is_finite() || v.abs() > 1.) {
            return Err(Error::Invalid);
        }
        Ok(Self::from_prepared(Prepared::with_noise(noise)))
    }
    fn from_prepared(prepared: Prepared) -> (Self, Mixer) {
        let shared = Arc::new(Shared::new());
        let prepared = Arc::new(prepared);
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
            other_engines: true,
            anc: false,
            duck: false,
            global_compressor: false,
        }
    }
    pub fn set_state(&self, gate: sop_app::sound::Gate, quiet: bool) {
        self.shared.running.store(gate.running, Ordering::Relaxed);
        self.shared.playing.store(gate.playing, Ordering::Relaxed);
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
            || !self.shared.playing.load(Ordering::Relaxed)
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
            u64::from(command.key.is_some())
                | (u64::from(command.start) << 1)
                | (command.kind.map_or(0, |k| k as u64) << 8),
            t.hz.to_bits(),
            t.depth.to_bits(),
            t.tone.to_bits(),
            t.level.to_bits(),
            t.settle.to_bits(),
            command.squeal.to_bits(),
            t.roar_hz.to_bits(),
            t.roar_gain.to_bits(),
            t.avas_pitch.to_bits(),
            t.avas_pulse.to_bits(),
            t.avas_gain.to_bits(),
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
    /// Current drivetrain readback (gear, shift, blip, load, rpm); diagnostic
    /// reads never advance it.
    pub fn drive(&self) -> Drive {
        self.model.drive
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
    #[cfg(test)]
    master: Envelope,
    #[cfg(test)]
    last_on: bool,
    #[cfg(test)]
    last_quiet: bool,
    #[cfg(test)]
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
            #[cfg(test)]
            master: Envelope::new(0.8),
            #[cfg(test)]
            last_on: true,
            #[cfg(test)]
            last_quiet: false,
            #[cfg(test)]
            bus: [Envelope::new(1.0); 2],
            frames: 0,
        }
    }
    /// Raw source engine and tyre outputs, before the shared bus graph.
    pub fn buses(&mut self) -> [f64; 2] {
        let generation = self.shared.generation.load(Ordering::Acquire);
        if generation != self.generation {
            self.dsp.reset();
            self.generation = generation;
            self.block = 0;
        }
        if !self.shared.running.load(Ordering::Relaxed)
            || self.shared.paused.load(Ordering::Relaxed)
        {
            return [0.0; 2];
        }
        if self.block == 0 {
            for _ in 0..CAPACITY {
                let Some(w) = self.shared.queue.pop() else {
                    break;
                };
                if w[0] != generation {
                    continue;
                }
                let kinds = [
                    EngineKind::Petrol,
                    EngineKind::Diesel,
                    EngineKind::ThreeCylinder,
                    EngineKind::Van,
                    EngineKind::Flat6,
                    EngineKind::V8,
                    EngineKind::Electric,
                    EngineKind::Moto,
                ];
                let kind = kinds.get((w[2] >> 8) as usize).copied();
                if w[2] & 1 != 0 && kind.is_none() {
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
                        roar_hz: f64::from_bits(w[9]),
                        roar_gain: f64::from_bits(w[10]),
                        avas_pitch: f64::from_bits(w[11]),
                        avas_pulse: f64::from_bits(w[12]),
                        avas_gain: f64::from_bits(w[13]),
                    },
                    squeal: f64::from_bits(w[8]),
                    kind,
                });
                if self.dsp.overflow != before {
                    self.shared.voice_full.fetch_add(1, Ordering::Relaxed);
                    self.shared.reset_needed.store(true, Ordering::Release);
                }
            }
            #[cfg(test)]
            {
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
        }
        self.block = (self.block + 1) % 128;
        self.frames = self.frames.wrapping_add(1);
        let x = self.dsp.sample();
        if self.shared.effects_ready.load(Ordering::Relaxed) {
            x
        } else {
            [0.0; 2]
        }
    }
    // Direct-bus diagnostic retained for independent source voice fixtures.
    #[cfg(test)]
    pub fn sample(&mut self) -> f32 {
        let before = self.frames;
        let x = self.buses();
        if self.frames == before {
            return 0.0;
        }
        ((x[0] * self.bus[0].sample() + x[1] * self.bus[1].sample()) * self.master.sample()) as f32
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
                if let (Some(key), Some(kind)) = (c.key, c.kind) {
                    *slot = Some(Engine::new(key, kind));
                }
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
                kind: engine_kind("hatch", c["kind"].as_str()),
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
                        (command.targets.roar_hz, "roar_hz"),
                        (command.targets.roar_gain, "roar_gain"),
                    ] {
                        assert_eq!(
                            actual.to_bits(),
                            n(&e[key]["value"]).to_bits(),
                            "{} {key}",
                            case["name"]
                        );
                    }
                    if e["avas"].is_object() {
                        for (actual, key) in [
                            (command.targets.avas_pitch, "pitch"),
                            (command.targets.avas_pulse, "pulse"),
                            (command.targets.avas_gain, "gain"),
                        ] {
                            assert_eq!(
                                actual.to_bits(),
                                n(&e["avas"][key]["value"]).to_bits(),
                                "{} {key}",
                                case["name"]
                            );
                        }
                        let mut avas = Avas::new();
                        avas.update(command.targets, 0.45);
                        for (actual, expected) in
                            avas.hz.iter().zip(e["avas"]["notes"].as_array().unwrap())
                        {
                            assert_eq!(actual.target.to_bits(), n(&expected["value"]).to_bits());
                        }
                        assert_eq!(
                            avas.swell.target.to_bits(),
                            n(&e["avas"]["swell"]["value"]).to_bits()
                        );
                        assert_eq!(
                            avas.pulse_depth.target.to_bits(),
                            n(&e["avas"]["depth"]["value"]).to_bits()
                        );
                    }
                } else {
                    assert!(command.kind.is_none() && command.key.is_none());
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
        for case in fixture()["logs"].as_array().unwrap().iter().filter(|c| {
            let name = c["name"].as_str().unwrap();
            !name.starts_with("gears") && !name.starts_with("no-pcm")
        }) {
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
    fn actual_coupe_controls_keep_flat6_frame_and_pcm_without_a_device() {
        actual_engine_pcm(
            sop_core::vehicle::FourWheelClass::Coupe,
            "Kronberg|Silhouette|3.0 S",
            EngineKind::Flat6,
            58.,
        );
    }
    #[test]
    fn actual_pickup_controls_keep_v8_frame_and_pcm_without_a_device() {
        actual_engine_pcm(
            sop_core::vehicle::FourWheelClass::Pickup,
            "Prairie|Rancher|5.0 V8",
            EngineKind::V8,
            38.,
        );
    }
    #[test]
    fn actual_default_taxi_uses_source_petrol_controls_without_a_device() {
        actual_engine_pcm(
            sop_core::vehicle::FourWheelClass::Taxi,
            sop_core::traffic::CityVehicle::PLAYER_TAXI_NAME,
            EngineKind::Petrol,
            43.,
        );
    }
    fn actual_engine_pcm(
        class: sop_core::vehicle::FourWheelClass,
        name: &str,
        kind: EngineKind,
        vmax: f64,
    ) {
        use sop_core::{
            driving::{Car, Controls},
            play::{Game, Ground},
            vehicle,
        };
        struct Floor;
        impl Ground for Floor {
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
        }
        let mut game = Game::default();
        game.driving = true;
        game.car =
            Car::from_profile(vehicle::profile(class, Some(name)).unwrap(), 0., 0., 0.).unwrap();
        let (mut host, mut mixer) = Foreground::new(7);
        host.set_state(gate(true), false);
        let mut sum = 0.;
        let mut peak = 0.0f64;
        let mut samples = 0;
        let mut moving = false;
        for step in 0..360 {
            let input = Controls {
                throttle: match step {
                    0..60 => 0.,
                    60..240 => 0.55,
                    240..300 => -0.9,
                    _ => 0.,
                },
                ..Default::default()
            };
            game.tick(&Floor, input, 1. / 60.);
            let f = crate::native_audio::foreground(&game, input, 42, 1. / 60.);
            let actor = f.actor.unwrap();
            assert_eq!(actor.key, 42);
            assert_eq!(actor.kind, kind);
            assert_eq!(actor.vmax, vmax);
            assert_eq!(actor.speed, game.car.speed());
            assert_eq!(actor.forward_speed, game.car.forward());
            assert_eq!(f.throttle, input.throttle);
            assert_eq!(f.surface, None);
            assert_eq!(f.wet, None);
            assert!(matches!(
                host.submit(f),
                Submission::Queued { tyres_ready: false }
            ));
            for _ in 0..735 {
                let v = f64::from(mixer.sample());
                assert!(v.is_finite());
                sum += v * v;
                peak = peak.max(v.abs());
                samples += 1;
            }
            let engines: Vec<_> = mixer.dsp.engines.iter().flatten().collect();
            assert_eq!(engines.len(), 1);
            assert_eq!(engines[0].key, 42);
            assert_eq!(engines[0].kind, kind);
            moving |= game.car.speed() > 1.;
        }
        let rms = (sum / f64::from(samples)).sqrt();
        assert!(moving && game.distance_driven > 1.);
        assert!(rms > 1e-6 && peak > rms && peak < 1.);
        assert_eq!(host.stats().unsupported, 0);
        println!(
            "Actual {} direct-foreground PCM: {samples} samples, RMS {:.4} dBFS, peak {:.4} dBFS; no device/LUFS/full-mixer equivalence claim",
            class.body_key(),
            20. * rms.log10(),
            20. * peak.log10()
        );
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
        let mut refit = input();
        refit.actor.as_mut().unwrap().kind = EngineKind::Electric;
        refit.actor.as_mut().unwrap().vmax = 44.0;
        assert!(matches!(host.submit(refit), Submission::Queued { .. }));
        assert_eq!(host.model.kind, Some(EngineKind::Petrol)); // same source car keeps its original voice
        refit.actor.as_mut().unwrap().key = 2;
        assert!(matches!(host.submit(refit), Submission::Queued { .. }));
        for _ in 0..128 {
            mixer.sample();
        }
        assert!(
            mixer
                .dsp
                .engines
                .iter()
                .flatten()
                .any(|e| e.kind == EngineKind::Electric)
        );
        assert_eq!(host.stats().unsupported, 0);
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
        assert!(q.petrol_direct_bus && q.tyre_squeal && q.other_engines && !q.anc && !q.duck);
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
                    let mut f = input();
                    let kinds = [
                        EngineKind::Petrol,
                        EngineKind::Diesel,
                        EngineKind::ThreeCylinder,
                        EngineKind::Van,
                        EngineKind::Flat6,
                        EngineKind::V8,
                        EngineKind::Electric,
                        EngineKind::Moto,
                    ];
                    f.actor.as_mut().unwrap().kind = kinds[(i / 512) % 8];
                    f.actor.as_mut().unwrap().key = (i / 512 + 1) as u64;
                    std::hint::black_box(host.submit(f));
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
