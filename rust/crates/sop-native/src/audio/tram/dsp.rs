//! Fixed retained tram graph. Immutable prepared samples remain in Shared until
//! final context destruction; frames, holds and epochs change no PCM ownership.
use super::{
    controller::{Op, Sample, VOICES},
    recordings::{Name, RATE},
    transport::{CAPACITY, RUN, SHOTS, Shared},
};
use std::sync::{Arc, atomic::Ordering};
const SR: f64 = RATE as f64;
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
            alpha: 0.,
            tau: 0.,
            age: 0,
        }
    }
    fn target(&mut self, value: f64, tau: f64) {
        self.target = f64::from(value as f32);
        self.alpha = 1. - (-1. / (tau * SR)).exp();
        self.tau = tau;
        self.age = 0;
    }
    fn sample(&mut self, quantum: bool) -> f32 {
        if quantum && self.alpha != 0. {
            let v = self.value as f32;
            let t = self.target as f32;
            if self.age as f64 / SR > 10. * self.tau
                || (t == 0. && v.abs() < 4.539993e-5)
                || (t != 0. && (t - v).abs() < 4.539993e-5 * v.abs())
            {
                self.value = self.target;
                self.alpha = 0.;
            }
        }
        let v = self.value;
        self.value += (self.target - self.value) * self.alpha;
        self.age = self.age.wrapping_add(1);
        v as f32
    }
}
#[derive(Clone, Copy)]
struct Loop {
    start: u64,
    position: f64,
    rate: Envelope,
    latched_rate: f64,
    gain: Envelope,
}
impl Loop {
    fn new() -> Self {
        Self {
            start: 0,
            position: 0.,
            rate: Envelope::new(1.),
            latched_rate: 1.,
            gain: Envelope::new(0.),
        }
    }
}
#[derive(Clone, Copy)]
struct Voice {
    loops: [Loop; 3],
    hum_start: u64,
    hum_phase: f64,
    hum: Envelope,
    out: Envelope,
    pan: Envelope,
}
impl Voice {
    fn new() -> Self {
        Self {
            loops: [Loop::new(); 3],
            hum_start: 0,
            hum_phase: 0.,
            hum: Envelope::new(0.),
            out: Envelope::new(0.),
            pan: Envelope::new(0.),
        }
    }
}
#[derive(Clone, Copy)]
struct Shot {
    slot: usize,
    sample: Sample,
    start: u64,
    position: f64,
    gain: f32,
    rate: f64,
}
fn ceil_frame(seconds: f64) -> u64 {
    let f = seconds * SR;
    let rounded = f.round();
    if (f - rounded).abs() <= rounded.max(1.) * 10. * f64::EPSILON {
        rounded as u64
    } else {
        f.ceil() as u64
    }
}
fn interpolate(samples: &[f32], position: f64, looping: bool) -> f32 {
    // AudioBufferSource's nonlooping terminal interpolation uses the final
    // two actual samples, extrapolating over the final fractional frame.
    let i = if !looping {
        (position as usize).min(samples.len() - 2)
    } else {
        position as usize
    };
    let mix = position - i as f64;
    let a = samples.get(i).copied().unwrap_or(0.);
    let b = if looping {
        samples[(i + 1) % samples.len()]
    } else {
        samples[i + 1]
    };
    (f64::from(a) + (f64::from(b) - f64::from(a)) * mix) as f32
}
struct Prepared {
    sine: Vec<f32>,
    pans: Vec<[f32; 2]>,
}
impl Prepared {
    fn new() -> Self {
        Self {
            sine: (0..4096)
                .map(|i| (2. * std::f64::consts::PI * i as f64 / 4096.).sin() as f32)
                .collect(),
            pans: (0..=1024)
                .map(|i| {
                    let angle = i as f64 / 1024. * std::f64::consts::FRAC_PI_2;
                    [angle.cos() as f32, angle.sin() as f32]
                })
                .collect(),
        }
    }
    fn sine(&self, phase: f64) -> f32 {
        let at = phase * 4096.;
        let i = at as usize;
        let k = f64::from(at as f32) - i as f64;
        (f64::from(self.sine[i % 4096]) * (1. - k) + f64::from(self.sine[(i + 1) % 4096]) * k)
            as f32
    }
    fn pan(&self, value: f32) -> [f32; 2] {
        let at = ((f64::from(value) + 1.) * 512.).clamp(0., 1024.);
        let i = (at as usize).min(1023);
        let k = at - i as f64;
        std::array::from_fn(|ch| {
            (f64::from(self.pans[i][ch]) * (1. - k) + f64::from(self.pans[i + 1][ch]) * k) as f32
        })
    }
}
pub struct Dsp {
    shared: Arc<Shared>,
    prepared: Prepared,
    pub frames: u64,
    active: bool,
    block: usize,
    wake: u64,
    voices: [Voice; VOICES],
    shots: [Option<Shot>; SHOTS],
    desk: super::cab::Voice,
}
impl Dsp {
    pub(super) fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            prepared: Prepared::new(),
            frames: 0,
            active: false,
            block: 0,
            wake: 0,
            voices: std::array::from_fn(|_| Voice::new()),
            shots: [None; SHOTS],
            desk: super::cab::Voice::default(),
        }
    }
    fn apply(&mut self, op: Op) {
        match op {
            Op::Inert => {}
            Op::Release { slot, .. } => self.voices[slot].out.target(0., 0.2),
            Op::Place {
                slot, gain, pan, ..
            } => {
                self.voices[slot].out.target(gain, 0.1);
                self.voices[slot].pan.target(pan, 0.1);
            }
            Op::Bed {
                slot,
                motor_rate,
                motor,
                roll_rate,
                roll,
                hum,
                squeal_rate,
                squeal,
                ..
            } => {
                let v = &mut self.voices[slot];
                v.loops[1].rate.target(motor_rate, 0.06);
                v.loops[1].gain.target(motor, 0.15);
                v.loops[0].rate.target(roll_rate, 0.06);
                v.loops[0].gain.target(roll, 0.06);
                v.hum.target(hum, 0.3);
                v.loops[2].rate.target(squeal_rate, 0.1);
                v.loops[2].gain.target(squeal, 0.2);
            }
            Op::Play {
                slot,
                sample,
                at,
                gain,
                rate,
            } => {
                let start = ceil_frame(at).max(self.frames);
                let offset = if start == ceil_frame(at) {
                    (start as f64 - at * SR).max(0.) * f64::from(rate as f32)
                } else {
                    0.
                };
                let cursor = Shot {
                    slot,
                    sample,
                    start,
                    position: offset,
                    gain: gain as f32,
                    rate: f64::from(rate as f32),
                };
                let dest = self
                    .shots
                    .iter_mut()
                    .find(|s| s.is_none())
                    .expect("producer reserves all active and scheduled slots before RNG");
                *dest = Some(cursor);
            }
        }
    }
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
            let frame = self.shared.desk.load(Ordering::Acquire);
            let key = self.shared.key.swap(0, Ordering::AcqRel);
            self.desk.update(frame, key);
            if !self.active
                && let Some(a) = self.shared.attached.get()
            {
                for (slot, start) in a.starts.iter().enumerate() {
                    let v = &mut self.voices[slot];
                    v.hum_start = start.requested_frame.max(self.frames);
                    for (i, voice) in v.loops.iter_mut().enumerate() {
                        let name = [Name::Roll, Name::Motor, Name::Squeal][i];
                        let length = a.bank.get(name).samples().len();
                        voice.start = start.requested_frame.max(self.frames);
                        voice.position = ((start.offsets[i] * SR).round() as usize).min(length)
                            as f64
                            % length as f64;
                    }
                }
                self.active = true;
            }
            for _ in 0..CAPACITY {
                let Some(plan) = self.shared.queue.pop() else {
                    break;
                };
                for op in plan.ops[..plan.count].iter().copied() {
                    self.apply(op);
                }
            }
        }
        self.block = (self.block + 1) % 128;
        let at = self.frames;
        self.frames = self.frames.wrapping_add(1);
        let mut stereo = self.desk.sample();
        let Some(attached) = self.shared.attached.get().filter(|_| self.active) else {
            return stereo;
        };
        let q = at.is_multiple_of(128);
        let mut sum = [0.; VOICES];
        for (slot, v) in self.voices.iter_mut().enumerate() {
            for (i, voice) in v.loops.iter_mut().enumerate() {
                let rate = voice.rate.sample(q);
                if q {
                    voice.latched_rate = f64::from(rate);
                }
                let gain = voice.gain.sample(q);
                if at >= voice.start {
                    let samples = attached
                        .bank
                        .get([Name::Roll, Name::Motor, Name::Squeal][i])
                        .samples();
                    sum[slot] += interpolate(samples, voice.position, true) * gain;
                    voice.position = (voice.position + voice.latched_rate) % samples.len() as f64;
                }
            }
            let gain = v.hum.sample(q);
            if at >= v.hum_start {
                sum[slot] += self.prepared.sine(v.hum_phase) * gain;
                v.hum_phase = super::super::wave::advance(v.hum_phase, 100.);
            }
        }
        for slot in &mut self.shots {
            if let Some(shot) = slot {
                if at < shot.start {
                    continue;
                }
                let samples = match shot.sample {
                    Sample::Recording(name) => attached.bank.get(name).samples(),
                    Sample::Clack => &self.shared.clack,
                };
                if shot.position >= samples.len() as f64 {
                    *slot = None;
                    self.shared.outstanding.fetch_sub(1, Ordering::AcqRel);
                    self.shared.retired.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                sum[shot.slot] += interpolate(samples, shot.position, false) * shot.gain;
                shot.position += shot.rate;
            }
        }
        for (slot, v) in self.voices.iter_mut().enumerate() {
            let level = v.out.sample(q);
            let pan = self.prepared.pan(v.pan.sample(q));
            let input = sum[slot] * level;
            for ch in 0..2 {
                stereo[ch] += input * pan[ch];
            }
        }
        stereo
    }
}
#[cfg(test)]
mod tests;
