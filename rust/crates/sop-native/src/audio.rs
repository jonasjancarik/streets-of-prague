//! Native adapter: existing recordings, bounded sample work, pause and impact ducking.
use anyhow::{Context, Result};
use rodio::Source;
use sop_core::{driving::Controls, play::Game};
use sop_world::AssetSource;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
};
#[derive(Clone)]
pub struct Clip {
    samples: Arc<Vec<f32>>,
    rate: u32,
}
pub async fn clips(source: &impl AssetSource) -> Result<Vec<Clip>> {
    let mut clips = Vec::new();
    for file in [
        "engine-idle.wav",
        "engine-mid.wav",
        "roll.wav",
        "squeal.wav",
        "footfalls.wav",
        "crash-car-2.m4a",
    ] {
        let bytes = source.read(&format!("audio/{file}")).await?;
        let decoder = rodio::Decoder::builder()
            .with_byte_len(bytes.len() as u64)
            .with_seekable(true)
            .with_hint(file.rsplit('.').next().unwrap_or("wav"))
            .with_data(std::io::Cursor::new(bytes))
            .build()
            .with_context(|| format!("decode {file}"))?;
        let channels = decoder.channels().get() as usize;
        let rate = decoder.sample_rate().get();
        let raw: Vec<_> = decoder.collect();
        let samples = raw
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect();
        clips.push(Clip {
            samples: Arc::new(samples),
            rate,
        });
    }
    Ok(clips)
}
#[derive(Default)]
pub struct Parameters {
    speed: AtomicU32,
    engine: AtomicU32,
    tyres: AtomicU32,
    foot: AtomicU32,
    hit: AtomicU32,
    hit_time: AtomicU64,
    audible: AtomicBool,
}
pub struct Sound {
    _sink: rodio::MixerDeviceSink,
    pub parameters: Arc<Parameters>,
}
impl Sound {
    pub fn open(clips: Vec<Clip>) -> Result<Self> {
        let sink = rodio::DeviceSinkBuilder::open_default_sink()?;
        let parameters = Arc::new(Parameters::default());
        sink.mixer().add(Voice::new(clips, parameters.clone()));
        Ok(Self {
            _sink: sink,
            parameters,
        })
    }
    pub fn update(&self, g: &Game, ctl: Controls) {
        self.parameters.update(g, ctl);
    }
}
impl Parameters {
    pub fn update(&self, g: &Game, ctl: Controls) {
        let on = !g.paused;
        self.audible.store(on, Ordering::Relaxed);
        self.speed
            .store((g.car.speed() as f32).to_bits(), Ordering::Relaxed);
        self.engine.store(
            (if on && g.driving {
                0.08 + ctl.throttle.max(0.) as f32 * 0.035
            } else {
                0_f32
            })
            .to_bits(),
            Ordering::Relaxed,
        );
        self.tyres.store(
            (if on && g.driving {
                (g.car.skid_back as f32 * 0.045).min(0.045)
            } else {
                0_f32
            })
            .to_bits(),
            Ordering::Relaxed,
        );
        self.foot.store(
            (if on && !g.driving && g.walker.speed.abs() > 0.2 {
                0.075_f32
            } else {
                0.
            })
            .to_bits(),
            Ordering::Relaxed,
        );
        // Rendering a frozen scripted state must not restart its impact every frame.
        let event = g.elapsed.to_bits().wrapping_add(1);
        if on && g.last_impact > 0.8 && self.hit_time.swap(event, Ordering::Relaxed) != event {
            self.hit.store(
                ((g.last_impact as f32 / 14.).clamp(0.08, 0.6)).to_bits(),
                Ordering::Relaxed,
            );
        }
    }
}

pub struct Voice {
    clips: Vec<Clip>,
    parameters: Arc<Parameters>,
    phase: [f64; 5],
    crash: f64,
    crash_gain: f32,
    gain: f32,
}
impl Voice {
    fn new(clips: Vec<Clip>, parameters: Arc<Parameters>) -> Self {
        Self {
            clips,
            parameters,
            phase: [0.; 5],
            crash: 0.,
            crash_gain: 0.,
            gain: 0.,
        }
    }
    fn sample(&self, i: usize, position: f64) -> f32 {
        let clip = &self.clips[i];
        let len = clip.samples.len();
        if len < 2 {
            return 0.;
        }
        let at = position as usize;
        let k = (position - position.floor()) as f32;
        clip.samples[at % len] * (1. - k) + clip.samples[(at + 1) % len] * k
    }
}
impl Iterator for Voice {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if !self.parameters.audible.load(Ordering::Relaxed) {
            self.parameters.hit.store(0, Ordering::Relaxed);
            return Some(0.);
        }
        let load = |v: &AtomicU32| f32::from_bits(v.load(Ordering::Relaxed));
        let speed = load(&self.parameters.speed);
        let target = load(&self.parameters.engine);
        self.gain += (target - self.gain) * 0.002;
        let hit = self.parameters.hit.swap(0, Ordering::Relaxed);
        if hit != 0 {
            self.crash = 0.;
            self.crash_gain = f32::from_bits(hit);
        }
        let blend = (speed / 20.).clamp(0., 1.);
        let gains = [
            self.gain * (1. - blend),
            self.gain * blend,
            (speed / 30.).clamp(0., 1.) * self.gain * 0.18,
            load(&self.parameters.tyres),
            load(&self.parameters.foot),
        ];
        let duck = if self.crash_gain > 0.001 { 0.45 } else { 1. };
        let mut out = 0.;
        for (i, gain) in gains.iter().enumerate() {
            out += self.sample(i, self.phase[i]) * gain * duck;
            self.phase[i] = (self.phase[i]
                + self.clips[i].rate as f64 / 44100.
                    * if i < 2 { 1. + speed as f64 / 55. } else { 1. })
                % self.clips[i].samples.len().max(1) as f64;
        }
        if self.crash_gain > 0. {
            let clip = &self.clips[5];
            if self.crash < clip.samples.len() as f64 {
                out += self.sample(5, self.crash) * self.crash_gain;
                self.crash += clip.rate as f64 / 44100.;
            } else {
                self.crash_gain = 0.;
            }
        }
        Some(out.clamp(-0.95, 0.95))
    }
}
impl Source for Voice {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        1.try_into().unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        44100.try_into().unwrap()
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recordings_and_pause() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let assets = crate::assets::Assets::new(root.to_str().unwrap()).unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let clips = runtime.block_on(super::clips(&assets)).unwrap();
        assert_eq!(clips.len(), 6);
        assert!(
            clips
                .iter()
                .all(|c| c.samples.len() > 100 && c.samples.iter().all(|x| x.is_finite()))
        );
        for (name, speed, walk, skid, hit) in [
            ("idle", 0., false, 0., 0.),
            ("drive", 15., false, 0., 0.),
            ("skid", 15., false, 1., 0.),
            ("walk", 0., true, 0., 0.),
            ("impact", 10., false, 0., 14.),
        ] {
            let parameters = Arc::new(Parameters::default());
            let mut g = Game::default();
            g.driving = !walk;
            g.car.vx = speed;
            g.walker.speed = if walk { 3.6 } else { 0. };
            g.car.skid_back = skid;
            g.last_impact = hit;
            parameters.update(
                &g,
                Controls {
                    throttle: 0.6,
                    ..Default::default()
                },
            );
            let mut voice = Voice::new(clips.clone(), parameters.clone());
            let samples: Vec<f32> = voice.by_ref().take(44100 * 5).collect();
            assert!(samples.iter().all(|x| x.is_finite() && x.abs() <= 0.95));
            assert!(samples.iter().any(|x| x.abs() > 0.00001));
            if let Ok(out) = std::env::var("SOP_AUDIO_PROBE_DIR") {
                let out = std::path::Path::new(&out);
                std::fs::create_dir_all(out).unwrap();
                std::fs::write(
                    out.join(format!("{name}.f32")),
                    samples
                        .iter()
                        .flat_map(|s| s.to_le_bytes())
                        .collect::<Vec<_>>(),
                )
                .unwrap();
            }
            parameters.update(&g, Controls::default());
            assert_eq!(
                parameters.hit.load(Ordering::Relaxed),
                0,
                "repeated state replayed impact"
            );
            g.paused = true;
            parameters.update(&g, Controls::default());
            assert!(
                voice.take(4410).all(|x| x == 0.),
                "paused mixer emitted audio"
            );
        }
    }
}
