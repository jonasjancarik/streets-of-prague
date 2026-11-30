//! Retained source crash graph, qualified by actual-source CPU PCM fixtures.
use super::{
    recipe::{self, Destination, Part},
    recordings, shaper,
};
use std::{
    f64::consts::PI,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
const RATE: f64 = 44100.0;
fn ceil_frame(time: f64) -> u64 {
    let frame = time * RATE;
    let rounded = frame.round();
    if (frame - rounded).abs() <= rounded.max(1.0) * 10.0 * f64::EPSILON {
        rounded as u64
    } else {
        frame.ceil() as u64
    }
}
pub(super) const WORDS: usize = 9 + 128 * 29;
#[derive(Clone, Copy, Default)]
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}
impl Filter {
    fn new(kind: recipe::Filter, hz: f64, q: f64) -> Self {
        let hz = f64::from(hz as f32).clamp(0.0, RATE / 2.0);
        let q = f64::from(q as f32);
        let (s, c) = (2.0 * PI * hz / RATE).sin_cos();
        let alpha = s
            / (2.0
                * if kind == recipe::Filter::Bandpass {
                    q
                } else {
                    10.0f64.powf(q / 20.0)
                });
        let a0 = 1.0 + alpha;
        let b = match kind {
            recipe::Filter::Lowpass => [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0],
            recipe::Filter::Highpass => [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0],
            recipe::Filter::Bandpass => [alpha, 0.0, -alpha],
        };
        Self {
            b: b.map(|x| x / a0),
            a: [-2.0 * c / a0, (1.0 - alpha) / a0],
            z: [0.0; 2],
        }
    }
    fn sample(&mut self, x: f32) -> f32 {
        let y = self.b[0] * f64::from(x) + self.z[0];
        self.z[0] = self.b[1] * f64::from(x) - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * f64::from(x) - self.a[1] * y;
        y as f32
    }
    fn tail_frames(&self) -> u64 {
        // All admitted source recipes have distinct complex poles (Q>.5).
        // Blink TailFrame's 1/32768 impulse-response bound, capped at30s.
        let discrim = self.a[0] * self.a[0] - 4.0 * self.a[1];
        assert!(discrim < 0.0, "qualified source crash filter profile");
        let x = -self.a[0] / 2.0;
        let y = (-discrim).sqrt() / 2.0;
        let re = self.b[0] * (x * x - y * y) + self.b[1] * x + self.b[2];
        let im = (2.0 * self.b[0] * x + self.b[1]) * y;
        let c = (re * re + im * im).sqrt() / y;
        if c == 0.0 {
            return 0;
        }
        let r = self.a[1].sqrt();
        (1.0 + ((1.0 / 32768.0) / c).ln() / r.ln())
            .clamp(0.0, 30.0 * RATE)
            .ceil() as u64
    }
}
pub(super) struct Prepared {
    noise: Arc<[f32]>,
    sine: [f32; 4096],
    shaper: shaper::Prepared,
}
impl Prepared {
    pub fn new(noise: Arc<[f32]>) -> Result<Self, super::Error> {
        if noise.len() != 88200 || noise.iter().any(|x| !x.is_finite()) {
            return Err(super::Error::Invalid);
        }
        Ok(Self {
            noise,
            sine: std::array::from_fn(|i| (2.0 * PI * i as f64 / 4096.0).sin() as f32),
            shaper: shaper::Prepared::new(),
        })
    }
    fn sine(&self, phase: f64) -> f32 {
        let p = phase * 4096.0;
        let i = p as usize;
        let k = f64::from(p as f32) - i as f64;
        (f64::from(self.sine[i % 4096]) * (1.0 - k) + f64::from(self.sine[(i + 1) % 4096]) * k)
            as f32
    }
}
fn sample(data: &[f32], phase: f64, looping: bool) -> f32 {
    let i = phase as usize;
    if !looping && i >= data.len() {
        return 0.0;
    }
    let i = i % data.len();
    let j = if looping {
        (i + 1) % data.len()
    } else {
        (i + 1).min(data.len() - 1)
    };
    let k = phase - phase.floor();
    if !looping && i == j && i > 0 {
        (f64::from(data[i]) + (f64::from(data[i]) - f64::from(data[i - 1])) * k) as f32
    } else {
        (f64::from(data[i]) * (1.0 - k) + f64::from(data[j]) * k) as f32
    }
}
#[derive(Clone, Copy)]
struct Exponential {
    start: f64,
    end: f64,
    from: f64,
    to: f64,
    logarithm: f64,
    step: f64,
    last: Option<u64>,
    value: f64,
}
impl Exponential {
    fn new(start: f64, duration: f64, from: f64, to: f64) -> Self {
        let from = f64::from(from as f32);
        let to = f64::from(to as f32);
        let logarithm = (to / from).ln() / duration;
        Self {
            start,
            end: start + duration,
            from,
            to,
            logarithm,
            step: (logarithm / RATE).exp(),
            last: None,
            value: from,
        }
    }
    fn sample(&mut self, t: f64, frame: u64) -> f32 {
        if t < self.start {
            return self.from as f32;
        }
        if t >= self.end {
            return self.to as f32;
        }
        if self.last.is_some_and(|f| f.wrapping_add(1) == frame) {
            self.value *= self.step;
        } else {
            self.value = self.from * (self.logarithm * (t - self.start)).exp();
        }
        self.last = Some(frame);
        self.value as f32
    }
    fn clamp_time(&mut self, now: f64) {
        if self.start >= now {
            return;
        }
        self.start = now;
        self.end = self.end.max(now);
        let duration = self.end - self.start;
        self.logarithm = if duration > 0.0 {
            (self.to / self.from).ln() / duration
        } else {
            0.0
        };
        self.step = (self.logarithm / RATE).exp();
        self.last = None;
        self.value = self.from;
    }
}
#[derive(Clone, Copy)]
struct Playing {
    part: Part,
    phase: f64,
    started: bool,
    filter: Filter,
    gain: Exponential,
    pitch: Exponential,
    dead: u64,
}
impl Playing {
    fn new(part: Part) -> Self {
        let filter = if let Part::Grain { filter, hz, q, .. } = part {
            Filter::new(filter, hz, q)
        } else {
            Filter::default()
        };
        let (at, level, rise, len, from, to, drop, stop) = match part {
            Part::Grain {
                at,
                level,
                rise,
                len,
                ..
            } => (at, level, rise, len, 1.0, 1.0, 1.0, at + rise + len + 0.02),
            Part::Tone {
                at,
                level,
                len,
                from,
                to,
                drop,
                ..
            } => (
                at,
                level,
                0.003,
                len - 0.003,
                from,
                to,
                len * drop,
                at + len + 0.02,
            ),
            Part::Clip {
                at, level, last, ..
            } => (
                at + last * 0.7,
                level,
                0.0,
                last * 0.3,
                1.0,
                1.0,
                1.0,
                at + last + 0.02,
            ),
        };
        let tail = if matches!(part, Part::Grain { .. }) {
            filter.tail_frames() + 128
        } else {
            0
        };
        Self {
            part,
            phase: 0.0,
            started: false,
            filter,
            gain: Exponential::new(at + rise, len, level, level * 0.001),
            pitch: Exponential::new(at, drop, from, to),
            dead: (stop * RATE).ceil() as u64 + tail,
        }
    }
    fn gain(&mut self, t: f64, frame: u64, at: f64, level: f64, rise: f64) -> f32 {
        if t < at {
            0.0
        } else if t < at + rise {
            (f64::from(level as f32) * (t - at) / rise) as f32
        } else {
            self.gain.sample(t, frame)
        }
    }
    fn frame(
        &mut self,
        p: &Prepared,
        bank: &recordings::View,
        frame: u64,
        activated: u64,
    ) -> (f32, Destination) {
        let t = frame as f64 / RATE;
        match self.part {
            Part::Grain {
                at,
                level,
                len,
                rise,
                rate,
                offset,
                dest,
                ..
            } => {
                let start = at.max(activated as f64 / RATE);
                if t < start {
                    return (0.0, dest);
                }
                if !self.started {
                    let offset = if rate == 1.0 {
                        (offset * RATE).round()
                    } else {
                        offset * RATE
                    };
                    self.phase = offset + (frame as f64 - start * RATE) * rate;
                    self.started = true;
                }
                let raw = if t < at + rise + len + 0.02 {
                    let x = sample(&p.noise, self.phase, true);
                    self.phase = (self.phase + rate) % (p.noise.len() as f64);
                    x
                } else {
                    0.0
                };
                (
                    self.filter.sample(raw)
                        * self.gain(t, frame, start, level, self.gain.start - start),
                    dest,
                )
            }
            Part::Tone {
                at,
                level,
                from,
                to,
                len,
                drop: _,
                dest,
            } => {
                let start_at = at.max(activated as f64 / RATE);
                if t < start_at || t >= at + len + 0.02 {
                    return (0.0, dest);
                }
                // Blink's first a-rate oscillator quantum indexes its frequency
                // array from zero even when output begins partway into it.
                let start = ceil_frame(start_at).max(activated);
                let ft = if frame / 128 == start / 128 {
                    (frame - start % 128) as f64 / RATE
                } else {
                    t
                };
                let hz = if ft < self.pitch.start {
                    440.0
                } else {
                    f64::from(self.pitch.sample(
                        ft,
                        if frame / 128 == start / 128 {
                            frame - start % 128
                        } else {
                            frame
                        },
                    ))
                };
                if !self.started {
                    self.phase = if from == to && start.is_multiple_of(128) {
                        ((frame as f64 - start_at * RATE)
                            * f64::from((hz as f32) * (4096.0f32 / 44100.0f32))
                            / 4096.0)
                            .fract()
                    } else {
                        0.0
                    };
                    self.started = true;
                }
                let x = p.sine(self.phase);
                self.phase = super::super::wave::advance(self.phase, hz);
                (
                    x * self.gain(t, frame, start_at, level, self.gain.start - start_at),
                    dest,
                )
            }
            Part::Clip {
                at,
                level,
                name,
                rate,
                last,
            } => {
                let start = at.max(activated as f64 / RATE);
                if t < start || t >= at + last + 0.02 {
                    return (0.0, Destination::Air);
                }
                let data = bank
                    .get(name)
                    .expect("prepared recipe recording retains its immutable bank")
                    .samples();
                if !self.started {
                    self.phase = (frame as f64 - start * RATE) * rate;
                    self.started = true;
                }
                let x = sample(data, self.phase, false);
                self.phase += rate;
                let gain = if t < at + last * 0.7 {
                    level as f32
                } else {
                    self.gain.sample(t, frame)
                };
                (x * gain, Destination::Air)
            }
        }
    }
}
pub(super) struct Event {
    parts: [Option<Playing>; 128],
    air: Filter,
    blow: shaper::Shaper,
    pan: [f64; 2],
    pub source_end: f64,
    pub retire: u64,
    activated: u64,
}
impl Event {
    /// Fixed numeric handoff only. New events have no live filter/envelope history.
    pub fn write(&self, words: &[AtomicU64]) {
        assert_eq!(words.len(), WORDS);
        let put = |i: usize, v: f64| words[i].store(v.to_bits(), Ordering::Relaxed);
        put(0, self.source_end);
        words[1].store(self.retire, Ordering::Relaxed);
        put(2, self.pan[0]);
        put(3, self.pan[1]);
        for (i, v) in self.air.b.into_iter().chain(self.air.a).enumerate() {
            put(4 + i, v);
        }
        for (i, p) in self.parts.iter().enumerate() {
            let o = 9 + i * 29;
            let Some(p) = p else {
                words[o].store(0, Ordering::Relaxed);
                continue;
            };
            let mut w = [0.0; 29];
            match p.part {
                Part::Grain {
                    at,
                    level,
                    len,
                    rise,
                    rate,
                    offset,
                    dest,
                    filter,
                    hz,
                    q,
                } => {
                    w[..11].copy_from_slice(&[
                        1.0,
                        at,
                        level,
                        len,
                        rise,
                        rate,
                        offset,
                        if dest == Destination::Air { 0.0 } else { 1.0 },
                        match filter {
                            recipe::Filter::Lowpass => 0.0,
                            recipe::Filter::Highpass => 1.0,
                            recipe::Filter::Bandpass => 2.0,
                        },
                        hz,
                        q,
                    ]);
                }
                Part::Tone {
                    at,
                    level,
                    len,
                    drop,
                    from,
                    to,
                    dest,
                } => {
                    w[..8].copy_from_slice(&[
                        2.0,
                        at,
                        level,
                        len,
                        drop,
                        from,
                        to,
                        if dest == Destination::Air { 0.0 } else { 1.0 },
                    ]);
                }
                Part::Clip {
                    at,
                    level,
                    last,
                    rate,
                    name,
                } => {
                    w[..6].copy_from_slice(&[3.0, at, level, last, rate, name as usize as f64]);
                }
            }
            for (j, v) in p.filter.b.into_iter().chain(p.filter.a).enumerate() {
                w[11 + j] = v;
            }
            for (j, e) in [p.gain, p.pitch].into_iter().enumerate() {
                w[16 + j * 6..22 + j * 6].copy_from_slice(&[
                    e.start,
                    e.end,
                    e.from,
                    e.to,
                    e.logarithm,
                    e.step,
                ]);
            }
            for (j, v) in w.into_iter().enumerate().take(28) {
                put(o + j, v);
            }
            words[o + 28].store(p.dead, Ordering::Relaxed);
        }
    }
    pub fn read(words: &[AtomicU64]) -> Self {
        assert_eq!(words.len(), WORDS);
        let get = |i: usize| f64::from_bits(words[i].load(Ordering::Relaxed));
        let mut parts = [None; 128];
        for (i, slot) in parts.iter_mut().enumerate() {
            let o = 9 + i * 29;
            let tag = get(o);
            if tag == 0.0 {
                continue;
            }
            let dest = if get(o + 7) == 0.0 {
                Destination::Air
            } else {
                Destination::Blow
            };
            let part = match tag as u8 {
                1 => Part::Grain {
                    at: get(o + 1),
                    level: get(o + 2),
                    len: get(o + 3),
                    rise: get(o + 4),
                    rate: get(o + 5),
                    offset: get(o + 6),
                    dest,
                    filter: match get(o + 8) as u8 {
                        0 => recipe::Filter::Lowpass,
                        1 => recipe::Filter::Highpass,
                        _ => recipe::Filter::Bandpass,
                    },
                    hz: get(o + 9),
                    q: get(o + 10),
                },
                2 => Part::Tone {
                    at: get(o + 1),
                    level: get(o + 2),
                    len: get(o + 3),
                    drop: get(o + 4),
                    from: get(o + 5),
                    to: get(o + 6),
                    dest,
                },
                3 => Part::Clip {
                    at: get(o + 1),
                    level: get(o + 2),
                    last: get(o + 3),
                    rate: get(o + 4),
                    name: recordings::NAMES[get(o + 5) as usize],
                },
                _ => unreachable!("only validated internal event packets are published"),
            };
            let exp = |o: usize| Exponential {
                start: get(o),
                end: get(o + 1),
                from: get(o + 2),
                to: get(o + 3),
                logarithm: get(o + 4),
                step: get(o + 5),
                last: None,
                value: get(o + 2),
            };
            *slot = Some(Playing {
                part,
                phase: 0.0,
                started: false,
                filter: Filter {
                    b: std::array::from_fn(|j| get(o + 11 + j)),
                    a: std::array::from_fn(|j| get(o + 14 + j)),
                    z: [0.0; 2],
                },
                gain: exp(o + 16),
                pitch: exp(o + 22),
                dead: words[o + 28].load(Ordering::Relaxed),
            });
        }
        Self {
            parts,
            air: Filter {
                b: std::array::from_fn(|j| get(4 + j)),
                a: std::array::from_fn(|j| get(7 + j)),
                z: [0.0; 2],
            },
            blow: shaper::Shaper::default(),
            pan: [get(2), get(3)],
            source_end: get(0),
            retire: words[1].load(Ordering::Relaxed),
            activated: 0,
        }
    }
    #[cfg(test)]
    pub fn isolate(&mut self, component: &str) {
        for part in &mut self.parts {
            if part.is_some_and(|p| match component {
                "thud-no-tones" => matches!(p.part, Part::Tone { .. }),
                "thud-tones" => matches!(p.part, Part::Grain { .. }),
                _ => false,
            }) {
                *part = None;
            }
        }
    }
    pub fn new(
        r: &recipe::Recipe,
        pan: f64,
        bank: &recordings::View,
    ) -> Result<Self, super::Error> {
        if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
            return Err(super::Error::Invalid);
        }
        if r.parts()
            .any(|p| matches!(p,Part::Clip{name,..}if bank.get(*name).is_none()))
        {
            return Err(super::Error::Invalid);
        }
        let mut parts = [None; 128];
        for (slot, p) in parts.iter_mut().zip(r.parts()) {
            *slot = Some(Playing::new(*p));
        }
        let angle = (f64::from(pan as f32) + 1.0) * PI / 4.0;
        let air = Filter::new(recipe::Filter::Lowpass, r.top, 1.0);
        let last = parts.iter().flatten().map(|p| p.dead).max().unwrap_or(0);
        Ok(Self {
            parts,
            retire: last + 256 + air.tail_frames() + 128,
            activated: 0,
            air,
            blow: shaper::Shaper::default(),
            pan: [angle.cos(), angle.sin()],
            source_end: r.end,
        })
    }
    pub fn frame(&mut self, p: &Prepared, bank: &recordings::View, frame: u64) -> [f32; 2] {
        let mut blow = 0.0f32;
        let mut air = 0.0f32;
        for part in self.parts.iter_mut().flatten() {
            if frame > part.dead {
                continue;
            }
            let (x, dest) = part.frame(p, bank, frame, self.activated);
            match dest {
                Destination::Blow => blow += x,
                Destination::Air => air += x,
            }
        }
        let shaped = self.blow.sample(blow * 2.2f32, &p.shaper) * 0.65f32;
        let x = self.air.sample(shaped + air);
        self.pan.map(|pan| (f64::from(x) * pan) as f32)
    }
    pub fn activate(&mut self, frame: u64) {
        self.activated = frame;
        let now = frame as f64 / RATE;
        for p in self.parts.iter_mut().flatten() {
            p.gain.clamp_time(now);
            p.pitch.clamp_time(now);
        }
    }
}
