//! Continuous desk contacts for the doors and electric points. The
//! rising edge is dispatched once, then each fixed step samples the
//! original vehicle, pointer capture and state of the physical cap.
use super::{Capture, Panel, State, Target};
use sop_core::trams::{TramId, manual::Drive, t15::Controller};
use sop_render::tram_service::cab::{BUTTONS, Button};
use winit::keyboard::KeyCode;

impl Target {
    pub(super) fn contact_key(self) -> Option<Button> {
        if self.panel != Panel::None || self.key != KeyCode::F24 {
            return None;
        }
        BUTTONS.get(self.item?).copied().filter(|b| {
            matches!(
                b,
                Button::Close | Button::RailRelease | Button::PointCoast | Button::PointThrow
            )
        })
    }

    pub(super) fn on_press(self) -> Option<Button> {
        self.contact_key().or_else(|| self.mirror_arrow())
    }

    pub(super) fn momentary(self) -> bool {
        self.battery_key().is_some() || self.on_press().is_some()
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) enum Contact {
    #[default]
    Idle,
    Close,
    Tip {
        closing: bool,
    },
    Release,
    Point {
        throw: bool,
    },
}

impl Contact {
    /// Returns true on the one step that calls for demand release.
    pub(crate) fn apply(self, drive: &mut Drive, dt: f64) -> bool {
        if let Some(run) = &mut drive.duty {
            run.close_held = matches!(self, Self::Close | Self::Tip { closing: true });
        }
        let Some(c) = &mut drive.t15 else {
            return false;
        };
        self.update_key(c, dt)
    }

    fn update_key(self, c: &mut Controller, dt: f64) -> bool {
        if self != Self::Release {
            c.panel.demand_s = 0.;
        }
        match self {
            Self::Idle => (),
            Self::Point { throw } => {
                let key = if throw {
                    Button::PointThrow
                } else {
                    Button::PointCoast
                };
                if c.pressed == key as u8 + 1 {
                    c.hold_key(c.pressed, dt);
                    c.panel.hold_point(throw, dt);
                }
            }
            Self::Close => c.hold_key(Button::Close as u8 + 1, dt),
            Self::Tip { .. } if c.panel.tilt > 0. => {
                // In the middle of its 360 ms animation the grip is
                // fully over. Let it spring back when the contact ends.
                c.panel.tilt = c.panel.tilt.max(0.18 + dt as f32);
            }
            Self::Tip { .. } => (),
            Self::Release => {
                c.hold_key(Button::RailRelease as u8 + 1, dt);
                let elapsed = &mut c.panel.demand_s;
                let before = *elapsed;
                // Thirty increments at 60 Hz can fall just short of 0.5.
                *elapsed = (*elapsed + dt).min(0.5);
                return before < 0.5 - 1e-9 && *elapsed >= 0.5 - 1e-9;
            }
        }
        false
    }
}

impl State {
    /// Called once per fixed update after lever_input has validated the grip.
    pub(crate) fn cab_contact(
        &mut self,
        epoch: u32,
        tram: Option<TramId>,
        enabled: bool,
    ) -> Contact {
        let target = match self.capture {
            Capture::Touch(_, t) => Some(t),
            Capture::None => self.pressed,
            Capture::Grip(g) if enabled && g.tipped() => {
                return Contact::Tip { closing: g.closing };
            }
            _ => None,
        };
        let Some((t, key)) = target.and_then(|t| t.contact_key().map(|k| (t, k))) else {
            return Contact::Idle;
        };
        if !enabled || !tram.is_some_and(|id| (u64::from(epoch) << 32 | id.0) == t.witness) {
            self.capture = Capture::None;
            self.pressed = None;
            return Contact::Idle;
        }
        match key {
            Button::Close => Contact::Close,
            Button::RailRelease => Contact::Release,
            Button::PointThrow | Button::PointCoast => Contact::Point {
                throw: key == Button::PointThrow,
            },
            _ => Contact::Idle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn press(s: &mut State, touch: bool, key: Button) {
        let t = Target {
            panel: Panel::None,
            key: KeyCode::F24,
            item: Some(key as usize),
            witness: 3 << 32 | 88,
        };
        assert!(t.momentary());
        if touch {
            s.capture = Capture::Touch(5, t);
        } else {
            s.pressed = Some(t);
        }
    }

    fn step(s: &mut State, c: &mut Controller) -> (Contact, bool) {
        let key = s.cab_contact(3, Some(TramId(88)), true);
        (key, key.update_key(c, 1. / 60.))
    }

    #[test]
    fn point_contact_requires_the_same_car_and_releases_on_cancel() {
        for touch in [false, true] {
            for key in [Button::PointThrow, Button::PointCoast] {
                let mut s = State::default();
                let mut c = Controller::default();
                let throw = key == Button::PointThrow;
                press(&mut s, touch, key);
                c.feedback(key as u8 + 1);
                assert!(c.panel.point_pulse(throw));
                for _ in 0..90 {
                    assert_eq!(step(&mut s, &mut c), (Contact::Point { throw }, false));
                    c.tick_panel(1. / 60.);
                }
                assert_eq!(c.panel.point, if throw { 2 } else { 1 });
                assert_eq!(c.key_pressure(), 1.);
                assert_eq!(s.cab_contact(3, Some(TramId(89)), true), Contact::Idle);
                assert_eq!(step(&mut s, &mut c), (Contact::Idle, false));
                c.tick_panel(0.5);
                assert_eq!(c.panel.point, 0);
                assert_eq!(c.pressed, 0);
            }
        }
    }

    #[test]
    fn side_switch_needs_a_continuous_half_second_and_cannot_repeat() {
        for touch in [false, true] {
            let mut s = State::default();
            let mut c = Controller::default();
            let held = (Contact::Release, false);
            for cancel in 0..5 {
                press(&mut s, touch, Button::RailRelease);
                for _ in 0..29 {
                    assert_eq!(step(&mut s, &mut c), held);
                }
                match cancel {
                    0 => s.cancel(),
                    1 if touch => {
                        s.finish_touch(5, false);
                    }
                    1 => {
                        s.release(s.pressed);
                    }
                    n => {
                        let epoch = if n == 2 { 4 } else { 3 };
                        let tram = (n != 3).then_some(TramId(88));
                        assert_eq!(s.cab_contact(epoch, tram, n != 4), Contact::Idle);
                    }
                }
                assert_eq!(step(&mut s, &mut c), (Contact::Idle, false));
            }
            press(&mut s, touch, Button::RailRelease);
            for _ in 0..29 {
                assert_eq!(step(&mut s, &mut c), held);
            }
            assert_eq!(step(&mut s, &mut c), (Contact::Release, true));
            for _ in 0..600 {
                assert_eq!(step(&mut s, &mut c), held);
            }
            s.cancel();
            press(&mut s, touch, Button::Close);
            for _ in 0..240 {
                assert_eq!(step(&mut s, &mut c), (Contact::Close, false));
            }
            s.cancel();
            assert_eq!(step(&mut s, &mut c), (Contact::Idle, false));
        }
    }
}
