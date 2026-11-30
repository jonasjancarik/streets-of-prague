//! Native audio. Engine/tyre bed is MVP-only; source one-shot events are explicit.
#[allow(
    dead_code,
    reason = "Event entry points await integration-owner main wiring; offline tests exercise the backend"
)]
mod oneshot;
use anyhow::{Context, Result, ensure};
pub use oneshot::{OneShots, Stats as EventStats, Submit};
use rodio::Source;
use sop_app::sound::{DoorSpatial, EventStamp, FootfallInput, Gate};
use sop_core::{driving::Controls, play::Game};
use sop_world::AssetSource;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
};
#[derive(Clone)]
pub struct Clip {
    samples: Arc<Vec<f32>>,
    stereo: Arc<Vec<[f32; 2]>>,
    rate: u32,
    channels: u8,
}
impl Clip {
    fn silent() -> Self {
        Self {
            samples: Arc::new(Vec::new()),
            stereo: Arc::new(Vec::new()),
            rate: 44100,
            channels: 1,
        }
    }
    pub fn ready(&self) -> bool {
        self.samples.len() > 1 && self.samples.len() == self.stereo.len()
    }
}
pub async fn clips(source: &impl AssetSource) -> Result<Vec<Clip>> {
    let mut clips = Vec::new();
    let mut decoded_bytes = 0usize;
    for file in [
        "engine-idle.wav",
        "engine-mid.wav",
        "roll.wav",
        "squeal.wav",
        "footfalls.wav",
        "crash-car-2.m4a",
        "bump-door.m4a",
    ] {
        let decoded = async {
            let bytes = source.read(&format!("audio/{file}")).await?;
            ensure!(
                bytes.len() <= 64 * 1024 * 1024,
                "audio encoded byte budget exceeded"
            );
            let decoder = rodio::Decoder::builder()
                .with_byte_len(bytes.len() as u64)
                .with_seekable(true)
                .with_hint(file.rsplit('.').next().unwrap_or("wav"))
                .with_data(std::io::Cursor::new(bytes))
                .build()
                .with_context(|| format!("decode {file}"))?;
            let channels = decoder.channels().get() as usize;
            let rate = decoder.sample_rate().get();
            ensure!(
                (1..=2).contains(&channels) && (8000..=192000).contains(&rate),
                "unsupported audio channel/rate"
            );
            let limit = (rate as usize * 30).min(16 * 1024 * 1024 / 12) * channels;
            let raw: Vec<_> = decoder.take(limit + 1).collect();
            ensure!(
                raw.len() <= limit
                    && !raw.is_empty()
                    && raw.len() % channels == 0
                    && raw.iter().all(|v| v.is_finite()),
                "audio decoded frame/sample budget exceeded"
            );
            ensure!(
                decoded_bytes.saturating_add(raw.len() / channels * 12) <= 64 * 1024 * 1024,
                "audio bank PCM budget exceeded"
            );
            let samples: Vec<f32> = raw
                .chunks_exact(channels)
                .map(|frame| frame.iter().sum::<f32>() / channels as f32)
                .collect();
            let stereo = raw
                .chunks_exact(channels)
                .map(|frame| [frame[0], frame[channels - 1]])
                .collect();
            Ok::<_, anyhow::Error>(Clip {
                samples: Arc::new(samples),
                stereo: Arc::new(stereo),
                rate,
                channels: channels as u8,
            })
        }
        .await;
        clips.push(match decoded {
            Ok(clip) => {
                decoded_bytes += clip.samples.len() * 12;
                clip
            }
            Err(error) => {
                tracing::warn!(%error,file,"audio sample unavailable; game readiness unaffected");
                Clip::silent()
            }
        });
    }
    Ok(clips)
}
pub struct Parameters {
    speed: AtomicU32,
    engine: AtomicU32,
    tyres: AtomicU32,
    audible: AtomicBool,
    allowed: AtomicBool,
    paused: AtomicBool,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            speed: AtomicU32::new(0),
            engine: AtomicU32::new(0),
            tyres: AtomicU32::new(0),
            audible: AtomicBool::new(false),
            allowed: AtomicBool::new(true),
            paused: AtomicBool::new(false),
        }
    }
}
#[allow(
    dead_code,
    reason = "Source event API awaits integration-owner main wiring"
)]
pub struct Sound {
    _sink: rodio::MixerDeviceSink,
    pub parameters: Arc<Parameters>,
    pub events: OneShots,
    _clips: Arc<Vec<Clip>>,
    random: u64,
}
#[allow(
    dead_code,
    reason = "Source event API awaits integration-owner main wiring"
)]
impl Sound {
    pub fn open(clips: Vec<Clip>) -> Result<Self> {
        let sink = rodio::DeviceSinkBuilder::open_default_sink()?;
        let parameters = Arc::new(Parameters::default());
        let events = OneShots::new(&clips);
        let clips = Arc::new(clips);
        sink.mixer().add(Voice::with_shots(
            clips.clone(),
            parameters.clone(),
            events.shared.clone(),
        ));
        Ok(Self {
            _sink: sink,
            parameters,
            events,
            _clips: clips,
            random: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(1, |d| d.as_nanos() as u64)
                | 1,
        })
    }
    pub fn update(&self, g: &Game, ctl: Controls) {
        self.parameters.update(g, ctl);
        self.events.set_paused(g.paused);
    }
    pub fn set_state(&self, gate: Gate, quiet: bool) {
        let paused = self.parameters.paused.load(Ordering::Relaxed);
        self.events.set_state(gate, paused, quiet);
        self.parameters
            .allowed
            .store(gate.active(), Ordering::Relaxed);
        self.parameters
            .audible
            .store(gate.active() && !paused, Ordering::Relaxed);
    }
    pub fn door_shut(&mut self, stamp: EventStamp, spatial: DoorSpatial) -> Submit {
        self.events
            .door(stamp, spatial, || uniform(&mut self.random))
    }
    pub fn footfall(&mut self, stamp: EventStamp, input: FootfallInput) -> Submit {
        self.events
            .footfall(stamp, input, || uniform(&mut self.random))
    }
    pub fn event_stats(&self) -> EventStats {
        self.events.stats()
    }
}
#[allow(
    dead_code,
    reason = "Audio RNG is used by source events after main wiring"
)]
fn uniform(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}
impl Parameters {
    pub fn update(&self, g: &Game, ctl: Controls) {
        let on = !g.paused && self.allowed.load(Ordering::Relaxed);
        self.paused.store(g.paused, Ordering::Relaxed);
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
        // No footsteps or guessed crash events are synthesized from snapshots.
        // The source contact/event producers submit owned one-shots explicitly.
    }
}

pub struct Voice {
    clips: Arc<Vec<Clip>>,
    parameters: Arc<Parameters>,
    phase: [f64; 4],
    gain: f32,
    shots: oneshot::Mixer,
    right: Option<f32>,
}
impl Voice {
    #[cfg(test)]
    fn new(clips: Vec<Clip>, parameters: Arc<Parameters>) -> Self {
        let events = OneShots::new(&clips);
        Self::with_shots(Arc::new(clips), parameters, events.shared)
    }
    fn with_shots(
        clips: Arc<Vec<Clip>>,
        parameters: Arc<Parameters>,
        shared: Arc<oneshot::Shared>,
    ) -> Self {
        Self {
            clips,
            parameters,
            phase: [0.; 4],
            gain: 0.,
            shots: oneshot::Mixer::new(shared),
            right: None,
        }
    }
    fn sample(&self, i: usize, position: f64) -> f32 {
        let Some(clip) = self.clips.get(i) else {
            return 0.0;
        };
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
        let on = self.parameters.audible.load(Ordering::Relaxed);
        if let Some(right) = self.right.take() {
            return Some(if on { right } else { 0.0 });
        }
        let shots = self.shots.frame(&self.clips);
        if !on {
            self.right = Some(0.0);
            return Some(0.0);
        }
        let load = |v: &AtomicU32| f32::from_bits(v.load(Ordering::Relaxed));
        let speed = load(&self.parameters.speed);
        let target = load(&self.parameters.engine);
        self.gain += (target - self.gain) * 0.002;
        let blend = (speed / 20.).clamp(0., 1.);
        let gains = [
            self.gain * (1. - blend),
            self.gain * blend,
            (speed / 30.).clamp(0., 1.) * self.gain * 0.18,
            load(&self.parameters.tyres),
        ];
        let mut out = 0.;
        for (i, gain) in gains.iter().enumerate() {
            out += self.sample(i, self.phase[i]) * gain;
            self.phase[i] = (self.phase[i]
                + self.clips.get(i).map_or(44100, |c| c.rate) as f64 / 44100.
                    * if i < 2 { 1. + speed as f64 / 55. } else { 1. })
                % self.clips.get(i).map_or(1, |c| c.samples.len().max(1)) as f64;
        }
        // Retain the MVP bed's existing nominal level, but honor the shared
        // source metro/quiet master envelope. Its synthesis remains unqualified.
        out *= self.shots.bed_quiet_gain();
        self.right = Some((out + shots[1]).clamp(-0.95, 0.95));
        Some((out + shots[0]).clamp(-0.95, 0.95))
    }
}
impl Source for Voice {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        2.try_into().unwrap()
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
        assert_eq!(clips.len(), 7);
        assert!(
            clips
                .iter()
                .all(|c| c.samples.len() > 100 && c.samples.iter().all(|x| x.is_finite()))
        );
        for (name, speed, walk, skid, hit) in [
            ("idle", 0., false, 0., 0.),
            ("drive", 15., false, 0., 0.),
            ("skid", 15., false, 1., 0.),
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
            let samples: Vec<f32> = voice.by_ref().take(44100 * 2 * 5).collect();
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
            g.paused = true;
            parameters.update(&g, Controls::default());
            assert!(
                voice.take(4410).all(|x| x == 0.),
                "paused mixer emitted audio"
            );
        }
    }
    #[test]
    fn missing_recordings_are_not_game_readiness_failures_and_snapshots_create_no_events() {
        struct Missing;
        impl AssetSource for Missing {
            async fn read(&self, _: &str) -> Result<Vec<u8>> {
                anyhow::bail!("missing test recording")
            }
        }
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let clips = runtime.block_on(super::clips(&Missing)).unwrap();
        assert_eq!(clips.len(), 7);
        assert!(clips.iter().all(|c| !c.ready()));
        let p = Arc::new(Parameters::default());
        let mut g = Game::default();
        g.walker.speed = 3.6;
        g.last_impact = 14.0;
        p.update(&g, Controls::default());
        let v = Voice::new(clips, p);
        assert!(
            v.take(4410).all(|x| x == 0.0),
            "snapshot fabricated footfalls/crashes"
        );
        let p = Arc::new(Parameters::default());
        p.update(&Game::default(), Controls::default());
        assert!(Voice::new(Vec::new(), p).take(4410).all(|x| x == 0.0));
    }
    #[test]
    fn source_door_recording_offline_stereo_probe_without_a_device() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let source = crate::assets::Assets::new(root.to_str().unwrap()).unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let clips = runtime.block_on(super::clips(&source)).unwrap();
        assert!(clips[oneshot::DOOR].ready());
        let mut prior = 1.0f64;
        for distance in [0.0, 10.0, 40.0, 80.0] {
            let mut events = OneShots::new(&clips);
            events.set_state(
                Gate {
                    running: true,
                    on: true,
                    playing: true,
                },
                false,
                false,
            );
            assert!(matches!(
                events.door(
                    EventStamp {
                        epoch: 0,
                        sequence: 0
                    },
                    DoorSpatial {
                        distance,
                        east: 0.0,
                        north: distance,
                        right: Some(sop_app::sound::EarRight { x: 1.0, z: 0.0 })
                    },
                    || 0.5
                ),
                Submit::Queued(_)
            ));
            let mut mixer = oneshot::Mixer::new(events.shared.clone());
            let pcm: Vec<[f32; 2]> = (0..44100 * 2).map(|_| mixer.frame(&clips)).collect();
            let energy = pcm
                .iter()
                .flatten()
                .map(|x| f64::from(*x).powi(2))
                .sum::<f64>();
            let peak = pcm.iter().flatten().map(|x| x.abs()).fold(0.0f32, f32::max);
            assert!(energy > 0.0 && peak < 0.95);
            if distance > 0.0 {
                assert!(energy < prior);
            }
            prior = energy;
            if let Ok(dir) = std::env::var("SOP_AUDIO_PROBE_DIR") {
                let dir = std::path::Path::new(&dir);
                std::fs::create_dir_all(dir).unwrap();
                std::fs::write(
                    dir.join(format!("door-{distance:.0}.f32")),
                    pcm.iter()
                        .flatten()
                        .flat_map(|x| x.to_le_bytes())
                        .collect::<Vec<_>>(),
                )
                .unwrap();
                std::fs::write(dir.join("door-metadata.json"),serde_json::to_vec(&serde_json::json!({"clip_channels":clips[oneshot::DOOR].channels,"clip_rate":clips[oneshot::DOOR].rate,"clip_frames":clips[oneshot::DOOR].samples.len(),"output_channels":2,"output_rate":44100,"master":0.8,"bangs":1,"random":0.5})).unwrap()).unwrap();
            }
        }
    }
}
