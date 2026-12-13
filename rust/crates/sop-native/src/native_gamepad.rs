//! Platform key adapter; shared Rust owns standard-controller semantics.
use sop_app::gamepad::{self, KeyCode as SharedKey};
use std::ops::{Deref, DerefMut};
use winit::keyboard::KeyCode;
#[path = "native_gamepad/device.rs"]
mod device;
#[path = "native_gamepad/haptics.rs"]
mod haptics;
#[path = "native_gamepad/hints.rs"]
mod hints;
pub use device::Device;
pub use haptics::{BlastSink, Haptics, Kind as HapticKind};
pub use gamepad::{Context, Raw};
pub use hints::Hints;
#[derive(Default)]
pub struct State(gamepad::State);
impl Deref for State {
    type Target = gamepad::State;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl DerefMut for State {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
impl State {
    pub fn poll(
        &mut self,
        raw: Option<Raw>,
        focused: bool,
        context: Context,
        street: bool,
        dt: f64,
    ) -> Frame {
        Frame(self.0.poll_context(raw, focused, context, street, dt))
    }
    pub fn key_down(&self, key: KeyCode) -> bool {
        let logical = match key {
            KeyCode::Space => Some(SharedKey::Space),
            KeyCode::KeyE => Some(SharedKey::KeyE),
            KeyCode::KeyQ => Some(SharedKey::KeyQ),
            KeyCode::KeyF => Some(SharedKey::KeyF),
            KeyCode::KeyR => Some(SharedKey::KeyR),
            KeyCode::KeyX => Some(SharedKey::KeyX),
            KeyCode::ArrowUp => Some(SharedKey::ArrowUp),
            KeyCode::ArrowDown => Some(SharedKey::ArrowDown),
            KeyCode::ArrowLeft => Some(SharedKey::ArrowLeft),
            KeyCode::KeyT => Some(SharedKey::KeyT),
            KeyCode::ShiftLeft => Some(SharedKey::ShiftLeft),
            KeyCode::ArrowRight => Some(SharedKey::ArrowRight),
            KeyCode::Enter => Some(SharedKey::Enter),
            KeyCode::Escape => Some(SharedKey::Escape),
            KeyCode::KeyB => Some(SharedKey::KeyB),
            KeyCode::KeyJ => Some(SharedKey::KeyJ),
            _ => None,
        };
        logical.is_some_and(|k| self.0.key_down(k))
    }
}
pub struct Frame(gamepad::Frame);
impl Deref for Frame {
    type Target = gamepad::Frame;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
pub struct KeyChange {
    pub key: KeyCode,
    pub down: bool,
}
impl Frame {
    pub fn changes(&self) -> impl Iterator<Item = KeyChange> + '_ {
        self.0.changes().map(|c| KeyChange {
            key: match c.key {
                SharedKey::Space => KeyCode::Space,
                SharedKey::KeyE => KeyCode::KeyE,
                SharedKey::KeyQ => KeyCode::KeyQ,
                SharedKey::KeyF => KeyCode::KeyF,
                SharedKey::KeyR => KeyCode::KeyR,
                SharedKey::KeyX => KeyCode::KeyX,
                SharedKey::ArrowUp => KeyCode::ArrowUp,
                SharedKey::ArrowDown => KeyCode::ArrowDown,
                SharedKey::ArrowLeft => KeyCode::ArrowLeft,
                SharedKey::KeyT => KeyCode::KeyT,
                SharedKey::ShiftLeft => KeyCode::ShiftLeft,
                SharedKey::ArrowRight => KeyCode::ArrowRight,
                SharedKey::Enter => KeyCode::Enter,
                SharedKey::Escape => KeyCode::Escape,
                SharedKey::KeyB => KeyCode::KeyB,
                SharedKey::KeyJ => KeyCode::KeyJ,
                SharedKey::KeyP => KeyCode::KeyP,
            },
            down: c.down,
        })
    }
}
