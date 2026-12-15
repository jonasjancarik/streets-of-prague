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
pub use gamepad::{Context, Raw};
pub use haptics::{BlastSink, Haptics, Kind as HapticKind};
pub use hints::Hints;
#[derive(Default)]
pub struct State(gamepad::State, Option<usize>);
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
    // While an incomplete Source frame is retained its controls cannot
    // change. Sample only a fresh B edge from the same focused device.
    pub fn exit_back(&mut self, raw: Option<Raw>, focused: bool) -> bool {
        let armed = self.1.take();
        let Some(sample) = raw.filter(|r| focused && r.valid()) else { return false };
        if sample.buttons & 2 == 0 {
            self.1 = Some(sample.id);
            return false;
        }
        armed == Some(sample.id)
    }
    pub fn focus_lost(&mut self) {
        self.1 = None;
        self.0.focus_lost();
    }
    pub fn poll(
        &mut self,
        raw: Option<Raw>,
        focused: bool,
        context: Context,
        street: bool,
        dt: f64,
    ) -> Frame {
        self.exit_back(raw, focused);
        let connected = self.0.connected().is_some();
        let frame = self.0.poll_context(raw, focused, context, street, dt);
        if connected && self.0.connected().is_none() {
            // Disconnection and reader backpressure both break edge continuity.
            // Emit real releases first. Latch buttons on the next readable sample
            // just as when returning to the window after an unsampled interval.
            self.0.focus_lost();
            self.0.keyboard_used();
        }
        Frame(frame)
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
        // Source confirms and closes the same dialog. Native Enter can switch
        // screens synchronously, so a simultaneous Back must not hit its parent.
        let confirm = self
            .0
            .changes()
            .any(|c| c.down && c.key == SharedKey::Enter);
        self.0
            .changes()
            .filter(move |c| !confirm || c.key != SharedKey::Escape)
            .map(|c| KeyChange {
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

#[cfg(test)]
mod tests {
    use super::*;
    fn buttons(bits: u16) -> Option<Raw> {
        Some(Raw {
            id: 4,
            buttons: bits,
            ..Default::default()
        })
    }

    #[test]
    fn retained_exit_requires_fresh_back_and_does_not_change_live_controls() {
        let mut pad = State::default();
        let down = buttons(2);
        let up = buttons(0);
        let driving = Some(Raw { id:4, buttons: 2 | 8 | 128, triggers:[0.,0.8], ..Default::default() });
        pad.poll(driving, true, Context::Gameplay, true, 0.016);
        assert!(pad.key_down(KeyCode::KeyQ));
        assert!(!pad.exit_back(down, true));
        for broken in [None, Some(Raw {id: 5, buttons: 2,..Default::default()}),
            Some(Raw {id:4, buttons:2, axes:[f64::NAN;4],..Default::default()})] {
            assert!(!pad.exit_back(up, true));
            assert!(!pad.exit_back(broken, true));
            assert!(!pad.exit_back(down, true));
        }
        assert!(!pad.exit_back(up, true));
        assert!(!pad.exit_back(down, false));
        assert!(!pad.exit_back(down, true));
        assert!(!pad.exit_back(up, true));
        assert!(pad.exit_back(down, true));
        assert!(!pad.exit_back(down, true));
        assert!(pad.key_down(KeyCode::KeyQ));
        assert_eq!(pad.controls.throttle,0.8);
        pad.focus_lost();
        let f = pad.poll(driving, true, Context::Gameplay, true, 0.016);
        assert!(!f.changes().any(|e|e.down));
        assert_eq!(pad.controls.throttle,0.);
    }

    #[test]
    fn lost_device_releases_gameplay_then_rearms_each_button_on_release() {
        for context in [Context::Gameplay, Context::Panel, Context::Metro] {
            let mut pad = State::default();
            let held = (1 << 3) | (1 << 2) | 1;
            let f = pad.poll(buttons(held), true, Context::Gameplay, false, 0.016);
            assert_eq!(f.changes().filter(|c| c.down).count(), 3);
            assert!(pad.using_pad());
            let f = pad.poll(None, true, context, false, 0.016);
            assert_eq!(f.changes().filter(|c| !c.down).count(), 3);
            assert!(!pad.using_pad() && !pad.key_down(KeyCode::KeyQ));
            for sample in [None, buttons(held), buttons(held), buttons(0)] {
                let f = pad.poll(sample, true, context, false, 0.016);
                assert_eq!(f.changes().count(), 0);
                assert_eq!(f.panel_shortcut(), None);
            }
            let f = pad.poll(buttons(1), true, context, false, 0.016);
            let expected = if context == Context::Gameplay {
                KeyCode::Space
            } else {
                KeyCode::Enter
            };
            assert!(f.changes().any(|c| c.key == expected && c.down));
        }
    }

    #[test]
    fn controller_confirmation_cannot_close_a_new_screen_in_the_same_sample() {
        let mut pad = State::default();
        for (buttons_down, expected) in [
            (3, KeyCode::Enter),
            (2, KeyCode::Escape),
            (1, KeyCode::Enter),
        ] {
            pad.poll(buttons(0), true, Context::Panel, false, 0.016);
            let f = pad.poll(buttons(buttons_down), true, Context::Panel, false, 0.016);
            let edges = f.changes().map(|c| (c.key, c.down)).collect::<Vec<_>>();
            assert_eq!(edges, [(expected, true), (expected, false)]);
            assert_eq!(
                pad.poll(buttons(buttons_down), true, Context::Gameplay, false, 0.016)
                    .changes()
                    .count(),
                0
            );
        }
    }
}
