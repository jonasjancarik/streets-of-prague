//! Source WeatherSound. State snapshots are admitted only from an actual owner.
use super::{CONTEXT_SAMPLE_RATE, mixer::Queue};
use sop_app::sound::Gate;
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering},
};
const RATE: f64 = CONTEXT_SAMPLE_RATE as f64;
const RUN: u32 = 1;
const ON: u32 = 2;
const THUNDERS: usize = 16;
/// Prepared table lengths (Prepared::new): the 3 s patter loop and the
/// 0.25 Hz wind (200..500 Hz) and thunder (110..900 Hz) lowpass tables.
const PATTER_FRAMES: usize = 132_300;
const WIND_TABLE: usize = 1201;
const THUNDER_TABLE: usize = 3161;
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub rain: f64,
    pub snow: f64,
    pub shelter: f64,
    pub strikes: Option<f64>,
}
impl Frame {
    /// Source Sound.update's weather inputs (native update_audio_frame and
    /// the browser host): the owned Weather conditions plus the qualified
    /// passage/roof shelter. An unavailable shelter is not a dry/open frame.
    pub fn from_conditions(
        conditions: sop_core::weather::Conditions,
        shelter: Option<f64>,
    ) -> Result<Self, &'static str> {
        let shelter = shelter.ok_or("source shelter inputs are unavailable")?;
        // Source's counter is a JavaScript Number. Do not silently round a foreign
        // integer snapshot before scheduling an audible strike transition.
        if conditions.strikes > (1u64 << 53) - 1 {
            return Err("source strike counter exceeds exact Number range");
        }
        Ok(Self {
            rain: conditions.rain,
            snow: conditions.snow,
            shelter,
            strikes: Some(conditions.strikes as f64),
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    ClockReversed,
    Random,
    QueueFull,
    ThunderFull,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued { thunder: bool },
    Held,
    Rejected(Error),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub queue_full: u64,
    pub thunder_full: u64,
    pub invalid: u64,
    pub retired: u64,
}
#[derive(Clone, Copy)]
struct Model {
    strikes: f64,
    last_frame: u64,
    ends: [f64; THUNDERS],
}
impl Default for Model {
    fn default() -> Self {
        Self {
            strikes: -1.0,
            last_frame: 0,
            ends: [0.0; THUNDERS],
        }
    }
}
fn draw(random: &mut impl FnMut() -> f64) -> Result<f64, Error> {
    let v = random();
    if (0.0..1.0).contains(&v) {
        Ok(v)
    } else {
        Err(Error::Random)
    }
}
impl Model {
    fn validate(&self, f: Frame, clock: u64) -> Result<Option<usize>, Error> {
        if ![f.rain, f.snow, f.shelter].into_iter().all(f64::is_finite)
            || !(0.0..=1.0).contains(&f.rain)
            || !(0.0..=1.0).contains(&f.snow)
            || f.strikes.is_some_and(|v| !v.is_finite())
        {
            return Err(Error::Invalid);
        }
        if clock < self.last_frame {
            return Err(Error::ClockReversed);
        }
        if f.strikes
            .is_some_and(|v| self.strikes >= 0.0 && v > self.strikes)
        {
            self.ends
                .iter()
                .position(|v| *v <= clock as f64 / RATE)
                .map(Some)
                .ok_or(Error::ThunderFull)
        } else {
            Ok(None)
        }
    }
    fn packet(
        &mut self,
        f: Frame,
        clock: u64,
        slot: Option<usize>,
        random: &mut impl FnMut() -> f64,
    ) -> Result<[u64; 12], Error> {
        let t = clock as f64 / RATE;
        let shelter = f.shelter.clamp(0.0, 1.0);
        let gust = 0.6 + 0.25 * (t * 0.31).sin() + 0.15 * (t * 0.83 + 1.0).sin();
        let mut w = [0; 12];
        w[1] = clock;
        w[2] = (f.rain * 0.09 * (1.0 - shelter * (1.0 - 0.42))).to_bits();
        w[3] = (f.rain * 0.5 * (1.0 - shelter * (1.0 - 0.20))).to_bits();
        w[4] = (f.snow * 0.22 * gust * (1.0 - shelter * (1.0 - 0.34))).to_bits();
        w[5] = (260.0 + 240.0 * gust).to_bits();
        if let Some(slot) = slot {
            let at = t + 0.6 + draw(random)? * 3.5;
            let far = draw(random)?;
            let second = draw(random)?;
            w[6] = 1;
            w[7] = at.to_bits();
            w[8] = far.to_bits();
            w[9] = second.to_bits();
            w[10] = slot as u64;
            self.ends[slot] = at + 9.0;
        }
        if let Some(s) = f.strikes {
            self.strikes = s;
        }
        self.last_frame = clock;
        Ok(w)
    }
}
struct Shared {
    queue: Queue,
    state: AtomicU32,
    generation: AtomicU64,
    wake: AtomicU64,
    queue_full: AtomicU64,
    thunder_full: AtomicU64,
    invalid: AtomicU64,
    retired: AtomicU64,
}
pub struct Control {
    shared: Arc<Shared>,
    _prepared: Arc<Prepared>,
    model: Model,
    epoch: u64,
}
impl Control {
    pub(super) fn new(
        noise: Arc<[f32]>,
        mut random: impl FnMut() -> f64,
    ) -> Result<(Self, Dsp), Error> {
        let prepared = Arc::new(Prepared::new(noise, &mut random)?);
        let shared = Arc::new(Shared {
            queue: Queue::new(),
            state: AtomicU32::new(0),
            generation: AtomicU64::new(0),
            wake: AtomicU64::new(0),
            queue_full: AtomicU64::new(0),
            thunder_full: AtomicU64::new(0),
            invalid: AtomicU64::new(0),
            retired: AtomicU64::new(0),
        });
        let dsp = Dsp::new(shared.clone(), prepared.clone());
        Ok((
            Self {
                shared,
                _prepared: prepared,
                model: Model::default(),
                epoch: 0,
            },
            dsp,
        ))
    }
    pub fn set_state(&self, gate: Gate) {
        let state = u32::from(gate.running) | (u32::from(gate.on) << 1);
        let old = self.shared.state.swap(state, Ordering::AcqRel);
        if old & RUN == 0 && state & RUN != 0 {
            self.shared.wake.fetch_add(1, Ordering::Release);
        }
    }
    pub fn begin_epoch(&mut self, epoch: u64) {
        if self.epoch != epoch {
            self.epoch = epoch;
            self.model = Model::default();
            self.shared.generation.fetch_add(1, Ordering::Release);
        }
    }
    pub fn submit(&mut self, f: Frame, clock: u64, mut random: impl FnMut() -> f64) -> Submit {
        if self.shared.state.load(Ordering::Acquire) & (RUN | ON) != (RUN | ON) {
            return Submit::Held;
        }
        let slot = match self.model.validate(f, clock) {
            Ok(v) => v,
            Err(e) => {
                if e == Error::ThunderFull {
                    self.shared.thunder_full.fetch_add(1, Ordering::Relaxed);
                } else {
                    self.shared.invalid.fetch_add(1, Ordering::Relaxed);
                }
                return Submit::Rejected(e);
            }
        };
        let mut next = self.model;
        let mut error = None;
        let generation = self.shared.generation.load(Ordering::Acquire);
        if !self
            .shared
            .queue
            .push_with(|| match next.packet(f, clock, slot, &mut random) {
                Ok(mut w) => {
                    w[0] = generation;
                    w
                }
                Err(e) => {
                    error = Some(e);
                    let mut inert = [0; 12];
                    inert[0] = generation;
                    inert[6] = u64::MAX;
                    inert
                }
            })
        {
            self.shared.queue_full.fetch_add(1, Ordering::Relaxed);
            return Submit::Rejected(Error::QueueFull);
        }
        if let Some(e) = error {
            self.shared.invalid.fetch_add(1, Ordering::Relaxed);
            return Submit::Rejected(e);
        }
        self.model = next;
        Submit::Queued {
            thunder: slot.is_some(),
        }
    }
    /// Upper bound of what one WeatherSound retains apart from the caller's
    /// shared noise: both Arc allocations (command slots/counters and the
    /// prepared patter loop with its filter tables), from the actual types and
    /// the constructor's table lengths. Hosts prepay this before `new`.
    pub fn retained_bytes_bound() -> usize {
        let arc = 2 * std::mem::size_of::<usize>();
        arc + std::mem::size_of::<Shared>()
            + arc
            + std::mem::size_of::<Prepared>()
            + PATTER_FRAMES * std::mem::size_of::<f32>()
            + (WIND_TABLE + THUNDER_TABLE) * std::mem::size_of::<Coeff>()
    }
    /// What this WeatherSound actually retains (same parts as the bound).
    pub fn retained_bytes(&self) -> usize {
        let arc = 2 * std::mem::size_of::<usize>();
        let p = &self._prepared;
        arc + std::mem::size_of::<Shared>()
            + arc
            + std::mem::size_of::<Prepared>()
            + p.patter.capacity() * std::mem::size_of::<f32>()
            + (p.wind.capacity() + p.thunder.capacity()) * std::mem::size_of::<Coeff>()
    }
    pub fn stats(&self) -> Stats {
        Stats {
            queue_full: self.shared.queue_full.load(Ordering::Relaxed),
            thunder_full: self.shared.thunder_full.load(Ordering::Relaxed),
            invalid: self.shared.invalid.load(Ordering::Relaxed),
            retired: self.shared.retired.load(Ordering::Relaxed),
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Coeff {
    b: [f64; 3],
    a: [f64; 2],
}
impl Coeff {
    fn low(hz: f64, q_db: f64) -> Self {
        Self::pass(hz, q_db, false)
    }
    fn pass(hz: f64, q_db: f64, high: bool) -> Self {
        let (s, c) = (2.0 * std::f64::consts::PI * hz / RATE).sin_cos();
        let alpha = s / (2.0 * 10.0f64.powf(q_db / 20.0));
        let a0 = 1.0 + alpha;
        let b = if high {
            (1.0 + c) / 2.0 / a0
        } else {
            (1.0 - c) / 2.0 / a0
        };
        Self {
            b: [b, if high { -2.0 * b } else { 2.0 * b }, b],
            a: [-2.0 * c / a0, (1.0 - alpha) / a0],
        }
    }
    fn band(hz: f64, q: f64) -> Self {
        let (s, c) = (2.0 * std::f64::consts::PI * hz / RATE).sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b: [alpha / a0, 0.0, -alpha / a0],
            a: [-2.0 * c / a0, (1.0 - alpha) / a0],
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Filter {
    z: [f64; 2],
}
impl Filter {
    fn sample(&mut self, x: f64, c: Coeff) -> f32 {
        let y = c.b[0] * x + self.z[0];
        self.z[0] = c.b[1] * x - c.a[0] * y + self.z[1];
        self.z[1] = c.b[2] * x - c.a[1] * y;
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
    fn new(value: f64) -> Self {
        Self {
            value,
            target: value,
            alpha: 0.0,
            tau: 0.0,
            age: 0,
        }
    }
    fn target(&mut self, value: f64, tau: f64) {
        self.target = f64::from(value as f32);
        self.alpha = 1.0 - (-1.0 / (tau * RATE)).exp();
        self.tau = tau;
        self.age = 0;
    }
    fn sample(&mut self, quantum: bool) -> f32 {
        if quantum && self.alpha != 0.0 {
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
        let value = self.value;
        self.value += (self.target - self.value) * self.alpha;
        self.age = self.age.wrapping_add(1);
        value as f32
    }
}
struct Prepared {
    noise: Arc<[f32]>,
    patter: Vec<f32>,
    hiss: [Coeff; 2],
    patter_filter: Coeff,
    wind: Vec<Coeff>,
    thunder: Vec<Coeff>,
}
impl Prepared {
    fn new(noise: Arc<[f32]>, random: &mut impl FnMut() -> f64) -> Result<Self, Error> {
        if noise.len() != 88200 || noise.iter().any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        let mut patter = vec![0.0f32; 132300];
        for _ in 0..1800 {
            let at = (draw(random)? * (132300.0 - RATE * 0.01)).floor() as usize;
            let loud = draw(random)?.powi(3);
            let decay = 900.0 + draw(random)? * 2500.0;
            for i in 0..441 {
                patter[at + i] = (f64::from(patter[at + i])
                    + (draw(random)? * 2.0 - 1.0) * loud * (-(i as f64) / RATE * decay).exp())
                    as f32;
            }
        }
        Ok(Self {
            noise,
            patter,
            hiss: [Coeff::pass(500.0, 0.7, true), Coeff::low(6000.0, 0.7)],
            patter_filter: Coeff::band(2600.0, 0.5),
            wind: (0..=1200)
                .map(|i| Coeff::low(200.0 + i as f64 * 0.25, 1.8))
                .collect(),
            thunder: (0..=3160)
                .map(|i| Coeff::low(110.0 + i as f64 * 0.25, 0.8))
                .collect(),
        })
    }
    fn sample(data: &[f32], phase: f64) -> f32 {
        let i = phase as usize;
        let k = phase - i as f64;
        (f64::from(data[i % data.len()]) * (1.0 - k) + f64::from(data[(i + 1) % data.len()]) * k)
            as f32
    }
    fn coeff(table: &[Coeff], hz: f32, min: f64) -> Coeff {
        let p = ((f64::from(hz) - min) * 4.0).clamp(0.0, (table.len() - 1) as f64);
        let i = (p as usize).min(table.len() - 2);
        let k = p - i as f64;
        Coeff {
            b: std::array::from_fn(|j| table[i].b[j] * (1.0 - k) + table[i + 1].b[j] * k),
            a: std::array::from_fn(|j| table[i].a[j] * (1.0 - k) + table[i + 1].a[j] * k),
        }
    }
}
#[derive(Clone, Copy)]
struct Thunder {
    at: f64,
    far: f64,
    second: f64,
    stop: f64,
    phase: f64,
    filter: Filter,
    gain: Envelope,
    cut: Envelope,
    stage: u8,
    cut_started: bool,
    ramp_start: f64,
    ramp_value: f64,
}
impl Thunder {
    fn new(at: f64, far: f64, second: f64) -> Self {
        Self {
            at,
            far,
            second,
            stop: at + 9.0,
            phase: 0.0,
            filter: Filter::default(),
            gain: Envelope::new(0.0),
            cut: Envelope::new(900.0 - far * 600.0),
            stage: 0,
            cut_started: false,
            ramp_start: at,
            ramp_value: 0.0,
        }
    }
    fn sample(&mut self, p: &Prepared, frame: u64) -> f32 {
        let t = frame as f64 / RATE;
        if t < self.at || t >= self.stop {
            return 0.0;
        }
        let quantum = frame.is_multiple_of(128);
        let elapsed = t - self.at;
        let peak_time = 0.06 + self.far * 0.3;
        let peak = f64::from((0.9 - self.far * 0.4) as f32);
        if self.stage == 0 {
            if peak_time > 0.3 {
                // Source schedules the .3 s target before a late linear-ramp
                // endpoint. WebAudio replaces that target with the attained
                // value at its first sample, then ramps from there. It does
                // not play the near-thunder ramp from time zero in this case.
                if elapsed < 0.3 {
                    self.gain.value = 0.0;
                } else {
                    self.ramp_start = self.at + 0.3;
                    self.ramp_value = 0.45 * (1.0 - (-(t - self.ramp_start) / 0.4).exp());
                    self.stage = 1;
                }
            } else {
                self.stage = 1;
            }
        }
        if self.stage == 1 {
            if elapsed < peak_time {
                self.gain.value = self.ramp_value
                    + (peak - self.ramp_value) * (t - self.ramp_start)
                        / (self.at + peak_time - self.ramp_start);
            } else {
                self.gain.value = peak;
                self.gain.alpha = 0.0;
                self.stage = 2;
            }
        }
        if self.stage == 2 && elapsed >= 0.3 && peak_time <= 0.3 {
            self.gain.target(0.45, 0.4);
            self.stage = 3;
        }
        if self.stage < 4 && elapsed >= 1.2 + self.second {
            self.gain.target(0.6, 0.3);
            self.stage = 4;
        }
        if self.stage < 5 && elapsed >= 2.2 {
            self.gain.target(0.0, 1.1);
            self.stage = 5;
        }
        if !self.cut_started && elapsed >= 0.05 {
            self.cut.target(110.0, 0.35);
            self.cut_started = true;
        }
        let noise = Prepared::sample(&p.noise, self.phase);
        self.phase = (self.phase + 0.5) % (p.noise.len() as f64);
        let cut = self.cut.sample(quantum);
        let x = self
            .filter
            .sample(f64::from(noise), Prepared::coeff(&p.thunder, cut, 110.0));
        x * self.gain.sample(quantum)
    }
}
pub(super) struct Dsp {
    shared: Arc<Shared>,
    prepared: Arc<Prepared>,
    generation: u64,
    wake: u64,
    block: usize,
    pub frames: u64,
    phases: [f64; 3],
    filters: [Filter; 4],
    hiss: Envelope,
    patter: Envelope,
    wind: Envelope,
    cut: Envelope,
    thunders: [Option<Thunder>; THUNDERS],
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
            phases: [0.0; 3],
            filters: [Filter::default(); 4],
            hiss: Envelope::new(0.0),
            patter: Envelope::new(0.0),
            wind: Envelope::new(0.0),
            cut: Envelope::new(380.0),
            thunders: [None; THUNDERS],
        }
    }
    fn retire(&mut self) {
        self.shared.retired.fetch_add(
            self.thunders.iter().flatten().count() as u64,
            Ordering::Relaxed,
        );
        self.thunders.fill(None);
        self.hiss = Envelope::new(0.0);
        self.patter = Envelope::new(0.0);
        self.wind = Envelope::new(0.0);
        self.block = 0;
    }
    fn command(&mut self, w: [u64; 12]) {
        if w[6] == u64::MAX {
            return;
        }
        self.hiss.target(f64::from_bits(w[2]), 0.5);
        self.patter.target(f64::from_bits(w[3]), 0.5);
        self.wind.target(f64::from_bits(w[4]), 0.8);
        self.cut.target(f64::from_bits(w[5]), 0.8);
        if w[6] == 1 {
            self.thunders[w[10] as usize] = Some(Thunder::new(
                f64::from_bits(w[7]),
                f64::from_bits(w[8]),
                f64::from_bits(w[9]),
            ));
        }
    }
    pub fn sample(&mut self) -> f32 {
        let generation = self.shared.generation.load(Ordering::Acquire);
        if generation != self.generation {
            self.retire();
            self.generation = generation;
        }
        if self.shared.state.load(Ordering::Acquire) & RUN == 0 {
            return 0.0;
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
                    self.command(w);
                }
            }
        }
        self.block = (self.block + 1) % 128;
        let quantum = self.frames.is_multiple_of(128);
        let p = &self.prepared;
        let a = Prepared::sample(&p.noise, self.phases[0]);
        let a = self.filters[0].sample(f64::from(a), p.hiss[0]);
        let hiss = self.filters[1].sample(f64::from(a), p.hiss[1]) * self.hiss.sample(quantum);
        let patter = self.filters[2].sample(
            f64::from(Prepared::sample(&p.patter, self.phases[1])),
            p.patter_filter,
        ) * self.patter.sample(quantum);
        let wind = self.filters[3].sample(
            f64::from(Prepared::sample(&p.noise, self.phases[2])),
            Prepared::coeff(&p.wind, self.cut.sample(quantum), 200.0),
        ) * self.wind.sample(quantum);
        self.phases[0] = (self.phases[0] + f64::from(0.9f32)) % 88200.0;
        self.phases[1] = (self.phases[1] + 1.0) % 132300.0;
        self.phases[2] = (self.phases[2] + f64::from(0.23f32)) % 88200.0;
        let mut thunder = 0.0f32;
        for slot in &mut self.thunders {
            if let Some(v) = slot {
                if self.frames as f64 / RATE >= v.stop {
                    *slot = None;
                } else {
                    thunder += v.sample(p, self.frames);
                }
            }
        }
        self.frames = self.frames.wrapping_add(1);
        hiss + patter + wind + thunder
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{self, Clip, OneShots, Parameters, Voice, foreground, horn, mixer, siren};
    use serde_json::Value;
    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../../tests/fixtures/weather-audio.json"
        ))
        .unwrap()
    }
    fn n(v: &Value) -> f64 {
        v.as_f64().unwrap()
    }
    fn input(v: &Value) -> Frame {
        Frame {
            rain: v["rain"].as_f64().unwrap_or(0.0),
            snow: v["snow"].as_f64().unwrap_or(0.0),
            shelter: v["shelter"].as_f64().unwrap_or(0.0),
            strikes: v["strikes"].as_f64(),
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
            (a - b).abs() <= 1e-12 * b.abs().max(1.0),
            "source target {a} {b}"
        )
    }
    fn advance(seed: &mut u64) -> f64 {
        *seed = *seed * 16807 % 2147483647;
        *seed as f64 / 2147483647.0
    }
    fn after_noise() -> u64 {
        let mut seed = 17;
        for _ in 0..88200 {
            advance(&mut seed);
        }
        seed
    }
    #[test]
    fn actual_source_patter_and_weather_strike_order() {
        let f = fixture();
        let log = &f["log"];
        let (fg, _) = foreground::Foreground::new(17);
        let mut seed = after_noise();
        let mut draws = 0;
        let (control, _) = Control::new(fg.noise(), || {
            draws += 1;
            advance(&mut seed)
        })
        .unwrap();
        assert_eq!(draws, 799200);
        assert_eq!(log["constructor_draws"], draws);
        assert_eq!(log["noise_draws"], 88200);
        for s in log["patter_samples"].as_array().unwrap() {
            let actual = control._prepared.patter[s["i"].as_u64().unwrap() as usize];
            assert!((f64::from(actual) - n(&s["value"])).abs() < 1e-7);
        }
        let mut model = Model::default();
        for s in log["steps"].as_array().unwrap() {
            let v = &s["input"];
            let clock = (n(&v["time"]) * RATE).round() as u64;
            let frame = input(v);
            let mut values = s["random_values"].as_array().unwrap().iter();
            if v["on"].as_bool().unwrap_or(true) && v["running"].as_bool().unwrap_or(true) {
                let slot = model.validate(frame, clock).unwrap();
                let packet = model
                    .packet(frame, clock, slot, &mut || n(values.next().unwrap()))
                    .unwrap();
                for (key, index) in [("hiss", 2), ("patter", 3), ("wind", 4), ("cutoff", 5)] {
                    close(
                        f64::from_bits(packet[index]),
                        n(&s["targets"][key][0]["value"]),
                    );
                }
                if slot.is_some() {
                    let last = s["thunder"].as_array().unwrap().last().unwrap();
                    close(f64::from_bits(packet[7]), n(&last["start"]));
                    close(f64::from_bits(packet[7]) + 9.0, n(&last["stop"]));
                }
            }
            assert!(values.next().is_none());
            close(model.strikes, n(&s["last_strikes"]));
        }
    }
    #[test]
    fn source_weather_graphs_through_real_callback() {
        let f = fixture();
        let path = std::env::var_os("SOP_WEATHER_PROBE_DIR").map(std::path::PathBuf::from);
        if let Some(p) = &path {
            std::fs::create_dir_all(p).unwrap();
        }
        let mut worst = 0.0f64;
        for c in f["cases"].as_array().unwrap() {
            let (fg, fg_dsp) = foreground::Foreground::new(17);
            let mut seed = after_noise();
            let (mut control, dsp) = Control::new(fg.noise(), || advance(&mut seed)).unwrap();
            let (mut mix, processor) = mixer::Control::new();
            let (_, horn) = horn::Control::new();
            let (_, sirens) = siren::Control::new(|| 0.5).unwrap();
            let clips = Arc::new(Vec::<Clip>::new());
            let shots = OneShots::new(&clips);
            let mut g = gate();
            control.set_state(g);
            fg.set_state(g, false);
            mix.set_state(g, false);
            let mut voice = Voice::with_weather(
                clips,
                Arc::new(Parameters::default()),
                shots.shared,
                fg_dsp,
                processor,
                horn,
                sirens,
                dsp,
            );
            let events = c["events"].as_array().unwrap();
            let mut at = 0;
            let length = c["length"].as_u64().unwrap() as usize;
            let mut pcm = Vec::with_capacity(length * 2);
            audio::oneshot::audit_allocations(|| {
                for frame in 0..length {
                    while at < events.len() && events[at]["frame"].as_u64() == Some(frame as u64) {
                        let e = &events[at];
                        match e["op"].as_str().unwrap() {
                            "snapshot" => {
                                let mut random = e["random_values"].as_array().map(|v| v.iter());
                                let status = control.submit(input(e), frame as u64, || {
                                    if let Some(values) = &mut random {
                                        n(values.next().unwrap())
                                    } else {
                                        advance(&mut seed)
                                    }
                                });
                                assert!(!matches!(status, Submit::Rejected(_)));
                            }
                            "toggle" => {
                                g.on = !g.on;
                                control.set_state(g);
                                mix.set_state(g, false);
                            }
                            "anc" => {
                                mix.anc(e["on"].as_bool().unwrap());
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
                                let before = voice.weather.as_ref().unwrap().frames;
                                for _ in 0..e["silence_frames"].as_u64().unwrap() {
                                    assert_eq!(voice.next(), Some(0.0));
                                    assert_eq!(voice.next(), Some(0.0));
                                }
                                assert_eq!(voice.weather.as_ref().unwrap().frames, before);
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
                let frame = s["frame"].as_u64().unwrap() as usize;
                for ch in 0..2 {
                    let error = (f64::from(pcm[frame * 2 + ch]) - n(&s["output"][ch])).abs();
                    worst = worst.max(error);
                    assert!(
                        error < 0.03,
                        "{} frame{frame} ch{ch}: native{} source{} error{error}",
                        c["name"],
                        pcm[frame * 2 + ch],
                        s["output"][ch]
                    );
                }
            }
            if let Some(path) = &path {
                let bytes: Vec<u8> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(
                    path.join(format!("native-{}.f32", c["name"].as_str().unwrap())),
                    bytes,
                )
                .unwrap();
            }
        }
        println!("source weather sparse maximum {worst}");
    }
    #[test]
    fn admission_is_atomic_before_event_randomness_and_latch() {
        assert!(matches!(
            Control::new(Arc::from([]), || panic!()),
            Err(Error::Invalid)
        ));
        let (fg, _) = foreground::Foreground::new(17);
        assert!(matches!(
            Control::new(fg.noise(), || f64::NAN),
            Err(Error::Random)
        ));
        let (mut c, mut d) = Control::new(fg.noise(), || 0.5).unwrap();
        c.set_state(gate());
        let base = Frame {
            rain: 0.1,
            snow: 0.3,
            shelter: 0.0,
            strikes: Some(0.0),
        };
        let mut draws = 0;
        for _ in 0..64 {
            assert_eq!(
                c.submit(base, 0, || {
                    draws += 1;
                    0.5
                }),
                Submit::Queued { thunder: false }
            );
        }
        let strike = Frame {
            strikes: Some(1.0),
            ..base
        };
        assert_eq!(
            c.submit(strike, 0, || {
                draws += 1;
                0.5
            }),
            Submit::Rejected(Error::QueueFull)
        );
        assert_eq!(draws, 0);
        assert_eq!(c.model.strikes, 0.0);
        assert!(c.model.ends.iter().all(|v| *v == 0.0));
        d.sample();
        assert_eq!(
            c.submit(strike, 0, || f64::NAN),
            Submit::Rejected(Error::Random)
        );
        assert_eq!(c.model.strikes, 0.0);
        assert!(c.model.ends.iter().all(|v| *v == 0.0));
        for i in 1..=THUNDERS {
            assert_eq!(
                c.submit(
                    Frame {
                        strikes: Some(i as f64),
                        ..base
                    },
                    0,
                    || {
                        draws += 1;
                        0.5
                    }
                ),
                Submit::Queued { thunder: true }
            );
        }
        let before = draws;
        assert_eq!(
            c.submit(
                Frame {
                    strikes: Some(100.0),
                    ..base
                },
                0,
                || {
                    draws += 1;
                    0.5
                }
            ),
            Submit::Rejected(Error::ThunderFull)
        );
        assert_eq!(draws, before);
        assert_eq!(c.model.strikes, THUNDERS as f64);
        assert_eq!(
            c.submit(
                Frame {
                    rain: f64::NAN,
                    ..base
                },
                0,
                || panic!()
            ),
            Submit::Rejected(Error::Invalid)
        );
        let mut off = gate();
        off.on = false;
        c.set_state(off);
        assert_eq!(c.submit(strike, 100, || panic!()), Submit::Held);
        c.set_state(gate());
        c.begin_epoch(2);
        assert_eq!(c.model.strikes, -1.0);
        for _ in 0..128 {
            d.sample();
        }
        assert!(d.thunders.iter().all(Option::is_none));
        assert_eq!(
            c.submit(base, 500, || panic!()),
            Submit::Queued { thunder: false }
        );
        assert_eq!(
            c.submit(base, 499, || panic!()),
            Submit::Rejected(Error::ClockReversed)
        );
    }
}
