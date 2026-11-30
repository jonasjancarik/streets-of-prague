use super::{
    AUTOMATION, DecodedFrame, DecodedMedia, InputStatus, MediaKey, Packet, RATE, STATIC_SLOTS,
    transport::{CAPACITY, FREE, Shared},
};
use std::sync::{Arc, atomic::Ordering};
#[derive(Clone, Copy, Default)]
struct Coeff {
    b: [f64; 3],
    a: [f64; 2],
}
impl Coeff {
    fn pass(hz: f64, q: f64, high: bool) -> Self {
        let (s, c) = (2. * std::f64::consts::PI * hz / RATE).sin_cos();
        let alpha = s / (2. * 10f64.powf(q / 20.));
        let den = 1. + alpha;
        let b = if high {
            (1. + c) / 2. / den
        } else {
            (1. - c) / 2. / den
        };
        Self {
            b: [b, if high { -2. * b } else { 2. * b }, b],
            a: [-2. * c / den, (1. - alpha) / den],
        }
    }
    fn band(hz: f64, q: f64) -> Self {
        let (s, c) = (2. * std::f64::consts::PI * hz / RATE).sin_cos();
        let alpha = s / (2. * q);
        let den = 1. + alpha;
        Self {
            b: [alpha / den, 0., -alpha / den],
            a: [-2. * c / den, (1. - alpha) / den],
        }
    }
    fn peak(hz: f64, q: f64, db: f64) -> Self {
        let (s, c) = (2. * std::f64::consts::PI * hz / RATE).sin_cos();
        let a = 10f64.powf(db / 40.);
        let alpha = s / (2. * q);
        let den = 1. + alpha / a;
        Self {
            b: [
                (1. + alpha * a) / den,
                -2. * c / den,
                (1. - alpha * a) / den,
            ],
            a: [-2. * c / den, (1. - alpha / a) / den],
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
fn decay(mut base: f64, mut n: u64) -> f64 {
    let mut value = 1.;
    while n != 0 {
        if n & 1 != 0 {
            value *= base;
        }
        base *= base;
        n >>= 1;
    }
    value
}
#[derive(Clone, Copy)]
struct Envelope {
    anchor: f64,
    at: u64,
    value: f64,
    target: f64,
    alpha: f64,
}
impl Envelope {
    fn new(v: f64) -> Self {
        Self {
            anchor: v,
            at: 0,
            value: v,
            target: v,
            alpha: 0.,
        }
    }
    fn at(&self, frame: u64) -> f64 {
        if self.alpha == 0. {
            return self.target;
        }
        let n = frame.saturating_sub(self.at);
        self.target + (self.anchor - self.target) * decay(1. - self.alpha, n)
    }
    fn target(&mut self, v: f64, at: u64, now: u64, alpha: f64) {
        let anchor = self.at(at);
        self.anchor = anchor;
        self.at = at;
        self.target = f64::from(v as f32);
        self.alpha = alpha;
        self.value = self.at(now);
    }
    fn sample(&mut self, frame: u64) -> f32 {
        if frame.is_multiple_of(128) && self.alpha != 0. {
            let v = self.value as f32;
            let t = self.target as f32;
            if frame.saturating_sub(self.at) as f64 / RATE > 10. * (0.25 / 3.)
                || (t == 0. && v.abs() < 4.539993e-5)
                || (t != 0. && (t - v).abs() < 4.539993e-5 * v.abs())
            {
                self.value = self.target;
                self.alpha = 0.;
            }
        }
        let v = self.value;
        self.value += (self.target - self.value) * self.alpha;
        v as f32
    }
}
#[derive(Clone, Copy)]
struct Stream {
    key: MediaKey,
    gain: Envelope,
    channels: u8,
}
#[derive(Clone, Copy)]
struct Static {
    generation: u64,
    start: u64,
    stop: Option<(u64, f32)>,
    filter: Filter,
    intrinsic: f32,
}
impl Static {
    fn gain(&self, frame: u64) -> f32 {
        if let Some((at, value)) = self.stop
            && frame >= at
        {
            return (f64::from(value)
                * (1. - frame.saturating_sub(at) as f64 / (RATE * 0.25)).max(0.))
                as f32;
        }
        if frame >= self.start { 0.15f32 } else { 1. }
    }
}
pub struct Dsp {
    shared: Arc<Shared>,
    noise: Arc<[f32]>,
    coeff: [Coeff; 4],
    alpha: f64,
    filters: [[Filter; 3]; 2],
    channels: u8,
    streams: [Option<Stream>; 2],
    statics: [Option<Static>; STATIC_SLOTS],
    order: [usize; STATIC_SLOTS],
    count: usize,
    targets: [Option<Packet>; AUTOMATION],
    target_count: usize,
    out: Envelope,
    pub frames: u64,
    block: usize,
    pub input: InputStatus,
    pub late: u64,
}
impl Dsp {
    pub(super) fn new(shared: Arc<Shared>, noise: Arc<[f32]>) -> Self {
        Self {
            shared,
            noise,
            coeff: [
                Coeff::pass(190., 0.7, true),
                Coeff::peak(1400., 0.9, 3.),
                Coeff::pass(5200., 0.7, false),
                Coeff::band(2600., 0.5),
            ],
            alpha: 1. - (-1. / (RATE * (0.25 / 3.))).exp(),
            filters: [[Filter::default(); 3]; 2],
            channels: 1,
            streams: [None; 2],
            statics: [None; STATIC_SLOTS],
            order: [0; STATIC_SLOTS],
            count: 0,
            targets: [None; AUTOMATION],
            target_count: 0,
            out: Envelope::new(0.),
            frames: 0,
            block: 0,
            input: InputStatus::default(),
            late: 0,
        }
    }
    fn key(w: Packet) -> MediaKey {
        MediaKey {
            context: w[1] as usize,
            generation: w[2],
            index: w[3] as usize,
        }
    }
    fn same_parameter(a: Packet, b: Packet) -> bool {
        a[0] == b[0] && (a[0] == 3 || (a[1..4] == b[1..4]))
    }
    fn target_at(w: Packet) -> u64 {
        if w[0] == 3 { w[1] } else { w[4] }
    }
    fn schedule(&mut self, w: Packet) {
        let at = Self::target_at(w);
        let mut i = 0;
        while i < self.target_count {
            let old = self.targets[i].unwrap();
            if Self::same_parameter(old, w) && Self::target_at(old) >= at {
                self.targets[i..self.target_count].rotate_left(1);
                self.target_count -= 1;
                self.targets[self.target_count] = None;
                self.shared.automation.fetch_sub(1, Ordering::AcqRel);
            } else {
                i += 1;
            }
        }
        assert!(
            self.target_count < AUTOMATION,
            "preflighted automation capacity"
        );
        let mut i = self.target_count;
        while i > 0 && Self::target_at(self.targets[i - 1].unwrap()) > at {
            self.targets[i] = self.targets[i - 1];
            i -= 1;
        }
        self.targets[i] = Some(w);
        self.target_count += 1;
    }
    fn command(&mut self, w: Packet) {
        match w[0] {
            1 => {
                let key = Self::key(w);
                assert_eq!(key.context, self.shared.context.load(Ordering::Acquire));
                let slot = self
                    .streams
                    .iter_mut()
                    .find(|s| s.is_none())
                    .expect("two source streams");
                *slot = Some(Stream {
                    key,
                    gain: Envelope::new(0.),
                    channels: 1,
                });
            }
            2 => {
                let key = Self::key(w);
                if let Some(i) = self
                    .streams
                    .iter()
                    .position(|s| s.is_some_and(|s| s.key == key))
                {
                    self.streams[i..].rotate_left(1);
                    self.streams[1] = None;
                }
                let mut i = 0;
                while i < self.target_count {
                    let p = self.targets[i].unwrap();
                    if p[0] == 4 && Self::key(p) == key {
                        self.targets[i..self.target_count].rotate_left(1);
                        self.target_count -= 1;
                        self.targets[self.target_count] = None;
                        self.shared.automation.fetch_sub(1, Ordering::AcqRel);
                    } else {
                        i += 1;
                    }
                }
            }
            3 | 4 => self.schedule(w),
            5 => {
                let slot = w[1] as usize;
                assert_eq!(w[2] as usize, self.shared.context.load(Ordering::Acquire));
                assert!(self.statics[slot].is_none());
                self.statics[slot] = Some(Static {
                    generation: w[3],
                    start: w[4],
                    stop: None,
                    filter: Filter::default(),
                    intrinsic: 1.,
                });
                assert!(self.count < STATIC_SLOTS);
                self.order[self.count] = slot;
                self.count += 1;
            }
            6 => {
                let slot = w[1] as usize;
                let v = self.statics[slot].as_mut().expect("reserved source static");
                assert_eq!(v.generation, w[3]);
                v.stop = Some((w[4], f32::from_bits(w[5] as u32)));
            }
            _ => unreachable!("private numeric source packet"),
        }
    }
    fn apply_targets(&mut self) {
        while self.target_count > 0 {
            let w = self.targets[0].unwrap();
            let at = Self::target_at(w);
            if at > self.frames {
                break;
            }
            self.targets[..self.target_count].rotate_left(1);
            self.target_count -= 1;
            self.targets[self.target_count] = None;
            self.shared.automation.fetch_sub(1, Ordering::AcqRel);
            if self.frames.saturating_sub(at) > 128 {
                self.late += 1;
            }
            if w[0] == 3 {
                self.out
                    .target(f64::from_bits(w[2]), at, self.frames, self.alpha);
            } else if let Some(s) = self
                .streams
                .iter_mut()
                .flatten()
                .find(|s| s.key == Self::key(w))
            {
                s.gain
                    .target(f64::from_bits(w[5]), at, self.frames, self.alpha);
            }
        }
    }
    pub fn frame(&mut self, media: &mut (impl DecodedMedia + ?Sized)) -> [f32; 2] {
        if !self.shared.running.load(Ordering::Acquire) {
            return [0.; 2];
        }
        if self.block == 0 {
            for _ in 0..CAPACITY {
                let Some(p) = self.shared.queue.pop() else {
                    break;
                };
                for w in p.ops[..p.count].iter().copied() {
                    self.command(w);
                }
            }
        }
        self.apply_targets();
        self.input = InputStatus::default();
        let mut mixed = [0f32; 2];
        let mut channels = 1;
        for s in self.streams.iter_mut().flatten() {
            let f = media.peek(s.key);
            let (key, rate, ch, data) = match f {
                DecodedFrame::Pcm {
                    stream,
                    sample_rate,
                    channels,
                    samples,
                } => (stream, sample_rate, channels, Some(samples)),
                DecodedFrame::Unavailable {
                    stream,
                    sample_rate,
                    channels,
                } => (stream, sample_rate, channels, None),
            };
            let valid = key == s.key && rate == 44100 && matches!(ch, 1 | 2);
            if valid {
                s.channels = ch;
            }
            channels = channels.max(s.channels);
            let gain = s.gain.sample(self.frames);
            let data = if valid {
                match data {
                    Some(data)
                        if data[..ch as usize]
                            .iter()
                            .all(|v| v.is_finite() && v.abs() <= super::MAX_PCM_MAGNITUDE) =>
                    {
                        media.consume(s.key);
                        Some(data)
                    }
                    Some(_) => {
                        self.input.invalid += 1;
                        None
                    }
                    None => {
                        self.input.unavailable += 1;
                        None
                    }
                }
            } else {
                self.input.invalid += 1;
                None
            };
            if let Some(data) = data {
                mixed[0] += data[0] * gain;
                mixed[1] += data[if ch == 1 { 0 } else { 1 }] * gain;
            }
        }
        if channels != self.channels {
            self.filters = [[Filter::default(); 3]; 2];
            self.channels = channels;
        }
        let mut out = [0f32; 2];
        for ch in 0..channels as usize {
            let mut v = mixed[ch];
            for i in 0..3 {
                v = self.filters[ch][i].sample(v, self.coeff[i]);
            }
            out[ch] = v;
        }
        if channels == 1 {
            out[1] = out[0];
        }
        let mut i = 0;
        while i < self.count {
            let slot = self.order[i];
            let v = self.statics[slot].as_mut().unwrap();
            if v.stop
                .is_some_and(|(at, _)| self.frames as f64 >= at as f64 + RATE * 0.3)
            {
                self.statics[slot] = None;
                self.order[i..self.count].rotate_left(1);
                self.count -= 1;
                self.shared.slots[slot].state.store(FREE, Ordering::Release);
                self.shared.retired.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            let active = self.frames >= v.start;
            let sample = if active {
                self.noise[(self.frames - v.start) as usize % 88200]
            } else {
                0.
            };
            let sample = v.filter.sample(sample, self.coeff[3]) * v.gain(self.frames);
            out[0] += sample;
            out[1] += sample;
            if (self.frames + 1).is_multiple_of(128) {
                v.intrinsic = v.gain(self.frames);
                let obs = &self.shared.slots[slot];
                assert_eq!(obs.generation.load(Ordering::Acquire), v.generation);
                obs.value.store(v.intrinsic.to_bits(), Ordering::Release);
            }
            i += 1;
        }
        let gain = self.out.sample(self.frames);
        self.frames += 1;
        self.block = (self.block + 1) % 128;
        if self.block == 0 {
            self.shared.frames.store(self.frames, Ordering::Release);
        }
        out.map(|v| v * gain)
    }
}
