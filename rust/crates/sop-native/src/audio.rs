//! Native source voices and explicit events through one shared source mixer.
mod boom;
#[path = "audio/metro.rs"]
pub mod metro;
mod gun;
#[allow(
    dead_code,
    reason = "Compressor diagnostics are also used by the offline reference harness"
)]
mod compressor;
#[allow(
    dead_code,
    reason = "Foreground graph under CPU qualification before explicit root wiring"
)]
mod foreground;
#[allow(
    dead_code,
    reason = "Source horn input is explicit; integration-owner host wires the real key events"
)]
mod horn;
#[allow(
    dead_code,
    reason = "Real traffic honks are wired by the integration owner"
)]
mod toot;
/// Traffic honk transport policy shared with the browser horns (#[path]).
pub(crate) mod honk;
#[allow(
    unused_imports,
    reason = "Source horn events are consumed by integration-owner host wiring"
)]
pub use horn::{Kind as HornKind, Stats as HornStats, Submit as HornSubmission};
#[allow(
    unused_imports,
    reason = "Actual ordered traffic honk producer is integration-owned"
)]
pub use toot::{Input as TootInput, Stats as TootStats, Submit as TootSubmission};
#[allow(
    dead_code,
    reason = "Bus controls for future source producers are exposed before host wiring"
)]
mod mixer;
#[allow(
    unused_imports,
    reason = "Explicit foreground input API awaits root main wiring"
)]
pub use foreground::{
    CarInput as ForegroundCar, EngineKind, Error as ForegroundError, Frame as ForegroundFrame,
    Qualification as ForegroundQualification, Stats as ForegroundStats,
    Submission as ForegroundSubmission, Surface, engine_kind,
};
#[allow(
    unused_imports,
    reason = "Shared mixer facade is consumed by integration-owner host wiring"
)]
pub use mixer::{Bus, Stats as MixStats, Submit as MixSubmit, Volumes as MixVolumes};
#[cfg(test)]
mod crash_ready;
#[cfg(test)]
mod lifecycle;
// CPU-only bridge for the sibling native traffic producer's tests. No device
// constructor or production Sound/Voice ownership boundary changes.
#[cfg(test)]
pub(crate) mod traffic_test_support {
    pub(crate) fn context() -> (super::Sound, super::Voice) {
        let (sound, voice, owner) = super::Sound::prepare_context(
            Vec::new(),
            super::MixVolumes::default(),
            false,
            true,
            17,
            None::<fn(super::RadioConstruction<'_>) -> anyhow::Result<super::RadioAttachment>>,
        )
        .unwrap();
        assert!(owner.is_none());
        (sound, *voice)
    }
    pub(crate) fn random(sound: &super::Sound) -> u64 {
        sound.random
    }
    pub(crate) fn audit_allocations(operation: impl FnOnce()) {
        super::oneshot::audit_allocations(operation);
    }
}
#[allow(
    dead_code,
    reason = "Event entry points await integration-owner main wiring; offline tests exercise the backend"
)]
mod oneshot;
mod radio;
#[cfg(not(windows))]
pub(crate) fn resolver_helper() -> Option<std::io::Result<()>> {
    radio::host_dns::helper()
}

pub(crate) fn install_data_dns() {
    sop_native::install_data_dns(radio::host_dns::Resolver::data());
}

pub(crate) fn weather_dns() -> impl reqwest::dns::Resolve {
    radio::host_dns::Resolver::new()
}
#[cfg(test)]
pub(crate) mod radio_test_support {
    use super::*;
    pub fn context<F>(
        volumes: MixVolumes,
        anc: bool,
        on: bool,
        factory: F,
    ) -> (Sound, Voice, RadioOwner)
    where
        F: FnOnce(RadioConstruction<'_>) -> anyhow::Result<RadioAttachment>,
    {
        let (sound, voice, owner) =
            Sound::prepare_context(vec![], volumes, anc, on, 0x1234, Some(factory)).unwrap();
        (sound, *voice, owner.unwrap())
    }
}
#[allow(
    unused_imports,
    reason = "Live radio requires explicit integration-owner attachment"
)]
pub use radio::live::{
    Car as RadioCar, Command as RadioCommand, Failure as RadioFailure,
    Prepared as PreparedLiveRadio, Session as LiveRadio, Shutdown as RadioShutdown,
    Status as LiveRadioStatus,
};
mod reflections;
#[allow(
    unused_imports,
    reason = "Opt-in controlled endpoint; native transport/producers remain unavailable"
)]
pub use radio::facade::{
    Attachment as RadioAttachment, Construction as RadioConstruction,
    ControlledEndpoint as ControlledRadioEndpoint, Error as RadioError, Owner as RadioOwner,
    PreparedAction as PreparedRadioAction, Readiness as RadioReadiness,
};
#[allow(
    unused_imports,
    reason = "Opt-in controlled endpoint; native transport/producers remain unavailable"
)]
pub use radio::{
    DecodedFrame as RadioDecodedFrame, DecodedMedia as RadioDecodedMedia, MediaKey as RadioMediaKey,
};
#[allow(
    dead_code,
    reason = "Actual complete rotor actor snapshots remain integration-owned"
)]
mod rotor;
#[allow(
    unused_imports,
    reason = "Integration owner supplies actual complete source rotor snapshots"
)]
pub use rotor::{
    Error as RotorError, Frame as RotorFrame, Input as RotorInput, Listener as RotorListener,
    Stats as RotorStats, Submit as RotorSubmission,
};
#[allow(
    dead_code,
    reason = "Explicit complete siren snapshots await real integration-owned responders"
)]
mod siren;
#[allow(
    dead_code,
    reason = "Tram backend is qualified; actual transit snapshots remain integration-owned"
)]
mod tram;
pub use tram::cab::{Frame as TramDesk, Key as TramKey};
#[allow(
    unused_imports,
    reason = "Integration owner supplies real source siren snapshots"
)]
pub use siren::{
    Error as SirenError, Frame as SirenFrame, Input as SirenInput, Kind as SirenKind,
    Listener as SirenListener, Stats as SirenStats, Submit as SirenSubmission,
};
#[allow(
    unused_imports,
    reason = "Integration owner supplies complete actual source tram snapshots"
)]
pub use tram::controller::{
    Actor as TramActor, Error as TramError, Frame as TramFrame, Listener as TramListener,
    Part as TramPart,
};
#[allow(
    unused_imports,
    reason = "Integration owner prepares actual all-nine tram banks off-thread"
)]
pub use tram::recordings::{Bank as TramBank, Error as TramBankError};
#[allow(
    unused_imports,
    reason = "Integration owner observes explicit tram submission/readiness outcomes"
)]
pub use tram::transport::{Stats as TramStats, Submit as TramSubmission};
#[allow(
    dead_code,
    reason = "Ambience readiness and pure targets precede any admitted live ambience producer"
)]
mod ambience;
#[allow(
    dead_code,
    reason = "Density raster preparation precedes actual native spatial admission"
)]
mod ambience_spatial;
#[allow(
    dead_code,
    reason = "Source crash facade awaits integration-owned actual ordered impacts"
)]
pub mod crash;
#[allow(
    unused_imports,
    reason = "Integration owner assembles the shared density map from the worker raster"
)]
pub use ambience_spatial::{
    DensityRaster, LoadError as DensityLoadError, Phase as DensityLoadPhase,
    load as load_density_raster,
};
#[allow(
    unused_imports,
    reason = "Integration owner prepares actual source crash recordings off-thread"
)]
pub use crash::recordings::{
    Error as CrashRecordingError, Name as CrashClip, Readiness as CrashRecordingReadiness,
    Recording as PreparedCrashRecording, prepare as prepare_crash_recording,
};
#[allow(
    unused_imports,
    reason = "Integration owner supplies actual source crash inputs and independent recordings"
)]
pub use crash::transport::{Error as CrashError, Stats as CrashStats, Submit as CrashSubmission};
#[allow(
    unused_imports,
    reason = "Integration owner supplies actual source crash inputs and independent recordings"
)]
pub use crash::{
    Error as CrashControlError, Input as CrashInput, Kind as CrashKind, Listener as CrashListener,
    Suppressed as CrashSuppressed,
};
#[allow(
    dead_code,
    reason = "Passing snapshots await an actual integration-owned traffic producer"
)]
mod passing;
mod wave;
#[allow(
    unused_imports,
    reason = "Integration owner will qualify and supply actual ambience world inputs"
)]
pub use ambience::{
    Attach as AmbienceAttachment, AttachError as AmbienceAttachError, Bank as AmbienceBank,
    BirdSeason, Error as AmbienceError, Failure as AmbienceFailure, Frame as SourceAmbienceFrame,
    Metadata as AmbienceMetadata, Name as AmbienceName, Prepared as PreparedAmbience,
    ReadinessError as AmbienceReadinessError, Recording as AmbienceRecording,
    Stats as AmbienceStats, Submit as AmbienceSubmission, Targets as AmbienceTargets,
    bank as ambience_bank, prepare as prepare_ambience, targets as ambience_targets,
};
#[allow(
    unused_imports,
    reason = "Explicit source traffic snapshots are integration-owned"
)]
pub use passing::{
    Error as PassingError, Frame as PassingFrame, Input as PassingInput,
    Listener as PassingListener, Occupied as PassingOccupied, Stats as PassingStats,
    Submit as PassingSubmission, Traits as PassingTraits, Two as PassingTwo,
};
#[allow(
    dead_code,
    reason = "Explicit weather snapshots await an actual integration-owned Weather producer"
)]
mod weather;
#[allow(
    unused_imports,
    reason = "Integration owner admits complete weather audio inputs"
)]
pub use weather::{
    Error as WeatherError, Frame as WeatherFrame, Stats as WeatherStats,
    Submit as WeatherSubmission,
};
/// Rate of the retained software context, before the OS sink resamples output.
pub const CONTEXT_SAMPLE_RATE: u32 = 44_100;
use anyhow::{Context, Result, ensure};
pub use oneshot::{OneShots, Stats as EventStats, Submit};
use rodio::Source;
use sop_app::sound::{DoorSpatial, EventStamp, FootfallInput, Gate};
use sop_core::{driving::Controls, play::Game};
use sop_world::AssetSource;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
/// Full source bank readiness only; no context attachment, actor or RNG work.
#[allow(
    dead_code,
    reason = "Integration owner controls asynchronous bank loading"
)]
pub async fn prepare_tram_bank(
    source: &impl AssetSource,
) -> std::result::Result<Arc<TramBank>, TramBankError> {
    tram::recordings::bank(source).await.map(Arc::new)
}
#[derive(Clone)]
pub struct Clip {
    samples: Arc<Vec<f32>>,
    stereo: Arc<Vec<[f32; 2]>>,
    rate: u32,
    channels: u8,
    crash_common: Option<crash::recordings::Common>,
}
impl Clip {
    fn silent() -> Self {
        Self {
            samples: Arc::new(Vec::new()),
            stereo: Arc::new(Vec::new()),
            rate: 44100,
            channels: 1,
            crash_common: None,
        }
    }
    pub fn ready(&self) -> bool {
        self.samples.len() > 1 && self.samples.len() == self.stereo.len()
    }
}
pub async fn clips(source: &impl AssetSource) -> Result<Vec<Clip>> {
    let mut clips = Vec::new();
    let mut decoded_bytes = 0usize;
    let mut common = crash::recordings::CommonBuilder::new();
    for file in [
        "engine-idle.wav",
        "engine-mid.wav",
        "roll.wav",
        "squeal.wav",
        "footfalls.wav",
        "crash-car-2.m4a",
        "bump-door.m4a",
    ] {
        if file == "crash-car-2.m4a" {
            let decoded = crash::recordings::prepare(source, CrashClip::Car2).await;
            let clip = match decoded {
                Ok(recording)
                    if decoded_bytes.saturating_add(recording.samples().len() * 12)
                        <= 64 * 1024 * 1024 =>
                {
                    let samples = recording.shared_samples();
                    let stereo = Arc::new(samples.iter().map(|&sample| [sample; 2]).collect());
                    decoded_bytes += samples.len() * 12;
                    if let Err(error) =
                        common.push(recording, true, 64 * 1024 * 1024 - decoded_bytes)
                    {
                        common.failures[CrashClip::Car2 as usize] = Some(error.failure);
                        tracing::warn!(%error,"optional crash recording unavailable");
                    }
                    Clip {
                        samples,
                        stereo,
                        rate: 44100,
                        channels: 1,
                        crash_common: None,
                    }
                }
                Ok(_) => {
                    common.failures[CrashClip::Car2 as usize] =
                        Some(crash::recordings::Failure::BankFull);
                    tracing::warn!("Car2 shared audio bank unique PCM cap exceeded");
                    Clip::silent()
                }
                Err(error) => {
                    common.failures[CrashClip::Car2 as usize] = Some(error.failure);
                    tracing::warn!(%error,"optional crash recording unavailable");
                    Clip::silent()
                }
            };
            clips.push(clip);
            continue;
        }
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
                crash_common: None,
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
    for name in crash::recordings::COMMON_CARS {
        if name == CrashClip::Car2 {
            continue;
        }
        match crash::recordings::prepare(source, name).await {
            Ok(recording) => {
                match common.push(recording, false, 64 * 1024 * 1024 - decoded_bytes) {
                    Ok(bytes) => decoded_bytes += bytes,
                    Err(error) => {
                        common.failures[name as usize] = Some(error.failure);
                        tracing::warn!(%error,"optional crash recording unavailable");
                    }
                }
            }
            Err(error) => {
                common.failures[name as usize] = Some(error.failure);
                tracing::warn!(%error,"optional crash recording unavailable");
            }
        }
    }
    // Preserve all seven established generic indices; immutable optional crash
    // metadata rides with Clip5, including independently failed asset outcomes.
    clips[5].crash_common = Some(common.finish());
    Ok(clips)
}
pub struct Parameters {
    audible: AtomicBool,
    allowed: AtomicBool,
    paused: AtomicBool,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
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
    // None only while the private context is prepared, before sink publication.
    _sink: Option<Box<output::Output>>,
    pub parameters: Arc<Parameters>,
    pub events: OneShots,
    foreground: foreground::Foreground,
    horn: horn::Control,
    toots: toot::Control,
    sirens: siren::Control,
    weather: weather::Control,
    passing: passing::Control,
    ambience: ambience::LoopControl,
    trams: tram::transport::Control,
    rotors: rotor::Control,
    crashes: crash::transport::Control,
    boom:boom::Control,
    pub metro:metro::Control,
    gun:gun::Control,
    mix: mixer::Control,
    _clips: Arc<Vec<Clip>>,
    random: u64,
    radio: Option<radio::Link>,
    _radio_retained: Option<Arc<dyn std::any::Any + Send + Sync>>,
}
#[allow(
    dead_code,
    reason = "Source event API awaits integration-owner main wiring"
)]
impl Sound {
    pub fn output_online(&self) -> bool {
        self._sink.as_ref().is_none_or(|s| s.online())
    }

    pub fn poll_output(&mut self, runtime: &tokio::runtime::Runtime, visible: bool) {
        if let Some(output) = &mut self._sink {
            output.poll(runtime, visible);
        }
    }

    pub fn clock_frames(&self) -> u64 {
        self.mix.clock_frames()
    }
    pub fn open(clips: Vec<Clip>) -> Result<Self> {
        Self::open_with_mix(clips, MixVolumes::default(), false, true)
    }
    /// Apply actual saved sound settings before audio starts. No storage/UI policy.
    pub fn open_with_mix(
        clips: Vec<Clip>,
        volumes: MixVolumes,
        anc: bool,
        on: bool,
    ) -> Result<Self> {
        ensure!(
            volumes
                .0
                .iter()
                .all(|v| v.is_finite() && (0.0..=2.0).contains(v)),
            "invalid source mixer settings"
        );
        let sink = output::Device::open();
        let (mut sound, voice, owner) = Self::prepare_context(
            clips,
            volumes,
            anc,
            on,
            Self::initial_random(),
            None::<fn(RadioConstruction<'_>) -> Result<RadioAttachment>>,
        )?;
        debug_assert!(owner.is_none());
        sound._sink = Some(output::Output::new(sink, voice));
        Ok(sound)
    }
    /// Opt-in controlled or live radio attachment. The supplied typed factory
    /// owns actual backend readiness; this adds no implicit native producer.
    /// The factory must return its attachment immediately after successful source
    /// registration; throwing/reentering or abandoning an already delivered
    /// source listener is a provider contract violation, not a rollback receipt.
    pub fn open_with_radio<F>(
        clips: Vec<Clip>,
        volumes: MixVolumes,
        anc: bool,
        on: bool,
        factory: F,
    ) -> Result<(Self, RadioOwner)>
    where
        F: FnOnce(RadioConstruction<'_>) -> Result<RadioAttachment>,
    {
        ensure!(
            volumes
                .0
                .iter()
                .all(|v| v.is_finite() && (0.0..=2.0).contains(v)),
            "invalid source mixer settings"
        );
        let sink = output::Device::open();
        let (mut sound, voice, owner) = Self::prepare_context(
            clips,
            volumes,
            anc,
            on,
            Self::initial_random(),
            Some(factory),
        )?;
        sound._sink = Some(output::Output::new(sink, voice));
        Ok((
            sound,
            owner.expect("opt-in factory constructed actual owner"),
        ))
    }
    fn initial_random() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64)
            | 1
    }
    // Keep cold callback construction out of caller/menu event stack frames.
    #[inline(never)]
    fn prepare_context<F>(
        clips: Vec<Clip>,
        volumes: MixVolumes,
        anc: bool,
        on: bool,
        mut random: u64,
        factory: Option<F>,
    ) -> Result<(Self, Box<Voice>, Option<RadioOwner>)>
    where
        F: FnOnce(RadioConstruction<'_>) -> Result<RadioAttachment>,
    {
        let (mix, processor) = mixer::Control::with_settings(volumes, anc, on)
            .map_err(|_| anyhow::anyhow!("invalid source mixer settings"))?;
        let parameters = Arc::new(Parameters::default());
        let mut events = OneShots::new(&clips);
        let clips = Arc::new(clips);
        let (foreground, mixer) = if factory.is_some() {
            let noise = (0..88200)
                .map(|_| (uniform(&mut random) * 2. - 1.) as f32)
                .collect::<Arc<[f32]>>();
            foreground::Foreground::new_with_noise(noise)
                .map_err(|e| anyhow::anyhow!("shared source noise: {e:?}"))?
        } else {
            foreground::Foreground::new(random % 2_147_483_646 + 1)
        };
        // Opt-in source noise -> clack -> Weather -> Radio -> Siren draw order.
        // Default seeded-noise behavior and global Session RNG remain separate.
        let clack = tram::transport::prepare_clack(|| uniform(&mut random))
            .map_err(|e| anyhow::anyhow!("source tram clack initialization: {e:?}"))?;
        let (trams, tram_dsp) = tram::transport::Control::new(clack)
            .map_err(|e| anyhow::anyhow!("source tram initialization: {e:?}"))?;
        let (weather, weather_dsp) =
            weather::Control::new(foreground.noise(), || uniform(&mut random))
                .map_err(|e| anyhow::anyhow!("source weather initialization: {e:?}"))?;
        let radio = factory
            .map(|make| {
                make(RadioConstruction {
                    noise: foreground.noise(),
                    mix: &mix,
                    random: &mut random,
                    on,
                    radio_volume: volumes.0[Bus::Radio as usize],
                })
            })
            .transpose()?;
        let (passing, passing_dsp) = passing::Control::new(foreground.noise())
            .map_err(|e| anyhow::anyhow!("source passing initialization: {e:?}"))?;
        // Source RotorVoice follows PassingVoice and consumes no random draws.
        let (rotors, rotor_dsp) = rotor::Control::new(foreground.noise())
            .map_err(|e| anyhow::anyhow!("source rotor initialization: {e:?}"))?;
        let (ambience, ambience_dsp) = ambience::LoopControl::new();
        let (mut crashes, crash_dsp) =
            crash::transport::Control::new(foreground.noise(), mix.shared.clone())
                .map_err(|e| anyhow::anyhow!("source crash initialization: {e:?}"))?;
        for common in clips.iter().filter_map(|clip| clip.crash_common.as_ref()) {
            crashes.attach_common(common);
        }
        let processor = processor.with_crashes(crash_dsp);
        let (horn, horn_dsp) = horn::Control::new();
        let (toots, toot_dsp) = toot::Control::new();
        let (sirens, siren_dsp) = siren::Control::new(|| uniform(&mut random))
            .map_err(|e| anyhow::anyhow!("source siren initialization: {e:?}"))?;
        let (boom,boom_dsp)=boom::Control::new(foreground.noise());
        let (gun,gun_dsp)=gun::Control::new(foreground.noise())?;
        let (metro,metro_dsp)=metro::Control::new();
        events.attach_mix(mix.shared.clone());
        // Heap once before installing optional retained DSP. Consuming Voice
        // builders would copy this ~56 KiB callback through several temporaries.
        let mut voice = Box::new(Voice::with_weather(
            clips.clone(),
            parameters.clone(),
            events.shared.clone(),
            mixer,
            processor,
            horn_dsp,
            siren_dsp,
            weather_dsp,
        ));
        voice.passing = Some(passing_dsp);
        voice.ambience = Some(ambience_dsp);
        voice.trams = Some(tram_dsp);
        voice.rotors = Some(rotor_dsp);
        voice.toots = Some(toot_dsp);
        voice.boom=Some(boom_dsp);
        voice.metro=Some(metro_dsp);
        voice.gun=Some(gun_dsp);
        let (radio_link, radio_retained, radio_owner) = if let Some(r) = radio {
            assert!(
                Arc::ptr_eq(&r.mixer, &mix.shared),
                "foreign radio construction hook/context"
            );
            voice.radio = Some(r.callback);
            (Some(r.link), Some(r.retained), Some(r.owner))
        } else {
            (None, None, None)
        };
        Ok((
            Self {
                _sink: None,
                parameters,
                events,
                foreground,
                horn,
                toots,
                sirens,
                weather,
                passing,
                ambience,
                trams,
                rotors,
                crashes,
                boom,
                metro,
                gun,
                mix,
                _clips: clips,
                random,
                radio: radio_link,
                _radio_retained: radio_retained,
            },
            voice,
            radio_owner,
        ))
    }
    pub fn update(&self, g: &Game, ctl: Controls) {
        // Snapshot telemetry only. Actual context pause/resume requests are
        // explicit in set_state, including source resume while gameplay pauses.
        self.parameters.update(g, ctl);
    }
    /// Authoritative actual audio-context state, owned by the host.
    /// running alone clocks retained DSP; each event keeps its source admission
    /// guard. Source crash ignores playing, and checks running/on itself.
    pub fn set_state(&self, gate: Gate, quiet: bool) {
        // Hold the shared clock before changing producers; resume after them.
        if !gate.running {
            self.mix.set_state(gate, quiet);
        }
        self.set_producer_state(gate, quiet);
        if gate.running {
            self.mix.set_state(gate, quiet);
        }
    }
    /// Synchronize an actual context observation after a source preference
    /// toggle. Unlike set_state (a source update), this issues no master/quiet
    /// automation, including after a Full result. `quiet` is the existing
    /// source quiet value; this method preserves the mixer's quiet flag.
    pub fn sync_source_state(&self, gate: Gate, quiet: bool) {
        if !gate.running {
            self.mix.source_state(gate);
        }
        self.set_producer_state(gate, quiet);
        if gate.running {
            self.mix.source_state(gate);
        }
    }
    fn set_producer_state(&self, gate: Gate, quiet: bool) {
        if let Some(radio) = &self.radio {
            radio.set_running(gate.running);
        }
        self.events.set_state(gate, false, quiet);
        self.foreground.set_paused(false);
        self.mix.set_paused(false);
        self.foreground.set_state(gate, quiet);
        self.horn.set_state(gate);
        self.toots.set_state(gate);
        self.sirens.set_state(gate);
        self.weather.set_state(gate);
        self.passing.set_state(gate);
        self.ambience.set_state(gate);
        self.trams.set_state(gate);
        self.rotors.set_state(gate);
        self.crashes.set_state(gate);
        self.boom.set_state(gate);
        self.metro.set_state(gate);
        self.gun.set_state(gate);
        self.parameters
            .allowed
            .store(gate.active(), Ordering::Relaxed);
        self.parameters
            .audible
            .store(gate.running && gate.on, Ordering::Relaxed);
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
    pub fn footfall_reflections_ready(&self) -> bool {
        self.events.reflections_ready()
    }
    pub fn begin_epoch(&mut self, epoch: u64) {
        self.events.begin_epoch(epoch);
        self.foreground.begin_epoch(epoch);
        self.horn.begin_epoch(epoch);
        self.toots.begin_epoch(epoch);
        self.sirens.begin_epoch(epoch);
        self.weather.begin_epoch(epoch);
        self.passing.begin_epoch(epoch);
        self.ambience.begin_epoch(epoch);
        self.trams.begin_epoch(epoch);
        self.rotors.begin_epoch(epoch);
        self.crashes.begin_epoch(epoch);
        self.boom.begin_epoch(epoch);
        self.metro.begin_epoch(epoch);
        self.gun.begin_epoch(epoch);
        self.mix.begin_epoch(epoch);
    }
    pub fn boom(&mut self,d:f64,dx:f64,dy:f64,right:Option<sop_app::sound::EarRight>)->bool{self.boom.submit(d,dx,dy,right,&mut||uniform(&mut self.random))}
    pub fn boom_dropped(&self)->u64{self.boom.dropped()}
    pub fn shot(&mut self,d:f64,dx:f64,dy:f64,right:Option<sop_app::sound::EarRight>)->bool{self.gun.submit(d,dx,dy,right,&mut||uniform(&mut self.random))}
    pub fn gun_dropped(&self)->u64{self.gun.dropped()}
    pub fn gun_runtime_bytes(&self)->usize{gun::allocation_bytes()}
    pub fn foreground(&mut self, frame: ForegroundFrame) -> ForegroundSubmission {
        self.foreground.submit(frame)
    }
    pub fn foreground_stats(&self) -> ForegroundStats {
        self.foreground.stats()
    }
    pub fn toot(&mut self, input: TootInput) -> TootSubmission {
        let mix = &self.mix;
        self.toots
            .submit(input, || mix.clock_frames(), || uniform(&mut self.random))
    }
    pub fn toot_stats(&self) -> TootStats {
        self.toots.stats()
    }
    pub fn foreground_qualification() -> ForegroundQualification {
        let mut q = foreground::Foreground::qualification();
        q.anc = true;
        q.duck = true;
        q.global_compressor = true;
        q
    }
    pub fn set_foreground_mix(
        &self,
        engine: f32,
        tyres: f32,
        anc: bool,
        duck: f32,
    ) -> Result<(), ForegroundError> {
        if duck != 1.0 {
            return self.foreground.set_mix(engine, tyres, false, duck);
        }
        match self.mix.foreground(engine, tyres, anc) {
            MixSubmit::Queued => self.foreground.set_mix(engine, tyres, false, 1.0),
            MixSubmit::Full => Err(ForegroundError::Full),
            _ => Err(ForegroundError::Invalid),
        }
    }
    pub fn set_mix(&self, volumes: MixVolumes, anc: bool) -> MixSubmit {
        self.mix.settings(volumes, anc)
    }
    pub fn set_volume(&self, bus: Bus, value: f32) -> MixSubmit {
        self.mix.volume(bus, value)
    }
    pub fn set_anc(&self, on: bool) -> MixSubmit {
        self.mix.anc(on)
    }
    /// Source toggle master automation only. The host applies its context
    /// request afterwards and synchronizes the actual Gate before any later
    /// event producer. This does not infer pause/playing or resume a context.
    pub fn set_source_on(&self, on: bool) -> MixSubmit {
        self.mix.source_on(on)
    }
    /// Only an admitted source crash may produce this dip; no snapshot inference.
    pub fn duck(&mut self, stamp: EventStamp, dip: f64) -> MixSubmit {
        self.mix.duck(stamp, dip)
    }
    pub fn mix_stats(&self) -> MixStats {
        self.mix.stats()
    }
    /// A real source input callback, never inferred from car/Game snapshots.
    pub fn horn(&mut self, held: bool, kind: HornKind) -> HornSubmission {
        self.horn.set(held, kind)
    }
    pub fn horn_stats(&self) -> HornStats {
        self.horn.stats()
    }
    pub fn sirens(&mut self, frame: SirenFrame<'_>) -> SirenSubmission {
        let time = self.mix.clock_frames();
        self.sirens
            .submit(frame, time, || uniform(&mut self.random))
    }
    pub fn siren_stats(&self) -> SirenStats {
        self.sirens.stats()
    }
    pub fn weather(&mut self, frame: WeatherFrame) -> WeatherSubmission {
        let time = self.mix.clock_frames();
        self.weather
            .submit(frame, time, || uniform(&mut self.random))
    }
    pub fn weather_stats(&self) -> WeatherStats {
        self.weather.stats()
    }
    pub fn traffic_environment(&self, aloft: f64) -> MixSubmit {
        self.mix.traffic_environment(aloft)
    }
    pub fn passing(&mut self, frame: PassingFrame<'_>) -> PassingSubmission {
        self.passing.submit(frame)
    }
    pub fn passing_stats(&self) -> PassingStats {
        self.passing.stats()
    }
    /// Source environment automation is separate from snapshot publication so
    /// the host can preserve global Sound.update order and observe both results.
    pub fn tram_environment(&self, aloft: f64) -> MixSubmit {
        self.mix.tram_environment(aloft)
    }
    pub fn attach_tram_bank(&mut self, bank: Arc<TramBank>) -> std::result::Result<(), TramError> {
        let clock = &self.mix;
        let random = &mut self.random;
        self.trams
            .attach(bank, || clock.clock_frames(), || uniform(random))
    }
    pub fn tram_desk(&self, frame: Option<TramDesk>) {
        self.trams.desk(frame);
    }
    pub fn tram_key(&self, key: TramKey) {
        self.trams.key(key);
    }
    pub fn trams(&mut self, frame: TramFrame<'_>) -> TramSubmission {
        let clock = &self.mix;
        let random = &mut self.random;
        self.trams
            .submit(frame, || clock.clock_frames(), || uniform(random))
    }
    pub fn tram_ready(&self) -> bool {
        self.trams.ready()
    }
    pub fn tram_stats(&self) -> TramStats {
        self.trams.stats()
    }
    pub fn tram_retained_pcm_bytes(&self) -> usize {
        self.trams.retained_pcm_bytes()
    }
    pub fn rotors(&mut self, frame: RotorFrame<'_>) -> RotorSubmission {
        let clock = &self.mix;
        self.rotors.submit(frame, || clock.clock_frames())
    }
    pub fn rotor_stats(&self) -> RotorStats {
        self.rotors.stats()
    }
    /// Actual shared noise, already retained by foreground; not additional PCM.
    pub fn rotor_shared_noise_bytes(&self) -> usize {
        self.rotors.retained_pcm_bytes()
    }
    pub fn rotor_retained_table_bytes(&self) -> usize {
        self.rotors.retained_table_bytes()
    }
    pub fn attach_ambience(&mut self, prepared: PreparedAmbience) -> AmbienceAttachment {
        let clock = &self.mix;
        let random = &mut self.random;
        self.ambience
            .attach(prepared, || clock.clock_frames(), || uniform(random))
    }
    pub fn ambience(&mut self, frame: SourceAmbienceFrame) -> AmbienceSubmission {
        let clock = &self.mix;
        self.ambience.submit(frame, || clock.clock_frames())
    }
    pub fn ambience_ready(&self) -> bool {
        self.ambience.ready()
    }
    pub fn ambience_stats(&self) -> AmbienceStats {
        self.ambience.stats()
    }
    /// Copy the actual source event and listener state at their synchronous
    /// invocation. Aggregate damage/last_impact is not a qualified producer.
    pub fn crash(&mut self, input: CrashInput, listener: CrashListener) -> CrashSubmission {
        let clock = &self.mix;
        let random = &mut self.random;
        self.crashes
            .submit(input, listener, || clock.clock_frames(), || uniform(random))
    }
    pub fn tree_crash(&mut self, input: crash::TreeInput, listener: CrashListener) -> CrashSubmission {
        let clock = &self.mix;
        let random = &mut self.random;
        self.crashes
            .submit_tree(input, listener, || clock.clock_frames(), || uniform(random))
    }
    pub fn lamp_crash(&mut self,input:crash::LampInput,listener:CrashListener)->CrashSubmission{let clock=&self.mix;let random=&mut self.random;self.crashes.submit_lamp(input,listener,||clock.clock_frames(),||uniform(random))}
    pub fn sign_crash(&mut self,input:crash::SignInput,listener:CrashListener)->CrashSubmission{let clock=&self.mix;let random=&mut self.random;self.crashes.submit_sign(input,listener,||clock.clock_frames(),||uniform(random))}
    pub fn pole_crash(&mut self,input:crash::PoleInput,listener:CrashListener)->CrashSubmission{let clock=&self.mix;let random=&mut self.random;self.crashes.submit_pole(input,listener,||clock.clock_frames(),||uniform(random))}
    pub fn shelter_crash(&mut self,input:crash::ShelterInput,listener:CrashListener)->CrashSubmission{let clock=&self.mix;let random=&mut self.random;self.crashes.submit_shelter(input,listener,||clock.clock_frames(),||uniform(random))}
    #[cfg(feature="rapier-physics")]
    pub fn loose_crash(&mut self,input:CrashInput,epoch:u32,target:crate::native_physics::loose_effects::Target,listener:CrashListener)->CrashSubmission{
        let clock=&self.mix;
        let random=&mut self.random;
        use crate::native_physics::loose_effects::Target;
        let key = match target {
            Target::Rail => crash::SourceKey::Loose {epoch, tram:true},
            Target::Piece(_) => crash::SourceKey::Loose {epoch, tram:false},
            Target::Car(_) => crash::SourceKey::LooseCar {epoch},
        };
        self.crashes.submit_loose(input,key,listener,||clock.clock_frames(),||uniform(random))
    }
    pub fn board_crash(&mut self,input:crash::BoardInput,listener:CrashListener)->CrashSubmission {
        let clock=&self.mix;let random=&mut self.random;
        self.crashes.submit_board(input,listener,||clock.clock_frames(),||uniform(random))
    }
    pub fn attach_crash_recording(
        &mut self,
        recording: PreparedCrashRecording,
    ) -> std::result::Result<(), CrashRecordingError> {
        self.crashes.attach(recording)
    }
    pub fn crash_stats(&self) -> CrashStats {
        self.crashes.stats()
    }
    pub fn crash_retained_pcm_bytes(&self) -> usize {
        self.crashes.retained_pcm_bytes()
    }
    pub fn crash_recording_readiness(&self) -> CrashRecordingReadiness {
        self.crashes.recording_readiness()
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
    pub fn update(&self, g: &Game, _ctl: Controls) {
        self.paused.store(g.paused, Ordering::Relaxed);
        // This is gameplay telemetry, not the actual context clock. set_state
        // alone owns allowed/audible; source resume may occur during Game.pause.
    }
}

#[path = "audio/device_voice.rs"]
mod device_voice;
#[path = "audio/output.rs"]
mod output;

pub struct Voice {
    clips: Arc<Vec<Clip>>,
    shots: oneshot::Mixer,
    boom:Option<boom::Dsp>,
    metro:Option<metro::Dsp>,
    gun:Option<gun::Dsp>,
    foreground: foreground::Mixer,
    horn: horn::Dsp,
    toots: Option<toot::Dsp>,
    sirens: siren::Dsp,
    weather: Option<weather::Dsp>,
    passing: Option<passing::Dsp>,
    ambience: Option<ambience::LoopDsp>,
    trams: Option<tram::dsp::Dsp>,
    rotors: Option<rotor::dsp::Dsp>,
    mix: mixer::Processor,
    right: Option<f32>,
    radio: Option<radio::Callback>,
}
impl Voice {
    #[cfg(test)]
    fn new(clips: Vec<Clip>, parameters: Arc<Parameters>) -> Self {
        let events = OneShots::new(&clips);
        let (_, foreground) = foreground::Foreground::new(7);
        let (_, mix) = mixer::Control::new();
        Self::with_shots(Arc::new(clips), parameters, events.shared, foreground, mix)
    }
    #[cfg(test)]
    fn with_shots(
        clips: Arc<Vec<Clip>>,
        _parameters: Arc<Parameters>,
        shared: Arc<oneshot::Shared>,
        foreground: foreground::Mixer,
        mix: mixer::Processor,
    ) -> Self {
        let (_, horn) = horn::Control::new();
        Self::with_horn(clips, _parameters, shared, foreground, mix, horn)
    }
    #[cfg(test)]
    fn with_horn(
        clips: Arc<Vec<Clip>>,
        _parameters: Arc<Parameters>,
        shared: Arc<oneshot::Shared>,
        foreground: foreground::Mixer,
        mix: mixer::Processor,
        horn: horn::Dsp,
    ) -> Self {
        let (_, sirens) = siren::Control::new(|| 0.5).unwrap();
        Self::with_sirens(clips, _parameters, shared, foreground, mix, horn, sirens)
    }
    fn with_sirens(
        clips: Arc<Vec<Clip>>,
        _parameters: Arc<Parameters>,
        shared: Arc<oneshot::Shared>,
        foreground: foreground::Mixer,
        mix: mixer::Processor,
        horn: horn::Dsp,
        sirens: siren::Dsp,
    ) -> Self {
        Self {
            clips,
            shots: oneshot::Mixer::new(shared),
            boom:None,
            metro:None,
            gun:None,
            foreground,
            horn,
            toots: None,
            sirens,
            weather: None,
            passing: None,
            ambience: None,
            trams: None,
            rotors: None,
            mix,
            right: None,
            radio: None,
        }
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Private prepared voice assembly keeps existing qualified test constructors unchanged"
    )]
    fn with_weather(
        clips: Arc<Vec<Clip>>,
        parameters: Arc<Parameters>,
        shared: Arc<oneshot::Shared>,
        foreground: foreground::Mixer,
        mix: mixer::Processor,
        horn: horn::Dsp,
        sirens: siren::Dsp,
        weather: weather::Dsp,
    ) -> Self {
        let mut voice = Self::with_sirens(clips, parameters, shared, foreground, mix, horn, sirens);
        voice.weather = Some(weather);
        voice
    }
    #[cfg(test)]
    fn with_passing(mut self, passing: passing::Dsp) -> Self {
        self.passing = Some(passing);
        self
    }
    #[cfg(test)]
    fn with_ambience(mut self, ambience: ambience::LoopDsp) -> Self {
        self.ambience = Some(ambience);
        self
    }
    #[cfg(test)]
    fn with_trams(mut self, trams: tram::dsp::Dsp) -> Self {
        self.trams = Some(trams);
        self
    }
    #[cfg(test)]
    fn with_rotors(mut self, rotors: rotor::dsp::Dsp) -> Self {
        self.rotors = Some(rotors);
        self
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "Legacy offline Voice builder; production installs boxed fields in place"
    )]
    fn with_radio(mut self, radio: radio::Callback) -> Self {
        self.radio = Some(radio);
        self
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "Legacy offline Voice builder; production installs boxed fields in place"
    )]
    fn with_toots(mut self, toots: toot::Dsp) -> Self {
        self.toots = Some(toots);
        self
    }
}
impl Iterator for Voice {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        if let Some(radio) = &mut self.radio {
            radio.poll();
        }
        if !self.mix.running() {
            let output = self.mix.frame([[0.0; 2]; 9]);
            self.right = Some(output[1]);
            return Some(output[0]);
        }
        let shots = self.shots.buses(&self.clips);
        let foreground = self.foreground.buses();
        let mut buses = [[0.0; 2]; 9];
        buses[Bus::Engine as usize] = [foreground[0] as f32; 2];
        buses[Bus::Tyres as usize] = [foreground[1] as f32; 2];
        buses[Bus::Bangs as usize] = shots[0];
        let boom=self.boom.as_mut().map_or([0.;2],boom::Dsp::frame);
        for ch in 0..2{buses[Bus::Bangs as usize][ch]+=boom[ch];}
        let gun=self.gun.as_mut().map_or([0.;2],gun::Dsp::frame);
        for ch in 0..2{buses[Bus::Bangs as usize][ch]+=gun[ch];}
        buses[Bus::City as usize] = shots[1];
        let ambience = self
            .ambience
            .as_mut()
            .map_or([0.0; 2], ambience::LoopDsp::frame);
        for ch in 0..2 {
            buses[Bus::City as usize][ch] += ambience[ch];
        }
        buses[Bus::Horns as usize] = [self.horn.sample(); 2];
        let toots = self.toots.as_mut().map_or([0.; 2], toot::Dsp::frame);
        for ch in 0..2 {
            buses[Bus::Horns as usize][ch] += toots[ch];
        }
        let sirens = self.sirens.frame();
        for (channel, siren) in sirens.into_iter().enumerate() {
            buses[Bus::Horns as usize][channel] += siren;
        }
        buses[Bus::Weather as usize] = [self.weather.as_mut().map_or(0.0, weather::Dsp::sample); 2];
        buses[Bus::Traffic as usize] = self.passing.as_mut().map_or([0.0; 2], passing::Dsp::frame);
        buses[Bus::Trams as usize] = self.trams.as_mut().map_or([0.; 2], tram::dsp::Dsp::frame);
        let rotors = self
            .rotors
            .as_mut()
            .map_or([[0.; 2]; 2], rotor::dsp::Dsp::frame);
        for ch in 0..2 {
            buses[Bus::Engine as usize][ch] += rotors[0][ch];
            buses[Bus::Traffic as usize][ch] += rotors[1][ch];
        }
        buses[Bus::Radio as usize] = self.radio.as_mut().map_or([0.; 2], radio::Callback::frame);
        if let Some(metro) = &mut self.metro {
            let own = metro.frame();
            let street = metro.street();
            if street < 1. { for (i, bus) in buses.iter_mut().enumerate() { if i != Bus::Radio as usize { for x in bus { *x *= street; } } } }
            for ch in 0..2 { buses[Bus::City as usize][ch] += own[ch]; }
        }
        let output = self.mix.frame(buses);
        self.right = Some(output[1]);
        Some(output[0])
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
        CONTEXT_SAMPLE_RATE.try_into().unwrap()
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_engine_tyres_door_share_one_real_callback_graph_without_a_device() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../../tests/fixtures/mixer.json")).unwrap();
        let c = fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == "foreground-door")
            .unwrap();
        // A controlled clip tests graph composition, not recording decoding or a replacement asset.
        let samples: Vec<f32> = (0..5292)
            .map(|i| {
                (0.18
                    * (2.0 * std::f64::consts::PI * 180.0 * i as f64 / 44100.0).sin()
                    * (-f64::from(i) / 3000.0).exp()) as f32
            })
            .collect();
        let stereo = samples.iter().map(|v| [*v; 2]).collect();
        let mut clips = vec![Clip::silent(); 7];
        clips[oneshot::DOOR] = Clip {
            samples: Arc::new(samples),
            stereo: Arc::new(stereo),
            rate: 44100,
            channels: 1,
            crash_common: None,
        };
        let (mut mix, processor) = mixer::Control::new();
        let (mut foreground, dsp) = foreground::Foreground::new(7);
        let mut events = OneShots::new(&clips);
        events.attach_mix(mix.shared.clone());
        let gate = Gate {
            running: true,
            on: true,
            playing: true,
        };
        mix.set_state(gate, false);
        foreground.set_state(gate, false);
        events.set_state(gate, false, false);
        assert!(matches!(
            foreground.submit(ForegroundFrame {
                source_dt: 0.05,
                throttle: 0.4,
                surface: Some(Surface::Asphalt),
                wet: Some(0.0),
                actor: Some(ForegroundCar {
                    key: 1,
                    kind: EngineKind::Petrol,
                    vmax: 36.0,
                    forward_speed: 6.0,
                    speed: 6.0f64.hypot(5.0),
                    lateral_slip: 5.0,
                    two_wheels: false
                })
            }),
            ForegroundSubmission::Queued { .. }
        ));
        assert!(matches!(
            events.door(
                EventStamp {
                    epoch: 0,
                    sequence: 0
                },
                DoorSpatial {
                    distance: 0.0,
                    east: 0.0,
                    north: 0.0,
                    right: Some(sop_app::sound::EarRight { x: 1.0, z: 0.0 })
                },
                || 0.5
            ),
            Submit::Queued(_)
        ));
        let mut voice = Voice::with_shots(
            Arc::new(clips),
            Arc::new(Parameters::default()),
            events.shared.clone(),
            dsp,
            processor,
        );
        let mut pcm = Vec::with_capacity(44100 * 6);
        let commands = c["events"].as_array().unwrap();
        let mut at = 0;
        // Audit the actual interleaved stereo callback (all buffers allocated above).
        oneshot::audit_allocations(|| {
            for frame in 0..44100 * 3 {
                while at < commands.len() && commands[at]["frame"].as_u64() == Some(frame as u64) {
                    let e = &commands[at];
                    match e["kind"].as_str().unwrap() {
                        "anc" => assert_eq!(mix.anc(e["on"].as_bool().unwrap()), MixSubmit::Queued),
                        "duck" => assert_eq!(
                            mix.duck(
                                EventStamp {
                                    epoch: 0,
                                    sequence: at as u64
                                },
                                e["value"].as_f64().unwrap()
                            ),
                            MixSubmit::Queued
                        ),
                        _ => panic!(),
                    }
                    at += 1;
                }
                pcm.push(voice.next().unwrap());
                pcm.push(voice.next().unwrap());
            }
        });
        let (mut error, mut energy, mut max) = (0.0f64, 0.0f64, 0.0f64);
        for sample in c["samples"].as_array().unwrap() {
            let frame = sample["frame"].as_u64().unwrap() as usize;
            for ch in 0..2 {
                let expected = sample["output"][ch].as_f64().unwrap();
                let delta = f64::from(pcm[frame * 2 + ch]) - expected;
                error += delta * delta;
                energy += expected * expected;
                max = max.max(delta.abs());
            }
        }
        assert!(
            (error / energy).sqrt() < 0.03 && max < 0.03,
            "composed graph norm={} max={max}",
            (error / energy).sqrt()
        );
        assert_eq!(mix.stats().ducked, 1);
        let q = Sound::foreground_qualification();
        assert!(q.anc && q.duck && q.global_compressor);
        if let Some(dir) = std::env::var_os("SOP_MIXER_PROBE_DIR") {
            std::fs::write(
                std::path::Path::new(&dir).join("native-foreground-door.f32"),
                pcm.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(),
            )
            .unwrap();
        }
    }
    #[test]
    fn recordings_decode_but_snapshots_never_create_a_recorded_foreground_bed() {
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
            assert!(
                samples.iter().all(|x| *x == 0.0),
                "{name} fabricated an engine/tyre bed"
            );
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
