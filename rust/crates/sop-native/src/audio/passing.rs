//! Complete source passing-traffic snapshots, without any traffic producer.
use super::{mixer::Queue, wave};
use sop_app::sound::{EarRight, Gate, source_pan};
use sop_core::interaction::distance;
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering},
};
const RATE: f64 = 44100.0;
const LIMIT: usize = 1024;
const VOICES: usize = 4;
const OPS: usize = 8;
const RUN: u32 = 1;
const ON: u32 = 2;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Two {
    Bike,
    Moto,
}
#[derive(Clone, Copy, Debug)]
pub struct Traits {
    pub electric_variant: bool,
    pub heavy: bool,
    pub two: Option<Two>,
}
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub key: u64,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub traits: Traits,
}
#[derive(Clone, Copy, Debug)]
pub struct Occupied {
    pub key: u64,
    pub vx: f64,
    pub vy: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub x: f64,
    pub y: f64,
    pub occupied: Option<Occupied>,
    pub right: Option<EarRight>,
}
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub sources: &'a [Input],
    pub listener: Listener,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    TooMany,
    Invalid,
    Full,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued { heard: u8 },
    Held,
    Rejected(Error),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub queue_full: u64,
    pub invalid: u64,
    pub retired: u64,
    pub incomplete: u64,
}
#[derive(Clone, Copy, Default)]
struct Model {
    keys: [Option<u64>; VOICES],
}
struct Plan {
    packets: [[u64; 12]; OPS],
    count: usize,
    heard: u8,
}
impl Model {
    fn plan(&mut self, frame: Frame<'_>) -> Result<Plan, Error> {
        let l = frame.listener;
        if frame.sources.len() > LIMIT {
            return Err(Error::TooMany);
        }
        if ![l.x, l.y].into_iter().all(f64::is_finite)
            || l.right
                .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite())
            || l.occupied
                .is_some_and(|c| !c.vx.is_finite() || !c.vy.is_finite())
            || frame
                .sources
                .iter()
                .any(|c| ![c.x, c.y, c.vx, c.vy].into_iter().all(f64::is_finite))
        {
            return Err(Error::Invalid);
        }
        let mut near: [Option<(usize, f64)>; VOICES] = [None; VOICES];
        let mut heard = 0;
        for (i, c) in frame.sources.iter().enumerate() {
            if l.occupied.is_some_and(|o| o.key == c.key) || c.traits.two == Some(Two::Bike) {
                continue;
            }
            let d = distance(c.x - l.x, c.y - l.y);
            if d >= 60.0 {
                continue;
            }
            let mut candidate = (i, d);
            for slot in &mut near {
                if slot.is_none_or(|(j, old)| {
                    candidate.1 < old || (candidate.1 == old && candidate.0 < j)
                }) {
                    if let Some(old) = slot.replace(candidate) {
                        candidate = old;
                    } else {
                        heard = (heard + 1).min(VOICES as u8);
                        break;
                    }
                }
            }
        }
        let mut p = Plan {
            packets: [[0; 12]; OPS],
            count: 0,
            heard,
        };
        for (i, key) in self.keys.iter_mut().enumerate() {
            if key.is_some_and(|key| {
                !near
                    .iter()
                    .flatten()
                    .any(|(n, _)| frame.sources[*n].key == key)
            }) {
                *key = None;
                p.packets[p.count][3] = 1 | ((i as u64) << 4);
                p.count += 1;
            }
        }
        for (n, d) in near.into_iter().flatten() {
            let c = frame.sources[n];
            let i = self
                .keys
                .iter()
                .position(|v| *v == Some(c.key))
                .or_else(|| self.keys.iter().position(Option::is_none))
                .expect("nearest4 always reuses or frees a slot");
            let fresh = self.keys[i] != Some(c.key);
            self.keys[i] = Some(c.key);
            let (kind_band, idle, top, cylinders, mult, electric) = if c.traits.electric_variant {
                (7.0, 850.0, 2600.0, 4.0, 1.0, true)
            } else if c.traits.heavy {
                (4.0, 600.0, 1700.0, 6.0, 1.6, false)
            } else if c.traits.two == Some(Two::Moto) {
                (9.0, 1300.0, 5500.0, 2.0, 1.0, false)
            } else {
                (7.0, 850.0, 2600.0, 4.0, 1.0, false)
            };
            let speed = distance(c.vx, c.vy);
            let gear = (speed / kind_band).floor().min(4.0);
            let share = ((speed - gear * kind_band) / kind_band).clamp(0.0, 1.0);
            let low = if gear == 0.0 { idle } else { top * 0.6 };
            let note = ((low + (top - low) * share) / 60.0) * (cylinders / 2.0);
            let engine = if electric {
                0.0
            } else {
                0.035 * mult * (0.6 + 0.4 * (speed / 14.0).clamp(0.0, 1.3))
            };
            let whoosh = 0.07 * mult * (speed / 14.0).clamp(0.0, 1.5).powi(2);
            let falloff = (8.0 / (8.0 + d)) * (1.0 - d / 60.0).clamp(0.0, 1.0);
            let dx = l.x - c.x;
            let dy = l.y - c.y;
            let me = l.occupied.map_or([0.0; 2], |o| [o.vx, o.vy]);
            let toward = ((c.vx - me[0]) * dx + (c.vy - me[1]) * dy) / d.max(1.0);
            if toward.is_nan() {
                return Err(Error::Invalid);
            }
            let doppler = 343.0 / (343.0 - toward.clamp(-40.0, 40.0));
            let hz = note * doppler;
            let dull = (1.0 - d / 80.0).clamp(0.35, 1.0);
            let values = [
                hz,
                (150.0 + hz * 2.5) * dull,
                (250.0 + speed * 18.0) * dull * doppler,
                engine * falloff,
                whoosh * falloff,
                source_pan(-dx, -dy, d, 25.0, l.right, 0.85),
            ];
            if values
                .into_iter()
                .any(|v| !v.is_finite() || !(v as f32).is_finite())
            {
                return Err(Error::Invalid);
            }
            let w = &mut p.packets[p.count];
            w[3] = 2 | ((i as u64) << 4);
            for (j, v) in values.into_iter().enumerate() {
                w[4 + j] = v.to_bits();
            }
            w[10] = u64::from(fresh);
            w[11] = c.key;
            p.count += 1;
        }
        Ok(p)
    }
}
struct Shared {
    queue: Queue,
    state: AtomicU32,
    generation: AtomicU64,
    wake: AtomicU64,
    full: AtomicU64,
    invalid: AtomicU64,
    retired: AtomicU64,
    incomplete: AtomicU64,
}
pub struct Control {
    shared: Arc<Shared>,
    _prepared: Arc<Prepared>,
    model: Model,
    epoch: u64,
    sequence: u64,
}
impl Control {
    pub(super) fn new(noise: Arc<[f32]>) -> Result<(Self, Dsp), Error> {
        if noise.len() != 88200 || noise.iter().any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        let prepared = Arc::new(Prepared::new(noise));
        let shared = Arc::new(Shared {
            queue: Queue::new(),
            state: AtomicU32::new(0),
            generation: AtomicU64::new(0),
            wake: AtomicU64::new(0),
            full: AtomicU64::new(0),
            invalid: AtomicU64::new(0),
            retired: AtomicU64::new(0),
            incomplete: AtomicU64::new(0),
        });
        let dsp = Dsp::new(shared.clone(), prepared.clone());
        Ok((
            Self {
                shared,
                _prepared: prepared,
                model: Model::default(),
                epoch: 0,
                sequence: 0,
            },
            dsp,
        ))
    }
    pub fn set_state(&self, g: Gate) {
        let s = u32::from(g.running) | (u32::from(g.on) << 1);
        let old = self.shared.state.swap(s, Ordering::AcqRel);
        if old & RUN == 0 && s & RUN != 0 {
            self.shared.wake.fetch_add(1, Ordering::Release);
        }
    }
    pub fn begin_epoch(&mut self, epoch: u64) {
        if epoch != self.epoch {
            self.epoch = epoch;
            self.model = Model::default();
            self.shared.generation.fetch_add(1, Ordering::Release);
        }
    }
    pub fn submit(&mut self, f: Frame<'_>) -> Submit {
        if self.shared.state.load(Ordering::Acquire) & (RUN | ON) != (RUN | ON) {
            return Submit::Held;
        }
        let mut next = self.model;
        let mut p = match next.plan(f) {
            Ok(p) => p,
            Err(e) => {
                self.shared.invalid.fetch_add(1, Ordering::Relaxed);
                return Submit::Rejected(e);
            }
        };
        let generation = self.shared.generation.load(Ordering::Acquire);
        self.sequence = self.sequence.wrapping_add(1);
        for (i, w) in p.packets[..p.count].iter_mut().enumerate() {
            w[0] = generation;
            w[1] = self.sequence;
            w[2] = i as u64;
        }
        let mut commit = [0; 12];
        commit[0] = generation;
        commit[1] = self.sequence;
        commit[2] = OPS as u64;
        commit[3] = p.count as u64;
        if !p
            .packets
            .into_iter()
            .take(p.count)
            .chain([commit])
            .all(|w| self.shared.queue.push(w))
        {
            self.shared.full.fetch_add(1, Ordering::Relaxed);
            return Submit::Rejected(Error::Full);
        }
        self.model = next;
        Submit::Queued { heard: p.heard }
    }
    pub fn stats(&self) -> Stats {
        Stats {
            queue_full: self.shared.full.load(Ordering::Relaxed),
            invalid: self.shared.invalid.load(Ordering::Relaxed),
            retired: self.shared.retired.load(Ordering::Relaxed),
            incomplete: self.shared.incomplete.load(Ordering::Relaxed),
        }
    }
    /// Upper bound of what `new` allocates and the Control/Dsp pair retains,
    /// apart from the caller's shared noise: the two Arc blocks (`Shared` with
    /// its command slots, `Prepared`) from the actual types, and the four
    /// `Prepared::new` tables at their range lengths. Hosts prepay this.
    pub fn retained_bytes_bound() -> usize {
        let [wave, tones, roads, pans] = TABLES;
        arc_block::<Shared>()
            .saturating_add(arc_block::<Prepared>())
            .saturating_add(wave * std::mem::size_of::<f32>())
            .saturating_add((tones + roads) * std::mem::size_of::<Coeff>())
            .saturating_add(pans * std::mem::size_of::<[f32; 2]>())
    }
    /// What this Control actually retains (same parts, actual capacities).
    pub fn retained_bytes(&self) -> usize {
        let p = &*self._prepared;
        arc_block::<Shared>()
            .saturating_add(arc_block::<Prepared>())
            .saturating_add(p.wave.capacity() * std::mem::size_of::<f32>())
            .saturating_add((p.tones.capacity() + p.roads.capacity()) * std::mem::size_of::<Coeff>())
            .saturating_add(p.pans.capacity() * std::mem::size_of::<[f32; 2]>())
    }
}
/// `Prepared::new` table lengths: `0..4096`, `0..=1744`, `70..=22050` and
/// `0..=1024` (exact-size ranges, so `collect` allocates exactly these).
const TABLES: [usize; 4] = [4096, 1744 + 1, 22050 - 70 + 1, 1024 + 1];
/// One `Arc::new::<T>` block: the two counters then `T`, padded (std's
/// ArcInner layout). Overflow saturates so an invoice refuses, never shrinks.
fn arc_block<T>() -> usize {
    std::alloc::Layout::new::<[usize; 2]>()
        .extend(std::alloc::Layout::new::<T>())
        .map_or(usize::MAX, |(l, _)| l.pad_to_align().size())
}
#[derive(Clone, Copy, Default)]
struct Coeff {
    b: [f64; 3],
    a: [f64; 2],
}
impl Coeff {
    fn pass(hz: f64, q: f64, high: bool) -> Self {
        if hz >= RATE / 2.0 {
            return if high {
                Self::default()
            } else {
                Self {
                    b: [1.0, 0.0, 0.0],
                    a: [0.0; 2],
                }
            };
        }
        let (s, c) = (2.0 * std::f64::consts::PI * hz / RATE).sin_cos();
        let alpha = s / (2.0 * 10.0f64.powf(q / 20.0));
        let den = 1.0 + alpha;
        let b = if high {
            (1.0 + c) / 2.0 / den
        } else {
            (1.0 - c) / 2.0 / den
        };
        Self {
            b: [b, if high { -2.0 * b } else { 2.0 * b }, b],
            a: [-2.0 * c / den, (1.0 - alpha) / den],
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Filter {
    z: [f64; 2],
}
impl Filter {
    fn sample(&mut self, x: f32, c: Coeff) -> f32 {
        let y = c.b[0] * f64::from(x) + self.z[0];
        self.z[0] = c.b[1] * f64::from(x) - c.a[0] * y + self.z[1];
        self.z[1] = c.b[2] * f64::from(x) - c.a[1] * y;
        y as f32
    }
}
#[derive(Clone, Copy)]
struct Envelope {
    value: f64,
    target: f64,
    alpha: f64,
    tau: f64,
    age: u64,
}
impl Envelope {
    fn new(v: f64) -> Self {
        Self {
            value: v,
            target: v,
            alpha: 0.0,
            tau: 0.0,
            age: 0,
        }
    }
    fn set(&mut self, v: f64) {
        *self = Self::new(f64::from(v as f32));
    }
    fn target(&mut self, v: f64, tau: f64) {
        self.target = f64::from(v as f32);
        self.alpha = 1.0 - (-1.0 / (tau * RATE)).exp();
        self.tau = tau;
        self.age = 0;
    }
    fn sample(&mut self, q: bool) -> f32 {
        if q && self.alpha != 0.0 {
            let v = self.value as f32;
            let t = self.target as f32;
            if self.age as f64 / RATE > 10.0 * self.tau
                || (t == 0.0 && v.abs() < 4.539993e-5)
                || (t != 0.0 && (t - v).abs() < 4.539993e-5 * v.abs())
            {
                self.value = self.target;
                self.alpha = 0.0;
            }
        }
        let v = self.value;
        self.value += (self.target - self.value) * self.alpha;
        self.age = self.age.wrapping_add(1);
        v as f32
    }
}
struct Prepared {
    noise: Arc<[f32]>,
    wave: Vec<f32>,
    tones: Vec<Coeff>,
    roads: Vec<Coeff>,
    high: Coeff,
    pans: Vec<[f32; 2]>,
}
impl Prepared {
    fn new(noise: Arc<[f32]>) -> Self {
        let mut wave: Vec<f32> = (0..4096)
            .map(|i| {
                let p = i as f64 / 4096.0 * 2.0 * std::f64::consts::PI;
                (p.sin()
                    + f64::from(0.3f32) * (2.0 * p).sin()
                    + f64::from(0.1f32) * (3.0 * p).sin()) as f32
            })
            .collect();
        let peak = wave.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
        for v in &mut wave {
            *v /= peak;
        }
        Self {
            noise,
            wave,
            tones: (0..=1744)
                .map(|i| Coeff::pass(64.0 + i as f64 * 0.25, 0.7, false))
                .collect(),
            roads: (70..=22050)
                .map(|hz| Coeff::pass(hz as f64, 0.5, false))
                .collect(),
            high: Coeff::pass(60.0, 0.7, true),
            pans: (0..=1024)
                .map(|i| {
                    let p = i as f64 / 1024.0 * std::f64::consts::FRAC_PI_2;
                    [p.cos() as f32, p.sin() as f32]
                })
                .collect(),
        }
    }
    fn sample(data: &[f32], p: f64) -> f32 {
        let i = p as usize;
        let k = p - i as f64;
        (f64::from(data[i % data.len()]) * (1.0 - k) + f64::from(data[(i + 1) % data.len()]) * k)
            as f32
    }
    fn coeff(table: &[Coeff], hz: f32, min: f64, step: f64) -> Coeff {
        let p = ((f64::from(hz) - min) / step).clamp(0.0, (table.len() - 1) as f64);
        let i = (p as usize).min(table.len() - 2);
        let k = p - i as f64;
        Coeff {
            b: std::array::from_fn(|j| table[i].b[j] * (1.0 - k) + table[i + 1].b[j] * k),
            a: std::array::from_fn(|j| table[i].a[j] * (1.0 - k) + table[i + 1].a[j] * k),
        }
    }
    fn pan(&self, v: f32) -> [f32; 2] {
        let p = ((f64::from(v) + 1.0) * 512.0).clamp(0.0, 1024.0);
        let i = (p as usize).min(1023);
        let k = (p - i as f64) as f32;
        std::array::from_fn(|j| self.pans[i][j] * (1.0 - k) + self.pans[i + 1][j] * k)
    }
}
#[derive(Clone, Copy)]
struct Voice {
    key: Option<u64>,
    phase: f64,
    noise: f64,
    rate: f64,
    hz: Envelope,
    tone: Envelope,
    road: Envelope,
    engine: Envelope,
    whoosh: Envelope,
    pan: Envelope,
    filters: [Filter; 3],
}
impl Voice {
    fn new(i: usize) -> Self {
        Self {
            key: None,
            phase: 0.0,
            noise: i as f64 * 0.37 * RATE,
            rate: f64::from((0.8 + i as f64 * 0.11) as f32),
            hz: Envelope::new(440.0),
            tone: Envelope::new(300.0),
            road: Envelope::new(400.0),
            engine: Envelope::new(0.0),
            whoosh: Envelope::new(0.0),
            pan: Envelope::new(0.0),
            filters: [Filter::default(); 3],
        }
    }
    fn command(&mut self, w: [u64; 12]) {
        if w[3] & 15 == 1 {
            self.key = None;
            self.engine.target(0.0, 0.3);
            self.whoosh.target(0.0, 0.3);
        } else {
            self.key = Some(w[11]);
            let fresh = w[10] != 0;
            for (i, p) in [&mut self.hz, &mut self.tone, &mut self.road]
                .into_iter()
                .enumerate()
            {
                if fresh {
                    p.set(f64::from_bits(w[4 + i]));
                } else {
                    p.target(f64::from_bits(w[4 + i]), 0.06);
                }
            }
            self.engine
                .target(f64::from_bits(w[7]), if fresh { 0.3 } else { 0.1 });
            self.whoosh
                .target(f64::from_bits(w[8]), if fresh { 0.3 } else { 0.1 });
            self.pan.target(f64::from_bits(w[9]), 0.1);
        }
    }
    fn sample(&mut self, p: &Prepared, q: bool) -> [f32; 2] {
        let hz = self.hz.sample(q);
        let tone = self.tone.sample(q);
        let road = self.road.sample(q);
        let x = Prepared::sample(&p.wave, self.phase * 4096.0);
        self.phase = wave::advance(self.phase, f64::from(hz));
        let engine = self.filters[0].sample(x, Prepared::coeff(&p.tones, tone, 64.0, 0.25))
            * self.engine.sample(q);
        let hiss = Prepared::sample(&p.noise, self.noise);
        self.noise = (self.noise + self.rate) % 88200.0;
        let hiss = self.filters[1].sample(hiss, p.high);
        let whoosh = self.filters[2].sample(hiss, Prepared::coeff(&p.roads, road, 70.0, 1.0))
            * self.whoosh.sample(q);
        let x = engine + whoosh;
        p.pan(self.pan.sample(q)).map(|v| v * x)
    }
}
pub(super) struct Dsp {
    shared: Arc<Shared>,
    prepared: Arc<Prepared>,
    generation: u64,
    wake: u64,
    block: usize,
    pub frames: u64,
    voices: [Voice; VOICES],
    pending: [[u64; 12]; OPS],
    mask: u8,
    id: u64,
}
impl Dsp {
    fn new(shared: Arc<Shared>, prepared: Arc<Prepared>) -> Self {
        Self {
            shared,
            prepared,
            generation: 0,
            wake: 0,
            block: 0,
            frames: 0,
            voices: std::array::from_fn(Voice::new),
            pending: [[0; 12]; OPS],
            mask: 0,
            id: 0,
        }
    }
    fn packet(&mut self, w: [u64; 12]) {
        if w[1] != self.id {
            if self.mask != 0 {
                self.shared.incomplete.fetch_add(1, Ordering::Relaxed);
            }
            self.mask = 0;
            self.id = w[1];
        }
        let op = w[2] as usize;
        if op < OPS {
            self.pending[op] = w;
            self.mask |= 1 << op;
        } else if op == OPS {
            let count = w[3] as usize;
            if count > OPS {
                self.shared.incomplete.fetch_add(1, Ordering::Relaxed);
                self.mask = 0;
                return;
            }
            let expected = if count == OPS {
                u8::MAX
            } else {
                ((1u16 << count) - 1) as u8
            };
            if count <= OPS && self.mask == expected {
                for w in &self.pending[..count] {
                    self.voices[(w[3] >> 4) as usize].command(*w);
                }
            } else {
                self.shared.incomplete.fetch_add(1, Ordering::Relaxed);
            }
            self.mask = 0;
        }
    }
    pub fn frame(&mut self) -> [f32; 2] {
        let generation = self.shared.generation.load(Ordering::Acquire);
        if generation != self.generation {
            self.shared.retired.fetch_add(
                self.voices.iter().filter(|v| v.key.is_some()).count() as u64,
                Ordering::Relaxed,
            );
            for v in &mut self.voices {
                v.key = None;
                v.engine.set(0.0);
                v.whoosh.set(0.0);
            }
            self.mask = 0;
            self.block = 0;
            self.generation = generation;
        }
        if self.shared.state.load(Ordering::Acquire) & RUN == 0 {
            return [0.0; 2];
        }
        let wake = self.shared.wake.load(Ordering::Acquire);
        if wake != self.wake {
            self.wake = wake;
            self.block = 0;
        }
        if self.block == 0 {
            for _ in 0..64 {
                let Some(w) = self.shared.queue.pop() else {
                    break;
                };
                if w[0] == generation {
                    self.packet(w);
                }
            }
        }
        self.block = (self.block + 1) % 128;
        let q = self.frames.is_multiple_of(128);
        self.frames = self.frames.wrapping_add(1);
        let mut out = [0.0; 2];
        for v in &mut self.voices {
            let x = v.sample(&self.prepared, q);
            out[0] += x[0];
            out[1] += x[1];
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{
        self, Clip, OneShots, Parameters, Voice as Callback, foreground, horn, mixer, siren,
    };
    use serde_json::Value;
    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../../tests/fixtures/passing-audio.json"
        ))
        .unwrap()
    }
    fn n(v: &Value) -> f64 {
        v.as_f64().unwrap()
    }
    fn list(v: &Value) -> Vec<Input> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|v| Input {
                key: v["key"].as_u64().unwrap(),
                x: n(&v["x"]),
                y: n(&v["y"]),
                vx: n(&v["vx"]),
                vy: n(&v["vy"]),
                traits: Traits {
                    electric_variant: v["traits"]["electric_variant"].as_bool().unwrap(),
                    heavy: v["traits"]["heavy"].as_bool().unwrap(),
                    two: match v["traits"]["two"].as_str() {
                        Some("bike") => Some(Two::Bike),
                        Some("moto") => Some(Two::Moto),
                        _ => None,
                    },
                },
            })
            .collect()
    }
    fn listener(v: &Value) -> Listener {
        Listener {
            x: n(&v["x"]),
            y: n(&v["y"]),
            occupied: v["occupied"].as_object().map(|_| Occupied {
                key: v["occupied"]["key"].as_u64().unwrap(),
                vx: n(&v["occupied"]["vx"]),
                vy: n(&v["occupied"]["vy"]),
            }),
            right: v["right"].as_object().map(|_| EarRight {
                x: n(&v["right"]["x"]),
                z: n(&v["right"]["z"]),
            }),
        }
    }
    fn gate() -> Gate {
        Gate {
            running: true,
            on: true,
            playing: true,
        }
    }
    fn close(a: f64, b: f64) {
        assert!(
            (a - b).abs() < 1e-12 * b.abs().max(1.0),
            "source {a} vs {b}"
        )
    }
    #[test]
    fn actual_source_nearest_identity_kinds_gears_and_ordered_parameters() {
        let f = fixture();
        for c in f["logs"].as_array().unwrap() {
            let mut model = Model::default();
            for step in c["steps"].as_array().unwrap() {
                let input = &step["input"];
                let sources = list(&input["sources"]);
                let writes = step["writes"].as_array().unwrap();
                let mut at = 0;
                let active = input["on"].as_bool().unwrap_or(true)
                    && input["running"].as_bool().unwrap_or(true);
                if active {
                    let p = model
                        .plan(Frame {
                            sources: &sources,
                            listener: listener(&input["listener"]),
                        })
                        .unwrap();
                    for w in &p.packets[..p.count] {
                        let slot = w[3] >> 4;
                        let release = w[3] & 15 == 1;
                        let fresh = w[10] != 0;
                        let names = if release {
                            &["engine", "whoosh"][..]
                        } else {
                            &["hz", "tone", "road", "engine", "whoosh", "pan"][..]
                        };
                        for (j, name) in names.iter().enumerate() {
                            let expected = &writes[at];
                            assert_eq!(expected["slot"], slot);
                            assert_eq!(expected["param"], *name);
                            assert_eq!(
                                expected["op"],
                                if !release && fresh && j < 3 {
                                    "set"
                                } else {
                                    "target"
                                }
                            );
                            close(
                                n(&expected["value"]),
                                if release {
                                    0.0
                                } else {
                                    f64::from_bits(w[4 + j])
                                },
                            );
                            if expected["op"] == "target" {
                                close(
                                    n(&expected["tau"]),
                                    if release {
                                        0.3
                                    } else if j < 3 {
                                        0.06
                                    } else if j == 5 {
                                        0.1
                                    } else if fresh {
                                        0.3
                                    } else {
                                        0.1
                                    },
                                );
                            }
                            at += 1;
                        }
                    }
                }
                assert_eq!(at, writes.len());
                for (i, key) in model.keys.iter().enumerate() {
                    assert_eq!(*key, step["keys"][i].as_u64());
                }
            }
        }
    }
    #[test]
    fn source_passing_graphs_through_real_callback() {
        let f = fixture();
        let path = std::env::var_os("SOP_PASSING_PROBE_DIR").map(std::path::PathBuf::from);
        if let Some(p) = &path {
            std::fs::create_dir_all(p).unwrap();
        }
        let mut worst = 0.0f64;
        for c in f["cases"].as_array().unwrap() {
            let (fg, fg_dsp) = foreground::Foreground::new(17);
            let (mut control, dsp) = Control::new(fg.noise()).unwrap();
            let (mut mix, processor) = mixer::Control::new();
            let (_, horn) = horn::Control::new();
            let (_, sirens) = siren::Control::new(|| 0.5).unwrap();
            let clips = Arc::new(Vec::<Clip>::new());
            let shots = OneShots::new(&clips);
            let mut g = gate();
            control.set_state(g);
            mix.set_state(g, false);
            let mut voice = Callback::with_sirens(
                clips,
                Arc::new(Parameters::default()),
                shots.shared,
                fg_dsp,
                processor,
                horn,
                sirens,
            )
            .with_passing(dsp);
            let events = c["events"].as_array().unwrap();
            let prepared: Vec<_> = events
                .iter()
                .map(|e| {
                    if e["op"] == "snapshot" {
                        Some((list(&e["sources"]), listener(&e["listener"])))
                    } else {
                        None
                    }
                })
                .collect();
            let mut at = 0;
            let length = c["length"].as_u64().unwrap() as usize;
            let mut pcm = Vec::with_capacity(length * 2);
            audio::oneshot::audit_allocations(|| {
                for frame in 0..length {
                    while at < events.len() && events[at]["frame"].as_u64() == Some(frame as u64) {
                        let e = &events[at];
                        match e["op"].as_str().unwrap() {
                            "snapshot" => {
                                assert!(!matches!(
                                    mix.traffic_environment(n(&e["aloft"])),
                                    mixer::Submit::Invalid | mixer::Submit::Full
                                ));
                                let (sources, listener) = prepared[at].as_ref().unwrap();
                                assert!(!matches!(
                                    control.submit(Frame {
                                        sources,
                                        listener: *listener
                                    }),
                                    Submit::Rejected(_)
                                ));
                            }
                            "toggle" => {
                                g.on = !g.on;
                                control.set_state(g);
                                mix.set_state(g, false);
                            }
                            "anc" => {
                                mix.anc(e["on"].as_bool().unwrap());
                            }
                            "volume" => {
                                mix.volume(mixer::Bus::Traffic, n(&e["value"]) as f32);
                            }
                            "duck" => {
                                mix.duck(
                                    sop_app::sound::EventStamp {
                                        epoch: 0,
                                        sequence: at as u64,
                                    },
                                    n(&e["dip"]),
                                );
                            }
                            "hold" => {
                                g.running = false;
                                control.set_state(g);
                                mix.set_state(g, false);
                                let before = voice.passing.as_ref().unwrap().frames;
                                for _ in 0..e["silence_frames"].as_u64().unwrap() {
                                    assert_eq!(voice.next(), Some(0.0));
                                    assert_eq!(voice.next(), Some(0.0));
                                }
                                assert_eq!(voice.passing.as_ref().unwrap().frames, before);
                                g.running = true;
                                control.set_state(g);
                                mix.set_state(g, false);
                            }
                            _ => panic!(),
                        }
                        at += 1;
                    }
                    pcm.push(voice.next().unwrap());
                    pcm.push(voice.next().unwrap());
                }
            });
            for s in c["samples"].as_array().unwrap() {
                let i = s["frame"].as_u64().unwrap() as usize;
                for ch in 0..2 {
                    let error = (f64::from(pcm[i * 2 + ch]) - n(&s["output"][ch])).abs();
                    worst = worst.max(error);
                    assert!(
                        error < 0.03,
                        "{} frame{i} error{error} source{} native{}",
                        c["name"],
                        s["output"][ch],
                        pcm[i * 2 + ch]
                    );
                }
            }
            if let Some(p) = &path {
                let bytes: Vec<u8> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(
                    p.join(format!("native-{}.f32", c["name"].as_str().unwrap())),
                    bytes,
                )
                .unwrap();
            }
        }
        println!("passing sparse max sample error {worst}");
    }
    #[test]
    fn complete_batches_rejection_and_lifecycle_are_bounded() {
        assert!(matches!(Control::new(Arc::from([])), Err(Error::Invalid)));
        let (fg, _) = foreground::Foreground::new(17);
        let (mut c, mut d) = Control::new(fg.noise()).unwrap();
        assert_eq!(c.retained_bytes(), Control::retained_bytes_bound());
        let l = Listener {
            x: 0.0,
            y: 0.0,
            occupied: None,
            right: None,
        };
        let item = Input {
            key: 0,
            x: 3.0,
            y: 4.0,
            vx: 8.0,
            vy: 6.0,
            traits: Traits {
                electric_variant: false,
                heavy: false,
                two: None,
            },
        };
        let f = Frame {
            sources: &[item],
            listener: l,
        };
        assert_eq!(c.submit(f), Submit::Held);
        c.set_state(gate());
        assert_eq!(c.submit(f), Submit::Queued { heard: 1 });
        d.frame();
        assert_eq!(d.voices[0].key, Some(0));
        let old_keys = c.model.keys;
        for i in 0..63 {
            let mut w = [0; 12];
            w[1] = 100 + i;
            w[2] = OPS as u64;
            assert!(c.shared.queue.push(w));
        }
        let next = Input { key: 1, ..item };
        assert_eq!(
            c.submit(Frame {
                sources: &[next],
                listener: l
            }),
            Submit::Rejected(Error::Full)
        );
        assert_eq!(c.model.keys, old_keys);
        for _ in 0..128 {
            d.frame();
        }
        assert_eq!(d.voices[0].key, Some(0));
        assert_eq!(
            c.submit(Frame {
                sources: &[next],
                listener: l
            }),
            Submit::Queued { heard: 1 }
        );
        for _ in 0..128 {
            d.frame();
        }
        assert_eq!(d.voices[0].key, Some(1));
        assert!(c.stats().incomplete > 0);
        let bad = Input {
            vx: f64::NAN,
            ..item
        };
        assert_eq!(
            c.submit(Frame {
                sources: &[bad],
                listener: l
            }),
            Submit::Rejected(Error::Invalid)
        );
        let many = vec![item; 1025];
        assert_eq!(
            c.submit(Frame {
                sources: &many,
                listener: l
            }),
            Submit::Rejected(Error::TooMany)
        );
        let mut g = gate();
        g.running = false;
        c.set_state(g);
        let before = d.frames;
        for _ in 0..200 {
            assert_eq!(d.frame(), [0.0; 2]);
        }
        assert_eq!(d.frames, before);
        g.running = true;
        g.on = false;
        c.set_state(g);
        assert_eq!(c.submit(f), Submit::Held);
        d.frame();
        assert_eq!(d.frames, before + 1);
        c.begin_epoch(4);
        d.frame();
        assert!(d.voices.iter().all(|v| v.key.is_none()));
    }
}
