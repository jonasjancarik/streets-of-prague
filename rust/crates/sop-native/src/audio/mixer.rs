//! One shared source bus -> ANC shelf -> duck -> master -> compressor graph.
//! Safe bounded command slots preserve the existing &self settings facade.
use super::compressor::Compressor;
#[cfg(test)]
mod traffic_environment_tests {
    use super::*;
    #[test]
    fn source_tram_environment_orders_actual_settings_and_reports_full_separately() {
        let (c, mut p) = Control::new();
        let gate = Gate {
            running: true,
            on: true,
            playing: false,
        };
        c.source_state(gate);
        assert_eq!(c.volume(Bus::Trams, 1.6), Submit::Queued);
        assert_eq!(c.anc(true), Submit::Queued);
        assert_eq!(c.tram_environment(0.6), Submit::Queued);
        p.frame([[0.; 2]; 9]);
        let i = Bus::Trams as usize;
        assert_eq!(
            p.bus[i].target,
            f64::from((f64::from(1.6f32) * 0.5 * (1. - 0.9 * 0.6)) as f32)
        );
        assert_eq!(p.bus[i].alpha, 1. - (-1. / (0.5 * RATE)).exp());
        assert_eq!(c.tram_environment(0.2), Submit::Queued);
        assert_eq!(c.volume(Bus::Trams, 0.7), Submit::Queued);
        assert_eq!(c.anc(false), Submit::Queued);
        for _ in 0..128 {
            p.frame([[0.; 2]; 9]);
        }
        assert_eq!(p.bus[i].target, f64::from(0.7f32));
        assert_eq!(p.bus[i].alpha, 1. - (-1. / (0.4 * RATE)).exp());
        for _ in 0..CAP {
            assert_eq!(c.tram_environment(0.2), Submit::Queued);
        }
        assert_eq!(c.tram_environment(1.), Submit::Full);
        for _ in 0..128 {
            p.frame([[0.; 2]; 9]);
        }
        assert_eq!(
            p.bus[i].target,
            f64::from((f64::from(0.7f32) * (1. - 0.9 * 0.2)) as f32)
        );
        assert_eq!(c.stats().queue_full, 1);
        for v in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
            assert_eq!(c.tram_environment(v), Submit::Invalid);
        }
        c.source_state(Gate { on: false, ..gate });
        assert_eq!(c.tram_environment(0.), Submit::Held);
        c.source_state(Gate {
            running: false,
            ..gate
        });
        assert_eq!(c.tram_environment(0.), Submit::Held);
    }
    #[test]
    fn source_traffic_environment_uses_ordered_retained_settings_and_reports_full() {
        let (c, mut p) = Control::new();
        let gate = Gate {
            running: true,
            on: true,
            playing: true,
        };
        c.set_state(gate, false);
        assert_eq!(c.volume(Bus::Traffic, 1.6), Submit::Queued);
        assert_eq!(c.anc(true), Submit::Queued);
        assert_eq!(c.traffic_environment(0.6), Submit::Queued);
        p.frame([[0.0; 2]; 9]);
        let i = Bus::Traffic as usize;
        assert_eq!(
            p.bus[i].target,
            f64::from((f64::from(1.6f32) * 0.5 * (1.0 - 0.9 * 0.6)) as f32)
        );
        assert_eq!(c.traffic_environment(0.6), Submit::Queued);
        assert_eq!(c.volume(Bus::Traffic, 0.7), Submit::Queued);
        assert_eq!(c.anc(false), Submit::Queued);
        for _ in 0..128 {
            p.frame([[0.0; 2]; 9]);
        }
        assert_eq!(p.bus[i].target, f64::from(0.7f32));
        assert_eq!(p.bus[i].alpha, 1.0 - (-1.0 / (0.4 * RATE)).exp());
        for _ in 0..64 {
            assert_eq!(c.traffic_environment(0.2), Submit::Queued);
        }
        assert_eq!(c.volume(Bus::Traffic, 0.1), Submit::Full);
        assert_eq!(c.traffic_environment(1.0), Submit::Full);
        for _ in 0..128 {
            p.frame([[0.0; 2]; 9]);
        }
        assert_eq!(p.volumes[i], f64::from(0.7f32));
        assert_eq!(
            p.bus[i].target,
            f64::from((f64::from(0.7f32) * (1.0 - 0.9 * 0.2)) as f32)
        );
        assert_eq!(p.bus[i].alpha, 1.0 - (-1.0 / (0.5 * RATE)).exp());
        assert_eq!(c.stats().queue_full, 2);
        assert_eq!(c.traffic_environment(f64::NAN), Submit::Invalid);
        assert_eq!(c.traffic_environment(1.1), Submit::Invalid);
        c.set_state(Gate { on: false, ..gate }, false);
        assert_eq!(c.traffic_environment(0.0), Submit::Held);
        c.set_state(
            Gate {
                running: false,
                ..gate
            },
            false,
        );
        assert_eq!(c.traffic_environment(0.0), Submit::Held);
    }
}
use sop_app::sound::{EventStamp, Gate};
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering},
};
const RATE: f64 = 44100.0;
const CAP: usize = 64;
const WORDS: usize = 12;
const RUN: u32 = 1;
const ON: u32 = 2;
const QUIET: u32 = 4;
const PAUSED: u32 = 8;
const PLAYING: u32 = 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Bus {
    Engine,
    Tyres,
    Traffic,
    Horns,
    Trams,
    City,
    Weather,
    Radio,
    Bangs,
}
pub const ALL: [Bus; 9] = [
    Bus::Engine,
    Bus::Tyres,
    Bus::Traffic,
    Bus::Horns,
    Bus::Trams,
    Bus::City,
    Bus::Weather,
    Bus::Radio,
    Bus::Bangs,
];
impl Bus {
    fn noisy(self) -> bool {
        matches!(
            self,
            Self::Engine | Self::Tyres | Self::Traffic | Self::Trams | Self::City | Self::Weather
        )
    }
    fn ducked(self) -> bool {
        self.noisy() || self == Self::Radio
    }
}
pub type BusFrame = [[f32; 2]; 9];
#[derive(Clone, Copy, Debug)]
pub struct Volumes(pub [f32; 9]);
impl Default for Volumes {
    fn default() -> Self {
        Self([1.0; 9])
    }
}
impl Volumes {
    fn valid(self) -> bool {
        self.0
            .iter()
            .all(|v| v.is_finite() && (0.0..=2.0).contains(v))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued,
    Held,
    Duplicate,
    StaleEpoch,
    Invalid,
    Full,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub queue_full: u64,
    pub stale: u64,
    pub duplicate: u64,
    pub ducked: u64,
    pub duck_guard: u64,
}
struct Slot {
    sequence: AtomicUsize,
    words: [AtomicU64; WORDS],
}
pub(super) struct Queue {
    slots: [Slot; CAP],
    head: AtomicUsize,
    tail: AtomicUsize,
}
impl Queue {
    pub(super) fn new() -> Self {
        Self::at(0)
    }
    fn at(start: usize) -> Self {
        Self {
            slots: std::array::from_fn(|i| {
                let offset = i.wrapping_sub(start % CAP) % CAP;
                Slot {
                    sequence: AtomicUsize::new(start.wrapping_add(offset)),
                    words: std::array::from_fn(|_| AtomicU64::new(0)),
                }
            }),
            head: AtomicUsize::new(start),
            tail: AtomicUsize::new(start),
        }
    }
    pub(super) fn push(&self, words: [u64; WORDS]) -> bool {
        self.push_with(|| words)
    }
    /// Reserve before preparing event randomness. The infallible producer must
    /// publish an inert packet if validation of injected randomness fails.
    pub(super) fn push_with(&self, prepare: impl FnOnce() -> [u64; WORDS]) -> bool {
        // Bounded CAS attempts. A stalled producer cannot make the callback wait.
        for _ in 0..CAP {
            let at = self.tail.load(Ordering::Relaxed);
            let slot = &self.slots[at % CAP];
            let seq = slot.sequence.load(Ordering::Acquire);
            let diff = seq.wrapping_sub(at) as isize;
            if diff < 0 {
                return false;
            }
            if diff != 0 {
                continue;
            }
            if self
                .tail
                .compare_exchange_weak(at, at.wrapping_add(1), Ordering::Relaxed, Ordering::Relaxed)
                .is_err()
            {
                continue;
            }
            for (p, w) in slot.words.iter().zip(prepare()) {
                p.store(w, Ordering::Relaxed);
            }
            slot.sequence.store(at.wrapping_add(1), Ordering::Release);
            return true;
        }
        false
    }
    pub(super) fn pop(&self) -> Option<[u64; WORDS]> {
        let at = self.head.load(Ordering::Relaxed);
        let slot = &self.slots[at % CAP];
        if slot.sequence.load(Ordering::Acquire) != at.wrapping_add(1) {
            return None;
        }
        let out = slot.words.each_ref().map(|v| v.load(Ordering::Relaxed));
        slot.sequence.store(at.wrapping_add(CAP), Ordering::Release);
        self.head.store(at.wrapping_add(1), Ordering::Relaxed);
        Some(out)
    }
}
pub(super) struct Shared {
    queue: Queue,
    state: AtomicU32,
    epoch: AtomicU64,
    full: AtomicU64,
    stale: AtomicU64,
    duplicate: AtomicU64,
    ducked: AtomicU64,
    duck_guard: AtomicU64,
    clock_frames: AtomicU64,
}
impl Shared {
    /// The crash producer reserves this same ordered queue before recipe RNG.
    /// Its closure always publishes a command, including inert rejection packets.
    pub(in crate::audio) fn source_crash_with(
        &self,
        prepare: impl FnOnce() -> [u64; WORDS],
    ) -> bool {
        let queued = self.queue.push_with(prepare);
        if !queued {
            self.full.fetch_add(1, Ordering::Relaxed);
        }
        queued
    }
    fn new() -> Self {
        Self {
            queue: Queue::new(),
            state: AtomicU32::new(ON),
            epoch: AtomicU64::new(0),
            full: AtomicU64::new(0),
            stale: AtomicU64::new(0),
            duplicate: AtomicU64::new(0),
            ducked: AtomicU64::new(0),
            duck_guard: AtomicU64::new(0),
            clock_frames: AtomicU64::new(0),
        }
    }
    fn command(&self, w: [u64; WORDS]) -> Submit {
        if self.queue.push(w) {
            Submit::Queued
        } else {
            self.full.fetch_add(1, Ordering::Relaxed);
            Submit::Full
        }
    }
    pub fn bangs_city(&self, bangs: f32, city: f32, anc: bool) -> Submit {
        if !bangs.is_finite()
            || !city.is_finite()
            || !(0.0..=2.0).contains(&bangs)
            || !(0.0..=2.0).contains(&city)
        {
            return Submit::Invalid;
        }
        let mut w = [0; WORDS];
        w[0] = 5;
        w[1] = u64::from(anc);
        w[2] = f64::from(bangs).to_bits();
        w[3] = f64::from(city).to_bits();
        self.command(w)
    }
}
pub struct Control {
    pub(super) shared: Arc<Shared>,
    _shelves: Arc<Shelves>,
    epoch: u64,
    last_duck: Option<u64>,
}
impl Control {
    /// Queue one source master toggle without a separate quiet/update command.
    /// Does not change authoritative producer flags. The host subsequently calls
    /// source_state, even on Full; a rejected automation is never retried there.
    pub fn source_on(&self, on: bool) -> Submit {
        let mut w = [0; WORDS];
        w[0] = 11;
        w[1] = u64::from(on);
        self.shared.command(w)
    }
    /// Host context observation only: preserve quiet and legacy pause, and do
    /// not replay master/quiet automation. Never called by the sample callback.
    pub fn source_state(&self, gate: Gate) {
        let state = (u32::from(gate.running) * RUN)
            | (u32::from(gate.on) * ON)
            | (u32::from(gate.playing) * PLAYING);
        self.shared
            .state
            .try_update(Ordering::AcqRel, Ordering::Relaxed, |s| {
                Some(state | (s & (QUIET | PAUSED)))
            })
            .unwrap();
    }
    /// Actual software context time, published after each completed 128-frame
    /// quantum. Held polls do not catch an old publication up on the next call.
    pub fn clock_frames(&self) -> u64 {
        self.shared.clock_frames.load(Ordering::Relaxed)
    }
    pub fn new() -> (Self, Processor) {
        Self::with_settings(Volumes::default(), false, true)
            .expect("source fresh settings are valid")
    }
    /// Source constructor values, before starting an audible graph, not automation.
    pub fn with_settings(
        volumes: Volumes,
        anc: bool,
        on: bool,
    ) -> Result<(Self, Processor), Submit> {
        if !volumes.valid() {
            return Err(Submit::Invalid);
        }
        let shared = Arc::new(Shared::new());
        shared
            .state
            .store(if on { ON } else { 0 }, Ordering::Relaxed);
        let shelves = Arc::new(Shelves::new());
        let mut p = Processor::new(shared.clone(), shelves.clone());
        p.volumes = volumes.0.map(f64::from);
        p.anc = anc;
        p.was_on = on;
        p.master = Envelope::new(if on { 0.8 } else { 0.0 });
        p.shelf = Envelope::new(if anc { -22.0 } else { 0.0 });
        for bus in ALL {
            p.bus[bus as usize] =
                Envelope::new(p.volumes[bus as usize] * if anc && bus.noisy() { 0.5 } else { 1.0 });
        }
        Ok((
            Self {
                shared,
                _shelves: shelves,
                epoch: 0,
                last_duck: None,
            },
            p,
        ))
    }
    pub fn set_state(&self, gate: Gate, quiet: bool) {
        let mut state = if gate.running { RUN } else { 0 };
        if gate.playing {
            state |= PLAYING;
        }
        if gate.on {
            state |= ON
        }
        if quiet {
            state |= QUIET
        }
        let old = self
            .shared
            .state
            .try_update(Ordering::AcqRel, Ordering::Relaxed, |s| {
                Some(state | (s & PAUSED))
            })
            .unwrap();
        if (old & ON != 0) != gate.on {
            let mut w = [0; WORDS];
            w[0] = 7;
            w[1] = u64::from(gate.on);
            self.shared.command(w);
        }
        if state & RUN != 0 && state & ON != 0 && old & PAUSED == 0 {
            let mut w = [0; WORDS];
            w[0] = 8;
            w[1] = u64::from(quiet);
            self.shared.command(w);
        }
    }
    pub fn set_paused(&self, on: bool) {
        if on {
            self.shared.state.fetch_or(PAUSED, Ordering::AcqRel);
        } else {
            self.shared.state.fetch_and(!PAUSED, Ordering::AcqRel);
        }
    }
    pub fn begin_epoch(&mut self, epoch: u64) {
        if epoch != self.epoch {
            self.epoch = epoch;
            self.last_duck = None;
            self.shared.epoch.store(epoch, Ordering::Release);
        }
    }
    pub fn volume(&self, bus: Bus, value: f32) -> Submit {
        if !value.is_finite() || !(0.0..=2.0).contains(&value) {
            return Submit::Invalid;
        }
        let mut w = [0; WORDS];
        w[0] = 1;
        w[1] = bus as u64;
        w[2] = f64::from(value).to_bits();
        self.shared.command(w)
    }
    /// Actual active Sound.update Traffic-bus target, before passing selection.
    /// This ordered operation is separate from the passing snapshot queue.
    pub fn traffic_environment(&self, aloft: f64) -> Submit {
        if !aloft.is_finite() || !(0.0..=1.0).contains(&aloft) {
            return Submit::Invalid;
        }
        let state = self.shared.state.load(Ordering::Acquire);
        if state & (RUN | ON | PAUSED) != (RUN | ON) {
            return Submit::Held;
        }
        let mut w = [0; WORDS];
        w[0] = 9;
        w[1] = aloft.to_bits();
        self.shared.command(w)
    }
    /// Actual Sound.update Trams target; the host orders this before Traffic
    /// environment and voice selection. Separate queue from tram snapshots.
    pub fn tram_environment(&self, aloft: f64) -> Submit {
        if !aloft.is_finite() || !(0.0..=1.0).contains(&aloft) {
            return Submit::Invalid;
        }
        let state = self.shared.state.load(Ordering::Acquire);
        if state & (RUN | ON | PAUSED) != (RUN | ON) {
            return Submit::Held;
        }
        let mut w = [0; WORDS];
        w[0] = 12;
        w[1] = aloft.to_bits();
        self.shared.command(w)
    }
    pub fn anc(&self, on: bool) -> Submit {
        let mut w = [0; WORDS];
        w[0] = 2;
        w[1] = u64::from(on);
        self.shared.command(w)
    }
    /// Bulk application invokes changed volumes in source bus order, then ANC.
    /// Use volume()/anc() when exact individual UI command ordering is required.
    pub fn settings(&self, volumes: Volumes, anc: bool) -> Submit {
        if !volumes.valid() {
            return Submit::Invalid;
        }
        let mut w = [0; WORDS];
        w[0] = 3;
        w[1] = u64::from(anc);
        for (out, v) in w[2..11].iter_mut().zip(volumes.0) {
            *out = f64::from(v).to_bits();
        }
        self.shared.command(w)
    }
    pub fn foreground(&self, engine: f32, tyres: f32, anc: bool) -> Submit {
        if !engine.is_finite()
            || !tyres.is_finite()
            || !(0.0..=2.0).contains(&engine)
            || !(0.0..=2.0).contains(&tyres)
        {
            return Submit::Invalid;
        }
        let mut w = [0; WORDS];
        w[0] = 6;
        w[1] = u64::from(anc);
        w[2] = f64::from(engine).to_bits();
        w[3] = f64::from(tyres).to_bits();
        self.shared.command(w)
    }
    /// Only after a real source crash passes its own range/cooldown/voice gates.
    /// dip=m.duck*loud, not last_impact or a new movement/collision producer.
    pub fn duck(&mut self, stamp: EventStamp, dip: f64) -> Submit {
        if stamp.epoch != self.epoch {
            self.shared.stale.fetch_add(1, Ordering::Relaxed);
            return Submit::StaleEpoch;
        }
        if self.last_duck.is_some_and(|s| stamp.sequence <= s) {
            self.shared.duplicate.fetch_add(1, Ordering::Relaxed);
            return Submit::Duplicate;
        }
        self.last_duck = Some(stamp.sequence);
        if !dip.is_finite() || !(0.0..=1.0).contains(&dip) {
            return Submit::Invalid;
        }
        let state = self.shared.state.load(Ordering::Acquire);
        if state & RUN == 0 || state & ON == 0 || state & PAUSED != 0 || state & PLAYING == 0 {
            return Submit::Held;
        }
        let mut w = [0; WORDS];
        w[0] = 4;
        w[1] = stamp.epoch;
        w[2] = stamp.sequence;
        w[3] = dip.to_bits();
        self.shared.command(w)
    }
    pub fn stats(&self) -> Stats {
        let s = &self.shared;
        Stats {
            queue_full: s.full.load(Ordering::Relaxed),
            stale: s.stale.load(Ordering::Relaxed),
            duplicate: s.duplicate.load(Ordering::Relaxed),
            ducked: s.ducked.load(Ordering::Relaxed),
            duck_guard: s.duck_guard.load(Ordering::Relaxed),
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
    fn target(&mut self, target: f64, tau: f64) {
        self.target = target as f32 as f64;
        self.alpha = 1.0 - (-1.0 / (tau * RATE)).exp();
    }
    fn sample(&mut self) -> f64 {
        let v = self.value;
        self.value += (self.target - self.value) * self.alpha;
        v
    }
}
#[derive(Clone, Copy)]
struct Coeff {
    b: [f64; 3],
    a: [f64; 2],
}
impl Coeff {
    fn shelf(db: f64) -> Self {
        let a = 10.0f64.powf(db / 40.0);
        let w = 2.0 * std::f64::consts::PI * 500.0 / RATE;
        let (sin, cos) = w.sin_cos();
        let beta = 2.0 * a.sqrt() * sin / std::f64::consts::SQRT_2;
        let den = (a + 1.0) + (a - 1.0) * cos + beta;
        Self {
            b: [
                a * ((a + 1.0) - (a - 1.0) * cos + beta) / den,
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos) / den,
                a * ((a + 1.0) - (a - 1.0) * cos - beta) / den,
            ],
            a: [
                -2.0 * ((a - 1.0) + (a + 1.0) * cos) / den,
                ((a + 1.0) + (a - 1.0) * cos - beta) / den,
            ],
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
struct Shelves {
    table: Vec<Coeff>,
}
impl Shelves {
    fn new() -> Self {
        Self {
            table: (0..=1024)
                .map(|i| Coeff::shelf(-22.0 + 22.0 * i as f64 / 1024.0))
                .collect(),
        }
    }
    fn at(&self, db: f64) -> Coeff {
        let p = ((db + 22.0) / 22.0 * 1024.0).clamp(0.0, 1024.0);
        let i = (p as usize).min(1023);
        let k = p - i as f64;
        let a = self.table[i];
        let b = self.table[i + 1];
        Coeff {
            b: std::array::from_fn(|j| a.b[j] * (1.0 - k) + b.b[j] * k),
            a: std::array::from_fn(|j| a.a[j] * (1.0 - k) + b.a[j] * k),
        }
    }
}
pub(super) struct Processor {
    shared: Arc<Shared>,
    shelves: Arc<Shelves>,
    volumes: [f64; 9],
    anc: bool,
    bus: [Envelope; 9],
    shelf: Envelope,
    filters: [[Filter; 2]; 9],
    duck: Envelope,
    recover: Option<u64>,
    master: Envelope,
    was_on: bool,
    callback: usize,
    held: bool,
    pub frames: u64,
    compressor: Compressor,
    crashes: Option<super::crash::transport::Dsp>,
}
impl Processor {
    pub(in crate::audio) fn with_crashes(mut self, crashes: super::crash::transport::Dsp) -> Self {
        self.crashes = Some(crashes);
        self
    }
    fn new(shared: Arc<Shared>, shelves: Arc<Shelves>) -> Self {
        Self {
            shared,
            shelves,
            volumes: [1.0; 9],
            anc: false,
            bus: [Envelope::new(1.0); 9],
            shelf: Envelope::new(0.0),
            filters: [[Filter::default(); 2]; 9],
            duck: Envelope::new(1.0),
            recover: None,
            master: Envelope::new(0.8),
            was_on: true,
            callback: 0,
            held: true,
            frames: 0,
            compressor: Compressor::new(),
            crashes: None,
        }
    }
    fn volume(&mut self, bus: Bus, v: f64) {
        self.volumes[bus as usize] = v;
        self.bus[bus as usize].target(v * if self.anc && bus.noisy() { 0.5 } else { 1.0 }, 0.05);
    }
    fn anc(&mut self, on: bool) {
        self.anc = on;
        for bus in ALL {
            if bus.noisy() {
                self.bus[bus as usize]
                    .target(self.volumes[bus as usize] * if on { 0.5 } else { 1.0 }, 0.4);
            }
        }
        self.shelf.target(if on { -22.0 } else { 0.0 }, 0.4);
    }
    fn apply(&mut self, w: [u64; WORDS]) {
        match w[0] {
            12 => {
                let level = self.volumes[Bus::Trams as usize] * if self.anc { 0.5 } else { 1.0 };
                self.bus[Bus::Trams as usize]
                    .target(level * (1.0 - 0.9 * f64::from_bits(w[1])), 0.5);
            }
            11 => {
                let on = w[1] != 0;
                self.master.target(if on { 0.8 } else { 0.0 }, 0.05);
                self.was_on = on;
            }
            10 => {
                self.crashes
                    .as_mut()
                    .expect("crash transport attaches before publication")
                    .activate(w[1] as usize, self.frames);
                let dip = f64::from_bits(w[2]);
                let current = self.duck.value as f32 as f64;
                if dip > 0.02 && 1.0 - current < dip {
                    self.duck.value = current;
                    self.duck.target(1.0 - dip, 0.03);
                    self.recover = Some(
                        (((f64::from_bits(w[3]) + 0.25) * RATE).round() as u64).max(self.frames),
                    );
                    self.shared.ducked.fetch_add(1, Ordering::Relaxed);
                } else {
                    self.shared.duck_guard.fetch_add(1, Ordering::Relaxed);
                }
            }
            9 => {
                let level = self.volumes[Bus::Traffic as usize] * if self.anc { 0.5 } else { 1.0 };
                self.bus[Bus::Traffic as usize]
                    .target(level * (1.0 - 0.9 * f64::from_bits(w[1])), 0.5);
            }
            7 => {
                let on = w[1] != 0;
                self.master.target(if on { 0.8 } else { 0.0 }, 0.05);
                self.was_on = on;
            }
            8 => {
                self.master.target(if w[1] != 0 { 0.0 } else { 0.8 }, 0.2);
                self.was_on = true;
            }
            1 => {
                if let Some(&bus) = ALL.get(w[1] as usize) {
                    self.volume(bus, f64::from_bits(w[2]));
                }
            }
            2 => self.anc(w[1] != 0),
            3 => {
                for bus in ALL {
                    let v = f64::from_bits(w[2 + bus as usize]);
                    if v != self.volumes[bus as usize] {
                        self.volume(bus, v);
                    }
                }
                if self.anc != (w[1] != 0) {
                    self.anc(w[1] != 0);
                }
            }
            5 | 6 => {
                let buses = if w[0] == 5 {
                    [Bus::Bangs, Bus::City]
                } else {
                    [Bus::Engine, Bus::Tyres]
                };
                for (i, bus) in buses.into_iter().enumerate() {
                    self.volume(bus, f64::from_bits(w[2 + i]));
                }
                if self.anc != (w[1] != 0) {
                    self.anc(w[1] != 0);
                }
            }
            4 => {
                if w[1] != self.shared.epoch.load(Ordering::Acquire) {
                    self.shared.stale.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                // Admission was synchronous at the source event call. A later
                // context hold/mute cannot cancel already admitted automation.
                let dip = f64::from_bits(w[3]);
                let current = self.duck.value as f32 as f64;
                if dip > 0.02 && 1.0 - current < dip {
                    self.duck.value = current;
                    self.duck.target(1.0 - dip, 0.03);
                    self.recover = Some(self.frames + (RATE * 0.25) as u64);
                    self.shared.ducked.fetch_add(1, Ordering::Relaxed);
                } else {
                    self.shared.duck_guard.fetch_add(1, Ordering::Relaxed);
                }
            }
            _ => {}
        }
    }
    pub fn running(&self) -> bool {
        let s = self.shared.state.load(Ordering::Acquire);
        s & RUN != 0 && s & PAUSED == 0
    }
    pub fn frame(&mut self, mut inputs: BusFrame) -> [f32; 2] {
        let running = self.running();
        if running && self.held {
            self.callback = 0;
        }
        self.held = !running;
        if self.callback == 0 {
            for _ in 0..CAP {
                let Some(w) = self.shared.queue.pop() else {
                    break;
                };
                self.apply(w);
            }
        }
        self.callback = (self.callback + 1) % 128;
        if !running {
            return [0.0; 2];
        }
        let crashes = self
            .crashes
            .as_mut()
            .map_or([0.0; 2], |c| c.frame(self.frames));
        for ch in 0..2 {
            inputs[Bus::Bangs as usize][ch] += crashes[ch];
        }
        // Host ON/QUIET flags control source admission, not automation. Only
        // ordered source commands 7/8/11 may retarget master; inferring from
        // flags here could retry a Full command or undo a newer queued toggle.
        if self.recover == Some(self.frames) {
            self.duck.target(1.0, 0.4);
            self.recover = None;
        }
        let duck = self.duck.sample();
        let shelf = self.shelves.at(self.shelf.sample());
        let mut output = [0.0f64; 2];
        for bus in ALL {
            let gain = self.bus[bus as usize].sample();
            for (channel, sum) in output.iter_mut().enumerate() {
                let x = f64::from(inputs[bus as usize][channel]) * gain;
                let x = if bus.noisy() {
                    self.filters[bus as usize][channel].sample(x, shelf)
                } else {
                    x
                };
                *sum += x * if bus.ducked() { duck } else { 1.0 };
            }
        }
        let master = self.master.sample();
        self.frames = self.frames.wrapping_add(1);
        if self.callback == 0 {
            self.shared
                .clock_frames
                .store(self.frames, Ordering::Relaxed);
        }
        self.compressor.frame(output.map(|v| (v * master) as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    #[test]
    fn published_clock_completes_quantum_and_freezes_under_hold_but_advances_muted() {
        let (c, mut p) = Control::new();
        let gate = |running, on| Gate {
            running,
            on,
            playing: true,
        };
        c.source_state(gate(true, true));
        assert_eq!(c.clock_frames(), 0);
        for _ in 0..127 {
            p.frame([[0.; 2]; 9]);
        }
        assert_eq!(c.clock_frames(), 0);
        p.frame([[0.; 2]; 9]);
        assert_eq!(c.clock_frames(), 128);
        c.source_state(gate(false, true));
        for _ in 0..257 {
            assert_eq!(p.frame([[0.; 2]; 9]), [0.; 2]);
            assert_eq!(c.clock_frames(), 128);
        }
        assert_eq!(p.frames, 128);
        c.source_state(gate(true, false));
        for _ in 0..127 {
            p.frame([[0.; 2]; 9]);
            assert_eq!(c.clock_frames(), 128);
        }
        p.frame([[0.; 2]; 9]);
        assert_eq!(c.clock_frames(), 256);
        c.source_state(gate(true, true));
        for _ in 0..128 {
            p.frame([[0.; 2]; 9]);
        }
        assert_eq!(c.clock_frames(), 384);
    }
    #[test]
    fn source_toggle_and_host_sync_never_replay_automation_or_write_flags_backwards() {
        let (mut c, mut p) = Control::new();
        c.begin_epoch(74);
        let held = Gate {
            running: false,
            on: true,
            playing: false,
        };
        c.set_state(held, true);
        p.frame([[0.; 2]; 9]); // establish existing quiet while held
        assert_eq!(p.frames, 0);
        assert_eq!(c.source_on(false), Submit::Queued);
        c.source_state(Gate { on: false, ..held });
        assert_eq!(c.source_on(true), Submit::Queued);
        c.source_state(held);
        assert_eq!(c.source_on(false), Submit::Queued);
        c.source_state(Gate { on: false, ..held });
        // No queued master callback is allowed to overwrite this newer host
        // observation. State synchronization itself adds no command.
        c.source_state(Gate { on: true, ..held });
        let before = c.shared.state.load(Ordering::Acquire);
        assert_eq!(before, ON | QUIET);
        assert_eq!(c.shared.epoch.load(Ordering::Acquire), 74);
        for _ in 0..128 {
            p.frame([[0.; 2]; 9]);
        }
        assert_eq!(c.shared.state.load(Ordering::Acquire), before);
        assert_eq!(p.master.target, 0.);
        assert_eq!(p.master.alpha, 1. - (-1. / (0.05 * RATE)).exp());
        assert_eq!(p.frames, 0);
        assert!(c.shared.queue.pop().is_none());
        // Sync is not Sound.update: quiet remains true but a successful toggle
        // can target .8 until a real later source update targets quiet again.
        assert_eq!(c.source_on(true), Submit::Queued);
        c.source_state(Gate {
            running: true,
            on: true,
            playing: false,
        });
        p.frame([[0.; 2]; 9]);
        assert_eq!(p.master.target, f64::from(0.8f32));
        assert_eq!(p.master.alpha, 1. - (-1. / (0.05 * RATE)).exp());
        assert_eq!(c.shared.state.load(Ordering::Acquire), RUN | ON | QUIET);
        c.set_state(
            Gate {
                running: true,
                on: true,
                playing: false,
            },
            true,
        );
        for _ in 0..128 {
            p.frame([[0.; 2]; 9]);
        }
        assert_eq!(p.master.target, 0.);
        assert_eq!(p.master.alpha, 1. - (-1. / (0.2 * RATE)).exp());
        assert_eq!(c.shared.epoch.load(Ordering::Acquire), 74);
    }
    #[test]
    fn full_toggle_is_not_retried_by_immediate_gate_sync_or_on_flag_fallback() {
        let (c, mut p) = Control::with_settings(Volumes::default(), false, false).unwrap();
        for _ in 0..CAP {
            assert_eq!(c.volume(Bus::Engine, 1.), Submit::Queued);
        }
        assert_eq!(c.source_on(true), Submit::Full);
        let gate = Gate {
            running: true,
            on: true,
            playing: true,
        };
        c.source_state(gate);
        p.frame([[0.; 2]; 9]);
        assert_eq!(p.master.target, 0.);
        assert_eq!(p.master.value, 0.);
        assert_eq!(p.frames, 1);
        c.source_state(gate);
        assert!(c.shared.queue.pop().is_none());
        for _ in 0..256 {
            p.frame([[0.; 2]; 9]);
        }
        assert_eq!(p.master.value, 0.);
        assert_eq!(c.stats().queue_full, 1);
        // An actual later Sound.update is a distinct source operation, not an
        // automatic retry hidden in the preference receipt or synchronization.
        c.set_state(gate, false);
        for _ in 0..128 {
            p.frame([[0.; 2]; 9]);
        }
        assert_eq!(p.master.target, f64::from(0.8f32));
        assert_eq!(p.master.alpha, 1. - (-1. / (0.2 * RATE)).exp());
        super::super::oneshot::audit_allocations(|| {
            for i in 0..1024 {
                let on = i % 2 == 0;
                assert_eq!(c.source_on(on), Submit::Queued);
                c.source_state(Gate { on, ..gate });
                for _ in 0..128 {
                    p.frame([[0.; 2]; 9]);
                }
            }
        });
    }
    #[test]
    fn actual_source_live_preference_parameter_targets_match_ordered_mixer_commands() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/native-audio-preferences.json"
        ))
        .unwrap();
        for case in fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["context"].is_string())
        {
            let initial = &case["initial"];
            let volumes = Volumes(std::array::from_fn(|i| {
                initial["volumes"][sop_app::persistence::preferences::BUSES[i].as_str()]
                    .as_f64()
                    .unwrap() as f32
            }));
            let (c, mut p) = Control::with_settings(
                volumes,
                initial["anc"].as_bool().unwrap(),
                initial["on"].as_bool().unwrap(),
            )
            .unwrap();
            for step in case["steps"].as_array().unwrap() {
                let e = &step["edit"];
                match e["op"].as_str().unwrap() {
                    "toggle" => {
                        assert_eq!(
                            c.source_on(step["state"]["on"].as_bool().unwrap()),
                            Submit::Queued
                        );
                    }
                    "anc" => {
                        assert_eq!(c.anc(e["value"].as_bool().unwrap()), Submit::Queued);
                    }
                    "volume" => {
                        let i = sop_app::persistence::preferences::BUSES
                            .iter()
                            .position(|b| b.as_str() == e["bus"].as_str().unwrap())
                            .unwrap();
                        assert_eq!(
                            c.volume(
                                ALL[i],
                                step["state"]["volumes"][e["bus"].as_str().unwrap()]
                                    .as_f64()
                                    .unwrap() as f32
                            ),
                            Submit::Queued
                        );
                    }
                    "radio" => {}
                    _ => unreachable!(),
                }
                while let Some(w) = c.shared.queue.pop() {
                    p.apply(w);
                }
                for effect in step["effects"].as_array().unwrap() {
                    let Some(node) = effect["node"].as_str() else {
                        continue;
                    };
                    let env = if node == "master" {
                        p.master
                    } else if node.starts_with("shelf:") {
                        p.shelf
                    } else {
                        p.bus[sop_app::persistence::preferences::BUSES
                            .iter()
                            .position(|b| b.as_str() == node)
                            .unwrap()]
                    };
                    assert!(
                        (env.target - effect["value"].as_f64().unwrap()).abs() < 2e-7,
                        "{node} {effect}"
                    );
                    assert_eq!(
                        env.alpha,
                        1. - (-1. / (effect["tau"].as_f64().unwrap() * RATE)).exp()
                    );
                }
            }
        }
    }
    #[test]
    fn already_admitted_duck_survives_later_hold_and_mute() {
        let (mut c, mut p) = Control::new();
        let gate = Gate {
            running: true,
            on: true,
            playing: true,
        };
        c.set_state(gate, false);
        assert_eq!(
            c.duck(
                EventStamp {
                    epoch: 0,
                    sequence: 0
                },
                0.8
            ),
            Submit::Queued
        );
        c.set_state(
            Gate {
                running: false,
                ..gate
            },
            false,
        );
        super::super::oneshot::audit_allocations(|| {
            for _ in 0..129 {
                assert_eq!(p.frame([[0.1; 2]; 9]), [0.0; 2]);
            }
            assert_eq!(p.frames, 0);
            assert_eq!(c.stats().ducked, 1);
            assert_eq!(p.duck.value, 1.0);
            c.set_state(Gate { on: false, ..gate }, false);
            for _ in 0..1024 {
                p.frame([[0.1; 2]; 9]);
            }
        });
        assert!(p.duck.value < 0.6);
        assert_eq!(c.stats().ducked, 1);
        assert_eq!(c.stats().stale, 0);
    }
    #[test]
    fn source_shared_graph() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../../../tests/fixtures/mixer.json")).unwrap();
        let probe = std::env::var_os("SOP_MIXER_PROBE_DIR").map(std::path::PathBuf::from);
        if let Some(p) = &probe {
            std::fs::create_dir_all(p).unwrap();
        }
        let mut worst = 0.0f64;
        for c in fixture["cases"].as_array().unwrap() {
            if c["bus"].as_i64() == Some(-2) {
                continue;
            } // Voice composition is tested through the actual callback.
            let initial = &c["initial"];
            let volumes = initial["volumes"]
                .as_array()
                .map_or(Volumes::default(), |v| {
                    Volumes(std::array::from_fn(|i| v[i].as_f64().unwrap() as f32))
                });
            let (_owner, mut p) = Control::with_settings(
                volumes,
                initial["anc"].as_bool().unwrap_or(false),
                initial["on"].as_bool().unwrap_or(true),
            )
            .unwrap();
            p.shared.state.fetch_or(RUN, Ordering::Relaxed);
            let count = c["length"].as_u64().unwrap() as usize;
            let bus = c["bus"].as_i64().unwrap();
            let events = c["events"].as_array().unwrap();
            let mut event = 0;
            let mut output = Vec::with_capacity(count * 2);
            for i in 0..count {
                while event < events.len() && events[event]["frame"].as_u64() == Some(i as u64) {
                    let e = &events[event];
                    let mut w = [0; WORDS];
                    match e["kind"].as_str().unwrap() {
                        "volume" => {
                            w[0] = 1;
                            w[1] = e["bus"].as_u64().unwrap();
                            w[2] = e["value"].as_f64().unwrap().to_bits();
                        }
                        "anc" => {
                            w[0] = 2;
                            w[1] = u64::from(e["on"].as_bool().unwrap());
                        }
                        "duck" => {
                            w[0] = 4;
                            w[3] = e["value"].as_f64().unwrap().to_bits();
                        }
                        "toggle" => {
                            w[0] = 7;
                            w[1] = u64::from(!p.was_on);
                            p.shared.state.fetch_xor(ON, Ordering::Relaxed);
                        }
                        "quiet" => {
                            w[0] = 8;
                            let on = e["on"].as_bool().unwrap();
                            w[1] = u64::from(on);
                            if on {
                                p.shared.state.fetch_or(QUIET, Ordering::Relaxed);
                            } else {
                                p.shared.state.fetch_and(!QUIET, Ordering::Relaxed);
                            }
                        }
                        _ => panic!(),
                    }
                    p.apply(w);
                    event += 1;
                }
                let input = std::array::from_fn(|b| {
                    std::array::from_fn(|ch| {
                        if bus == -1 || bus == b as i64 {
                            (0.09
                                * (2.0
                                    * std::f64::consts::PI
                                    * (80 + b * 117 + ch * 31) as f64
                                    * i as f64
                                    / RATE)
                                    .sin()
                                + 0.015
                                    * (2.0 * std::f64::consts::PI * (21 + b * 7) as f64 * i as f64
                                        / RATE)
                                        .cos()) as f32
                        } else {
                            0.0
                        }
                    })
                });
                output.extend(p.frame(input));
            }
            for sample in c["samples"].as_array().unwrap() {
                let i = sample["frame"].as_u64().unwrap() as usize;
                for ch in 0..2 {
                    let expected = sample["output"][ch].as_f64().unwrap();
                    worst = worst.max((f64::from(output[i * 2 + ch]) - expected).abs());
                }
            }
            if let Some(path) = &probe {
                let bytes: Vec<u8> = output.iter().flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(
                    path.join(format!("native-{}.f32", c["name"].as_str().unwrap())),
                    bytes,
                )
                .unwrap();
            }
        }
        eprintln!("shared mixer sparse maxabs={worst}");
        assert!(worst < 0.003, "source shared graph drift: {worst}");
    }
    #[test]
    fn command_slots_are_bounded_wrapping_and_multi_producer() {
        let q = Queue::at(usize::MAX - 31);
        for i in 0..CAP {
            let mut w = [0; WORDS];
            w[0] = i as u64;
            assert!(q.push(w));
        }
        assert!(!q.push([0; WORDS]));
        for i in 0..CAP {
            assert_eq!(q.pop().unwrap()[0], i as u64);
        }
        assert!(q.pop().is_none());
        let q = Arc::new(Queue::new());
        let mut threads = Vec::new();
        for id in 0..4 {
            let q = q.clone();
            threads.push(std::thread::spawn(move || {
                for n in 0..2000 {
                    let mut w = [0; WORDS];
                    w[0] = id;
                    w[1] = n;
                    w[2] = id ^ n;
                    while !q.push(w) {
                        std::thread::yield_now();
                    }
                }
            }));
        }
        let mut next = [0; 4];
        for _ in 0..8000 {
            let w = loop {
                if let Some(w) = q.pop() {
                    break w;
                }
                std::thread::yield_now();
            };
            assert_eq!(w[1], next[w[0] as usize]);
            assert_eq!(w[2], w[0] ^ w[1]);
            next[w[0] as usize] += 1;
        }
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(next, [2000; 4]);
        assert!(q.pop().is_none());
    }
    #[test]
    fn lifecycle_and_callback_have_no_allocation_or_drop() {
        let (mut c, mut p) = Control::new();
        let gate = Gate {
            running: true,
            on: true,
            playing: true,
        };
        c.set_state(gate, false);
        c.begin_epoch(2);
        assert_eq!(
            c.duck(
                EventStamp {
                    epoch: 1,
                    sequence: 1
                },
                0.8
            ),
            Submit::StaleEpoch
        );
        assert_eq!(
            c.duck(
                EventStamp {
                    epoch: 2,
                    sequence: 1
                },
                0.8
            ),
            Submit::Queued
        );
        assert_eq!(
            c.duck(
                EventStamp {
                    epoch: 2,
                    sequence: 1
                },
                0.9
            ),
            Submit::Duplicate
        );
        super::super::oneshot::audit_allocations(|| {
            for _ in 0..2048 {
                assert!(p.frame([[0.1; 2]; 9]).iter().all(|v| v.is_finite()));
            }
            c.set_paused(true);
            for _ in 0..128 {
                assert_eq!(p.frame([[0.1; 2]; 9]), [0.0; 2]);
            }
            c.set_paused(false);
            c.set_state(Gate { on: false, ..gate }, false);
            for _ in 0..44100 {
                p.frame([[0.0; 2]; 9]);
            }
        });
        assert_eq!(c.stats().ducked, 1);
        assert!(p.master.value < 1e-8);
        c.set_state(gate, false);
        assert_eq!(
            c.duck(
                EventStamp {
                    epoch: 2,
                    sequence: 2
                },
                0.8
            ),
            Submit::Queued
        );
        c.begin_epoch(3);
        for _ in 0..128 {
            p.frame([[0.0; 2]; 9]);
        }
        assert_eq!(c.stats().ducked, 1);
        assert_eq!(c.stats().stale, 2);
    }
}
