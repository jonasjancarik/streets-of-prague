//! One-context immutable bank and safe bounded numeric SPSC batches. All native
//! resource admission precedes external clock/RNG calls and source state commit.
use super::{
    controller::{
        Effects, Error, Frame, MAX_OPS, MAX_SHOTS, Model, Op, Plan, Sample, Selection, VOICES,
    },
    recordings::{Bank, NAMES, RATE},
};
use sop_app::sound::Gate;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering},
};
pub const CAPACITY: usize = 4;
pub const SHOTS: usize = 256;
const WIDTH: usize = 10;
const WORDS: usize = 2 + MAX_OPS * WIDTH;
pub(super) const RUN: u32 = 1;
const ON: u32 = 2;
struct Slot {
    words: [AtomicU64; WORDS],
}
pub(super) struct Queue {
    slots: [Slot; CAPACITY],
    head: AtomicUsize,
    tail: AtomicUsize,
}
fn words(op: Op) -> [u64; WIDTH] {
    let mut w = [0; WIDTH];
    match op {
        Op::Inert => {}
        Op::Release { slot, at } => {
            w[0] = 1;
            w[1] = slot as u64;
            w[2] = at;
        }
        Op::Place {
            slot,
            at,
            gain,
            pan,
        } => {
            w[0] = 2;
            w[1] = slot as u64;
            w[2] = at;
            w[3] = gain.to_bits();
            w[4] = pan.to_bits();
        }
        Op::Bed {
            slot,
            at,
            motor_rate,
            motor,
            roll_rate,
            roll,
            hum,
            squeal_rate,
            squeal,
        } => {
            w[0] = 3;
            w[1] = slot as u64;
            w[2] = at;
            for (i, v) in [motor_rate, motor, roll_rate, roll, hum, squeal_rate, squeal]
                .into_iter()
                .enumerate()
            {
                w[3 + i] = v.to_bits();
            }
        }
        Op::Play {
            slot,
            sample,
            at,
            gain,
            rate,
        } => {
            w[0] = 4;
            w[1] = slot as u64;
            w[2] = at.to_bits();
            w[3] = match sample {
                Sample::Recording(n) => n as u64,
                Sample::Clack => 9,
            };
            w[4] = gain.to_bits();
            w[5] = rate.to_bits();
        }
    }
    w
}
fn operation(w: [u64; WIDTH]) -> Op {
    let slot = w[1] as usize;
    let at = w[2];
    let f = |i| f64::from_bits(w[i]);
    match w[0] {
        1 => Op::Release { slot, at },
        2 => Op::Place {
            slot,
            at,
            gain: f(3),
            pan: f(4),
        },
        3 => Op::Bed {
            slot,
            at,
            motor_rate: f(3),
            motor: f(4),
            roll_rate: f(5),
            roll: f(6),
            hum: f(7),
            squeal_rate: f(8),
            squeal: f(9),
        },
        4 => Op::Play {
            slot,
            sample: if w[3] == 9 {
                Sample::Clack
            } else if let Some(name) = NAMES.get(w[3] as usize) {
                Sample::Recording(*name)
            } else {
                return Op::Inert;
            },
            at: f(2),
            gain: f(4),
            rate: f(5),
        },
        _ => Op::Inert,
    }
}
impl Queue {
    fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| Slot {
                words: std::array::from_fn(|_| AtomicU64::new(0)),
            }),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }
    fn available(&self) -> bool {
        self.tail
            .load(Ordering::Relaxed)
            .wrapping_sub(self.head.load(Ordering::Acquire))
            < CAPACITY
    }
    fn publish(&self, plan: &Plan) {
        // Only Control's exclusive producer can publish. After available(), the
        // consumer can only improve capacity, including during clock/RNG calls.
        debug_assert!(self.available());
        let tail = self.tail.load(Ordering::Relaxed);
        let slot = &self.slots[tail % CAPACITY];
        slot.words[0].store(plan.count as u64, Ordering::Relaxed);
        slot.words[1].store(plan.shots as u64, Ordering::Relaxed);
        for (i, op) in plan.ops[..plan.count].iter().copied().enumerate() {
            for (j, v) in words(op).into_iter().enumerate() {
                slot.words[2 + i * WIDTH + j].store(v, Ordering::Relaxed);
            }
        }
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
    }
    pub(super) fn pop(&self) -> Option<Plan> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        let slot = &self.slots[head % CAPACITY];
        let count = slot.words[0].load(Ordering::Relaxed) as usize;
        let mut p = Plan {
            count,
            shots: slot.words[1].load(Ordering::Relaxed) as usize,
            ..Plan::default()
        };
        for (i, op) in p.ops[..count].iter_mut().enumerate() {
            *op = operation(std::array::from_fn(|j| {
                slot.words[2 + i * WIDTH + j].load(Ordering::Relaxed)
            }));
        }
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(p)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub requested_frame: u64,
    pub offsets: [f64; 3],
}
pub(super) struct Attached {
    pub bank: Arc<Bank>,
    pub starts: [Start; VOICES],
}
pub(super) struct Shared {
    pub queue: Queue,
    pub attached: OnceLock<Attached>,
    pub clack: Arc<[f32]>,
    pub state: AtomicU32,
    pub wake: AtomicU64,
    pub desk: AtomicU32,
    pub key: AtomicU32,
    pub outstanding: AtomicUsize,
    pub retired: AtomicU64,
    full: AtomicU64,
    voice_full: AtomicU64,
    invalid: AtomicU64,
    attach_rejected: AtomicU64,
}
struct Reservation<'a> {
    shared: &'a Shared,
    count: usize,
    committed: bool,
}
impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        if !self.committed {
            self.shared
                .outstanding
                .fetch_sub(self.count, Ordering::AcqRel);
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued { heard: usize, shots: usize },
    Held,
    Rejected(Error),
}
#[derive(Clone, Copy, Debug)]
pub struct Stats {
    pub queue_full: u64,
    pub voice_full: u64,
    pub invalid: u64,
    pub attach_rejected: u64,
    pub outstanding: usize,
    pub retired: u64,
}
pub struct Control {
    pub(super) shared: Arc<Shared>,
    model: Model,
    last_clock: Option<u64>,
}
/// Only the actual source clack recipe can construct this context input.
pub struct PreparedClack {
    samples: Arc<[f32]>,
}
impl PreparedClack {
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
    pub fn pcm_bytes(&self) -> usize {
        self.samples.len() * 4
    }
}
fn emit_valid(op: Op) -> bool {
    match op {
        Op::Inert | Op::Release { .. } => true,
        Op::Place { gain, pan, .. } => [gain, pan]
            .into_iter()
            .all(|v| v.is_finite() && (v as f32).is_finite()),
        Op::Bed {
            motor_rate,
            motor,
            roll_rate,
            roll,
            hum,
            squeal_rate,
            squeal,
            ..
        } => [motor_rate, motor, roll_rate, roll, hum, squeal_rate, squeal]
            .into_iter()
            .all(|v| v.is_finite() && (v as f32).is_finite()),
        Op::Play { at, gain, rate, .. } => [at, gain, rate].into_iter().all(f64::is_finite),
    }
}
struct Probe {
    ops: usize,
    shots: usize,
}
impl Effects for Probe {
    fn clock(&mut self) -> Result<u64, Error> {
        Ok(0)
    }
    fn random(&mut self) -> Result<f64, Error> {
        Ok(0.)
    }
    fn emit(&mut self, op: Op) -> Result<(), Error> {
        if !emit_valid(op) {
            return Err(Error::Invalid);
        }
        self.ops += 1;
        self.shots += usize::from(matches!(op, Op::Play { .. }));
        if self.ops > MAX_OPS || self.shots > MAX_SHOTS {
            return Err(Error::Voices);
        }
        Ok(())
    }
}
struct Build<'a, C, R> {
    clock: &'a mut C,
    random: &'a mut R,
    last: Option<u64>,
    plan: Plan,
}
impl<C: FnMut() -> u64, R: FnMut() -> f64> Effects for Build<'_, C, R> {
    fn clock(&mut self) -> Result<u64, Error> {
        let at = (self.clock)();
        if self.last.is_some_and(|v| at < v) {
            return Err(Error::Clock);
        }
        self.last = Some(at);
        Ok(at)
    }
    fn random(&mut self) -> Result<f64, Error> {
        let r = (self.random)();
        if !(0.0..1.0).contains(&r) {
            return Err(Error::Random);
        }
        Ok(r)
    }
    fn emit(&mut self, op: Op) -> Result<(), Error> {
        if !emit_valid(op) {
            return Err(Error::Invalid);
        }
        if self.plan.count == MAX_OPS {
            return Err(Error::Voices);
        }
        self.plan.ops[self.plan.count] = op;
        self.plan.count += 1;
        self.plan.shots += usize::from(matches!(op, Op::Play { .. }));
        Ok(())
    }
}
impl Control {
    pub fn new(clack: PreparedClack) -> Result<(Self, super::dsp::Dsp), Error> {
        let clack = clack.samples;
        if clack.len() != 6615 || clack.iter().any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        let shared = Arc::new(Shared {
            queue: Queue::new(),
            attached: OnceLock::new(),
            clack,
            state: AtomicU32::new(0),
            wake: AtomicU64::new(0),
            desk: AtomicU32::new(0),
            key: AtomicU32::new(0),
            outstanding: AtomicUsize::new(0),
            retired: AtomicU64::new(0),
            full: AtomicU64::new(0),
            voice_full: AtomicU64::new(0),
            invalid: AtomicU64::new(0),
            attach_rejected: AtomicU64::new(0),
        });
        let dsp = super::dsp::Dsp::new(shared.clone());
        Ok((
            Self {
                shared,
                model: Model::default(),
                last_clock: None,
            },
            dsp,
        ))
    }
    pub fn ready(&self) -> bool {
        self.shared.attached.get().is_some()
    }
    pub fn retained_pcm_bytes(&self) -> usize {
        self.shared.clack.len() * 4 + self.shared.attached.get().map_or(0, |a| a.bank.pcm_bytes())
    }
    pub fn attach(
        &mut self,
        bank: Arc<Bank>,
        mut clock: impl FnMut() -> u64,
        mut random: impl FnMut() -> f64,
    ) -> Result<(), Error> {
        let result = (|| {
            if self.ready() {
                return Err(Error::AlreadyAttached);
            }
            let mut last = self.last_clock;
            let mut starts = [Start {
                requested_frame: 0,
                offsets: [0.; 3],
            }; VOICES];
            for start in &mut starts {
                let at = clock();
                if last.is_some_and(|v| at < v) {
                    return Err(Error::Clock);
                }
                last = Some(at);
                start.requested_frame = at;
                for (i, offset) in start.offsets.iter_mut().enumerate() {
                    let r = random();
                    if !(0.0..1.0).contains(&r) {
                        return Err(Error::Random);
                    }
                    *offset = r * (bank.get(NAMES[i]).samples().len() as f64 / f64::from(RATE));
                }
            }
            self.shared
                .attached
                .set(Attached { bank, starts })
                .map_err(|_| Error::AlreadyAttached)?;
            self.last_clock = last;
            Ok(())
        })();
        if result.is_err() {
            self.shared.attach_rejected.fetch_add(1, Ordering::Relaxed);
        }
        result
    }
    pub fn set_state(&self, gate: Gate) {
        let state = u32::from(gate.running) | (u32::from(gate.on) << 1);
        let old = self.shared.state.swap(state, Ordering::AcqRel);
        if state & (RUN | ON) != (RUN | ON) && old != state {
            self.desk(None);
        }
        if old & RUN == 0 && state & RUN != 0 {
            self.shared.wake.fetch_add(1, Ordering::Release);
        }
    }
    pub fn begin_epoch(&mut self, _epoch: u64) {
        self.desk(None);
    }
    pub fn desk(&self, frame: Option<super::cab::Frame>) {
        let word = frame.map_or(0, super::cab::Frame::bits);
        if word == 0 {
            self.shared.key.store(0, Ordering::Release);
        }
        self.shared.desk.store(word, Ordering::Release);
    }
    pub fn key(&self, key: super::cab::Key) {
        if self.shared.state.load(Ordering::Acquire) & (RUN | ON) == (RUN | ON) {
            self.shared.key.store(key as u32, Ordering::Release);
        }
    }
    pub fn submit(
        &mut self,
        frame: Frame<'_>,
        mut clock: impl FnMut() -> u64,
        mut random: impl FnMut() -> f64,
    ) -> Submit {
        if self.shared.state.load(Ordering::Acquire) & (RUN | ON) != (RUN | ON) {
            return Submit::Held;
        }
        if !self.ready() {
            return Submit::Rejected(Error::MissingBank);
        }
        match self.submit_inner(frame, &mut clock, &mut random) {
            Ok((heard, shots)) => Submit::Queued { heard, shots },
            Err(e) => {
                match e {
                    Error::Full => {
                        self.shared.full.fetch_add(1, Ordering::Relaxed);
                    }
                    Error::Voices => {
                        self.shared.voice_full.fetch_add(1, Ordering::Relaxed);
                    }
                    _ => {
                        self.shared.invalid.fetch_add(1, Ordering::Relaxed);
                    }
                }
                Submit::Rejected(e)
            }
        }
    }
    fn submit_inner(
        &mut self,
        frame: Frame<'_>,
        clock: &mut impl FnMut() -> u64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(usize, usize), Error> {
        let selection = Selection::new(frame)?;
        let mut dry = self.model;
        let mut demand = Probe { ops: 0, shots: 0 };
        dry.apply(frame, &selection, &mut demand)?;
        if !self.shared.queue.available() {
            return Err(Error::Full);
        }
        self.shared
            .outstanding
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                n.checked_add(demand.shots).filter(|n| *n <= SHOTS)
            })
            .map_err(|_| Error::Voices)?;
        let mut reservation = Reservation {
            shared: &self.shared,
            count: demand.shots,
            committed: false,
        };
        let mut build = Build {
            clock,
            random,
            last: self.last_clock,
            plan: Plan {
                heard: selection.heard,
                ..Plan::default()
            },
        };
        let mut next = self.model;
        next.apply(frame, &selection, &mut build)?;
        debug_assert_eq!(build.plan.shots, demand.shots);
        debug_assert_eq!(build.plan.count, demand.ops);
        self.model = next;
        self.last_clock = build.last;
        self.shared.queue.publish(&build.plan);
        reservation.committed = true;
        Ok((build.plan.heard, build.plan.shots))
    }
    pub fn stats(&self) -> Stats {
        Stats {
            queue_full: self.shared.full.load(Ordering::Relaxed),
            voice_full: self.shared.voice_full.load(Ordering::Relaxed),
            invalid: self.shared.invalid.load(Ordering::Relaxed),
            attach_rejected: self.shared.attach_rejected.load(Ordering::Relaxed),
            outstanding: self.shared.outstanding.load(Ordering::Acquire),
            retired: self.shared.retired.load(Ordering::Relaxed),
        }
    }
}
/// Source clackBuffer at context creation, before WeatherSound's random work.
/// Decoder/bank attachment never generates this buffer or consumes these draws.
pub fn prepare_clack(mut random: impl FnMut() -> f64) -> Result<PreparedClack, Error> {
    let mut output = Vec::with_capacity(6615);
    let mut lp = 0.;
    for i in 0..6615 {
        let r = random();
        if !(0.0..1.0).contains(&r) {
            return Err(Error::Random);
        }
        let t = i as f64 / f64::from(RATE);
        lp += (r * 2. - 1. - lp) * 0.3;
        output.push(
            (lp * 0.9 * (-t * 70.).exp()
                + (2. * std::f64::consts::PI * 85. * t).sin() * (-t * 30.).exp() * 0.8
                + (2. * std::f64::consts::PI * 1370. * t).sin() * (-t * 45.).exp() * 0.12)
                as f32,
        );
    }
    Ok(PreparedClack {
        samples: output.into(),
    })
}
#[cfg(test)]
mod tests;
