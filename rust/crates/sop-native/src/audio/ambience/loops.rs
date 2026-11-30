//! One source Ambience constructor per actual sound context. The immutable bank
//! and prepared LP table are published once; callback work never owns a transfer.
use super::{Bank, Frame, NAMES, RATE, targets};
use crate::audio::mixer::Queue;
use sop_app::sound::Gate;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU32, AtomicU64, Ordering},
};
const RUN: u32 = 1;
const ON: u32 = 2;
const LOOPS: usize = 7;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachError {
    AlreadyAttached,
    Incompatible,
    Random,
    ClockReversed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attach {
    Attached,
    Rejected(AttachError),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued,
    Held,
    MissingBank,
    Invalid,
    Full,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub full: u64,
    pub invalid: u64,
    pub incomplete: u64,
    pub attach_rejected: u64,
}
#[derive(Clone, Copy, Default)]
struct Coeff {
    b: [f64; 3],
    a: [f64; 2],
}
impl Coeff {
    fn low(hz: f64) -> Self {
        let (s, c) = (2.0 * std::f64::consts::PI * hz / f64::from(RATE)).sin_cos();
        let alpha = s / (2.0 * 10.0f64.powf(0.7 / 20.0));
        let den = 1.0 + alpha;
        let b = (1.0 - c) / 2.0 / den;
        Self {
            b: [b, 2.0 * b, b],
            a: [-2.0 * c / den, (1.0 - alpha) / den],
        }
    }
}
#[derive(Clone)]
pub struct Prepared {
    bank: Arc<Bank>,
    filters: Arc<Vec<Coeff>>,
}
impl Prepared {
    /// Shared PCM plus this prepared table; excludes Arc/allocator/control state.
    /// Clones share both immutable allocations across recreated sound contexts.
    pub fn retained_bytes(&self) -> usize {
        self.bank.pcm_bytes() + self.filters.capacity() * std::mem::size_of::<Coeff>()
    }
}
pub fn prepare(bank: Arc<Bank>) -> Result<Prepared, AttachError> {
    if bank
        .recordings
        .iter()
        .zip(NAMES)
        .any(|(r, n)| r.name != n || r.frames.len() != n.source_frames() || r.frames.is_empty())
    {
        return Err(AttachError::Incompatible);
    }
    Ok(Prepared {
        bank,
        filters: Arc::new((700..=20000).map(|hz| Coeff::low(hz as f64)).collect()),
    })
}
#[derive(Clone, Copy, Debug)]
struct Start {
    requested_frame: u64,
    offset_seconds: f64,
}
struct Attached {
    prepared: Prepared,
    starts: [Start; LOOPS],
}
struct Shared {
    attached: OnceLock<Attached>,
    queue: Queue,
    state: AtomicU32,
    wake: AtomicU64,
    full: AtomicU64,
    invalid: AtomicU64,
    incomplete: AtomicU64,
    rejected: AtomicU64,
}
pub struct Control {
    shared: Arc<Shared>,
    sequence: u64,
}
impl Control {
    pub(crate) fn new() -> (Self, Dsp) {
        let shared = Arc::new(Shared {
            attached: OnceLock::new(),
            queue: Queue::new(),
            state: AtomicU32::new(0),
            wake: AtomicU64::new(0),
            full: AtomicU64::new(0),
            invalid: AtomicU64::new(0),
            incomplete: AtomicU64::new(0),
            rejected: AtomicU64::new(0),
        });
        (
            Self {
                shared: shared.clone(),
                sequence: 0,
            },
            Dsp::new(shared),
        )
    }
    pub fn attach(
        &mut self,
        prepared: Prepared,
        mut clock: impl FnMut() -> u64,
        mut random: impl FnMut() -> f64,
    ) -> Attach {
        // &mut Control is exclusive; callback get() never initializes or waits. There
        // is no target-queue reservation dependency, including when that queue is full.
        if self.shared.attached.get().is_some() {
            self.shared.rejected.fetch_add(1, Ordering::Relaxed);
            return Attach::Rejected(AttachError::AlreadyAttached);
        }
        if prepared
            .bank
            .recordings
            .iter()
            .zip(NAMES)
            .any(|(r, n)| r.name != n || r.frames.len() != n.source_frames())
            || prepared.filters.len() != 19301
        {
            self.shared.rejected.fetch_add(1, Ordering::Relaxed);
            return Attach::Rejected(AttachError::Incompatible);
        }
        let mut starts = [Start {
            requested_frame: 0,
            offset_seconds: 0.0,
        }; LOOPS];
        let mut last = 0;
        for (i, start) in starts.iter_mut().enumerate() {
            let frame = clock();
            if frame < last {
                self.shared.rejected.fetch_add(1, Ordering::Relaxed);
                return Attach::Rejected(AttachError::ClockReversed);
            }
            last = frame;
            let r = random();
            if !(0.0..1.0).contains(&r) {
                self.shared.rejected.fetch_add(1, Ordering::Relaxed);
                return Attach::Rejected(AttachError::Random);
            }
            *start = Start {
                requested_frame: frame,
                offset_seconds: r
                    * (prepared.bank.recordings[i].frames.len() as f64 / f64::from(RATE)),
            };
        }
        assert!(
            self.shared
                .attached
                .set(Attached { prepared, starts })
                .is_ok(),
            "exclusive one-time ambience publication"
        );
        Attach::Attached
    }
    pub fn set_state(&self, g: Gate) {
        let state = u32::from(g.running) | (u32::from(g.on) << 1);
        let old = self.shared.state.swap(state, Ordering::AcqRel);
        if old & RUN == 0 && state & RUN != 0 {
            self.shared.wake.fetch_add(1, Ordering::Release);
        }
    }
    /// The source Ambience belongs to Sound, not a scene/actor epoch.
    pub fn begin_epoch(&mut self, _epoch: u64) {}
    pub fn ready(&self) -> bool {
        self.shared.attached.get().is_some()
    }
    pub fn submit(&mut self, frame: Frame, mut clock: impl FnMut() -> u64) -> Submit {
        if self.shared.state.load(Ordering::Acquire) & (RUN | ON) != (RUN | ON) {
            return Submit::Held;
        }
        if !self.ready() {
            return Submit::MissingBank;
        }
        let requested = clock();
        let t = match targets(frame) {
            Ok(v) => v,
            Err(_) => {
                self.shared.invalid.fetch_add(1, Ordering::Relaxed);
                return Submit::Invalid;
            }
        };
        self.sequence = self.sequence.wrapping_add(1);
        let seq = self.sequence;
        for i in 0..=LOOPS {
            let mut w = [0; 12];
            w[0] = seq;
            w[1] = i as u64;
            w[4] = requested;
            if i < LOOPS {
                w[2] = t.gains[i].to_bits();
                w[3] = t.cutoffs[i].to_bits();
            }
            if !self.shared.queue.push(w) {
                self.shared.full.fetch_add(1, Ordering::Relaxed);
                return Submit::Full;
            }
        }
        Submit::Queued
    }
    pub fn stats(&self) -> Stats {
        Stats {
            full: self.shared.full.load(Ordering::Relaxed),
            invalid: self.shared.invalid.load(Ordering::Relaxed),
            incomplete: self.shared.incomplete.load(Ordering::Relaxed),
            attach_rejected: self.shared.rejected.load(Ordering::Relaxed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{self, Clip, OneShots, Parameters, Voice, foreground, horn, mixer, siren};
    use serde_json::Value;
    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/ambience-loops-audio.json"
        ))
        .unwrap()
    }
    fn n(v: &Value) -> f64 {
        v.as_f64().unwrap()
    }
    fn input(i: &Value) -> Frame {
        Frame {
            busy: n(&i["busy"]),
            hour: n(&i["hour"]),
            rain: n(&i["rain"]),
            snow: n(&i["snow"]),
            road: n(&i["road"]),
            aloft: n(&i["aloft"]),
            shelter: n(&i["shelter"]),
            season: i["season"].as_object().map(|_| super::super::BirdSeason {
                fresh: n(&i["season"]["fresh"]),
                dry: n(&i["season"]["dry"]),
                cold: n(&i["season"]["cold"]),
            }),
        }
    }
    fn bank() -> Arc<Bank> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let assets = crate::assets::Assets::new(root.to_str().unwrap()).unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        Arc::new(runtime.block_on(super::super::bank(&assets)).unwrap())
    }
    fn gate() -> Gate {
        Gate {
            running: true,
            on: true,
            playing: true,
        }
    }
    #[test]
    fn prepared_bank_and_filters_survive_context_recreation_without_copy() {
        let prepared = prepare(bank()).unwrap();
        let next = prepared.clone();
        assert!(Arc::ptr_eq(&prepared.bank, &next.bank));
        assert!(Arc::ptr_eq(&prepared.filters, &next.filters));
        assert_eq!(prepared.retained_bytes(), next.retained_bytes());
        let (mut first, old_dsp) = Control::new();
        let (mut second, _new_dsp) = Control::new();
        assert_eq!(
            first.attach(prepared.clone(), || 0, || 0.25),
            Attach::Attached
        );
        drop(first);
        // The retiring callback can still own the old context while the new
        // context starts fresh phases against exactly the same PCM/table.
        let mut clock_reads = 0;
        let mut random_reads = 0;
        assert_eq!(
            second.attach(
                next,
                || {
                    clock_reads += 1;
                    44100
                },
                || {
                    random_reads += 1;
                    0.75
                }
            ),
            Attach::Attached
        );
        assert_eq!((clock_reads, random_reads), (7, 7));
        let starts = &second.shared.attached.get().unwrap().starts;
        assert!(starts.iter().all(|s| s.requested_frame == 44100));
        assert_eq!(
            second.attach(
                prepared,
                || panic!("already attached clock"),
                || panic!("already attached RNG")
            ),
            Attach::Rejected(AttachError::AlreadyAttached)
        );
        drop(old_dsp);
    }
    #[test]
    fn actual_source_ambience_loops_through_shared_city_callback() {
        let bank = bank();
        let f = fixture();
        let path = std::env::var_os("SOP_AMBIENCE_LOOPS_PROBE_DIR").map(std::path::PathBuf::from);
        if let Some(p) = &path {
            std::fs::create_dir_all(p).unwrap();
        }
        let mut worst = 0.0f64;
        for c in f["cases"].as_array().unwrap() {
            let (mut control, dsp) = Control::new();
            let (mut mix, processor) = mixer::Control::new();
            let (_, fg) = foreground::Foreground::new(7);
            let (_, horn) = horn::Control::new();
            let (_, sirens) = siren::Control::new(|| 0.5).unwrap();
            let clips = Arc::new(Vec::<Clip>::new());
            let shots = OneShots::new(&clips);
            let mut g = gate();
            control.set_state(g);
            mix.set_state(g, false);
            let mut voice = Voice::with_sirens(
                clips,
                Arc::new(Parameters::default()),
                shots.shared,
                fg,
                processor,
                horn,
                sirens,
            )
            .with_ambience(dsp);
            let events = c["events"].as_array().unwrap();
            let mut prepared = Some(prepare(bank.clone()).unwrap());
            let inputs: Vec<_> = events
                .iter()
                .map(|e| {
                    if e["op"] == "snapshot" {
                        Some(input(&e["input"]))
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
                            "attach" => {
                                if e["held"].as_bool().unwrap_or(false) {
                                    g.running = false;
                                    control.set_state(g);
                                    mix.set_state(g, false);
                                }
                                let clocks = e["requested_frames"].as_array().unwrap();
                                let random = e["random_values"].as_array().unwrap();
                                let trace = e["trace"].as_array().unwrap();
                                let ci = std::cell::Cell::new(0usize);
                                let ri = std::cell::Cell::new(0usize);
                                let p = prepared.take().unwrap();
                                assert_eq!(
                                    control.attach(
                                        p,
                                        || {
                                            assert_eq!(ci.get(), ri.get());
                                            assert_eq!(trace[ci.get() * 3]["kind"], "clock");
                                            let v = clocks[ci.get()].as_u64().unwrap();
                                            ci.set(ci.get() + 1);
                                            v
                                        },
                                        || {
                                            assert_eq!(ci.get(), ri.get() + 1);
                                            assert_eq!(trace[ri.get() * 3 + 1]["kind"], "random");
                                            let v = n(&random[ri.get()]);
                                            ri.set(ri.get() + 1);
                                            v
                                        }
                                    ),
                                    Attach::Attached
                                );
                                assert_eq!(ci.get(), 7);
                                assert_eq!(ri.get(), 7);
                                let published = control.shared.attached.get().unwrap();
                                for i in 0..7 {
                                    assert_eq!(
                                        published.starts[i].requested_frame,
                                        clocks[i].as_u64().unwrap()
                                    );
                                    assert_eq!(
                                        published.starts[i].offset_seconds,
                                        n(&trace[i * 3 + 2]["offset"])
                                    );
                                }
                                if e["held"].as_bool().unwrap_or(false) {
                                    let before = voice.ambience.as_ref().unwrap().frames;
                                    for _ in 0..e["silence_frames"].as_u64().unwrap() {
                                        assert_eq!(voice.next(), Some(0.0));
                                        assert_eq!(voice.next(), Some(0.0));
                                    }
                                    assert_eq!(voice.ambience.as_ref().unwrap().frames, before);
                                    g.running = true;
                                    control.set_state(g);
                                    mix.set_state(g, false);
                                }
                            }
                            "snapshot" => {
                                let mut reads = 0;
                                let status = control.submit(inputs[at].unwrap(), || {
                                    reads += 1;
                                    frame as u64
                                });
                                assert!(!matches!(status, Submit::Invalid | Submit::Full));
                                assert_eq!(reads, e["clock_reads"].as_u64().unwrap());
                            }
                            "toggle" => {
                                g.on = !g.on;
                                control.set_state(g);
                                mix.set_state(g, false);
                            }
                            "hold" => {
                                g.running = false;
                                control.set_state(g);
                                mix.set_state(g, false);
                                let before = voice.ambience.as_ref().unwrap().frames;
                                for _ in 0..e["silence_frames"].as_u64().unwrap() {
                                    assert_eq!(voice.next(), Some(0.0));
                                    assert_eq!(voice.next(), Some(0.0));
                                }
                                assert_eq!(voice.ambience.as_ref().unwrap().frames, before);
                                g.running = true;
                                control.set_state(g);
                                mix.set_state(g, false);
                            }
                            "epoch" => {
                                control.begin_epoch(e["epoch"].as_u64().unwrap());
                            }
                            "anc" => {
                                mix.anc(e["on"].as_bool().unwrap());
                            }
                            "volume" => {
                                mix.volume(mixer::Bus::City, n(&e["value"]) as f32);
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
                        "{} frame{i} ch{ch} error{error} native{} source{}",
                        c["name"],
                        pcm[i * 2 + ch],
                        s["output"][ch]
                    );
                }
            }
            if let Some(p) = &path {
                let bytes: Vec<_> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(
                    p.join(format!("native-{}.f32", c["name"].as_str().unwrap())),
                    bytes,
                )
                .unwrap();
            }
        }
        println!("ambience loops sparse maximum {worst}");
    }
    #[test]
    fn one_context_attachment_atomic_targets_and_epochs_keep_ownership() {
        let bank = bank();
        let (mut c, mut d) = Control::new();
        let f = Frame {
            busy: 0.3,
            hour: 12.0,
            rain: 0.0,
            snow: 0.0,
            road: 0.0,
            aloft: 0.0,
            shelter: 0.0,
            season: None,
        };
        c.set_state(gate());
        assert_eq!(c.submit(f, || panic!()), Submit::MissingBank);
        let order = std::cell::Cell::new(0usize);
        let p = prepare(bank.clone()).unwrap();
        assert_eq!(
            c.attach(
                p,
                || {
                    assert_eq!(order.get() % 2, 0);
                    order.set(order.get() + 1);
                    0
                },
                || {
                    assert_eq!(order.get() % 2, 1);
                    order.set(order.get() + 1);
                    0.5
                }
            ),
            Attach::Attached
        );
        assert_eq!(order.get(), 14);
        let again = prepare(bank.clone()).unwrap();
        assert_eq!(
            c.attach(again, || panic!(), || panic!()),
            Attach::Rejected(AttachError::AlreadyAttached)
        );
        let t = targets(f).unwrap();
        assert_eq!(c.submit(f, || 0), Submit::Queued);
        c.begin_epoch(1);
        d.frame();
        for (i, v) in d.loops.iter().enumerate() {
            assert_eq!(v.gain.target, f64::from(t.gains[i] as f32));
        }
        let old = d.loops[0].gain.target;
        for i in 0..57 {
            let mut w = [0; 12];
            w[0] = 100 + i;
            w[1] = 7;
            assert!(c.shared.queue.push(w));
        }
        assert_eq!(c.submit(Frame { busy: 1.0, ..f }, || 128), Submit::Full);
        c.begin_epoch(2);
        for _ in 0..128 {
            d.frame();
        }
        assert_eq!(d.loops[0].gain.target, old);
        assert_eq!(c.stats().full, 1);
        assert_eq!(c.submit(Frame { busy: 0.5, ..f }, || 256), Submit::Queued);
        c.begin_epoch(3);
        for _ in 0..128 {
            d.frame();
        }
        assert_ne!(d.loops[0].gain.target, old);
        let before = d.loops[0].at;
        let mut g = gate();
        g.running = false;
        c.set_state(g);
        for _ in 0..128 {
            d.frame();
        }
        assert_eq!(d.loops[0].at, before);
        g.running = true;
        g.on = false;
        c.set_state(g);
        assert_eq!(c.submit(f, || panic!()), Submit::Held);
        d.frame();
        assert_ne!(d.loops[0].at, before);
        let weak = Arc::downgrade(&bank);
        drop(bank);
        audio::oneshot::audit_allocations(|| {
            for e in 4..20 {
                c.begin_epoch(e);
                d.frame();
            }
        });
        drop(c);
        assert!(weak.upgrade().is_some());
        drop(d);
        assert!(weak.upgrade().is_none());
    }
    #[test]
    fn attachment_rejection_and_full_target_queue_precede_or_avoid_random_work() {
        let bank = bank();
        let (mut control, mut dsp) = Control::new();
        let mut incompatible = prepare(bank.clone()).unwrap();
        Arc::get_mut(&mut incompatible.filters).unwrap().clear();
        assert_eq!(
            control.attach(incompatible, || panic!(), || panic!()),
            Attach::Rejected(AttachError::Incompatible)
        );
        assert!(!control.ready());
        assert_eq!(
            control.attach(prepare(bank.clone()).unwrap(), || 0, || f64::NAN),
            Attach::Rejected(AttachError::Random)
        );
        assert!(!control.ready());
        let clocks = std::cell::Cell::new(0);
        assert_eq!(
            control.attach(
                prepare(bank.clone()).unwrap(),
                || {
                    let i = clocks.get();
                    clocks.set(i + 1);
                    if i == 0 { 128 } else { 0 }
                },
                || 0.5
            ),
            Attach::Rejected(AttachError::ClockReversed)
        );
        assert!(!control.ready());
        for seq in 100..108 {
            for i in 0..=7 {
                let mut w = [0; 12];
                w[0] = seq;
                w[1] = i;
                if i < 7 {
                    w[3] = 20000.0f64.to_bits();
                }
                assert!(control.shared.queue.push(w));
            }
        }
        // Promise.all construction has no on/running guard and has no target-
        // queue capacity dependency. Its immutable publication is independent.
        let draws = std::cell::Cell::new(0);
        assert_eq!(
            control.attach(
                prepare(bank).unwrap(),
                || 0,
                || {
                    draws.set(draws.get() + 1);
                    0.5
                }
            ),
            Attach::Attached
        );
        assert_eq!(draws.get(), 7);
        assert!(!dsp.active);
        control.set_state(gate());
        let frame = Frame {
            busy: 0.3,
            hour: 12.0,
            rain: 0.0,
            snow: 0.0,
            road: 0.0,
            aloft: 0.0,
            shelter: 0.0,
            season: None,
        };
        assert_eq!(control.submit(frame, || 0), Submit::Full);
        dsp.frame();
        assert!(dsp.active);
        assert!(dsp.loops.iter().all(|v| v.gain.target == 0.0));
        assert_eq!(
            control.submit(
                Frame {
                    busy: f64::NAN,
                    ..frame
                },
                || 1
            ),
            Submit::Invalid
        );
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
        self.alpha = 1.0 - (-1.0 / (tau * f64::from(RATE))).exp();
        self.tau = tau;
        self.age = 0;
    }
    fn sample(&mut self, q: bool) -> f32 {
        if q && self.alpha != 0.0 {
            let v = self.value as f32;
            let t = self.target as f32;
            if self.age as f64 / f64::from(RATE) > 10.0 * self.tau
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
struct Loop {
    start: u64,
    at: usize,
    gain: Envelope,
    cut: Envelope,
    filters: [Filter; 2],
}
impl Loop {
    fn new() -> Self {
        Self {
            start: 0,
            at: 0,
            gain: Envelope::new(0.0),
            cut: Envelope::new(20000.0),
            filters: [Filter::default(); 2],
        }
    }
}
pub(crate) struct Dsp {
    shared: Arc<Shared>,
    block: usize,
    wake: u64,
    pub frames: u64,
    active: bool,
    loops: [Loop; LOOPS],
    pending: [[u64; 12]; LOOPS],
    mask: u8,
    id: u64,
}
impl Dsp {
    fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            block: 0,
            wake: 0,
            frames: 0,
            active: false,
            loops: std::array::from_fn(|_| Loop::new()),
            pending: [[0; 12]; LOOPS],
            mask: 0,
            id: 0,
        }
    }
    fn packet(&mut self, w: [u64; 12]) {
        if w[0] != self.id {
            if self.mask != 0 {
                self.shared.incomplete.fetch_add(1, Ordering::Relaxed);
            }
            self.id = w[0];
            self.mask = 0;
        }
        let i = w[1] as usize;
        if i < LOOPS {
            self.pending[i] = w;
            self.mask |= 1 << i;
        } else if i == LOOPS {
            if self.mask == 127 {
                for (i, row) in self.pending.iter().enumerate() {
                    self.loops[i].gain.target(f64::from_bits(row[2]), 2.0);
                    self.loops[i].cut.target(f64::from_bits(row[3]), 1.0);
                }
            } else {
                self.shared.incomplete.fetch_add(1, Ordering::Relaxed);
            }
            self.mask = 0;
        }
    }
    fn filter(p: &Prepared, hz: f32) -> Coeff {
        let pos = (f64::from(hz) - 700.0).clamp(0.0, 19300.0);
        let i = (pos as usize).min(19299);
        let k = pos - i as f64;
        let a = p.filters[i];
        let b = p.filters[i + 1];
        Coeff {
            b: std::array::from_fn(|j| a.b[j] * (1.0 - k) + b.b[j] * k),
            a: std::array::from_fn(|j| a.a[j] * (1.0 - k) + b.a[j] * k),
        }
    }
    pub fn frame(&mut self) -> [f32; 2] {
        if self.shared.state.load(Ordering::Acquire) & RUN == 0 {
            return [0.0; 2];
        }
        let wake = self.shared.wake.load(Ordering::Acquire);
        if wake != self.wake {
            self.wake = wake;
            self.block = 0;
        }
        if self.block == 0 {
            if !self.active
                && let Some(attached) = self.shared.attached.get()
            {
                for (i, start) in attached.starts.iter().enumerate() {
                    self.loops[i].start = start.requested_frame.max(self.frames);
                    let length = attached.prepared.bank.recordings[i].frames.len();
                    self.loops[i].at = ((start.offset_seconds * f64::from(RATE)).round() as usize)
                        .min(length)
                        % length;
                }
                self.active = true;
            }
            for _ in 0..64 {
                let Some(w) = self.shared.queue.pop() else {
                    break;
                };
                self.packet(w);
            }
        }
        self.block = (self.block + 1) % 128;
        let q = self.frames.is_multiple_of(128);
        let frame = self.frames;
        self.frames = self.frames.wrapping_add(1);
        let Some(attached) = self.shared.attached.get().filter(|_| self.active) else {
            return [0.0; 2];
        };
        let p = &attached.prepared;
        let mut sum = [0.0f32; 2];
        for (i, voice) in self.loops.iter_mut().enumerate() {
            let cut = voice.cut.sample(q);
            let gain = voice.gain.sample(q);
            if frame < voice.start {
                continue;
            }
            let record = &p.bank.recordings[i].frames;
            let input = record[voice.at];
            voice.at = (voice.at + 1) % record.len();
            let coeff = Self::filter(p, cut);
            for ch in 0..2 {
                sum[ch] += voice.filters[ch].sample(input[ch], coeff) * gain;
            }
        }
        sum
    }
}
