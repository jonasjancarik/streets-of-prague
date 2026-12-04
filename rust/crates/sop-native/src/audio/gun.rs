//! Source Sound.shot: crack, delayed echo and sine thump on Bangs. The
//! existing two-second noise is shared; callback work allocates and locks nothing.
use super::oneshot::Filter;
use sop_app::sound::{EarRight, Gate, source_pan};
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering},
};
const CAPACITY: usize = 16;
const RATE: f64 = 44_100.;
struct Slot {
    words: [AtomicU64; 8],
}
struct Shared {
    slots: Box<[Slot]>,
    head: AtomicUsize,
    tail: AtomicUsize,
    gate: AtomicU32,
    epoch: AtomicU64,
    dropped: AtomicU64,
}
pub(super) struct Control {
    shared: Arc<Shared>,
    _noise: Arc<[f32]>,
}
pub(super) struct Dsp {
    shared: Arc<Shared>,
    noise: Arc<[f32]>,
    voices: Box<[Option<Voice>]>,
}
#[derive(Clone, Copy)]
struct Layer {
    at: f64,
    rate: f64,
    start: f64,
    level: f64,
    filter: Filter,
}
#[derive(Clone, Copy)]
struct Voice {
    epoch: u64,
    age: u32,
    loud: f64,
    pan: [f64; 2],
    phase: f64,
    layers: [Layer; 2],
}
pub(super) const fn allocation_bytes() -> usize {
    std::mem::size_of::<Shared>()
        + 2 * std::mem::size_of::<usize>()
        + CAPACITY * (std::mem::size_of::<Slot>() + std::mem::size_of::<Option<Voice>>())
}
const _: () = assert!(allocation_bytes() <= 16 * 1024);
impl Control {
    pub fn new(noise: Arc<[f32]>) -> anyhow::Result<(Self, Dsp)> {
        anyhow::ensure!(noise.len() == 88_200, "actual shared Source gun noise");
        let shared = Arc::new(Shared {
            slots: (0..CAPACITY)
                .map(|_| Slot {
                    words: std::array::from_fn(|_| AtomicU64::new(0)),
                })
                .collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            gate: AtomicU32::new(0),
            epoch: AtomicU64::new(1),
            dropped: AtomicU64::new(0),
        });
        Ok((
            Self {
                shared: shared.clone(),
                _noise: noise.clone(),
            },
            Dsp {
                shared,
                noise,
                voices: vec![None; CAPACITY].into_boxed_slice(),
            },
        ))
    }
    pub fn set_state(&self, gate: Gate) {
        self.shared.gate.store(
            u32::from(gate.running) | (u32::from(gate.on) << 1),
            Ordering::Release,
        );
    }
    pub fn begin_epoch(&self, epoch: u64) {
        self.shared.epoch.store(epoch, Ordering::Release);
    }
    pub fn dropped(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }
    pub fn submit(
        &self,
        d: f64,
        dx: f64,
        dy: f64,
        right: Option<EarRight>,
        random: &mut impl FnMut() -> f64,
    ) -> bool {
        if self.shared.gate.load(Ordering::Acquire) != 3
            || ![d, dx, dy].into_iter().all(f64::is_finite)
            || d < 0.
        {
            return false;
        }
        let tail = self.shared.tail.load(Ordering::Relaxed);
        if tail.wrapping_sub(self.shared.head.load(Ordering::Acquire)) >= CAPACITY {
            self.shared.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        // Source constructs the echo tuple first, then each layer's rate and
        // offset in loop order. These are Sound's cosmetic stream, never Game RNG.
        let choices = std::array::from_fn::<_, 5, _>(|_| random());
        if choices
            .into_iter()
            .any(|r| !r.is_finite() || !(0. ..1.).contains(&r))
        {
            return false;
        }
        let pan = source_pan(dx, dy, d, 45., right, 0.85);
        let values = [
            self.shared.epoch.load(Ordering::Acquire),
            d.to_bits(),
            pan.to_bits(),
            (0.07 + choices[0] * 0.1).to_bits(),
            (0.9 + choices[1] * 0.3).to_bits(),
            (choices[2] * 1.5 * RATE).to_bits(),
            (0.9 + choices[3] * 0.3).to_bits(),
            (choices[4] * 1.5 * RATE).to_bits(),
        ];
        for (word, value) in self.shared.slots[tail % CAPACITY].words.iter().zip(values) {
            word.store(value, Ordering::Relaxed);
        }
        self.shared
            .tail
            .store(tail.wrapping_add(1), Ordering::Release);
        true
    }
}
impl Dsp {
    pub fn frame(&mut self) -> [f32; 2] {
        let epoch = self.shared.epoch.load(Ordering::Acquire);
        for slot in &mut self.voices {
            if slot.as_ref().is_some_and(|v| v.epoch != epoch) {
                *slot = None;
            }
        }
        loop {
            let head = self.shared.head.load(Ordering::Relaxed);
            if head == self.shared.tail.load(Ordering::Acquire) {
                break;
            }
            let words = self.shared.slots[head % CAPACITY]
                .words
                .each_ref()
                .map(|w| w.load(Ordering::Relaxed));
            self.shared
                .head
                .store(head.wrapping_add(1), Ordering::Release);
            if words[0] != epoch {
                continue;
            }
            let Some(slot) = self.voices.iter_mut().find(|v| v.is_none()) else {
                self.shared.dropped.fetch_add(1, Ordering::Relaxed);
                continue;
            };
            let d = f64::from_bits(words[1]);
            let pan = f64::from_bits(words[2]);
            let angle = (pan + 1.) * std::f64::consts::FRAC_PI_4;
            *slot = Some(Voice {
                epoch,
                age: 0,
                loud: 20. / (20. + d),
                pan: [angle.cos(), angle.sin()],
                phase: 0.,
                layers: [
                    Layer {
                        start: 0.,
                        level: 1.,
                        rate: f64::from_bits(words[4]),
                        at: f64::from_bits(words[5]),
                        filter: Filter::lowpass(6000. - d.min(200.) * 22., 0.7),
                    },
                    Layer {
                        start: f64::from_bits(words[3]),
                        level: 0.25,
                        rate: f64::from_bits(words[6]),
                        at: f64::from_bits(words[7]),
                        filter: Filter::lowpass(1400., 0.7),
                    },
                ],
            });
        }
        let mut output = [0.; 2];
        for slot in &mut self.voices {
            let Some(voice) = slot else {
                continue;
            };
            let time = f64::from(voice.age) / RATE;
            if time >= voice.layers[1].start + 0.25 {
                *slot = None;
                continue;
            }
            let mut sample = 0.;
            for layer in &mut voice.layers {
                let age = time - layer.start;
                if !(0. ..0.25).contains(&age) {
                    continue;
                }
                let i = layer.at as usize % self.noise.len();
                let fraction = layer.at.fract();
                let noise = f64::from(self.noise[i]) * (1. - fraction)
                    + f64::from(self.noise[(i + 1) % self.noise.len()]) * fraction;
                layer.at = (layer.at + layer.rate) % self.noise.len() as f64;
                let start = voice.loud * layer.level;
                let envelope = if age < 0.22 {
                    start * (0.0005 / start).powf(age / 0.22)
                } else {
                    0.0005
                };
                sample += layer.filter.sample(noise) * envelope;
            }
            if time < 0.16 {
                let hz = 140. * (45_f64 / 140.).powf((time / 0.12).min(1.));
                voice.phase += std::f64::consts::TAU * hz / RATE;
                let start = voice.loud * 0.8;
                let gain = if time < 0.15 {
                    start * (0.0005 / start).powf(time / 0.15)
                } else {
                    0.0005
                };
                sample += voice.phase.sin() * gain;
            }
            for (i, value) in output.iter_mut().enumerate() {
                *value += (sample * voice.pan[i]) as f32;
            }
            voice.age += 1;
        }
        output
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_gun_crack_echo_and_epoch_use_one_bounded_shared_noise_owner() {
        let noise: Arc<[f32]> = (0..88_200)
            .map(|i| (i as f64 * 0.071).sin() as f32)
            .collect();
        let (control, mut dsp) = Control::new(noise.clone()).unwrap();
        assert!(Arc::ptr_eq(&control._noise, &dsp.noise));
        let mut draws = 0;
        assert!(!control.submit(10., 10., 0., None, &mut || {
            draws += 1;
            0.5
        }));
        assert_eq!(draws, 0);
        control.set_state(Gate {
            running: true,
            on: true,
            playing: true,
        });
        assert!(control.submit(10., 10., 0., None, &mut || {
            draws += 1;
            0.5
        }));
        assert_eq!(draws, 5);
        let mut early = 0.;
        let mut echo = 0.;
        for i in 0..22_050 {
            let frame = dsp.frame();
            assert!(frame.into_iter().all(f32::is_finite));
            let energy = frame
                .into_iter()
                .map(|v| f64::from(v) * f64::from(v))
                .sum::<f64>();
            if i < 2646 {
                early += energy;
            }
            if (5292..11_025).contains(&i) {
                echo += energy;
            }
        }
        assert!(early > 0. && echo > 0.);
        assert!(dsp.voices.iter().all(Option::is_none));
        assert!(control.submit(10., 10., 0., None, &mut || 0.5));
        control.begin_epoch(2);
        assert_eq!(dsp.frame(), [0.; 2]);
        eprintln!(
            "actual gun runtime allocation={}B, shared noise={}B, crack/echo finite and epoch drained",
            allocation_bytes(),
            noise.len() * 4
        );
    }
}
