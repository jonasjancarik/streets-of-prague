//! Source Sound.toot for actual traffic vehicle families. Context-owned tails;
//! source scene epochs do not cancel an already admitted driver's horn.
use super::{horn::Kind, mixer::Queue, oneshot::Filter, wave};
use sop_app::sound::{EarRight, Gate, source_pan};
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering},
};
const RATE: f64 = 44100.;
const TAILS: usize = 16;
const RUN: u32 = 1;
const ON: u32 = 2;
const FILTER_TAIL: u64 = 1024;
/// `Prepared::new` exact-size table lengths (bell `0..44100`, attack
/// `0..=40000`, release `0..=19000`) and its two saw banks' frequency ranges
/// (minimum, maximum, step), named once so the static invoice reads them.
const BELL: usize = 44100;
const ATTACK: usize = 40000 + 1;
const RELEASE: usize = 19000 + 1;
const SAW: [f64; 3] = [400., 550., 0.25];
const OTHER_SAW: [f64; 3] = [250., 820., 0.25];
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub distance: f64,
    pub east: f64,
    pub north: f64,
    pub right: Option<EarRight>,
    pub kind: Kind,
    pub long: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued,
    Inactive,
    OutOfRange,
    UnsupportedKind,
    Invalid,
    Full,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub retained_bytes: usize,
    pub admitted: u64,
    pub queue_full: u64,
    pub tails_full: u64,
    pub invalid: u64,
    pub retired: u64,
    pub reserved: u32,
}
struct Shared {
    queue: Queue,
    state: AtomicU32,
    wake: AtomicU64,
    slots: AtomicU32,
    admitted: AtomicU64,
    queue_full: AtomicU64,
    tails_full: AtomicU64,
    invalid: AtomicU64,
    retired: AtomicU64,
}
pub struct Control {
    shared: Arc<Shared>,
    _prepared: Arc<Prepared>,
}
impl Control {
    pub(super) fn new() -> (Self, Dsp) {
        let shared = Arc::new(Shared {
            queue: Queue::new(),
            state: AtomicU32::new(0),
            wake: AtomicU64::new(0),
            slots: AtomicU32::new(0),
            admitted: AtomicU64::new(0),
            queue_full: AtomicU64::new(0),
            tails_full: AtomicU64::new(0),
            invalid: AtomicU64::new(0),
            retired: AtomicU64::new(0),
        });
        let prepared = Arc::new(Prepared::new());
        let dsp = Dsp {
            shared: shared.clone(),
            prepared: prepared.clone(),
            voices: [None; TAILS],
            frames: 0,
            block: 0,
            wake: 0,
        };
        (
            Self {
                shared,
                _prepared: prepared,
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
    /// Intentional source no-op: these nodes belong to the Sound context.
    pub fn begin_epoch(&mut self, _epoch: u64) {}
    /// Reserve BOTH numeric queue and a retained tail before source clock/pitch
    /// draws. Full is a native resource refusal, never source suppression.
    pub fn submit(
        &mut self,
        input: Input,
        clock: impl FnOnce() -> u64,
        mut random: impl FnMut() -> f64,
    ) -> Submit {
        if self.shared.state.load(Ordering::Acquire) & (RUN | ON) != (RUN | ON) {
            return Submit::Inactive;
        }
        if input.distance > 120. {
            return Submit::OutOfRange;
        }
        if ![input.distance, input.east, input.north]
            .into_iter()
            .all(f64::is_finite)
            || input.distance < 0.
            || input
                .right
                .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite())
        {
            self.shared.invalid.fetch_add(1, Ordering::Relaxed);
            return Submit::Invalid;
        }
        let mut old = self.shared.slots.load(Ordering::Acquire);
        let slot = loop {
            let free = (!old) & 0xffff;
            if free == 0 {
                self.shared.tails_full.fetch_add(1, Ordering::Relaxed);
                return Submit::Full;
            }
            let slot = free.trailing_zeros() as usize;
            match self.shared.slots.compare_exchange_weak(
                old,
                old | (1 << slot),
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => break slot,
                Err(next) => old = next,
            }
        };
        // Unwind before publication cannot strand a reserved tail. Providers are
        // infallible on the native facade; invalid injected values publish inert.
        struct Reservation<'a> {
            shared: &'a Shared,
            slot: usize,
            keep: bool,
        }
        impl Drop for Reservation<'_> {
            fn drop(&mut self) {
                if !self.keep {
                    self.shared
                        .slots
                        .fetch_and(!(1 << self.slot), Ordering::Release);
                }
            }
        }
        let mut reservation = Reservation {
            shared: &self.shared,
            slot,
            keep: false,
        };
        let mut valid = true;
        let mut unwind = None;
        let queued = self.shared.queue.push_with(|| {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let frame = clock();
                let draws = if input.kind == Kind::Bike {
                    [0.; 2]
                } else {
                    [random(), random()]
                };
                if draws
                    .iter()
                    .any(|r| !r.is_finite() || !(0. ..1.).contains(r))
                    || frame > u64::MAX - 100000
                {
                    valid = false;
                    return [0; 12];
                }
                let t = frame as f64 / RATE;
                let len = if input.kind == Kind::Bike {
                    1.
                } else if input.long {
                    0.9
                } else {
                    0.32
                };
                let hz = match input.kind {
                    Kind::Car => [415., 523.],
                    Kind::Heavy => [262., 330.],
                    Kind::Moto => [620., 780.],
                    Kind::Bike => [0.; 2],
                };
                let pan = source_pan(
                    input.east,
                    input.north,
                    input.distance,
                    45.,
                    input.right,
                    0.85,
                );
                let angle = (pan + 1.) * std::f64::consts::FRAC_PI_4;
                [
                    1,
                    slot as u64,
                    (t * RATE).ceil() as u64,
                    ((t + len) * RATE).ceil() as u64,
                    ((t + len + if input.kind == Kind::Bike { 0. } else { 0.4 }) * RATE).ceil()
                        as u64,
                    (hz[0] * (0.97 + draws[0] * 0.06)).to_bits(),
                    (hz[1] * (0.97 + draws[1] * 0.06)).to_bits(),
                    ((if input.kind == Kind::Bike { 1. } else { 0.16 })
                        * (25. / (25. + input.distance)))
                        .to_bits(),
                    angle.cos().to_bits(),
                    angle.sin().to_bits(),
                    input.kind as u64,
                    0,
                ]
            })) {
                Ok(words) => words,
                Err(payload) => {
                    unwind = Some(payload);
                    [0; 12]
                }
            }
        });
        if let Some(payload) = unwind {
            std::panic::resume_unwind(payload);
        }
        if !queued {
            self.shared.queue_full.fetch_add(1, Ordering::Relaxed);
            return Submit::Full;
        }
        if !valid {
            self.shared.invalid.fetch_add(1, Ordering::Relaxed);
            return Submit::Invalid;
        }
        reservation.keep = true;
        self.shared.admitted.fetch_add(1, Ordering::Relaxed);
        Submit::Queued
    }
    pub fn stats(&self) -> Stats {
        let s = &self.shared;
        Stats {
            retained_bytes: self._prepared.saw.retained_heap_bytes()
                + self._prepared.other_saw.retained_heap_bytes()
                + self._prepared.bell.capacity() * std::mem::size_of::<f32>()
                + (self._prepared.attack.capacity() + self._prepared.release.capacity())
                    * std::mem::size_of::<f64>()
                + std::mem::size_of::<Prepared>()
                + std::mem::size_of::<Shared>()
                + std::mem::size_of::<Control>()
                + std::mem::size_of::<Dsp>()
                + 4 * std::mem::size_of::<usize>(),
            admitted: s.admitted.load(Ordering::Relaxed),
            queue_full: s.queue_full.load(Ordering::Relaxed),
            tails_full: s.tails_full.load(Ordering::Relaxed),
            invalid: s.invalid.load(Ordering::Relaxed),
            retired: s.retired.load(Ordering::Relaxed),
            reserved: s.slots.load(Ordering::Acquire).count_ones(),
        }
    }
    /// Upper bound of the heap `new` allocates and the Control/Dsp pair
    /// retains, before construction: the two `Arc::new` blocks (`Shared` with
    /// its 64 command slots and counters, `Prepared`) sized as std's ArcInner,
    /// both saw banks from their actual ranges, and the bell, attack and
    /// release tables at their exact-size range lengths. Hosts prepay this.
    /// The inline Control and Dsp (16 tails) belong to their owner's size.
    pub fn retained_bytes_bound() -> usize {
        arc_block::<Shared>()
            .saturating_add(arc_block::<Prepared>())
            .saturating_add(wave::WaveBank::<7>::heap_bytes_bound(SAW[0], SAW[1], SAW[2]))
            .saturating_add(wave::WaveBank::<7>::heap_bytes_bound(
                OTHER_SAW[0],
                OTHER_SAW[1],
                OTHER_SAW[2],
            ))
            .saturating_add(BELL.saturating_mul(std::mem::size_of::<f32>()))
            .saturating_add((ATTACK + RELEASE).saturating_mul(std::mem::size_of::<f64>()))
    }
    /// What this Control actually retains (same parts, actual capacities).
    pub fn retained_bytes(&self) -> usize {
        let p = &*self._prepared;
        arc_block::<Shared>()
            .saturating_add(arc_block::<Prepared>())
            .saturating_add(p.saw.retained_heap_bytes())
            .saturating_add(p.other_saw.retained_heap_bytes())
            .saturating_add(p.bell.capacity() * std::mem::size_of::<f32>())
            .saturating_add((p.attack.capacity() + p.release.capacity()) * std::mem::size_of::<f64>())
    }
}
/// One `Arc::new::<T>` block: the two counters then `T`, padded (std's
/// ArcInner layout, as `passing.rs`). Overflow saturates so an invoice refuses.
fn arc_block<T>() -> usize {
    std::alloc::Layout::new::<[usize; 2]>()
        .extend(std::alloc::Layout::new::<T>())
        .map_or(usize::MAX, |(l, _)| l.pad_to_align().size())
}
struct Prepared {
    saw: wave::WaveBank<7>,
    other_saw: wave::WaveBank<7>,
    bell: Vec<f32>,
    filter: Filter,
    attack: Vec<f64>,
    release: Vec<f64>,
}
impl Prepared {
    fn new() -> Self {
        Self {
            saw: wave::WaveBank::new(wave::Shape::Saw, 14, SAW[0], SAW[1], SAW[2]),
            other_saw: wave::WaveBank::new(
                wave::Shape::Saw,
                14,
                OTHER_SAW[0],
                OTHER_SAW[1],
                OTHER_SAW[2],
            ),
            bell: (0..BELL)
                .map(|i| {
                    let t = i as f64 / RATE;
                    let gain = if t < 0.004 {
                        f64::from(0.0001f32)
                            * (f64::from(0.22f32) / f64::from(0.0001f32)).powf(t / 0.004)
                    } else {
                        f64::from(0.22f32)
                            * (f64::from(0.0005f32) / f64::from(0.22f32))
                                .powf((t.min(0.9) - 0.004) / 0.896)
                    };
                    let a = ((std::f64::consts::TAU * 2350. * t).sin() * gain) as f32;
                    let b = ((std::f64::consts::TAU * 3130. * t).sin() * gain) as f32;
                    a + b
                })
                .collect(),
            filter: Filter::lowpass(2600., 0.7),
            attack: (0..ATTACK)
                .map(|n| 1. - (-(n as f64) / (RATE * 0.012)).exp())
                .collect(),
            release: (0..RELEASE)
                .map(|n| (-(n as f64) / (RATE * 0.04)).exp())
                .collect(),
        }
    }
}
#[derive(Clone, Copy)]
struct Voice {
    kind: Kind,
    start: u64,
    release: u64,
    stop: u64,
    phase: [f64; 2],
    hz: [f64; 2],
    level: f32,
    pan: [f32; 2],
    filter: Filter,
}
pub(super) struct Dsp {
    shared: Arc<Shared>,
    prepared: Arc<Prepared>,
    voices: [Option<Voice>; TAILS],
    frames: u64,
    block: usize,
    wake: u64,
}
impl Dsp {
    pub fn frame(&mut self) -> [f32; 2] {
        if self.shared.state.load(Ordering::Acquire) & RUN == 0 {
            return [0.; 2];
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
                if w[0] == 0 {
                    continue;
                }
                let slot = w[1] as usize;
                self.voices[slot] = Some(Voice {
                    kind: match w[10] {
                        1 => Kind::Heavy,
                        2 => Kind::Moto,
                        3 => Kind::Bike,
                        _ => Kind::Car,
                    },
                    start: w[2],
                    release: w[3],
                    stop: w[4],
                    phase: [0.; 2],
                    hz: [f64::from_bits(w[5]), f64::from_bits(w[6])],
                    level: f64::from_bits(w[7]) as f32,
                    pan: [f64::from_bits(w[8]) as f32, f64::from_bits(w[9]) as f32],
                    filter: self.prepared.filter,
                });
            }
        }
        self.block = (self.block + 1) % 128;
        let mut out = [0.; 2];
        for (slot, voice) in self.voices.iter_mut().enumerate() {
            let Some(v) = voice else { continue };
            if self.frames < v.start {
                continue;
            }
            if self.frames >= v.stop + if v.kind == Kind::Bike { 0 } else { FILTER_TAIL } {
                *voice = None;
                self.shared.slots.fetch_and(!(1 << slot), Ordering::Release);
                self.shared.retired.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            let mut sum = 0f32;
            if v.kind == Kind::Bike {
                if self.frames < v.stop {
                    let at = (self.frames - v.start) as usize;
                    let sample = self.prepared.bell.get(at).copied().unwrap_or(0.) * v.level;
                    for (o, pan) in out.iter_mut().zip(v.pan) {
                        *o += sample * pan;
                    }
                }
                continue;
            }
            if self.frames < v.stop {
                for i in 0..2 {
                    let hz = f64::from(v.hz[i] as f32);
                    let bank = if v.kind == Kind::Car {
                        &self.prepared.saw
                    } else {
                        &self.prepared.other_saw
                    };
                    sum += bank.sample(hz, v.phase[i]) as f32;
                    v.phase[i] = wave::advance(v.phase[i], hz);
                }
            }
            let attack = (self.frames.min(v.release) - v.start) as usize;
            let release = self.frames.saturating_sub(v.release) as usize;
            let envelope = (f64::from(v.level)
                * self.prepared.attack[attack.min(40000)]
                * self.prepared.release[release.min(19000)]) as f32;
            let filtered = v.filter.sample(f64::from(sum)) as f32 * envelope;
            for (o, pan) in out.iter_mut().zip(v.pan) {
                *o += filtered * pan;
            }
        }
        self.frames = self.frames.wrapping_add(1);
        out
    }
}

#[cfg(test)]
mod tests;
