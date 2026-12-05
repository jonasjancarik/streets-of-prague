//! Actual source foreground Horn/ding control and bounded retained DSP.
use super::{mixer::Queue, oneshot::Filter};
use sop_app::sound::Gate;
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering},
};
const RATE: f64 = 44100.0;
const TABLE: usize = 4096;
const BELLS: usize = 16;
const RUN: u32 = 1;
const ON: u32 = 2;
const CREATE: u64 = 1;
const FREQUENCY: u64 = 2;
const LEVEL: u64 = 4;
const BELL: u64 = 8;
/// `Prepared::new` exact-size bell table length (two delay variants) and its
/// saw bank's frequency range (minimum, maximum, step), named once so the
/// static invoice reads them.
const BELL_LEN: usize = 44100;
const SAW: [f64; 3] = [256.0, 800.0, 0.25];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Car,
    Heavy,
    Moto,
    Bike,
}
impl Kind {
    fn frequencies(self) -> Option<[f64; 2]> {
        match self {
            Self::Car => Some([415.0, 523.0]),
            Self::Heavy => Some([262.0, 330.0]),
            Self::Moto => Some([620.0, 780.0]),
            Self::Bike => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued { bell: bool },
    Unchanged,
    Inactive,
    Full,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub queue_full: u64,
    pub bell_full: u64,
    pub retired: u64,
}
#[derive(Clone, Copy, Debug, Default)]
struct Model {
    initialized: bool,
    on: bool,
    kind: Kind,
}
impl Model {
    fn plan(&mut self, on: bool, kind: Kind, active: bool) -> Option<[u64; 12]> {
        if !active && !self.initialized {
            return None;
        }
        let mut words = [0; 12];
        if !self.initialized {
            self.initialized = true;
            words[1] |= CREATE;
        }
        let on = on && active;
        if on && kind == Kind::Bike {
            if !self.on {
                words[1] |= BELL;
            }
            // The source returns without changing kind, notes or horn gain.
            self.on = true;
        } else if on != self.on || kind != self.kind {
            self.on = on;
            self.kind = kind;
            if let Some(f) = kind.frequencies() {
                words[1] |= FREQUENCY;
                words[2] = f[0].to_bits();
                words[3] = f[1].to_bits();
            }
            words[1] |= LEVEL;
            words[4] = (if on { 0.16f64 } else { 0.0 }).to_bits();
            words[5] = (if on { 0.012f64 } else { 0.05 }).to_bits();
        }
        Some(words)
    }
}
struct Shared {
    queue: Queue,
    state: AtomicU32,
    generation: AtomicU64,
    wake: AtomicU64,
    full: AtomicU64,
    bell_full: AtomicU64,
    retired: AtomicU64,
}
pub struct Control {
    shared: Arc<Shared>,
    _prepared: Arc<Prepared>,
    model: Model,
    epoch: u64,
}
impl Control {
    pub(super) fn new() -> (Self, Dsp) {
        let shared = Arc::new(Shared {
            queue: Queue::new(),
            state: AtomicU32::new(0),
            generation: AtomicU64::new(0),
            wake: AtomicU64::new(0),
            full: AtomicU64::new(0),
            bell_full: AtomicU64::new(0),
            retired: AtomicU64::new(0),
        });
        let prepared = Arc::new(Prepared::new());
        let dsp = Dsp::new(shared.clone(), prepared.clone());
        (
            Self {
                shared,
                _prepared: prepared,
                model: Model::default(),
                epoch: 0,
            },
            dsp,
        )
    }
    pub fn set_state(&self, gate: Gate) {
        let state = (u32::from(gate.running) * RUN) | (u32::from(gate.on) * ON);
        let old = self.shared.state.swap(state, Ordering::AcqRel);
        if state & RUN != 0 && old & RUN == 0 {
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
    pub fn set(&mut self, on: bool, kind: Kind) -> Submit {
        let active = self.shared.state.load(Ordering::Acquire) & (RUN | ON) == (RUN | ON);
        let mut next = self.model;
        let Some(mut words) = next.plan(on, kind, active) else {
            return Submit::Inactive;
        };
        if words[1] == 0 {
            return Submit::Unchanged;
        }
        words[0] = self.shared.generation.load(Ordering::Acquire);
        if !self.shared.queue.push(words) {
            self.shared.full.fetch_add(1, Ordering::Relaxed);
            self.shared.generation.fetch_add(1, Ordering::Release);
            self.model = Model::default();
            return Submit::Full;
        }
        self.model = next;
        Submit::Queued {
            bell: words[1] & BELL != 0,
        }
    }
    pub fn stats(&self) -> Stats {
        Stats {
            queue_full: self.shared.full.load(Ordering::Relaxed),
            bell_full: self.shared.bell_full.load(Ordering::Relaxed),
            retired: self.shared.retired.load(Ordering::Relaxed),
        }
    }
    /// Upper bound of the heap `new` allocates and the Control/Dsp pair
    /// retains, before construction: the two `Arc::new` blocks (`Shared` with
    /// its 64 command slots and counters, `Prepared`) sized as std's ArcInner,
    /// the sine table, the saw bank from its actual range and both bell tables
    /// at their exact-size range lengths. Hosts prepay this. The inline
    /// Control and Dsp (16 bell cursors) belong to their owner's size.
    pub fn retained_bytes_bound() -> usize {
        arc_block::<Shared>()
            .saturating_add(arc_block::<Prepared>())
            .saturating_add(TABLE.saturating_mul(std::mem::size_of::<f32>()))
            .saturating_add(super::wave::WaveBank::<7>::heap_bytes_bound(
                SAW[0], SAW[1], SAW[2],
            ))
            .saturating_add(
                BELL_LEN
                    .saturating_mul(2)
                    .saturating_mul(std::mem::size_of::<f32>()),
            )
    }
    /// What this Control actually retains (same parts, actual capacities).
    pub fn retained_bytes(&self) -> usize {
        let p = &*self._prepared;
        arc_block::<Shared>()
            .saturating_add(arc_block::<Prepared>())
            .saturating_add(p.sine.capacity() * std::mem::size_of::<f32>())
            .saturating_add(p.saw.retained_heap_bytes())
            .saturating_add(
                p.bell
                    .iter()
                    .map(|b| b.capacity() * std::mem::size_of::<f32>())
                    .sum::<usize>(),
            )
    }
}
/// One `Arc::new::<T>` block: the two counters then `T`, padded (std's
/// ArcInner layout, as `toot.rs`). Overflow saturates so an invoice refuses.
fn arc_block<T>() -> usize {
    std::alloc::Layout::new::<[usize; 2]>()
        .extend(std::alloc::Layout::new::<T>())
        .map_or(usize::MAX, |(l, _)| l.pad_to_align().size())
}
struct Prepared {
    sine: Vec<f32>,
    saw: super::wave::WaveBank<7>,
    bell: [Vec<f32>; 2],
}
fn lookup(wave: &[f32], phase: f64) -> f64 {
    let p = phase * TABLE as f64;
    let i = p as usize;
    let k = p - i as f64;
    f64::from(wave[i % TABLE]) * (1.0 - k) + f64::from(wave[(i + 1) % TABLE]) * k
}
impl Prepared {
    fn new() -> Self {
        let sine: Vec<f32> = (0..TABLE)
            .map(|i| (2.0 * std::f64::consts::PI * i as f64 / TABLE as f64).sin() as f32)
            .collect();
        let saw = super::wave::WaveBank::new(super::wave::Shape::Saw, 14, SAW[0], SAW[1], SAW[2]);
        let bell = std::array::from_fn(|delay| {
            (0usize..BELL_LEN)
                .map(|i| {
                    let t = i as f64 / RATE;
                    let gain = if t < 0.004 {
                        f64::from(0.0001f32)
                            * (f64::from(0.22f32) / f64::from(0.0001f32)).powf(t / 0.004)
                    } else {
                        f64::from(0.22f32)
                            * (f64::from(0.0005f32) / f64::from(0.22f32)).powf((t - 0.004) / 0.896)
                    };
                    let phase_time = i.saturating_sub(delay) as f64 / RATE;
                    let a = (lookup(&sine, (2350.0 * phase_time).fract()) * gain) as f32;
                    let b = (lookup(&sine, (3130.0 * phase_time).fract()) * gain) as f32;
                    a + b
                })
                .collect()
        });
        Self { sine, saw, bell }
    }
    fn saw(&self, hz: f64, phase: f64) -> f64 {
        self.saw.sample(hz, phase)
    }
}
#[derive(Clone, Copy)]
struct Envelope {
    value: f64,
    target: f64,
    alpha: f64,
}
impl Envelope {
    fn new(v: f64) -> Self {
        Self {
            value: v,
            target: v,
            alpha: 0.0,
        }
    }
    fn target(&mut self, v: f64, tau: f64) {
        self.target = f64::from(v as f32);
        self.alpha = 1.0 - (-1.0 / (tau * RATE)).exp();
    }
    fn sample(&mut self) -> f64 {
        let v = self.value;
        self.value += (self.target - self.value) * self.alpha;
        v
    }
}
#[derive(Clone, Copy)]
struct BellCursor {
    at: usize,
    delayed: usize,
}
pub(super) struct Dsp {
    shared: Arc<Shared>,
    prepared: Arc<Prepared>,
    generation: u64,
    wake: u64,
    block: usize,
    initialized: bool,
    start_skip: bool,
    phase: [f64; 2],
    hz: [Envelope; 2],
    buzz: f64,
    level: Envelope,
    filter: Filter,
    bells: [Option<BellCursor>; BELLS],
    pub frames: u64,
}
impl Dsp {
    fn new(shared: Arc<Shared>, prepared: Arc<Prepared>) -> Self {
        Self {
            shared,
            prepared,
            generation: 0,
            wake: 0,
            block: 0,
            initialized: false,
            start_skip: false,
            phase: [0.0; 2],
            hz: [Envelope::new(440.0); 2],
            buzz: 0.0,
            level: Envelope::new(0.0),
            filter: Filter::lowpass(2600.0, 0.7),
            bells: [None; BELLS],
            frames: 0,
        }
    }
    fn retire(&mut self) {
        self.shared.retired.fetch_add(
            u64::from(self.initialized) + self.bells.iter().filter(|b| b.is_some()).count() as u64,
            Ordering::Relaxed,
        );
        self.initialized = false;
        self.start_skip = false;
        self.bells.fill(None);
        self.phase = [0.0; 2];
        self.hz = [Envelope::new(440.0); 2];
        self.buzz = 0.0;
        self.level = Envelope::new(0.0);
        self.filter.clear();
        self.block = 0;
    }
    fn command(&mut self, w: [u64; 12]) {
        if w[1] & CREATE != 0 {
            self.initialized = true;
            self.start_skip = (self.frames as f64 / RATE) * RATE > self.frames as f64;
        }
        if w[1] & FREQUENCY != 0 {
            for i in 0..2 {
                self.hz[i].target(f64::from_bits(w[2 + i]), 0.005);
            }
        }
        if w[1] & LEVEL != 0 {
            self.level
                .target(f64::from_bits(w[4]), f64::from_bits(w[5]));
        }
        if w[1] & BELL != 0 {
            if let Some(slot) = self.bells.iter_mut().find(|s| s.is_none()) {
                // Preserve source oscillator start offset when the context time
                // round-trip lies infinitesimally after its integer audio frame.
                let time = self.frames as f64 / RATE;
                *slot = Some(BellCursor {
                    at: 0,
                    delayed: usize::from(time * RATE > self.frames as f64),
                });
            } else {
                self.shared.bell_full.fetch_add(1, Ordering::Relaxed);
            }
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
        self.frames = self.frames.wrapping_add(1);
        let mut out = 0.0f32;
        if self.initialized {
            let skip = self.start_skip;
            self.start_skip = false;
            let mut sum = 0.0;
            for i in 0..2 {
                let hz = f64::from(self.hz[i].sample() as f32);
                if !skip {
                    sum += self.prepared.saw(hz, self.phase[i]) as f32;
                    self.phase[i] = super::wave::advance(self.phase[i], hz);
                }
            }
            let tone = self.filter.sample(sum as f64) as f32;
            let am = 0.85f32 + (lookup(&self.prepared.sine, self.buzz) as f32) * 0.15f32;
            if !skip {
                self.buzz = (self.buzz + 95.0 / RATE).fract();
            }
            out = tone * am * (self.level.sample() as f32);
        }
        for slot in &mut self.bells {
            if let Some(i) = slot {
                out += self.prepared.bell[i.delayed][i.at];
                i.at += 1;
                if i.at == 44100 {
                    *slot = None;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{self, Clip, OneShots, Parameters, Voice, foreground, mixer};
    use serde_json::Value;
    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../../../tests/fixtures/horn.json")).unwrap()
    }
    fn kind(v: &Value) -> Kind {
        match v.as_str().unwrap() {
            "car" => Kind::Car,
            "heavy" => Kind::Heavy,
            "moto" => Kind::Moto,
            "bike" => Kind::Bike,
            _ => panic!(),
        }
    }
    #[test]
    fn actual_source_horn_control_and_bike_quirks() {
        for c in fixture()["logs"].as_array().unwrap() {
            let mut model = Model::default();
            for s in c["steps"].as_array().unwrap() {
                let i = &s["input"];
                let active =
                    i["running"].as_bool().unwrap_or(true) && i["on"].as_bool().unwrap_or(true);
                let words = model
                    .plan(i["held"].as_bool().unwrap(), kind(&i["kind"]), active)
                    .unwrap_or([0; 12]);
                assert_eq!(model.initialized, s["initialized"].as_bool().unwrap());
                assert_eq!(model.on, s["held"].as_bool().unwrap());
                assert_eq!(model.kind, kind(&s["kind"]));
                assert_eq!(words[1] & CREATE != 0, s["created"].as_bool().unwrap());
                assert_eq!(words[1] & BELL != 0, s["bell"].as_bool().unwrap());
                let f = s["frequency"].as_array().unwrap();
                assert_eq!(words[1] & FREQUENCY != 0, !f.is_empty());
                if !f.is_empty() {
                    for ch in 0..2 {
                        assert_eq!(
                            f64::from_bits(words[2 + ch]),
                            f[ch]["value"].as_f64().unwrap()
                        );
                        assert_eq!(f[ch]["tau"], 0.005);
                    }
                }
                let gain = s["gain"].as_array().unwrap();
                assert_eq!(words[1] & LEVEL != 0, !gain.is_empty());
                if !gain.is_empty() {
                    assert_eq!(f64::from_bits(words[4]), gain[0]["value"].as_f64().unwrap());
                    assert_eq!(f64::from_bits(words[5]), gain[0]["tau"].as_f64().unwrap());
                }
            }
        }
    }
    #[test]
    fn actual_source_horn_through_real_shared_callback() {
        let f = fixture();
        let path = std::env::var_os("SOP_HORN_PROBE_DIR").map(std::path::PathBuf::from);
        if let Some(p) = &path {
            std::fs::create_dir_all(p).unwrap();
        }
        let mut worst = 0.0f64;
        for c in f["cases"].as_array().unwrap() {
            let (mut horn, dsp) = Control::new();
            let (mut mix, processor) = mixer::Control::new();
            let (_, fg) = foreground::Foreground::new(7);
            let clips = Arc::new(Vec::<Clip>::new());
            let shots = OneShots::new(&clips);
            let mut gate = Gate {
                running: true,
                on: true,
                playing: true,
            };
            horn.set_state(gate);
            mix.set_state(gate, false);
            let mut voice = Voice::with_horn(
                clips,
                Arc::new(Parameters::default()),
                shots.shared,
                fg,
                processor,
                dsp,
            );
            let n = c["length"].as_u64().unwrap() as usize;
            let commands = c["events"].as_array().unwrap();
            let mut at = 0;
            let mut pcm = Vec::with_capacity(n * 2);
            audio::oneshot::audit_allocations(|| {
                for frame in 0..n {
                    while at < commands.len()
                        && commands[at]["frame"].as_u64() == Some(frame as u64)
                    {
                        let e = &commands[at];
                        match e["op"].as_str().unwrap() {
                            "horn" => {
                                assert!(!matches!(
                                    horn.set(e["held"].as_bool().unwrap(), kind(&e["kind"])),
                                    Submit::Full
                                ));
                            }
                            "anc" => {
                                assert_eq!(
                                    mix.anc(e["on"].as_bool().unwrap()),
                                    mixer::Submit::Queued
                                );
                            }
                            "duck" => {
                                assert_eq!(
                                    mix.duck(
                                        sop_app::sound::EventStamp {
                                            epoch: 0,
                                            sequence: at as u64
                                        },
                                        e["dip"].as_f64().unwrap()
                                    ),
                                    mixer::Submit::Queued
                                );
                            }
                            "toggle" => {
                                gate.on = !gate.on;
                                horn.set_state(gate);
                                mix.set_state(gate, false);
                            }
                            "hold" => {
                                gate.running = false;
                                horn.set_state(gate);
                                mix.set_state(gate, false);
                                if e["release"].as_bool().unwrap_or(false) {
                                    horn.set(false, Kind::Car);
                                }
                                let before = voice.horn.frames;
                                for _ in 0..e["silence_frames"].as_u64().unwrap() {
                                    assert_eq!(voice.next(), Some(0.0));
                                    assert_eq!(voice.next(), Some(0.0));
                                }
                                assert_eq!(voice.horn.frames, before);
                                gate.running = true;
                                horn.set_state(gate);
                                mix.set_state(gate, false);
                            }
                            _ => panic!(),
                        }
                        at += 1;
                    }
                    pcm.push(voice.next().unwrap());
                    pcm.push(voice.next().unwrap());
                }
            });
            assert!(pcm.iter().all(|v| v.is_finite()));
            for sample in c["samples"].as_array().unwrap() {
                let i = sample["frame"].as_u64().unwrap() as usize;
                for ch in 0..2 {
                    worst = worst.max(
                        (f64::from(pcm[i * 2 + ch]) - sample["output"][ch].as_f64().unwrap()).abs(),
                    );
                }
            }
            if let Some(p) = &path {
                std::fs::write(
                    p.join(format!("native-{}.f32", c["name"].as_str().unwrap())),
                    pcm.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(),
                )
                .unwrap();
            }
        }
        eprintln!("horn sparse max sample error {worst}");
        assert!(worst < 0.03, "source horn DSP drift {worst}");
    }
    #[test]
    fn static_heap_invoice_equals_actual_construction() {
        let (c, _d) = Control::new();
        assert_eq!(c.retained_bytes(), Control::retained_bytes_bound());
    }
    #[test]
    fn retained_bells_overload_epochs_and_callbacks_are_bounded() {
        let (mut c, mut d) = Control::new();
        let gate = Gate {
            running: true,
            on: true,
            playing: true,
        };
        c.set_state(gate);
        audio::oneshot::audit_allocations(|| {
            for _ in 0..20 {
                assert!(matches!(
                    c.set(true, Kind::Bike),
                    Submit::Queued { bell: true }
                ));
                c.set(false, Kind::Bike);
                for _ in 0..128 {
                    d.sample();
                }
            }
            assert!(c.stats().bell_full > 0);
            c.set(true, Kind::Car);
            for _ in 0..128 {
                d.sample();
            }
            c.set_state(Gate {
                running: false,
                ..gate
            });
            let before = d.frames;
            for _ in 0..129 {
                assert_eq!(d.sample(), 0.0);
            }
            assert_eq!(d.frames, before);
            c.set(false, Kind::Car);
            c.set_state(gate);
            for _ in 0..1024 {
                d.sample();
            }
            c.begin_epoch(1);
            for _ in 0..128 {
                assert_eq!(d.sample(), 0.0);
            }
            for i in 0..64 {
                assert!(matches!(
                    c.set(i % 2 == 0, Kind::Car),
                    Submit::Queued { .. }
                ));
            }
            assert_eq!(c.set(true, Kind::Heavy), Submit::Full);
            for _ in 0..128 {
                assert_eq!(d.sample(), 0.0);
            }
        });
        assert_eq!(c.stats().queue_full, 1);
        assert!(c.stats().retired > 0);
    }
}
