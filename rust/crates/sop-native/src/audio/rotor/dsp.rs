use super::{
    Op, Plan, RATE, VOICES,
    transport::{CAPACITY, RUN, Shared},
};
use std::sync::{Arc, atomic::Ordering};
const TABLE: usize = 4096;
#[derive(Clone, Copy, Default)]
struct Coeff {
    b: [f64; 3],
    a: [f64; 2],
}
impl Coeff {
    fn low(hz: f64, q: f64) -> Self {
        let (s, c) = (2. * std::f64::consts::PI * hz / RATE).sin_cos();
        let alpha = s / (2. * 10f64.powf(q / 20.));
        let den = 1. + alpha;
        let b = (1. - c) / 2. / den;
        Self {
            b: [b, 2. * b, b],
            a: [-2. * c / den, (1. - alpha) / den],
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
pub(super) struct Prepared {
    noise: Arc<[f32]>,
    pulse: Vec<f32>,
    sine: Vec<f32>,
    tones: Vec<Coeff>,
    pans: Vec<[f32; 2]>,
    rumble: Coeff,
    alphas: [f64; 3],
}
impl Prepared {
    pub fn new(noise: Arc<[f32]>) -> Self {
        let harmonic = [1f32, 0.8, 0.55, 0.35, 0.2, 0.1];
        let raw: Vec<f64> = (0..TABLE)
            .map(|i| {
                let p = i as f64 / TABLE as f64 * 2. * std::f64::consts::PI;
                harmonic
                    .iter()
                    .enumerate()
                    .map(|(n, v)| f64::from(*v) * ((n + 1) as f64 * p).sin())
                    .sum()
            })
            .collect();
        let peak = raw.iter().map(|v| v.abs()).fold(0., f64::max);
        Self {
            noise,
            pulse: raw.into_iter().map(|v| (v / peak) as f32).collect(),
            sine: (0..TABLE)
                .map(|i| (2. * std::f64::consts::PI * i as f64 / TABLE as f64).sin() as f32)
                .collect(),
            tones: (0..=2200)
                .map(|i| Coeff::low(50. + i as f64 * 0.25, 0.8))
                .collect(),
            pans: (0..=1024)
                .map(|i| {
                    let p = i as f64 / 1024. * std::f64::consts::FRAC_PI_2;
                    [p.cos() as f32, p.sin() as f32]
                })
                .collect(),
            rumble: Coeff::low(90., 0.7),
            alphas: [0.15, 0.3, 0.5].map(|t| 1. - (-1. / (RATE * t)).exp()),
        }
    }
    #[allow(dead_code,reason="Shared browser preallocation includes the same retained Source tables, excluding already-paid shared noise")]
    pub fn table_bytes_bound()->usize{2*TABLE*4+2201*std::mem::size_of::<Coeff>()+1025*8}
    pub fn pcm_bytes(&self) -> usize {
        self.noise.len() * 4
    }
    pub fn table_bytes(&self) -> usize {
        (self.pulse.len() + self.sine.len()) * 4
            + self.tones.len() * std::mem::size_of::<Coeff>()
            + self.pans.len() * 8
    }
    fn coeff(&self, hz: f32) -> Coeff {
        let p = ((f64::from(hz) - 50.) * 4.).clamp(0., 2200.);
        let i = (p as usize).min(2199);
        let k = p - i as f64;
        Coeff {
            b: std::array::from_fn(|j| self.tones[i].b[j] * (1. - k) + self.tones[i + 1].b[j] * k),
            a: std::array::from_fn(|j| self.tones[i].a[j] * (1. - k) + self.tones[i + 1].a[j] * k),
        }
    }
    fn sample(data: &[f32], p: f64, oscillator: bool) -> f32 {
        let i = p as usize;
        let k = if oscillator {
            f64::from(p as f32) - i as f64
        } else {
            p - i as f64
        };
        (f64::from(data[i % data.len()]) * (1. - k) + f64::from(data[(i + 1) % data.len()]) * k)
            as f32
    }
    fn pan(&self, v: f32) -> [f32; 2] {
        let p = ((f64::from(v) + 1.) * 512.).clamp(0., 1024.);
        let i = (p as usize).min(1023);
        let k = p - i as f64;
        std::array::from_fn(|ch| {
            (f64::from(self.pans[i][ch]) * (1. - k) + f64::from(self.pans[i + 1][ch]) * k) as f32
        })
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
            alpha: 0.,
            tau: 0.,
            age: 0,
        }
    }
    fn set(&mut self, v: f64) {
        *self = Self::new(f64::from(v as f32));
    }
    fn target(&mut self, v: f64, index: usize, p: &Prepared) {
        self.target = f64::from(v as f32);
        self.alpha = p.alphas[index];
        self.tau = [0.15, 0.3, 0.5][index];
        self.age = 0;
    }
    fn sample(&mut self, q: bool) -> f32 {
        if q && self.alpha != 0. {
            let v = self.value as f32;
            let t = self.target as f32;
            if self.age as f64 / RATE > 10. * self.tau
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
struct Voice {
    noise: f64,
    rate: f64,
    mod_phase: f64,
    whine_phase: f64,
    params: [Envelope; 8],
    filters: [Filter; 2],
}
impl Voice {
    fn new(i: usize) -> Self {
        Self {
            noise: i as f64 * 0.41 * RATE,
            rate: f64::from((0.9 + i as f64 * 0.13) as f32),
            mod_phase: 0.,
            whine_phase: 0.,
            params: [440., 500., 440., 0., 0., 0., 0., 0.].map(Envelope::new),
            filters: [Filter::default(); 2],
        }
    }
    fn command(&mut self, o: Op, p: &Prepared) {
        if o.release {
            self.params[4].target(0., 2, p);
            return;
        }
        for (i, e) in self.params.iter_mut().enumerate() {
            if i < 3 && o.fresh {
                e.set(o.values[i]);
            } else {
                let tau = match i {
                    0 | 1 | 5 => 0,
                    2 | 3 | 6 | 7 => 1,
                    4 => {
                        if o.fresh {
                            2
                        } else {
                            0
                        }
                    }
                    _ => unreachable!(),
                };
                e.target(o.values[i], tau, p);
            }
        }
    }
    fn frame(&mut self, p: &Prepared, q: bool) -> [[f32; 2]; 2] {
        let v = self.params.each_mut().map(|e| e.sample(q));
        let hiss = Prepared::sample(&p.noise, self.noise, false);
        self.noise = (self.noise + self.rate) % 88200.;
        let pulse = Prepared::sample(&p.pulse, self.mod_phase * TABLE as f64, true);
        self.mod_phase = super::super::wave::advance(self.mod_phase, f64::from(v[0]));
        let whine = Prepared::sample(&p.sine, self.whine_phase * TABLE as f64, true);
        self.whine_phase = super::super::wave::advance(self.whine_phase, f64::from(v[2]));
        let thud = self.filters[0].sample(hiss, p.coeff(v[1]));
        let chop = 0.35f32 + 0.35f32 * pulse;
        let rumble = self.filters[1].sample(hiss, p.rumble) * 0.8f32;
        let x = (thud * chop + rumble + whine * v[3]) * v[4];
        let stereo = p.pan(v[5]).map(|g| g * x);
        [stereo.map(|x| x * v[6]), stereo.map(|x| x * v[7])]
    }
}
pub struct Dsp {
    shared: Arc<Shared>,
    prepared: Arc<Prepared>,
    voices: [Voice; VOICES],
    pub frames: u64,
    pending: Plan,
    index: usize,
    block: usize,
    wake: u64,
}
impl Dsp {
    pub(super) fn new(shared: Arc<Shared>, prepared: Arc<Prepared>) -> Self {
        Self {
            shared,
            prepared,
            voices: std::array::from_fn(Voice::new),
            frames: 0,
            pending: Plan::default(),
            index: 0,
            block: 0,
            wake: 0,
        }
    }
    /// Engine stereo, Traffic stereo. Integration must ADD to existing producers.
    pub fn frame(&mut self) -> [[f32; 2]; 2] {
        if self.shared.state.load(Ordering::Acquire) & RUN == 0 {
            return [[0.; 2]; 2];
        }
        let wake = self.shared.wake.load(Ordering::Acquire);
        if wake != self.wake {
            self.wake = wake;
            self.block = 0;
        }
        // At most four new complete batches per quantum. One retained pending
        // batch holds future operations; producer/consumer never share PCM.
        let mut budget = if self.block == 0 { CAPACITY } else { 0 };
        loop {
            if self.index >= self.pending.count {
                if budget == 0 {
                    break;
                }
                let Some(p) = self.shared.queue.pop() else {
                    break;
                };
                budget -= 1;
                self.pending = p;
                self.index = 0;
                if self.pending.count == 0 {
                    continue;
                }
            }
            let o = self.pending.ops[self.index];
            if o.at > self.frames {
                break;
            }
            self.voices[o.slot].command(o, &self.prepared);
            self.index += 1;
        }
        self.block = (self.block + 1) % 128;
        let q = self.frames.is_multiple_of(128);
        self.frames = self.frames.wrapping_add(1);
        let mut out = [[0.; 2]; 2];
        for v in &mut self.voices {
            let x = v.frame(&self.prepared, q);
            for bus in 0..2 {
                for ch in 0..2 {
                    out[bus][ch] += x[bus][ch];
                }
            }
        }
        out
    }
}
