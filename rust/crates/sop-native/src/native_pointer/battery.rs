//! Battery pushbuttons are momentary contacts. The drive samples the
//! captured switch on physics steps, independently of any release action.
use super::{Capture, Panel, State, Target};
use sop_core::trams::{TramId, t15::BatteryKey};
use sop_render::tram_service::cab::Button;
use winit::keyboard::KeyCode;

impl Target {
    pub(super) fn battery_key(self) -> Option<BatteryKey> {
        if self.panel != Panel::None || self.key != KeyCode::F24 {
            return None;
        }
        match self.item? {
            i if i == Button::BatteryOn as usize => Some(BatteryKey::On),
            i if i == Button::BatteryOff as usize => Some(BatteryKey::Off),
            _ => None,
        }
    }
}

impl State {
    pub(crate) fn battery_input(
        &mut self,
        epoch: u32,
        tram: Option<TramId>,
        enabled: bool,
    ) -> BatteryKey {
        let target = match self.capture {
            Capture::Touch(_, t) => Some(t),
            Capture::None => self.pressed,
            _ => None,
        };
        let Some((t, key)) = target.and_then(|t| t.battery_key().map(|k| (t, k))) else {
            return BatteryKey::Released;
        };
        if enabled && tram.is_some_and(|id| (u64::from(epoch) << 32 | id.0) == t.witness) {
            key
        } else {
            self.capture = Capture::None;
            self.pressed = None;
            BatteryKey::Released
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_continuous_contact_on_this_desk_can_connect_the_battery() {
        let tram = Some(TramId(407));
        for touch in [false, true] {
            for (button, key) in [
                (Button::BatteryOn, BatteryKey::On),
                (Button::BatteryOff, BatteryKey::Off),
            ] {
                let t = Target {
                    witness: 2 << 32 | 407,
                    panel: Panel::None,
                    key: KeyCode::F24,
                    item: Some(button as usize),
                };
                for stale in 0..5 {
                    let mut state = State::default();
                    if touch {
                        state.capture = Capture::Touch(88, t);
                    } else {
                        state.pressed = Some(t);
                    }
                    assert_eq!(state.battery_input(2, tram, true), key);
                    if stale == 0 {
                        state.cancel();
                    }
                    if stale == 1 {
                        if touch {
                            state.finish_touch(88, false);
                        } else {
                            state.release(Some(t));
                        }
                    }
                    assert_eq!(
                        state.battery_input(
                            if stale == 2 { 3 } else { 2 },
                            if stale == 3 { None } else { tram },
                            stale != 4
                        ),
                        BatteryKey::Released
                    );
                    assert_eq!(state.battery_input(2, tram, true), BatteryKey::Released);
                }
            }
        }
        let other = Target {
            witness: 2 << 32 | 407,
            panel: Panel::None,
            key: KeyCode::F24,
            item: Some(Button::Grip as usize),
        };
        let mut state = State {
            pressed: Some(other),
            ..Default::default()
        };
        assert_eq!(state.battery_input(5, None, false), BatteryKey::Released);
        assert_eq!(state.pressed, Some(other));
    }
}
