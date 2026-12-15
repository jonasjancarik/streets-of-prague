//! Source haptics (src/haptics.ts, rust/browser/haptic-feedback.mjs) adapted to
//! real gilrs force feedback on the one selected native controller.
//!
//! Source semantics kept: kinds tick/bump/thud/boom at strength .2/.4/.8/.8 and
//! 12/30/130/200 ms, one buzz per 120 ms, the `haptics` on/off key (owned by the
//! preference Session), `hapticCrash` (hit > 14 thud, else bump) and
//! `hapticBlast` (< 60 m boom, < 120 m thud). Native adaptation: gilrs schedules
//! effects in 50 ms ticks, so a pulse lasts its Source length rounded up to a
//! whole tick (tick/bump 50, thud 150, boom 200 ms), never above 200 ms.
//!
//! gilrs 0.11.2 (ff/server.rs, ff/effect_source.rs, ff/base_effect.rs) runs one
//! 50 ms force-feedback thread; `Effect::play` restarts at the current tick,
//! `Effect::stop` zeroes it on the next tick, dropping the last handle removes
//! it, and `Repeat::For(n)` only stops once `ticks > n`, still sampling tick
//! n + 1. So each base effect is on for `play_for` ticks and then off for two
//! whole ticks (`with_delay`), which keeps the n and n + 1 samples silent.
//!
//! One `Rumble` owns at most one prepared effect per kind for the one selected
//! controller; selection change, disconnect or a stop releases them. Nothing
//! here runs per simulation step: effects are prepared only when the selected
//! controller changes and played only for an admitted event.
use gilrs::{GamepadId, Gilrs, ff};
use std::time::Instant;

/// gilrs force-feedback scheduling resolution.
const TICK_MS: u32 = 50;
/// Source/browser wrapper cap on one pulse.
const MAX_MS: u32 = 200;
/// Source MIN_GAP: a scrape along a wall is not one long drone.
const MIN_GAP_MS: f64 = 120.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Tick,
    Bump,
    Thud,
    Boom,
}
const KINDS: [Kind; 4] = [Kind::Tick, Kind::Bump, Kind::Thud, Kind::Boom];
impl Kind {
    fn index(self) -> usize {
        self as usize
    }
    /// haptic-feedback.mjs devices.pulse strength.
    pub fn strength(self) -> f32 {
        match self {
            Kind::Tick => 0.2,
            Kind::Bump => 0.4,
            Kind::Thud | Kind::Boom => 0.8,
        }
    }
    /// haptic-feedback.mjs devices.pulse length (ms).
    pub fn source_ms(self) -> u32 {
        match self {
            Kind::Tick => 12,
            Kind::Bump => 30,
            Kind::Thud => 130,
            Kind::Boom => 200,
        }
    }
    /// The Source length on gilrs's 50 ms tick grid, within the 200 ms cap.
    pub fn native_ms(self) -> u32 {
        (self.source_ms().div_ceil(TICK_MS) * TICK_MS).min(MAX_MS)
    }
    fn magnitude(self) -> u16 {
        (self.strength().clamp(0., 1.) * f32::from(u16::MAX)).round() as u16
    }
}
/// Source hapticCrash(hit): firmer the harder it was. Only a real positive hit.
pub fn crash(hit: f64) -> Option<Kind> {
    (hit.is_finite() && hit > 0.).then_some(if hit > 14. { Kind::Thud } else { Kind::Bump })
}
/// Source hapticBlast(d): felt in the hand only when it's close.
pub fn blast(d: f64) -> Option<Kind> {
    if !d.is_finite() || d < 0. {
        None
    } else if d < 60. {
        Some(Kind::Boom)
    } else if d < 120. {
        Some(Kind::Thud)
    } else {
        None
    }
}

/// What the selected controller can do, reported as it is.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    /// The reader was built without force feedback (its error is kept).
    Unavailable,
    NoController,
    /// The selected controller reports no force feedback.
    Unsupported,
    Ready,
    /// The backend refused to prepare an effect for this controller.
    Failed,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct RumbleStatus {
    pub support: Support,
    pub controller: Option<usize>,
    pub active: Option<Kind>,
    /// play() calls the backend accepted. Not proof that a motor turned.
    pub played: u64,
    pub errors: u64,
    pub last_error: Option<String>,
    pub tick_ms: u32,
}
/// Device-side owner: prepared effects for exactly the selected controller.
pub struct Rumble {
    available: bool,
    target: Option<GamepadId>,
    effects: [Option<ff::Effect>; 4],
    active: Option<Kind>,
    support: Support,
    played: u64,
    errors: u64,
    last_error: Option<String>,
}
impl Rumble {
    pub fn new(available: bool) -> Self {
        Self {
            available,
            target: None,
            effects: Default::default(),
            active: None,
            support: if available {
                Support::NoController
            } else {
                Support::Unavailable
            },
            played: 0,
            errors: 0,
            last_error: None,
        }
    }
    fn fail(&mut self, error: impl std::fmt::Display) {
        self.errors = self.errors.saturating_add(1);
        let mut text = error.to_string();
        if text.len() > 256 {
            let mut end = 256;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
        }
        self.last_error = Some(text);
    }
    pub(super) fn selected(&self) -> Option<GamepadId> {
        self.target
    }
    /// Follow the input reader's selected controller. O(1) when unchanged.
    pub fn select(&mut self, gilrs: &mut Gilrs, id: Option<GamepadId>) {
        if !self.available || self.target == id {
            return;
        }
        // Dropping the only handles stops and frees the old controller's effects.
        self.stop();
        self.effects = Default::default();
        self.target = id;
        let Some(id) = id else {
            self.support = Support::NoController;
            return;
        };
        if !gilrs.gamepad(id).is_ff_supported() {
            self.support = Support::Unsupported;
            return;
        }
        for kind in KINDS {
            match prepare(gilrs, id, kind) {
                Ok(effect) => self.effects[kind.index()] = Some(effect),
                Err(error) => {
                    tracing::warn!(%error, ?kind, "controller vibration effect unavailable");
                    self.fail(error);
                    self.effects = Default::default();
                    self.support = Support::Failed;
                    return;
                }
            }
        }
        self.support = Support::Ready;
    }
    pub fn unsupported(&self) -> bool {
        matches!(
            self.support,
            Support::Unavailable | Support::Unsupported | Support::Failed
        )
    }
    /// One pulse on the selected controller; a running one is replaced.
    pub fn play(&mut self, kind: Kind) -> bool {
        if self.support != Support::Ready {
            return false;
        }
        self.stop();
        let Some(effect) = &self.effects[kind.index()] else {
            return false;
        };
        match effect.play() {
            Ok(()) => {
                self.active = Some(kind);
                self.played = self.played.saturating_add(1);
                true
            }
            Err(error) => {
                self.fail(error);
                false
            }
        }
    }
    /// Cancel the pulse in progress (pause, focus loss, load, disconnect).
    pub fn stop(&mut self) {
        let Some(kind) = self.active.take() else {
            return;
        };
        if let Some(effect) = &self.effects[kind.index()]
            && let Err(error) = effect.stop()
        {
            self.fail(error);
        }
    }
    pub fn status(&self) -> RumbleStatus {
        RumbleStatus {
            support: self.support.clone(),
            controller: self.target.map(usize::from),
            active: self.active,
            played: self.played,
            errors: self.errors,
            last_error: self.last_error.clone(),
            tick_ms: TICK_MS,
        }
    }
}
/// One pulse on gilrs's tick grid: on for `play_for`, then two silent ticks
/// that cover the `Repeat::For` end sample (see the module note).
fn schedule(kind: Kind) -> (ff::Replay, ff::Repeat) {
    let play_for = ff::Ticks::from_ms(kind.native_ms());
    let replay = ff::Replay {
        play_for,
        with_delay: ff::Ticks::from_ms(2 * TICK_MS),
        ..Default::default()
    };
    (replay, ff::Repeat::For(play_for))
}
/// Source dual-rumble: both motors at the kind's strength for its length.
/// `finish` itself rejects a disconnected or non-force-feedback pad.
fn prepare(gilrs: &mut Gilrs, id: GamepadId, kind: Kind) -> Result<ff::Effect, ff::Error> {
    let (scheduling, repeat) = schedule(kind);
    let magnitude = kind.magnitude();
    ff::EffectBuilder::new()
        .add_effect(ff::BaseEffect {
            kind: ff::BaseEffectType::Strong { magnitude },
            scheduling,
            ..Default::default()
        })
        .add_effect(ff::BaseEffect {
            kind: ff::BaseEffectType::Weak { magnitude },
            scheduling,
            ..Default::default()
        })
        .repeat(repeat)
        .gamepads(&[id])
        .finish(gilrs)
}

/// Why an event did or did not reach the controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Admit {
    Off,
    Held,
    Rate,
    Yes,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Counts {
    pub admitted: u64,
    pub off: u64,
    pub held: u64,
    pub rate: u64,
}
/// Host policy: preference, play gate and Source rate limit. Pure apart from
/// its monotonic clock; the device call is the caller's single owner.
pub struct Haptics {
    origin: Instant,
    playing: bool,
    last_ms: Option<f64>,
    last: Option<(Kind, Admit)>,
    counts: Counts,
}
impl Default for Haptics {
    fn default() -> Self {
        Self {
            origin: Instant::now(),
            playing: false,
            last_ms: None,
            last: None,
            counts: Counts::default(),
        }
    }
}
impl Haptics {
    /// Browser wrapper gate(): leaving play cancels the pulse in progress.
    /// Returns whether the caller must stop the device.
    pub fn gate(&mut self, playing: bool) -> bool {
        let stop = self.playing && !playing;
        self.playing = playing;
        stop
    }
    /// Source haptic(kind) order: preference, then the 120 ms gap (the gap
    /// starts at an admitted event whether or not a device accepts it).
    /// `live` is the play gate for game events and focus for a Settings tick.
    pub fn admit(&mut self, kind: Kind, on: bool, live: bool, now_ms: f64) -> Admit {
        let admit = if !on {
            self.counts.off += 1;
            Admit::Off
        } else if !live || !now_ms.is_finite() {
            self.counts.held += 1;
            Admit::Held
        } else if self.last_ms.is_some_and(|last| now_ms - last < MIN_GAP_MS) {
            self.counts.rate += 1;
            Admit::Rate
        } else {
            self.last_ms = Some(now_ms);
            self.counts.admitted += 1;
            Admit::Yes
        };
        self.last = Some((kind, admit));
        admit
    }
    /// An actual game event (horn, crash) while play is running, to the
    /// selected controller's single effect owner. True when the backend took it.
    pub fn emit(&mut self, kind: Kind, on: bool, device: &mut super::Device) -> bool {
        let now = self.now_ms();
        self.admit(kind, on, self.playing, now) == Admit::Yes && device.rumble(kind)
    }
    /// Source hapticCrash(hit) for the player's own vehicle.
    pub fn crash(&mut self, hit: f64, on: bool, device: &mut super::Device) -> bool {
        crash(hit).is_some_and(|kind| self.emit(kind, on, device))
    }
    /// Source hapticBlast(d): a distance of 120 m or more is no haptic call at
    /// all (it neither counts nor starts the gap).
    pub fn blast(&mut self, d: f64, on: bool, device: &mut super::Device) -> bool {
        blast(d).is_some_and(|kind| self.emit(kind, on, device))
    }
    /// Source setHaptics(true) confirmation tick, from a focused Settings action.
    pub fn ui(&mut self, kind: Kind, on: bool, focused: bool, device: &mut super::Device) -> bool {
        let now = self.now_ms();
        self.admit(kind, on, focused, now) == Admit::Yes && device.rumble(kind)
    }
    fn now_ms(&self) -> f64 {
        self.origin.elapsed().as_secs_f64() * 1000.
    }
    pub fn status(&self, on: bool) -> serde_json::Value {
        serde_json::json!({
            "on": on,
            "playing": self.playing,
            "counts": self.counts,
            "last": self.last.map(|(kind, admit)| serde_json::json!({"kind": kind, "admit": admit})),
            "min_gap_ms": MIN_GAP_MS,
        })
    }
}
/// The sole policy and the sole device owner, lent for one simulation step to
/// the Fire/air callbacks that compute Source blast distances (next to their
/// `sound.boom`), with the preference read once for that step.
pub struct BlastSink<'a> {
    haptics: &'a mut Haptics,
    device: &'a mut super::Device,
    on: bool,
}
impl<'a> BlastSink<'a> {
    pub fn new(haptics: &'a mut Haptics, device: &'a mut super::Device, on: bool) -> Self {
        Self {
            haptics,
            device,
            on,
        }
    }
    /// One Source hapticBlast(d) for one actual boom.
    pub fn blast(&mut self, d: f64) -> bool {
        self.haptics.blast(d, self.on, self.device)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_kinds_crash_blast_and_native_tick_grid() {
        assert_eq!(KINDS.map(Kind::strength), [0.2, 0.4, 0.8, 0.8]);
        assert_eq!(KINDS.map(Kind::source_ms), [12, 30, 130, 200]);
        assert_eq!(KINDS.map(Kind::native_ms), [50, 50, 150, 200]);
        assert!(KINDS.iter().all(|k| k.native_ms() <= MAX_MS && k.native_ms() % TICK_MS == 0));
        assert_eq!(Kind::Tick.magnitude(), 13107);
        assert_eq!(Kind::Boom.magnitude(), 52428);
        assert_eq!(crash(0.), None);
        assert_eq!(crash(f64::NAN), None);
        assert_eq!(crash(7.), Some(Kind::Bump));
        assert_eq!(crash(14.), Some(Kind::Bump));
        assert_eq!(crash(14.5), Some(Kind::Thud));
        assert_eq!(blast(59.9), Some(Kind::Boom));
        assert_eq!(blast(60.), Some(Kind::Thud));
        assert_eq!(blast(120.), None);
        assert_eq!(blast(f64::INFINITY), None);
        for kind in KINDS {
            let (replay, repeat) = schedule(kind);
            assert_eq!(replay.play_for, ff::Ticks::from_ms(kind.native_ms()));
            assert_eq!(replay.after, ff::Ticks::default());
            assert_eq!(repeat, ff::Repeat::For(replay.play_for));
            // gilrs samples tick play_for + 1 before Repeat::For stops: still off.
            assert!(replay.dur() > replay.play_for + ff::Ticks::from_ms(TICK_MS));
        }
    }
    #[test]
    fn source_blast_is_one_haptic_call_only_when_close() {
        let mut device = super::super::Device::new(false);
        let mut h = Haptics::default();
        assert!(!h.blast(10., true, &mut device), "not playing: held");
        h.gate(true);
        assert!(!h.blast(130., true, &mut device), "far: no call");
        assert!(!h.blast(f64::NAN, true, &mut device));
        // Admitted, but a reader without a backend accepts no pulse.
        assert!(!BlastSink::new(&mut h, &mut device, true).blast(50.));
        assert_eq!(h.last, Some((Kind::Boom, Admit::Yes)));
        assert!(!h.blast(30., false, &mut device));
        assert_eq!(h.last, Some((Kind::Boom, Admit::Off)));
        let c = h.counts;
        assert_eq!((c.admitted, c.off, c.held, c.rate), (1, 1, 1, 0));
        assert!(device.rumble_unsupported());
    }
    #[test]
    fn preference_gate_and_source_rate_limit() {
        let mut h = Haptics::default();
        assert_eq!(h.admit(Kind::Tick, true, false, 0.), Admit::Held, "not playing yet");
        assert!(!h.gate(true), "starting play stops nothing");
        assert_eq!(h.admit(Kind::Tick, false, true, 0.), Admit::Off);
        assert_eq!(h.admit(Kind::Bump, true, true, 1000.), Admit::Yes);
        assert_eq!(h.admit(Kind::Thud, true, true, 1119.), Admit::Rate);
        assert_eq!(h.admit(Kind::Thud, true, true, 1120.), Admit::Yes);
        assert_eq!(h.admit(Kind::Boom, false, true, 5000.), Admit::Off, "off never starts the gap");
        assert_eq!(h.admit(Kind::Boom, true, true, 5000.), Admit::Yes);
        assert_eq!(h.admit(Kind::Tick, true, true, f64::NAN), Admit::Held);
        assert!(h.gate(false), "pause/focus/load cancels the pulse");
        assert!(!h.gate(false), "once");
        assert_eq!(h.admit(Kind::Bump, true, h.playing, 9000.), Admit::Held);
        let c = h.counts;
        assert_eq!((c.admitted, c.off, c.held, c.rate), (3, 2, 3, 1));
    }
    #[test]
    fn rumble_without_backend_reports_unavailable_and_never_plays() {
        let mut r = Rumble::new(false);
        assert_eq!(r.status().support, Support::Unavailable);
        assert!(!r.play(Kind::Boom));
        r.stop();
        let s = r.status();
        assert_eq!((s.played, s.errors, s.active), (0, 0, None));
        assert_eq!(Rumble::new(true).status().support, Support::NoController);
    }
}
