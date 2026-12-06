//! Browser foreground synthesis: the SAME native Source engine/drivetrain/tyre
//! graph (`sop-native/src/audio/foreground.rs`; the host supplies the shared
//! Source tyre material, `sop_world::sound_surface::TyreLatch`, as native
//! does) and Source crash control,
//! recipe and retained DSP (`audio/crash/{control,names,recipe,dsp,shaper}.rs`,
//! `audio/wave.rs`) and Source WeatherSound (`audio/weather.rs`, rain hiss and
//! patter, snow wind, thunder, on the engine graph's shared Source noise),
//! compiled here unchanged through #[path], plus the Source passing traffic
//! voices (`traffic_audio`, native `audio/passing.rs` on the same noise) and
//! the Source traffic horns and bicycle bells (`horns`, native `audio/toot.rs`
//! fed once per accepted step by the shared native honk policy) and the
//! player's own held horn/bicycle bell (`horns::Player`, native `audio/horn.rs`,
//! fed by `player_horn` from the ordinary horn input).
//! Rust renders fixed planar PCM
//! blocks; WebAudio only plays them through the Source bus graph (bus
//! volumes, ANC shelf, duck, master and compressor nodes).
//!
//! Clock: the rendered-frame counter is the only audio clock. A block is
//! rendered only while the host's context is running and play is not held, so
//! hold freezes the clock exactly as the native callback does; mute keeps it
//! running (envelopes and phases advance) while Source admission is suppressed.
//! No game clock, physics step or render frame advances it.
//!
//! Ownership: everything this type retains is allocated once in `new` and
//! bounded by `retained_bytes_bound`, which the caller prepays from the Source
//! cache BEFORE construction. Rendering, submission and reset never allocate.
//! Pure module: no browser, world or WebAudio types, so it is CPU-testable.
use anyhow::{Context, Result, ensure};
use sop_app::sound::{EarRight, Gate};

#[allow(
    dead_code,
    reason = "shared native module; the browser host uses its control, mixer and mapping"
)]
#[path = "../../sop-native/src/audio/foreground.rs"]
mod engine;
#[allow(
    dead_code,
    reason = "shared native module; crash tones use its oscillator phase advance"
)]
#[path = "../../sop-native/src/audio/wave.rs"]
pub(crate) mod wave;
#[path = "foreground_audio/crash.rs"]
pub mod crash;
#[allow(
    dead_code,
    reason = "shared native module; the browser host reads its Submit and stats"
)]
#[path = "../../sop-native/src/audio/weather.rs"]
mod weather;
/// The native command slots weather.rs pushes to (`audio/mixer/queue.rs`).
#[path = "foreground_audio/mixer.rs"]
pub(crate) mod mixer;
/// Source traffic horns and bicycle bells (native toot.rs + honk.rs), and
/// the player's own horn voice (native horn.rs).
#[path = "foreground_audio/horns.rs"]
pub(crate) mod horns;
/// The player's horn input adapter (Source `honk(on)`, native Events::horn).
#[path = "foreground_audio/player_horn.rs"]
pub(crate) mod player_horn;
#[path="foreground_audio/police.rs"]
pub(crate) mod police;
/// weather.rs's context rate (native `audio::CONTEXT_SAMPLE_RATE`).
const CONTEXT_SAMPLE_RATE: u32 = 44_100;
pub use weather::{Frame as WeatherFrame, Submit as WeatherSubmit};

pub use engine::{Frame, Submission, Surface};
/// Test-only hook: the native engine tests compiled through #[path] audit
/// allocations via `super::super::oneshot` (host CPU carrier only).
#[cfg(test)]
mod oneshot {
    pub(super) fn audit_allocations(operation: impl FnOnce()) {
        crate::audit_allocations(operation);
    }
}

/// Native Source audio rate; the host context must run at exactly this rate.
pub const RATE: f64 = 44_100.0;
/// Frames per rendered block (23.2 ms at 44.1 kHz).
pub const BLOCK: usize = 1024;
/// Planar block channels: engine bus, tyre bus, crash left, crash right, the
/// shared Source duck as an offset (duck - 1) for the ducked bus gain, the
/// weather bus (Source WeatherSound is mono into its bus), then the Source
/// passing traffic left and right (`traffic_audio`, panned per car) for the
/// traffic bus, then the Source horns bus left and right: the traffic
/// horns/bells (`horns`, panned per toot) plus the player's own mono horn or
/// bell (`horns::Player`, equal in both, as Source's unpanned `Horn` into the
/// bus). The page pins this exact layout.
pub const CHANNELS: usize = 10;
/// Source shared-duck time constants and recovery delay (Sound.duck).
const DUCK_DIP_TAU: f64 = 0.03;
const DUCK_RECOVER_TAU: f64 = 0.4;
const DUCK_HOLD: f64 = 0.25;
/// Control updates admitted per rendered audio: the native control queue
/// holds 64 commands consumed by rendering. When the page renders no audio
/// between this many Sound.updates (scripted fixed-step bursts with the
/// context clock frozen), further updates are deferred exactly like the
/// native Held state (drivetrain frozen, nothing queued) until audio renders
/// again, instead of overflowing and invalidating the graph. Ordinary frames
/// render a block every one or two frames and never reach this bound.
const UNRENDERED: u32 = 16;
/// Upper bound of foreground::Prepared heap: shared noise (88,200 f32), eight
/// 16,384-entry harmonic tables, one sine table, two 16,385-entry coefficient
/// tables of five f64 ({b:[f64;3],a:[f64;2]}), plus one Arc header each.
const ENGINE_TABLES: usize = 88_200 * 4 + 8 * 16_384 * 4 + 16_384 * 4 + 2 * 16_385 * 40 + 4 * 32;
/// Engine control queue (64 slots x 14 AtomicU64) with its counters and Arc.
const ENGINE_QUEUE: usize = 64 * 14 * 8 + 32 * 8 + 32;

/// Source Sound shared duck, as the native mixer applies crash command 10:
/// admit only a deeper dip, approach it with 0.03 s, recover 0.25 s after the
/// event time with 0.4 s. Applied by WebAudio to the ducked buses through the
/// rendered offset channel; the native mixer graph itself is device-bound.
#[derive(Clone, Copy, Debug)]
struct Duck {
    value: f64,
    target: f64,
    alpha: f64,
    recover: Option<u64>,
    ducked: u64,
    guarded: u64,
}
impl Default for Duck {
    fn default() -> Self {
        Self { value: 1.0, target: 1.0, alpha: 0.0, recover: None, ducked: 0, guarded: 0 }
    }
}
impl Duck {
    fn target(&mut self, value: f64, tau: f64) {
        self.target = value;
        self.alpha = 1.0 - (-1.0 / (tau * RATE)).exp();
    }
    fn admit(&mut self, dip: f64, time: f64, frame: u64) {
        let current = self.value as f32 as f64;
        if dip > 0.02 && 1.0 - current < dip {
            self.value = current;
            self.target(1.0 - dip, DUCK_DIP_TAU);
            self.recover = Some((((time + DUCK_HOLD) * RATE).round() as u64).max(frame));
            self.ducked += 1;
        } else {
            self.guarded += 1;
        }
    }
    fn sample(&mut self, frame: u64) -> f64 {
        if self.recover == Some(frame) {
            self.target(1.0, DUCK_RECOVER_TAU);
            self.recover = None;
        }
        let v = self.value;
        self.value += (self.target - self.value) * self.alpha;
        v
    }
}

/// Actual crash listener at the event (active actor, occupied lifetime and
/// the cached camera's ear right), as native `CrashListener`.
pub type Listener = crash::Listener;
pub type CrashInput = crash::Input;
pub type CrashKind = crash::Kind;

pub struct Synth {
    control: engine::Foreground,
    mixer: engine::Mixer,
    crashes: crash::Browser,
    duck: Duck,
    frame: u64,
    out: Box<[f32]>,
    gate: Gate,
    held: bool,
    last: Option<Submission>,
    actor: Option<engine::CarInput>,
    submissions: u64,
    deferred: u64,
    unrendered: u32,
    blocks: u64,
    weather: weather::Control,
    weather_dsp: weather::Dsp,
    weather_last: Option<WeatherSubmit>,
    weather_submissions: u64,
    weather_deferred: u64,
    weather_unrendered: u32,
    /// Source passing traffic voices and DSP (native passing.rs).
    traffic: crate::traffic_audio::Voices,
    /// Source traffic horn/bell tails and DSP (native toot.rs).
    horns: horns::Voices,
    /// The player's own Source Horn and DSP (native horn.rs).
    player_horn: horns::Player,
    police:police::Voices,
}
impl Synth {
    /// Everything a Synth retains, from the actual included types (no
    /// allocation). The caller pays this before `new`. The `size_of::<Self>()`
    /// term is the struct itself, which the browser owner keeps in a box
    /// (`audio::Paid`) so that it never sits inline in the host's startup frames.
    pub fn retained_bytes_bound() -> Result<usize> {
        std::mem::size_of::<Self>()
            .checked_add(ENGINE_TABLES + std::mem::size_of::<engine::Prepared>())
            .and_then(|n| n.checked_add(ENGINE_QUEUE))
            .and_then(|n| n.checked_add(CHANNELS * BLOCK * 4))
            .and_then(|n| n.checked_add(crash::Browser::retained_bytes_bound()))
            .and_then(|n| n.checked_add(weather::Control::retained_bytes_bound()))
            .and_then(|n| n.checked_add(crate::traffic_audio::Voices::retained_bytes_bound()))
            .and_then(|n| n.checked_add(horns::Voices::retained_bytes_bound()))
            .and_then(|n| n.checked_add(horns::Player::retained_bytes_bound()))
            .and_then(|n| n.checked_add(police::Voices::retained_bytes_bound()))
            .context("browser foreground synth invoice overflow")
    }
    /// Builds the shared Source tables once: the engine graph from an
    /// independent audio seed, then (Source Sound.start order: noise, then
    /// WeatherSound) the weather patter loop from the audio random stream.
    pub fn new(seed: u64, mut random: impl FnMut() -> f64) -> Result<Self> {
        let (control, mixer) = engine::Foreground::new(seed);
        let (weather, weather_dsp) = weather::Control::new(control.noise(), &mut random)
            .map_err(|e| anyhow::anyhow!("Source weather preparation: {e:?}"))?;
        let crashes = crash::Browser::new(control.noise())
            .map_err(|e| anyhow::anyhow!("Source crash DSP preparation: {e:?}"))?;
        // Source PassingVoices read the same shared noise; no random draw.
        let traffic = crate::traffic_audio::Voices::new(control.noise())?;
        // Source toot tails: their own tables, no noise and no random draw.
        let horns = horns::Voices::new();
        // Source Horn: its own tables, no noise and no random draw.
        let player_horn = horns::Player::new();
        let police=police::Voices::new(control.noise(),&mut random)?;
        let mut out = Vec::new();
        out.try_reserve_exact(CHANNELS * BLOCK)?;
        out.resize(CHANNELS * BLOCK, 0.0);
        let mut synth = Self {
            control,
            mixer,
            crashes,
            duck: Duck::default(),
            frame: 0,
            out: out.into_boxed_slice(),
            gate: Gate { running: false, on: false, playing: false },
            held: true,
            last: None,
            actor: None,
            submissions: 0,
            deferred: 0,
            unrendered: 0,
            blocks: 0,
            weather,
            weather_dsp,
            weather_last: None,
            weather_submissions: 0,
            weather_deferred: 0,
            weather_unrendered: 0,
            traffic,
            horns,
            player_horn,police,
        };
        synth.set_state(synth.gate, true);
        Ok(synth)
    }
    /// Source context state: `running` is the actual running context, `on`
    /// the sound preference, `playing` the unpaused game; `held` freezes the
    /// audio clock (pause, hidden page, graphics/restore holds).
    pub fn set_state(&mut self, gate: Gate, held: bool) {
        self.gate = gate;
        self.held = held;
        self.control.set_state(gate, false);
        self.control.set_paused(held);
        self.crashes.set_state(gate);
        self.weather.set_state(gate);
        self.traffic.set_state(gate);
        self.horns.set_state(gate);
        self.player_horn.set_state(gate);self.police.set_state(gate);
    }
    /// A Source save load or new scene: forget the old car and its graph.
    /// Crash cooldown/voice state belongs to actual lifetimes (native).
    pub fn begin_epoch(&mut self, epoch: u64) {
        self.control.begin_epoch(epoch);
        self.crashes.begin_epoch(epoch);
        // Source load: forget the strike count and retire rolling thunder.
        self.weather.begin_epoch(epoch);
        // and retire every passing voice with its slot identity.
        self.traffic.begin_epoch(epoch);
        // Source toot tails belong to the context: an admitted horn finishes.
        self.horns.begin_epoch(epoch);
        // The player's Horn is the scene's car: forget and retire (native).
        self.player_horn.begin_epoch(epoch);self.police.begin_epoch(epoch);
    }
    /// The Source passing traffic voices (`traffic_audio::State::update`
    /// submits through this, once per render frame).
    pub fn police(&mut self,owner:&crate::native_police::State,game:&sop_core::play::Game,id:Option<sop_core::city_identity::CityActorId>,z:f64,right:Option<EarRight>,random:impl FnMut()->f64)->Result<()>{self.police.update(owner,game,id,z,right,self.frame,random)}
    pub fn shot(&mut self,from:[f64;3],at:[f64;2],right:Option<EarRight>,random:&mut impl FnMut()->f64){self.police.shot(from,at,right,random);}
    pub fn traffic(&mut self) -> &mut crate::traffic_audio::Voices {
        &mut self.traffic
    }
    /// Source Sound.toot for one actual honk of an accepted step: the toot
    /// clock is the next rendered frame (native `mix.clock_frames()`); the
    /// tail and queue slot are reserved before any pitch draw from `random`.
    pub fn toot(
        &mut self,
        input: horns::TootInput,
        random: impl FnMut() -> f64,
    ) -> horns::TootSubmit {
        self.horns.submit(input, self.frame, random)
    }
    /// Source Sound.horn(on, kind) for the player's own horn or bicycle bell
    /// (`player_horn` calls this on input edges only). No clock or random
    /// read: the DSP starts on the next rendered frame.
    pub fn horn(&mut self, on: bool, kind: horns::HornKind) -> horns::HornSubmit {
        self.player_horn.set(on, kind)
    }
    /// Exactly one Source Sound.update per render frame.
    pub fn foreground(&mut self, frame: Frame) -> Submission {
        let s = if self.unrendered >= UNRENDERED {
            self.deferred += 1;
            Submission::Held
        } else {
            let s = self.control.submit(frame);
            if matches!(s, Submission::Queued { .. }) {
                self.unrendered += 1;
            }
            s
        };
        self.submissions += 1;
        self.actor = frame.actor;
        self.last = Some(s);
        s
    }
    /// Source WeatherSound.update/thunder once per render frame (native
    /// update_audio_frame order, after the foreground update), on the audio
    /// clock. Bursts of updates with no rendered audio are deferred like the
    /// foreground, so the 64 command slots never overflow.
    pub fn weather(&mut self, frame: WeatherFrame, random: impl FnMut() -> f64) -> WeatherSubmit {
        let s = if self.weather_unrendered >= UNRENDERED {
            self.weather_deferred += 1;
            WeatherSubmit::Held
        } else {
            let s = self.weather.submit(frame, self.frame, random);
            if matches!(s, WeatherSubmit::Queued { .. }) {
                self.weather_unrendered += 1;
            }
            s
        };
        self.weather_submissions += 1;
        self.weather_last = Some(s);
        s
    }
    /// Source Sound.crash at the actual event, against the audio clock.
    pub fn crash(
        &mut self,
        input: CrashInput,
        listener: Listener,
        random: impl FnMut() -> f64,
    ) -> crash::Submit {
        let (submit, duck) = self.crashes.submit(input, listener, self.frame, random);
        if let Some((dip, time)) = duck {
            self.duck.admit(dip, time, self.frame);
        }
        submit
    }
    /// One decoded Source recording (exact qualified frame count) into its
    /// prepaid slot; a missing or refused name keeps the Source procedural
    /// fallback for that selection.
    pub fn attach(&mut self, name: crash::recordings::Name, pcm: &[f32]) -> Result<()> {
        self.crashes.attach(name, pcm)
    }
    /// Render one planar block of `frames` (<= BLOCK) samples per channel.
    /// Refused while held: the audio clock never advances on hold.
    pub fn render(&mut self, frames: usize) -> Result<&[f32]> {
        ensure!(frames > 0 && frames <= BLOCK, "bounded foreground block");
        ensure!(self.gate.running && !self.held, "foreground audio is held");
        for i in 0..frames {
            let [engine, tyres] = self.mixer.buses();
            let crash = self.crashes.frame(self.frame);
            let duck = self.duck.sample(self.frame);
            let weather = self.weather_dsp.sample();
            let traffic = self.traffic.frame();
            let horns = self.horns.frame();
            let player = self.player_horn.sample();
            let(sirens,[_,rotors],gun)=self.police.sample();
            self.out[i] = engine as f32;
            self.out[BLOCK + i] = tyres as f32;
            self.out[2 * BLOCK + i] = crash[0]+gun[0];
            self.out[3 * BLOCK + i] = crash[1]+gun[1];
            self.out[4 * BLOCK + i] = (duck - 1.0) as f32;
            self.out[5 * BLOCK + i] = weather;
            self.out[6 * BLOCK + i] = traffic[0]+rotors[0];
            self.out[7 * BLOCK + i] = traffic[1]+rotors[1];
            // Native Voice order on the one horns bus: the Horn, then toots.
            self.out[8 * BLOCK + i] = player + horns[0]+sirens[0];
            self.out[9 * BLOCK + i] = player + horns[1]+sirens[1];
            self.frame += 1;
        }
        self.blocks += 1;
        self.unrendered = 0;
        self.weather_unrendered = 0;
        self.traffic.rendered();self.police.rendered();
        Ok(&self.out)
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + ENGINE_TABLES
            + std::mem::size_of::<engine::Prepared>()
            + ENGINE_QUEUE
            + self.out.len() * 4
            + self.crashes.retained_bytes()
            + self.weather.retained_bytes()
            + self.traffic.retained_bytes()
            + self.horns.retained_bytes()
            + self.player_horn.retained_bytes()+self.police.retained_bytes()
    }
    fn weather_status(&self) -> serde_json::Value {
        let w = self.weather.stats();
        serde_json::json!({"submissions":self.weather_submissions,"deferred":self.weather_deferred,"unrendered":self.weather_unrendered,
            "last":self.weather_last.map(|v|format!("{v:?}")),"dsp_frames":self.weather_dsp.frames,"retained_bytes":self.weather.retained_bytes(),
            "stats":{"queue_full":w.queue_full,"thunder_full":w.thunder_full,"invalid":w.invalid,"retired":w.retired}})
    }
    pub fn status(&self) -> serde_json::Value {
        let s = self.control.stats();
        serde_json::json!({"frame":self.frame,"seconds":self.frame as f64/RATE,"blocks":self.blocks,"held":self.held,
            "gate":{"running":self.gate.running,"on":self.gate.on,"playing":self.gate.playing},
            "foreground":{"submissions":self.submissions,"deferred":self.deferred,"unrendered":self.unrendered,
                "actor":self.actor.map(|a|serde_json::json!({"key":a.key,"kind":format!("{:?}",a.kind),"vmax":a.vmax,"speed":a.speed,"forward":a.forward_speed,"slip":a.lateral_slip,"two_wheels":a.two_wheels})),"last":self.last.map(|v|format!("{v:?}")),"stats":{"queue_full":s.queue_full,"voice_full":s.voice_full,"invalid":s.invalid,"unsupported":s.unsupported},
                "mixer_frames":self.mixer.frames,"drive":{"gear":self.control.drive().gear,"rpm":self.control.drive().rpm,"load":self.control.drive().load}},
            "crash":self.crashes.status(),
            "duck":{"value":self.duck.value,"ducked":self.duck.ducked,"guard":self.duck.guarded,"recover_frame":self.duck.recover},
            "weather":(self.weather_status()),
            "traffic":self.traffic.status(),
            "horns":self.horns.status(),
            "player_horn":self.player_horn.status(),"police":self.police.status(),
            "channels":CHANNELS,
            "retained_bytes":self.retained_bytes()})
    }
}

/// Camera ear right (Source cached listener right), or None when degenerate.
pub fn ear_right(camera: &sop_core::Camera) -> Option<EarRight> {
    let f: [f64; 3] = std::array::from_fn(|i| camera.target[i] - camera.eye[i]);
    let r = [
        f[1] * camera.up[2] - f[2] * camera.up[1],
        f[2] * camera.up[0] - f[0] * camera.up[2],
        f[0] * camera.up[1] - f[1] * camera.up[0],
    ];
    let len = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
    (len.is_finite() && len > 0.).then(|| EarRight { x: r[0] / len, z: r[2] / len })
}
