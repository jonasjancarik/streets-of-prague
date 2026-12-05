//! Browser crash host: the SAME Source crash control (impacts.ts gate,
//! crashMix, listener/cooldown/voice admission), playCrash recipe and the
//! qualified retained crash DSP as native (`sop-native/src/audio/crash/*.rs`,
//! compiled unchanged), with a single-threaded transport in place of the
//! native device queue. Recordings come from the browser's own decoder into
//! prepaid slots (`recordings.rs`); nothing here touches WebAudio.
#![allow(
    dead_code,
    reason = "shared native Source crash files; the browser admits the occupied-car and person families"
)]
#[path = "../../../sop-native/src/audio/crash/control.rs"]
mod control;
pub use control::*;
#[path = "../../../sop-native/src/audio/crash/dsp.rs"]
mod dsp;
#[path = "../../../sop-native/src/audio/crash/recipe.rs"]
pub mod recipe;
#[path = "recordings.rs"]
pub mod recordings;
#[path = "../../../sop-native/src/audio/crash/shaper.rs"]
mod shaper;

use std::sync::Arc;
/// Native crash event capacity (source voices are 6; own-car bypasses).
const EVENTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued {
        selected: recordings::Name,
        recorded: bool,
        parts: usize,
    },
    Suppressed(Suppressed),
    Rejected(Error),
    SlotsFull,
}
pub struct Browser {
    model: Control,
    gate: sop_app::sound::Gate,
    prepared: dsp::Prepared,
    bank: recordings::View,
    active: Box<[Option<dsp::Event>]>,
    queued: u64,
    recorded: u64,
    suppressed: u64,
    rejected: u64,
    slots_full: u64,
    retired: u64,
    last: Option<Submit>,
}
impl Browser {
    /// Event slots, DSP tables and the exact qualified recording bank.
    pub fn retained_bytes_bound() -> usize {
        std::mem::size_of::<Self>()
            + EVENTS * std::mem::size_of::<Option<dsp::Event>>()
            + recordings::View::retained_bytes_bound()
    }
    /// `noise` is the engine graph's shared Source noise buffer (native shares
    /// the same Arc); it is not charged twice.
    pub fn new(noise: Arc<[f32]>) -> Result<Self, Error> {
        let mut active = Vec::new();
        active.try_reserve_exact(EVENTS).map_err(|_| Error::EventSlotsFull)?;
        active.resize_with(EVENTS, || None);
        Ok(Self {
            model: Control::default(),
            gate: sop_app::sound::Gate { running: false, on: false, playing: false },
            prepared: dsp::Prepared::new(noise)?,
            bank: recordings::View::new().map_err(|_| Error::Invalid)?,
            active: active.into_boxed_slice(),
            queued: 0,
            recorded: 0,
            suppressed: 0,
            rejected: 0,
            slots_full: 0,
            retired: 0,
            last: None,
        })
    }
    pub fn set_state(&mut self, gate: sop_app::sound::Gate) {
        self.gate = gate;
    }
    pub fn begin_epoch(&mut self, epoch: u64) {
        self.model.begin_epoch(epoch);
    }
    pub fn attach(&mut self, name: recordings::Name, pcm: &[f32]) -> anyhow::Result<()> {
        self.bank.attach(name, pcm)
    }
    /// Native transport order: inspect (one clock read), reserve a slot
    /// BEFORE recipe RNG, build recipe + event, commit, activate at the
    /// current audio frame. Returns the Source duck (dip, event time).
    pub fn submit(
        &mut self,
        input: Input,
        listener: Listener,
        frame: u64,
        mut random: impl FnMut() -> f64,
    ) -> (Submit, Option<(f64, f64)>) {
        // Playing is not a crash admission gate (native transport).
        self.model.set_state(sop_app::sound::Gate { playing: false, ..self.gate });
        let clock = || if frame > (1u64 << 53) { f64::NAN } else { frame as f64 / 44_100.0 };
        let result = (|| {
            let pending = match self.model.inspect(input, listener, clock)? {
                Inspection::Suppressed(s) => return Ok((Submit::Suppressed(s), None)),
                Inspection::Ready(p) => p,
            };
            let Some(slot) = self.active.iter().position(Option::is_none) else {
                return Ok((Submit::SlotsFull, None));
            };
            let durations = self.bank.durations();
            let recipe = pending.recipe(&durations, &mut random)?;
            let mut event = dsp::Event::new(&recipe, pending.pan, &self.bank)?;
            let duck = (pending.mix.duck * pending.loud, pending.time);
            pending.commit(recipe.end)?;
            event.activate(frame);
            self.active[slot] = Some(event);
            Ok::<_, Error>((
                Submit::Queued { selected: recipe.selected, recorded: recipe.recorded, parts: recipe.count() },
                Some(duck),
            ))
        })();
        let (submit, duck) = result.unwrap_or_else(|e| (Submit::Rejected(e), None));
        match submit {
            Submit::Queued { recorded, .. } => {
                self.queued += 1;
                self.recorded += u64::from(recorded);
            }
            Submit::Suppressed(_) => self.suppressed += 1,
            Submit::Rejected(_) => self.rejected += 1,
            Submit::SlotsFull => self.slots_full += 1,
        }
        self.last = Some(submit);
        (submit, duck)
    }
    /// One stereo frame of every active event; retired slots are freed.
    pub fn frame(&mut self, frame: u64) -> [f32; 2] {
        let mut out = [0.0f32; 2];
        for slot in self.active.iter_mut() {
            let Some(e) = slot else { continue };
            if frame > e.retire {
                *slot = None;
                self.retired += 1;
                continue;
            }
            let x = e.frame(&self.prepared, &self.bank, frame);
            out[0] += x[0];
            out[1] += x[1];
        }
        out
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.active.len() * std::mem::size_of::<Option<dsp::Event>>()
            + self.bank.retained_bytes()
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"active":self.active.iter().flatten().count(),"capacity":EVENTS,"queued":self.queued,"recorded":self.recorded,
            "suppressed":self.suppressed,"rejected":self.rejected,"slots_full":self.slots_full,"retired":self.retired,
            "last":self.last.map(|v|format!("{v:?}")),"recordings":self.bank.status()})
    }
}
