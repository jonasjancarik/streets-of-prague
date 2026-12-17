//! The player's own horn and bicycle bell in the browser: Source main.ts
//! `honk(on)` -> `Sound.horn(on, hornKind(inCar))`, as native
//! `Events::horn` does it. Input edges only, never a level poll: the ordinary
//! held Q key (page keydown without repeat / keyup), controller Y (shared
//! gamepad button 3 -> KeyQ changes, as Source gamepad.ts dispatches them)
//! and the touch Horn button each call `input` on press and release. Pause,
//! focus loss, gamepad suspend and a Source load release it, as native does.
//!
//! The voice is `horns::Player` (native horn.rs Control and Dsp on the synth
//! clock). The rules stay there: an inactive context (held, muted, not yet
//! running) only releases; a bicycle rings once per press and keeps its notes
//! and gain; there is no randomness, so the audio random stream is untouched.
//! Pure module: no browser or WebAudio types.
use super::{
    Synth,
    horns::{HornKind, HornSubmit},
};
use sop_core::{driving::VehicleKind, play::Game, two_wheel::Kind as Cycle};

/// Source `hornKind(c)` for the actual controlled body: a bicycle rings, a
/// motorbike has its thin beep, a Source `spec.heavy` body (car.ts: truck,
/// artic, bus, minibus, fire, garbage) the deep notes, every other
/// four-wheel body the car's. Exhaustive, so a new class must choose.
pub fn kind(vehicle: VehicleKind) -> HornKind {
    use sop_core::vehicle::FourWheelClass as C;
    match vehicle {
        VehicleKind::TwoWheel(Cycle::Bike) => HornKind::Bike,
        VehicleKind::TwoWheel(Cycle::Moto) => HornKind::Moto,
        VehicleKind::FourWheel(class) => match class {
            C::Truck | C::Artic | C::Bus | C::Minibus | C::Fire | C::Garbage => HornKind::Heavy,
            C::Hatch
            | C::Sedan
            | C::Suv
            | C::Van
            | C::Coupe
            | C::Estate
            | C::Mini | C::Mpv | C::Smallvan | C::Classic
            | C::Taxi
            | C::Pickup
            | C::Police
            | C::Ambulance => HornKind::Car,
        },
    }
}

/// Held state and counters (no heap). Reading the status submits nothing.
#[derive(Default)]
pub struct State {
    held: bool,
    presses: u64,
    releases: u64,
    no_device: u64,
    kind: Option<HornKind>,
    last: Option<HornSubmit>,
}
impl State {
    /// Source `honk(on)`: in a vehicle, its own horn held or released; on
    /// foot, a release as a car (Source `sound.horn(false)`). Without a synth
    /// (before the first trusted gesture) nothing is created or queued.
    pub fn input(
        &mut self,
        on: bool,
        game: &Game,
        synth: Option<&mut Synth>,
    ) -> Option<HornSubmit> {
        let kind = if game.driving {
            kind(game.car.kind())
        } else {
            HornKind::Car
        };
        self.held = on && game.driving;
        if on {
            self.presses = self.presses.saturating_add(1);
        } else {
            self.releases = self.releases.saturating_add(1);
        }
        self.kind = Some(kind);
        self.last = synth.map(|s| s.horn(self.held, kind));
        if self.last.is_none() {
            self.no_device = self.no_device.saturating_add(1);
        }
        self.last
    }
    /// Source per-frame rule (main.ts update): a horn still held after
    /// leaving the vehicle stops. Nothing happens otherwise.
    pub fn frame(&mut self, game: &Game, synth: Option<&mut Synth>) {
        if self.held && !game.driving {
            self.input(false, game, synth);
        }
    }
    /// A Source load (native `Events::reset`): not held; the synth's epoch
    /// retires the graph.
    pub fn reset(&mut self) {
        self.held = false;
        self.last = None;
    }
    pub fn status(&self, ready: bool) -> serde_json::Value {
        serde_json::json!({"ready":ready,"held":self.held,"presses":self.presses,"releases":self.releases,
            "no_device":self.no_device,"kind":self.kind.map(|k|format!("{k:?}")),"last":self.last.map(|v|format!("{v:?}")),
            "input":"Q held, controller Y, touch Horn","source":"main.ts honk -> Sound.horn (Horn), native horn.rs"})
    }
}
