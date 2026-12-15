//! Complete source siren snapshots, stable source identities and retained voices.
use super::{
    CONTEXT_SAMPLE_RATE,
    mixer::Queue,
    wave::{Shape, WaveBank},
};
use sop_app::sound::{EarRight, Gate, source_pan};
use sop_core::interaction::distance;
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering},
};
const RATE: f64 = CONTEXT_SAMPLE_RATE as f64;
const LIMIT: usize = 1024;
const VOICES: usize = 3;
const RUN: u32 = 1;
const ON: u32 = 2;
const UPDATE: u64 = 2;
const RELEASE: u64 = 1;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Police,
    Fire,
    Ambulance,
}
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub key: u64,
    pub kind: Kind,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub x: f64,
    pub y: f64,
    pub car_velocity: Option<[f64; 2]>,
    pub right: Option<EarRight>,
    pub aloft: f64,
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
    ClockReversed,
    Random,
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
struct VoiceModel {
    key: Option<u64>,
    phase: f64,
    last: f64,
}
#[derive(Clone, Copy)]
struct Model {
    voices: [VoiceModel; VOICES],
    last_frame: u64,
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
    fn new(random: &mut impl FnMut() -> f64) -> Result<Self, Error> {
        let mut voices = [VoiceModel::default(); VOICES];
        for v in &mut voices {
            v.phase = draw(random)?;
        }
        Ok(Self {
            voices,
            last_frame: 0,
        })
    }
    fn plan(
        &mut self,
        frame: Frame<'_>,
        clock_frames: u64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<([[u64; 12]; 3], u8), Error> {
        if frame.sources.len() > LIMIT {
            return Err(Error::TooMany);
        }
        let l = frame.listener;
        if ![l.x, l.y, l.aloft].into_iter().all(f64::is_finite)
            || !(0.0..=1.0).contains(&l.aloft)
            || l.car_velocity
                .is_some_and(|v| !v.into_iter().all(f64::is_finite))
            || l.right
                .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite())
            || frame
                .sources
                .iter()
                .any(|q| ![q.x, q.y, q.vx, q.vy].into_iter().all(f64::is_finite))
        {
            return Err(Error::Invalid);
        }
        if clock_frames < self.last_frame {
            return Err(Error::ClockReversed);
        }
        let mut near: [Option<(usize, f64)>; VOICES] = [None; VOICES];
        let mut heard = 0;
        for (i, q) in frame.sources.iter().enumerate() {
            let d = distance(q.x - l.x, q.y - l.y);
            if d >= 450.0 {
                continue;
            }
            let mut candidate = (i, d);
            for slot in &mut near {
                if slot.is_none_or(|(old_index, old)| {
                    candidate.1 < old || (candidate.1 == old && candidate.0 < old_index)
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
        let mut packets = [[0; 12]; VOICES];
        for (i, v) in self.voices.iter_mut().enumerate() {
            if v.key.is_some_and(|key| {
                !near
                    .iter()
                    .flatten()
                    .any(|(n, _)| frame.sources[*n].key == key)
            }) {
                v.key = None;
                packets[i][3] = RELEASE;
            }
        }
        let t = clock_frames as f64 / RATE;
        for (n, d) in near.into_iter().flatten() {
            let q = frame.sources[n];
            let slot = self
                .voices
                .iter()
                .position(|v| v.key == Some(q.key))
                .or_else(|| self.voices.iter().position(|v| v.key.is_none()))
                .expect("source nearest-three always has a free/reused voice");
            let v = &mut self.voices[slot];
            if v.key != Some(q.key) {
                v.key = Some(q.key);
                v.last = t;
                v.phase = draw(random)?;
            }
            v.phase = (v.phase
                + (t - v.last)
                    * match q.kind {
                        Kind::Fire => 1.0,
                        Kind::Ambulance => 1.9,
                        Kind::Police => 1.6,
                    })
                % 1.0;
            v.last = t;
            let hz = match q.kind {
                Kind::Fire => {
                    if v.phase < 0.5 {
                        660.0
                    } else {
                        495.0
                    }
                }
                Kind::Ambulance => {
                    if v.phase < 0.5 {
                        880.0
                    } else {
                        660.0
                    }
                }
                Kind::Police => {
                    650.0 + 550.0 * (0.5 - 0.5 * (v.phase * std::f64::consts::PI * 2.0).cos())
                }
            };
            let dx = l.x - q.x;
            let dy = l.y - q.y;
            let me = l.car_velocity.unwrap_or([0.0; 2]);
            let toward = ((q.vx - me[0]) * dx + (q.vy - me[1]) * dy) / d.max(1.0);
            if toward.is_nan() {
                return Err(Error::Invalid);
            }
            let f = hz * 343.0 / (343.0 - toward.clamp(-40.0, 40.0));
            let cutoff = (3600.0 - d * 7.0).clamp(800.0, 3600.0) * (1.0 - 0.6 * l.aloft);
            let level = match q.kind {
                Kind::Fire => 0.12,
                Kind::Police => 0.1,
                Kind::Ambulance => 0.11,
            };
            let gain = level
                * (25.0 / (25.0 + d))
                * (1.0 - d / 450.0).clamp(0.0, 1.0)
                * (1.0 - 0.65 * l.aloft);
            let pan = source_pan(-dx, -dy, d, 45.0, l.right, 0.85);
            if ![f, cutoff, gain, pan].into_iter().all(f64::is_finite) {
                return Err(Error::Invalid);
            }
            let w = &mut packets[slot];
            w[3] = UPDATE;
            w[4] = f.to_bits();
            w[5] = (f * 2.0).to_bits();
            w[6] = cutoff.to_bits();
            w[7] = gain.to_bits();
            w[8] = pan.to_bits();
            w[9] = (if q.kind == Kind::Police {
                0.05f64
            } else {
                0.02
            })
            .to_bits();
            w[10] = q.key;
            w[11] = clock_frames;
        }
        self.last_frame = clock_frames;
        Ok((packets, heard))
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
    /// Shared browser admission; the Native device owner keeps its own invoice.
    #[allow(dead_code,reason="The shared browser audio owner prepays this actual Native graph before allocation")]
    pub fn retained_bytes_bound()->usize{
        std::mem::size_of::<Shared>()+std::mem::size_of::<Prepared>()+4*std::mem::size_of::<usize>()
        +WaveBank::<7>::heap_bytes_bound(400.,1360.,1.)+WaveBank::<10>::heap_bytes_bound(400.,2720.,1.)
        +3841*std::mem::size_of::<Coeff>()+1025*std::mem::size_of::<[f64;2]>()
    }
    #[allow(dead_code,reason="The shared browser audio owner verifies the actual retained graph against its paid bound")]
    pub fn retained_bytes(&self)->usize{
        std::mem::size_of::<Shared>()+std::mem::size_of::<Prepared>()+4*std::mem::size_of::<usize>()
        +self._prepared.saw.retained_heap_bytes()+self._prepared.square.retained_heap_bytes()
        +self._prepared.filters.capacity()*std::mem::size_of::<Coeff>()+self._prepared.pans.capacity()*std::mem::size_of::<[f64;2]>()
    }

    pub(super) fn new(mut random: impl FnMut() -> f64) -> Result<(Self, Dsp), Error> {
        let model = Model::new(&mut random)?;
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
        let prepared = Arc::new(Prepared::new());
        let d = Dsp::new(shared.clone(), prepared.clone());
        Ok((
            Self {
                shared,
                _prepared: prepared,
                model,
                epoch: 0,
                sequence: 0,
            },
            d,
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
            self.model.voices.iter_mut().for_each(|v| v.key = None);
            self.shared.generation.fetch_add(1, Ordering::Release);
        }
    }
    pub fn submit(
        &mut self,
        frame: Frame<'_>,
        clock_frames: u64,
        mut random: impl FnMut() -> f64,
    ) -> Submit {
        if self.shared.state.load(Ordering::Acquire) & (RUN | ON) != (RUN | ON) {
            return Submit::Held;
        }
        let mut next = self.model;
        let (mut packets, heard) = match next.plan(frame, clock_frames, &mut random) {
            Ok(v) => v,
            Err(e) => {
                self.shared.invalid.fetch_add(1, Ordering::Relaxed);
                return Submit::Rejected(e);
            }
        };
        let generation = self.shared.generation.load(Ordering::Acquire);
        self.sequence = self.sequence.wrapping_add(1);
        for (slot, w) in packets.iter_mut().enumerate() {
            w[0] = generation;
            w[1] = self.sequence;
            w[2] = slot as u64;
        }
        let mut commit = [0; 12];
        commit[0] = generation;
        commit[1] = self.sequence;
        commit[2] = 3;
        if !packets
            .into_iter()
            .chain([commit])
            .all(|p| self.shared.queue.push(p))
        {
            self.shared.full.fetch_add(1, Ordering::Relaxed);
            self.shared.generation.fetch_add(1, Ordering::Release);
            self.model.voices.iter_mut().for_each(|v| v.key = None);
            return Submit::Rejected(Error::Full);
        }
        self.model = next;
        Submit::Queued { heard }
    }
    pub fn stats(&self) -> Stats {
        Stats {
            queue_full: self.shared.full.load(Ordering::Relaxed),
            invalid: self.shared.invalid.load(Ordering::Relaxed),
            retired: self.shared.retired.load(Ordering::Relaxed),
            incomplete: self.shared.incomplete.load(Ordering::Relaxed),
        }
    }
}
#[derive(Clone, Copy)]
struct Coeff {
    b: [f64; 3],
    a: [f64; 2],
}
impl Coeff {
    fn low(hz: f64) -> Self {
        let w = 2.0 * std::f64::consts::PI * hz / RATE;
        let alpha = w.sin() / (2.0 * 10.0f64.powf(0.7 / 20.0));
        let den = 1.0 + alpha;
        let b = (1.0 - w.cos()) / 2.0 / den;
        Self {
            b: [b, 2.0 * b, b],
            a: [-2.0 * w.cos() / den, (1.0 - alpha) / den],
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
    fn target(&mut self, v: f64, tau: f64) {
        self.target = f64::from(v as f32);
        self.alpha = 1.0 - (-1.0 / (tau * RATE)).exp();
        self.tau = tau;
        self.age = 0;
    }
    fn sample(&mut self, quantum: bool) -> f64 {
        // The source's AudioParam target event eventually converges; keep the
        // check on its render quantum, without a sample-rate threshold scan.
        if quantum && self.alpha != 0.0 {
            let v = self.value as f32;
            let t = self.target as f32;
            let threshold = 4.539993e-5f32;
            if self.age as f64 / RATE > 10.0 * self.tau
                || (t == 0.0 && v.abs() < threshold)
                || (t != 0.0 && (t - v).abs() < threshold * v.abs())
            {
                self.value = self.target;
                self.alpha = 0.0;
            }
        }
        let v = self.value;
        self.value += (self.target - self.value) * self.alpha;
        self.age = self.age.wrapping_add(1);
        v
    }
}
struct Prepared {
    saw: WaveBank<7>,
    square: WaveBank<10>,
    filters: Vec<Coeff>,
    pans: Vec<[f64; 2]>,
}
impl Prepared {
    fn new() -> Self {
        Self {
            saw: WaveBank::new(Shape::Saw, 16, 400.0, 1360.0, 1.0),
            square: WaveBank::new(Shape::Square, 16, 400.0, 2720.0, 1.0),
            filters: (256..=4096).map(|hz| Coeff::low(hz as f64)).collect(),
            pans: (0..=1024)
                .map(|i| {
                    let p = i as f64 / 1024.0 * std::f64::consts::FRAC_PI_2;
                    [p.cos(), p.sin()]
                })
                .collect(),
        }
    }
    fn filter(&self, hz: f64) -> Coeff {
        let p = (hz - 256.0).clamp(0.0, 3840.0);
        let i = (p as usize).min(3839);
        let k = p - i as f64;
        let a = self.filters[i];
        let b = self.filters[i + 1];
        Coeff {
            b: std::array::from_fn(|j| a.b[j] * (1.0 - k) + b.b[j] * k),
            a: std::array::from_fn(|j| a.a[j] * (1.0 - k) + b.a[j] * k),
        }
    }
    fn pan(&self, v: f64) -> [f64; 2] {
        let p = ((v + 1.0) * 512.0).clamp(0.0, 1024.0);
        let i = (p as usize).min(1023);
        let k = p - i as f64;
        std::array::from_fn(|j| self.pans[i][j] * (1.0 - k) + self.pans[i + 1][j] * k)
    }
}
#[derive(Clone, Copy)]
struct Voice {
    key: Option<u64>,
    phase: [f64; 2],
    hz: [Envelope; 2],
    cutoff: Envelope,
    level: Envelope,
    pan: Envelope,
    filter: Filter,
}
impl Voice {
    fn new() -> Self {
        Self {
            key: None,
            phase: [0.0; 2],
            hz: [Envelope::new(440.0); 2],
            cutoff: Envelope::new(3000.0),
            level: Envelope::new(0.0),
            pan: Envelope::new(0.0),
            filter: Filter::default(),
        }
    }
    fn apply(&mut self, w: [u64; 12]) {
        if w[3] == RELEASE {
            self.key = None;
            self.level.target(0.0, 0.1);
        } else if w[3] == UPDATE {
            self.key = Some(w[10]);
            self.hz[0].target(f64::from_bits(w[4]), f64::from_bits(w[9]));
            self.hz[1].target(f64::from_bits(w[5]), f64::from_bits(w[9]));
            self.cutoff.target(f64::from_bits(w[6]), 0.1);
            self.level.target(f64::from_bits(w[7]), 0.1);
            self.pan.target(f64::from_bits(w[8]), 0.1);
        }
    }
    fn sample(&mut self, p: &Prepared, quantum: bool) -> [f32; 2] {
        let a = f64::from(self.hz[0].sample(quantum) as f32);
        let b = f64::from(self.hz[1].sample(quantum) as f32);
        let x = (p.saw.sample(a, self.phase[0]) as f32)
            + (p.square.sample(b, self.phase[1]) as f32) * 0.18f32;
        self.phase[0] = super::wave::advance(self.phase[0], a);
        self.phase[1] = super::wave::advance(self.phase[1], b);
        let cut = f64::from(self.cutoff.sample(quantum) as f32);
        let x = (self.filter.sample(f64::from(x), p.filter(cut)) as f32)
            * (self.level.sample(quantum) as f32);
        let pan = p.pan(f64::from(self.pan.sample(quantum) as f32));
        pan.map(|v| (v * f64::from(x)) as f32)
    }
}
pub(super) struct Dsp {
    shared: Arc<Shared>,
    prepared: Arc<Prepared>,
    generation: u64,
    wake: u64,
    block: usize,
    voices: [Voice; 3],
    pending: [[u64; 12]; 3],
    pending_mask: u8,
    pending_id: u64,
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
            voices: [Voice::new(); 3],
            pending: [[0; 12]; 3],
            pending_mask: 0,
            pending_id: 0,
            frames: 0,
        }
    }
    fn retire(&mut self) {
        self.shared.retired.fetch_add(
            self.voices.iter().filter(|v| v.key.is_some()).count() as u64,
            Ordering::Relaxed,
        );
        self.voices = [Voice::new(); 3];
        self.pending_mask = 0;
        self.block = 0;
    }
    fn packet(&mut self, w: [u64; 12]) {
        if w[1] != self.pending_id {
            if self.pending_mask != 0 {
                self.shared.incomplete.fetch_add(1, Ordering::Relaxed);
            }
            self.pending_id = w[1];
            self.pending_mask = 0;
        }
        if w[2] < 3 {
            self.pending[w[2] as usize] = w;
            self.pending_mask |= 1 << w[2];
        } else if w[2] == 3 {
            if self.pending_mask == 7 {
                for i in 0..3 {
                    self.voices[i].apply(self.pending[i]);
                }
            } else {
                self.shared.incomplete.fetch_add(1, Ordering::Relaxed);
            }
            self.pending_mask = 0;
        }
    }
    pub fn frame(&mut self) -> [f32; 2] {
        let generation = self.shared.generation.load(Ordering::Acquire);
        if generation != self.generation {
            self.retire();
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
        self.frames = self.frames.wrapping_add(1);
        let mut sum = [0.0; 2];
        for v in &mut self.voices {
            let x = v.sample(&self.prepared, self.frames % 128 == 1);
            sum[0] += x[0];
            sum[1] += x[1];
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{
        self, Clip, OneShots, Parameters, Voice as Callback, foreground, horn, mixer,
    };
    use serde_json::Value;
    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../../../tests/fixtures/siren.json")).unwrap()
    }
    fn number(v: &Value) -> f64 {
        v.as_f64().unwrap()
    }
    fn kind(v: &Value) -> Kind {
        match v.as_str().unwrap() {
            "police" => Kind::Police,
            "fire" => Kind::Fire,
            "ambulance" => Kind::Ambulance,
            _ => panic!(),
        }
    }
    fn sources(v: &Value) -> Vec<Input> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|q| Input {
                key: q["key"].as_u64().unwrap(),
                kind: kind(&q["kind"]),
                x: number(&q["x"]),
                y: number(&q["y"]),
                vx: number(&q["vx"]),
                vy: number(&q["vy"]),
            })
            .collect()
    }
    fn listener(v: &Value) -> Listener {
        Listener {
            x: number(&v["x"]),
            y: number(&v["y"]),
            car_velocity: v["car_velocity"]
                .as_array()
                .map(|p| [number(&p[0]), number(&p[1])]),
            right: v["right"].as_object().map(|_| EarRight {
                x: number(&v["right"]["x"]),
                z: number(&v["right"]["z"]),
            }),
            aloft: number(&v["aloft"]),
        }
    }
    fn close(a: f64, b: f64) {
        assert!(
            (a - b).abs() <= 1e-12 * b.abs().max(1.0),
            "source target mismatch {a} {b}"
        );
    }
    #[test]
    fn aircraft_listener_attenuates_sirens_and_preserves_service_order_on_ties() {
        for (aloft,scale,cutoff) in [(0.,1.,3425.),(0.5,0.675,2397.5),(1.,0.35,1370.)] {
            let mut model=Model::new(&mut ||0.5).unwrap();
            let sources=[(1,Kind::Police),(2,Kind::Fire),(3,Kind::Ambulance),(4,Kind::Police)]
                .map(|(key,kind)|Input{key,kind,x:1025.,y:500.,vx:0.,vy:0.});
            let listener=Listener{x:1000.,y:500.,aloft,right:None,car_velocity:None};
            let (packets,n)=model.plan(Frame{listener,sources:&sources},0,&mut ||0.5).unwrap();
            assert_eq!(n,3);
            for (p,(key,gain)) in packets.into_iter().zip([(1,0.1),(2,0.12),(3,0.11)]) {
                assert_eq!(p[10],key);
                close(f64::from_bits(p[6]),cutoff);
                close(f64::from_bits(p[7]),gain*0.5*17./18.*scale);
            }
        }
    }
    #[test]
    fn actual_source_nearest_keys_phase_and_parameter_targets() {
        for c in fixture()["logs"].as_array().unwrap() {
            let mut initial = c["constructor_values"].as_array().unwrap().iter();
            let mut model = Model::new(&mut || number(initial.next().unwrap())).unwrap();
            assert!(initial.next().is_none());
            assert_eq!(c["constructor_draws"], 3);
            for s in c["steps"].as_array().unwrap() {
                let i = &s["input"];
                let list = sources(&i["sources"]);
                let frame = Frame {
                    sources: &list,
                    listener: listener(&i["listener"]),
                };
                let mut random = s["random_values"].as_array().unwrap().iter();
                let packets = if i["running"].as_bool().unwrap_or(true)
                    && i["on"].as_bool().unwrap_or(true)
                {
                    model
                        .plan(frame, i["clock_frames"].as_u64().unwrap(), &mut || {
                            number(random.next().unwrap())
                        })
                        .unwrap()
                        .0
                } else {
                    [[0; 12]; 3]
                };
                assert!(random.next().is_none());
                for (slot, v) in s["voices"].as_array().unwrap().iter().enumerate() {
                    assert_eq!(model.voices[slot].key, v["key"].as_u64());
                    close(model.voices[slot].phase, number(&v["phase"]));
                    close(model.voices[slot].last, number(&v["last"]));
                    let changes = &v["changes"];
                    let w = packets[slot];
                    let update = changes["hz"].is_object();
                    let release = !update && changes["gain"].is_object();
                    assert_eq!(
                        w[3],
                        if update {
                            UPDATE
                        } else if release {
                            RELEASE
                        } else {
                            0
                        }
                    );
                    if update {
                        for (key, index) in [
                            ("hz", 4),
                            ("top", 5),
                            ("cutoff", 6),
                            ("gain", 7),
                            ("pan", 8),
                        ] {
                            close(f64::from_bits(w[index]), number(&changes[key]["value"]));
                        }
                        close(f64::from_bits(w[9]), number(&changes["hz"]["tau"]));
                    } else if release {
                        assert_eq!(changes["gain"]["value"], 0);
                    }
                }
            }
        }
    }
    #[test]
    fn source_siren_graphs_through_real_callback() {
        let f = fixture();
        let path = std::env::var_os("SOP_SIREN_PROBE_DIR").map(std::path::PathBuf::from);
        if let Some(p) = &path {
            std::fs::create_dir_all(p).unwrap();
        }
        let mut worst = 0.0f64;
        for c in f["cases"].as_array().unwrap() {
            let mut seed = 17u64;
            let mut random = || {
                seed = seed * 16807 % 2147483647;
                seed as f64 / 2147483647.0
            };
            let (mut control, dsp) = Control::new(&mut random).unwrap();
            let (mut mix, processor) = mixer::Control::new();
            let (_, fg) = foreground::Foreground::new(7);
            let (_, horn) = horn::Control::new();
            let clips = Arc::new(Vec::<Clip>::new());
            let shots = OneShots::new(&clips);
            let mut gate = Gate {
                running: true,
                on: true,
                playing: true,
            };
            control.set_state(gate);
            mix.set_state(gate, false);
            let mut voice = Callback::with_sirens(
                clips,
                Arc::new(Parameters::default()),
                shots.shared,
                fg,
                processor,
                horn,
                dsp,
            );
            let events = c["events"].as_array().unwrap();
            let prepared: Vec<_> = events
                .iter()
                .map(|e| {
                    if e["op"] == "snapshot" {
                        Some((sources(&e["sources"]), listener(&e["listener"])))
                    } else {
                        None
                    }
                })
                .collect();
            let mut at = 0;
            let n = c["length"].as_u64().unwrap() as usize;
            let mut pcm = Vec::with_capacity(n * 2);
            audio::oneshot::audit_allocations(|| {
                for frame in 0..n {
                    while at < events.len() && events[at]["frame"].as_u64() == Some(frame as u64) {
                        let e = &events[at];
                        match e["op"].as_str().unwrap() {
                            "snapshot" => {
                                let (list, l) = prepared[at].as_ref().unwrap();
                                assert!(!matches!(
                                    control.submit(
                                        Frame {
                                            sources: list,
                                            listener: *l
                                        },
                                        frame as u64,
                                        &mut random
                                    ),
                                    Submit::Rejected(_)
                                ));
                            }
                            "toggle" => {
                                gate.on = !gate.on;
                                control.set_state(gate);
                                mix.set_state(gate, false);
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
                                    number(&e["dip"]),
                                );
                            }
                            "hold" => {
                                gate.running = false;
                                control.set_state(gate);
                                mix.set_state(gate, false);
                                let before = voice.sirens.frames;
                                for _ in 0..e["silence_frames"].as_u64().unwrap() {
                                    assert_eq!(voice.next(), Some(0.0));
                                    assert_eq!(voice.next(), Some(0.0));
                                }
                                assert_eq!(voice.sirens.frames, before);
                                gate.running = true;
                                control.set_state(gate);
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
                    worst = worst
                        .max((f64::from(pcm[i * 2 + ch]) - number(&sample["output"][ch])).abs());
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
        eprintln!("siren sparse max error {worst}");
        assert!(worst < 0.03, "source siren waveform drift {worst}");
    }
    #[test]
    fn complete_batches_resource_gates_hold_and_epochs_are_bounded() {
        let (mut c, mut d) = Control::new(|| 0.25).unwrap();
        let gate = Gate {
            running: true,
            on: true,
            playing: true,
        };
        c.set_state(gate);
        let l = Listener {
            x: 0.0,
            y: 0.0,
            car_velocity: None,
            right: None,
            aloft: 0.0,
        };
        let inputs = [Input {
            key: 0,
            kind: Kind::Fire,
            x: 0.0,
            y: 10.0,
            vx: 0.0,
            vy: 0.0,
        }];
        let frame = Frame {
            sources: &inputs,
            listener: l,
        };
        // A missing commit/slot cannot expose any part of a new snapshot.
        let mut partial = [0; 12];
        partial[1] = 1;
        partial[2] = 0;
        partial[3] = UPDATE;
        partial[4] = 660f64.to_bits();
        partial[5] = 1320f64.to_bits();
        partial[6] = 3000f64.to_bits();
        partial[7] = 0.1f64.to_bits();
        partial[9] = 0.02f64.to_bits();
        assert!(c.shared.queue.push(partial));
        for _ in 0..128 {
            assert_eq!(d.frame(), [0.0; 2]);
        }
        assert!(d.voices.iter().all(|v| v.key.is_none()));
        let mut end = [0; 12];
        end[1] = 1;
        end[2] = 3;
        assert!(c.shared.queue.push(end));
        for _ in 0..128 {
            assert_eq!(d.frame(), [0.0; 2]);
        }
        assert_eq!(c.stats().incomplete, 1);
        let too_many = vec![inputs[0]; LIMIT + 1];
        assert_eq!(
            c.submit(
                Frame {
                    sources: &too_many,
                    listener: l
                },
                0,
                || panic!("budget RNG")
            ),
            Submit::Rejected(Error::TooMany)
        );
        let bad = Listener {
            aloft: f64::NAN,
            ..l
        };
        assert_eq!(
            c.submit(
                Frame {
                    sources: &inputs,
                    listener: bad
                },
                0,
                || panic!("invalid RNG")
            ),
            Submit::Rejected(Error::Invalid)
        );
        audio::oneshot::audit_allocations(|| {
            assert!(matches!(
                c.submit(frame, 256, || 0.5),
                Submit::Queued { heard: 1 }
            ));
            for _ in 0..1024 {
                d.frame();
            }
            c.set_state(Gate {
                running: false,
                ..gate
            });
            let t = d.frames;
            for _ in 0..129 {
                assert_eq!(d.frame(), [0.0; 2]);
            }
            assert_eq!(d.frames, t);
            assert_eq!(c.submit(frame, 256, || panic!("held RNG")), Submit::Held);
            c.set_state(Gate { on: false, ..gate });
            for _ in 0..128 {
                d.frame();
            }
            assert_eq!(c.submit(frame, 256, || panic!("muted RNG")), Submit::Held);
            c.set_state(gate);
            assert_eq!(
                c.submit(frame, 128, || panic!("backward RNG")),
                Submit::Rejected(Error::ClockReversed)
            );
            c.begin_epoch(1);
            for _ in 0..128 {
                assert_eq!(d.frame(), [0.0; 2]);
            }
            // 61 old slots leave room for three staged slots but not the commit.
            for _ in 0..61 {
                let mut filler = [0; 12];
                filler[0] = c.shared.generation.load(Ordering::Relaxed);
                filler[2] = 9;
                assert!(c.shared.queue.push(filler));
            }
            assert_eq!(c.submit(frame, 512, || 0.5), Submit::Rejected(Error::Full));
            for _ in 0..128 {
                assert_eq!(d.frame(), [0.0; 2]);
            }
        });
        assert_eq!(c.stats().queue_full, 1);
        assert!(c.stats().retired > 0);
    }
}
