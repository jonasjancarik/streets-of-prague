//! Source Sound.boom on the existing Bangs bus. The same prepared two-second
//! noise is borrowed; no PCM, allocation, locks or ownership changes occur in
//! the audio callback. This is an explicitly bounded cosmetic voice bank.
use super::oneshot::Filter;
use sop_app::sound::{EarRight, Gate, source_pan};
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering},
};
const CAP: usize = 16;
const RATE: f64 = 44_100.;
struct Slot {
    words: [AtomicU64; 4],
}
struct Shared {
    slots: Box<[Slot]>,
    head: AtomicUsize,
    tail: AtomicUsize,
    gate: AtomicU32,
    epoch: AtomicU64,
    full: AtomicU64,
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
struct Voice {
    epoch: u64,
    age: u32,
    at: f64,
    phase: f64,
    loud: f64,
    pan: [f64; 2],
    hz: f64,
    filter: Filter,
}
impl Control {
    pub fn new(noise: Arc<[f32]>) -> (Self, Dsp) {
        let shared = Arc::new(Shared {
            slots: (0..CAP)
                .map(|_| Slot {
                    words: std::array::from_fn(|_| AtomicU64::new(0)),
                })
                .collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            gate: AtomicU32::new(0),
            epoch: AtomicU64::new(1),
            full: AtomicU64::new(0),
        });
        (
            Self {
                shared: shared.clone(),
                _noise: noise.clone(),
            },
            Dsp {
                shared,
                noise,
                voices: vec![None; CAP].into_boxed_slice(),
            },
        )
    }
    pub fn set_state(&self, g: Gate) {
        self.shared.gate.store(
            u32::from(g.running) | u32::from(g.on) << 1,
            Ordering::Release,
        );
    }
    pub fn begin_epoch(&self, epoch: u64) {
        self.shared.epoch.store(epoch, Ordering::Release);
    }
    /// False means muted/unavailable/full, matching a cosmetic source event;
    /// gameplay must never retry the explosion to retry an audio voice.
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
        if tail.wrapping_sub(self.shared.head.load(Ordering::Acquire)) >= CAP {
            self.shared.full.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        let offset = random();
        if !offset.is_finite() || !(0. ..1.).contains(&offset) {
            return false;
        }
        let pan = source_pan(dx, dy, d, 45., right, 0.85);
        let values = [
            self.shared.epoch.load(Ordering::Acquire),
            d.to_bits(),
            pan.to_bits(),
            (offset * 1.5 * RATE).to_bits(),
        ];
        for (w, v) in self.shared.slots[tail % CAP].words.iter().zip(values) {
            w.store(v, Ordering::Relaxed);
        }
        self.shared
            .tail
            .store(tail.wrapping_add(1), Ordering::Release);
        true
    }
    pub fn dropped(&self) -> u64 {
        self.shared.full.load(Ordering::Relaxed)
    }
}
impl Dsp {
    pub fn frame(&mut self) -> [f32; 2] {
        let epoch = self.shared.epoch.load(Ordering::Acquire);
        for v in &mut self.voices {
            if v.as_ref().is_some_and(|v| v.epoch != epoch) {
                *v = None;
            }
        }
        loop {
            let head = self.shared.head.load(Ordering::Relaxed);
            if head == self.shared.tail.load(Ordering::Acquire) {
                break;
            }
            let p = self.shared.slots[head % CAP]
                .words
                .each_ref()
                .map(|w| w.load(Ordering::Relaxed));
            self.shared
                .head
                .store(head.wrapping_add(1), Ordering::Release);
            if p[0] != epoch {
                continue;
            }
            let Some(slot) = self.voices.iter_mut().find(|v| v.is_none()) else {
                self.shared.full.fetch_add(1, Ordering::Relaxed);
                continue;
            };
            let d = f64::from_bits(p[1]);
            let pan = f64::from_bits(p[2]);
            let angle = (pan + 1.) * std::f64::consts::FRAC_PI_4;
            let hz = 2400. - d.min(300.) * 6.;
            *slot = Some(Voice {
                epoch,
                age: 0,
                at: f64::from_bits(p[3]),
                phase: 0.,
                loud: 40. / (40. + d),
                pan: [angle.cos(), angle.sin()],
                hz,
                filter: Filter::lowpass(hz, 0.7),
            });
        }
        let mut out = [0.; 2];
        for slot in &mut self.voices {
            let Some(v) = slot else {
                continue;
            };
            let t = f64::from(v.age) / RATE;
            if t >= 4. {
                *slot = None;
                continue;
            }
            let i = v.at as usize % self.noise.len();
            let k = v.at.fract();
            let noise = f64::from(self.noise[i]) * (1. - k)
                + f64::from(self.noise[(i + 1) % self.noise.len()]) * k;
            v.at = (v.at + 0.6) % self.noise.len() as f64;
            // Recompute only coefficients; retaining delay state avoids a
            // discontinuity while the source low-pass target sweeps downward.
            if v.age % 128 == 0 {
                let hz = if t < 0.05 {
                    v.hz
                } else {
                    160. + (v.hz - 160.) * (-(t - 0.05) / 0.4).exp()
                };
                v.filter.retune_lowpass(hz, 0.7);
            }
            let envelope = if t < 0.08 {
                1.3
            } else if t < 0.5 {
                0.5 + 0.8 * (-(t - 0.08) / 0.15).exp()
            } else {
                (0.5 + 0.8 * (-0.42_f64 / 0.15).exp()) * (-(t - 0.5) / 0.6).exp()
            };
            let mut sample = v.filter.sample(noise) * envelope * v.loud;
            if t < 0.65 {
                let frequency = 90. * (28_f64 / 90.).powf((t / 0.5).min(1.));
                v.phase += std::f64::consts::TAU * frequency / RATE;
                let gain = if t < 0.6 {
                    v.loud * 1.2 * (0.0005 / (v.loud * 1.2)).powf(t / 0.6)
                } else {
                    0.0005
                };
                sample += v.phase.sin() * gain;
            }
            for (c, o) in out.iter_mut().enumerate() {
                *o += (sample * v.pan[c]) as f32;
            }
            v.age += 1;
        }
        out
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn bounded_boom_queue_epoch_and_finite_decay_use_one_context(){
        let noise:Arc<[f32]>=(0..88_200).map(|i|((i as f64*0.071).sin()*0.45)as f32).collect();
        let(c,mut dsp)=Control::new(noise);
        let mut draws=0;
        assert!(!c.submit(0.,0.,0.,None,&mut||{draws+=1;0.4}));
        assert_eq!(draws,0,"muted preparation must not draw a sound offset");
        c.set_state(Gate{running:true,on:true,playing:true});
        for _ in 0..CAP{assert!(c.submit(20.,20.,0.,None,&mut||{draws+=1;0.4}));}
        assert!(!c.submit(20.,20.,0.,None,&mut||{draws+=1;0.4}));
        assert_eq!(draws,CAP);assert_eq!(c.dropped(),1);
        let first=dsp.frame();assert!(first.iter().all(|v|v.is_finite()));
        assert_eq!(dsp.voices.iter().flatten().count(),CAP);
        c.begin_epoch(2);assert_eq!(dsp.frame(),[0.;2]);
        assert!(dsp.voices.iter().all(Option::is_none),"Source reset cannot leak an old explosion");
        assert!(c.submit(20.,20.,0.,None,&mut||0.4));
        let(mut early,mut late)=(0.,0.);
        for i in 0..176_401{let p=dsp.frame();assert!(p.iter().all(|v|v.is_finite()));let e=p.into_iter().map(|v|f64::from(v).powi(2)).sum::<f64>();
            if i<22_050{early+=e;}
            if i>132_300{late+=e;}}
        assert!(early>0.&&late<early*0.01,"actual low-pass/noise/thump tail must decay");
        assert!(dsp.voices.iter().all(Option::is_none));
    }
}
