//! Browser Source traffic horns and bicycle bells (audio.ts `Sound.toot`, fed
//! by `Traffic.onHonk`): a waiting driver's two sawtooth notes (car, heavy,
//! motorcycle) through the Source lowpass, or a bicycle's bell, at the
//! honking vehicle's place, panned to its side.
//!
//! Rust owns every rule and sample, compiled unchanged from native through
//! #[path]: the honk transport policy (`audio/honk.rs`: kinds, origin index,
//! caps, step dedupe and receipts, the one native `consume_vehicle_honks`
//! uses), the Source toot control and retained DSP (`audio/toot.rs`, its
//! `horn.rs` Kind and the shared `oneshot/filter.rs` lowpass), on the one
//! compiled shared oscillator bank (`audio/wave.rs`) and command slots
//! (`audio/mixer/queue.rs`, through the `traffic_audio::mixer` words shim).
//! `Synth` renders the tails into block channels 8 and 9 (left, right), which
//! the page routes into the Source `horns` bus (volume, master, compressor;
//! no ANC shelf or crash duck, as Source). No WebAudio node does any work.
//!
//! Input: once per ACCEPTED fixed step, right after the shared Traffic step
//! returns accepted and before the next step replaces them, the host borrows
//! `NativeTraffic::{events, honk_origins, cycle_honk_origins}` and stamps the
//! step with the City's scene epoch and `step_sequence()`, as native does.
//! Only an accepted call that advanced that City's `step_sequence` reaches
//! here (native's `receipt.updated` phase); a held/retried step or one that
//! ran no controller step never does. A repeated stamp is still a duplicate
//! (no toot, no draw). The listener is the accepted game pose and cached ear
//! right.
//!
//! Randomness: the two pitch draws of a horn come from the browser's audio
//! random stream (`Audio::random`, never gameplay), drawn only after the
//! toot has reserved its tail and queue slot; a bell draws nothing. Clock:
//! the synth's rendered-frame counter (hold freezes it; mute keeps it).
//!
//! The player's own held horn and bicycle bell (Source `Sound.horn`, the
//! `Horn` graph) is `Player` below: the SAME native `horn.rs` Control and
//! retained DSP, fed by `player_horn` from the ordinary Q / controller Y /
//! touch Horn input. Mono, as Source's `Horn` into the bus: the host adds it
//! to BOTH horns channels 8 and 9 (native `Voice` adds it to the same bus).
//! It draws no randomness; its clock is the same rendered frames.
//!
//! Sirens are not here: the "Horns and sirens" group is only partly fed.
use super::Synth;
use sop_app::sound::{EventStamp, Gate};

#[allow(
    dead_code,
    reason = "shared native module; the browser uses its Kind, Control, Dsp, Submit and Stats"
)]
#[path = "../../../sop-native/src/audio/horn.rs"]
mod horn;
#[allow(
    dead_code,
    reason = "shared native module; the browser uses its Control, Dsp, Input and Submit"
)]
#[path = "../../../sop-native/src/audio/toot.rs"]
mod toot;
/// The shared Web Audio lowpass, under the name toot.rs and horn.rs import.
#[allow(
    dead_code,
    reason = "shared native lowpass; the toot tails use lowpass and sample"
)]
#[path = "../../../sop-native/src/audio/oneshot/filter.rs"]
pub(crate) mod oneshot;
#[path = "../../../sop-native/src/audio/honk.rs"]
mod honk;
// The one compiled shared oscillator bank and command-slot shim.
use super::wave;
use crate::traffic_audio::mixer;

pub(crate) use honk::{Ear, Index, Receipt};
pub(crate) use horn::{Kind as HornKind, Submit as HornSubmit};
pub(crate) use toot::{Input as TootInput, Submit as TootSubmit};

/// The player's own Source `Horn` (native horn.rs Control and Dsp), owned by
/// the synth so it renders on its audio clock. Created with the synth (no
/// random draw); the source graph itself starts on the first admitted press.
pub(crate) struct Player {
    control: horn::Control,
    dsp: horn::Dsp,
    calls: u64,
    last: Option<HornSubmit>,
    frames: u64,
    sounding: u64,
    peak: f32,
}
impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}
impl Player {
    /// horn.rs's own static heap bound (both Arc blocks from the actual
    /// types, the sine table, the saw bank from its range, both bell tables at
    /// their exact lengths). The inline control and DSP are part of
    /// `size_of::<Synth>()`.
    pub fn retained_bytes_bound() -> usize {
        horn::Control::retained_bytes_bound()
    }
    /// What horn.rs actually retains (same parts, actual capacities).
    pub fn retained_bytes(&self) -> usize {
        self.control.retained_bytes()
    }
    pub fn new() -> Self {
        let (control, dsp) = horn::Control::new();
        Self {
            control,
            dsp,
            calls: 0,
            last: None,
            frames: 0,
            sounding: 0,
            peak: 0.,
        }
    }
    pub fn set_state(&self, gate: Gate) {
        self.control.set_state(gate);
    }
    /// Native Sound::begin_epoch: forget the model and retire the graph.
    pub fn begin_epoch(&mut self, epoch: u64) {
        self.control.begin_epoch(epoch);
    }
    /// One Source `Horn.set(on, kind)` (inactive context: release only).
    pub fn set(&mut self, on: bool, kind: HornKind) -> HornSubmit {
        let s = self.control.set(on, kind);
        self.calls += 1;
        self.last = Some(s);
        s
    }
    /// One mono frame on the synth clock.
    pub fn sample(&mut self) -> f32 {
        let out = self.dsp.sample();
        self.frames += 1;
        if out != 0. {
            self.sounding += 1;
            self.peak = self.peak.max(out.abs());
        }
        out
    }
    pub fn status(&self) -> serde_json::Value {
        let s = self.control.stats();
        serde_json::json!({"calls":self.calls,"last":self.last.map(|v|format!("{v:?}")),
            "dsp_frames":self.frames,"horn_frames":self.dsp.frames,"sounding_frames":self.sounding,"peak":self.peak,
            "retained_bytes":self.retained_bytes(),"bound_bytes":Self::retained_bytes_bound(),
            "stats":{"queue_full":s.queue_full,"bell_full":s.bell_full,"retired":s.retired}})
    }
}

/// The shared Source toot tails (16) and their DSP, owned by the synth so
/// they render on its audio clock.
pub(crate) struct Voices {
    control: toot::Control,
    dsp: toot::Dsp,
    submissions: u64,
    last: Option<TootSubmit>,
    frames: u64,
    sounding: u64,
    peak: f32,
}
impl Default for Voices {
    fn default() -> Self {
        Self::new()
    }
}
impl Voices {
    /// toot.rs's own static heap bound (both Arc blocks from the actual
    /// types, both saw banks from their ranges, the bell/attack/release tables
    /// at their exact lengths). The inline control and 16 tails are part of
    /// `size_of::<Synth>()`. No noise or recordings are retained.
    pub fn retained_bytes_bound() -> usize {
        toot::Control::retained_bytes_bound()
    }
    /// What toot.rs actually retains (same parts, actual capacities).
    pub fn retained_bytes(&self) -> usize {
        self.control.retained_bytes()
    }
    /// Source Sound.start's toot context state; no random draw.
    pub fn new() -> Self {
        let (control, dsp) = toot::Control::new();
        Self {
            control,
            dsp,
            submissions: 0,
            last: None,
            frames: 0,
            sounding: 0,
            peak: 0.,
        }
    }
    pub fn set_state(&self, gate: Gate) {
        self.control.set_state(gate);
    }
    /// Source scene epoch: an intentional no-op (native toot.rs). The tails
    /// belong to the Sound context, so an admitted driver's horn finishes.
    pub fn begin_epoch(&mut self, epoch: u64) {
        self.control.begin_epoch(epoch);
    }
    /// One Source Sound.toot at `clock` (the next rendered frame).
    pub fn submit(
        &mut self,
        input: TootInput,
        clock: u64,
        random: impl FnMut() -> f64,
    ) -> TootSubmit {
        let s = self.control.submit(input, || clock, random);
        self.submissions += 1;
        self.last = Some(s);
        s
    }
    /// One stereo frame on the synth clock.
    pub fn frame(&mut self) -> [f32; 2] {
        let out = self.dsp.frame();
        self.frames += 1;
        let peak = out[0].abs().max(out[1].abs());
        if peak > 0. {
            self.sounding += 1;
            self.peak = self.peak.max(peak);
        }
        out
    }
    pub fn status(&self) -> serde_json::Value {
        let s = self.control.stats();
        serde_json::json!({"submissions":self.submissions,"last":self.last.map(|v|format!("{v:?}")),
            "dsp_frames":self.frames,"sounding_frames":self.sounding,"peak":self.peak,
            "retained_bytes":self.retained_bytes(),"bound_bytes":Self::retained_bytes_bound(),
            "stats":{"admitted":s.admitted,"queue_full":s.queue_full,"tails_full":s.tails_full,"invalid":s.invalid,"retired":s.retired,"reserved":s.reserved}})
    }
}

/// What the last consumed (non-duplicate) accepted step did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// No synth yet (before the first trusted gesture, or refused): honks
    /// were consumed once as NoDevice.
    NoDevice,
    /// The step exceeded the native origin/event bounds; nothing was offered.
    Refused,
    /// The step's honks (possibly none) were offered to the toot tails. Held
    /// or muted context still counts (Inactive is muted, not absent).
    Delivered,
}
/// Settings > Sound: horns and bells are fed only while the last accepted
/// step reached the tails AND the current render frame knows the actual
/// Traffic on a synth (`traffic_audio::fed`), so a Legacy world, no City,
/// an initializing City or no synth never claims a producer. This is the
/// horns part only; it never establishes sirens.
pub fn fed(horns: Option<Outcome>, traffic: Option<crate::traffic_audio::Outcome>) -> bool {
    matches!(horns, Some(Outcome::Delivered)) && crate::traffic_audio::fed(traffic)
}

/// The adapter: step dedupe, receipts and counters (no heap; the origin
/// index is paid with the synth). Reading the status never submits anything.
#[derive(Default)]
pub struct State {
    honks: honk::Honks,
    steps: u64,
    delivered: u64,
    no_device: u64,
    refused: u64,
    last: Option<Outcome>,
    stamp: Option<EventStamp>,
}
impl State {
    /// One accepted traffic step. `device` is the paid index with the synth;
    /// `random` is the audio random stream (drawn only by an admitted horn).
    #[allow(
        clippy::too_many_arguments,
        reason = "One accepted step's actual events, both origin lists, listener, device and audio stream"
    )]
    pub fn consume(
        &mut self,
        step: EventStamp,
        events: &[crate::native_traffic::Event],
        origins: &[crate::native_traffic::HonkOrigin],
        cycles: &[crate::native_traffic::CycleHonkOrigin],
        ear: Ear,
        device: Option<(&mut Index, &mut Synth)>,
        mut random: impl FnMut() -> f64,
    ) -> Receipt {
        self.steps += 1;
        self.stamp = Some(step);
        let present = device.is_some();
        let receipt = match device {
            Some((index, synth)) => self.honks.consume(
                step,
                events,
                origins,
                cycles,
                ear,
                Some(index),
                Some(|input: TootInput| synth.toot(input, &mut random)),
            ),
            None => self.honks.consume(
                step,
                events,
                origins,
                cycles,
                ear,
                None,
                None::<fn(TootInput) -> TootSubmit>,
            ),
        };
        if !receipt.duplicate {
            let outcome = if receipt.refused {
                self.refused += 1;
                Outcome::Refused
            } else if present {
                self.delivered += 1;
                Outcome::Delivered
            } else {
                self.no_device += 1;
                Outcome::NoDevice
            };
            self.last = Some(outcome);
        }
        receipt
    }
    pub fn outcome(&self) -> Option<Outcome> {
        self.last
    }
    pub fn status(&self, index_bytes: Option<usize>) -> serde_json::Value {
        serde_json::json!({"scope":"accepted_traffic_steps","steps":self.steps,"delivered":self.delivered,
            "no_device":self.no_device,"refused":self.refused,"last":self.last.map(|o|format!("{o:?}")),
            "stamp":self.stamp.map(|s|[s.epoch,s.sequence]),
            "honks":{"total":self.honks.total(),"last":self.honks.last(),"duplicate_steps":self.honks.duplicate_steps(),"refused_steps":self.honks.refused_steps()},
            "index_bytes":index_bytes,"index_bound":Index::bytes_bound(),"sources":honk::SOURCES,"events":honk::EVENTS,
            "kinds":"native audio::honk: bus/minibus heavy, eight ordinary classes car, bike bell, moto; other classes unsupported",
            "sirens":"required"})
    }
}
