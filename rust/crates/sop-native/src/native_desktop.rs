//! Desktop equivalents of testkit.ts pointer lock and streetView.lookAround.
//! Relative motion and CSS-pixel drag are mutually exclusive.
use crate::{App, View, native_pointer::Panel};
use winit::{
    event::{ElementState, MouseButton, WindowEvent},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
    window::{CursorGrabMode, Fullscreen},
};

#[derive(Default)]
pub(super) struct Desktop {
    pub grabbed: bool,
    pub drag: Option<MouseButton>,
    modifiers: ModifiersState,
}

fn degrees(delta: [f64; 2], dpr: Option<f64>) -> [f64; 2] {
    match dpr {
        Some(scale) => [delta[0] * 0.25 / scale, delta[1] * 0.2 / scale],
        None => [delta[0] * 0.12, delta[1] * 0.1],
    }
}

impl App {
    pub(super) fn street_look(&mut self, right: f64, down: f64) {
        if self.game.view == View::Overhead {
            return;
        }
        let foot = self.game.view == View::Eye
            && !self.game.driving
            && !self.player_air.active()
            && !self.navigation_passenger();
        if self.game.look_around(
            right,
            down,
            foot,
            self.audio_preferences.first_person().sensitivity,
        ) {
            self.native_follow.looked();
        }
    }

    fn may_grab(&self) -> bool {
        self.input_focused
            && !self.occluded
            && !self.suspended
            && !self.game.paused
            && self.started.is_some()
            && self.gpu.is_some()
            && self.mvp.is_some()
            && self.game.view != View::Overhead
            && self.pointer_panel() == Panel::None
            && !self.navigation_map.active()
            && !self.metro_trip.active()
            && !self.photo.active()
            && !self.missions.as_ref().is_some_and(|m| m.dialog_active())
            && self.exit_after_source.is_none()
    }
    pub(super) fn release_look(&mut self) {
        self.desktop.drag = None;
        self.mouse_position = None;
        if std::mem::take(&mut self.desktop.grabbed)
            && let Some(w) = &self.window
        {
            if let Err(e) = w.set_cursor_grab(CursorGrabMode::None) {
                tracing::warn!(%e,"cursor release");
            }
            w.set_cursor_visible(true);
            self.pointer.cancel();
        }
    }
    pub(super) fn check_look(&mut self) {
        if (self.desktop.grabbed || self.desktop.drag.is_some()) && !self.may_grab() {
            self.release_look();
        }
    }
    pub(super) fn relative_look(&mut self, (x, y): (f64, f64)) {
        if self.desktop.grabbed && self.may_grab() {
            let [right, down] = degrees([x, y], None);
            self.street_look(right, down);
        }
    }
    pub(super) fn drag_look(&mut self, x: f64, y: f64) {
        if let Some((a, b)) = self.mouse_position
            && self.desktop.drag.is_some()
            && self.may_grab()
        {
            let scale = self.window.as_ref().map_or(1., |w| w.scale_factor());
            let [right, down] = degrees([x - a, y - b], Some(scale));
            self.street_look(right, down);
        }
        self.mouse_position = Some((x, y));
    }
    /// Runs after the HUD hit test, so a minimap press never grabs the mouse.
    pub(super) fn begin_look(&mut self, button: MouseButton) {
        if self.desktop.drag.is_some() || !self.may_grab() {
            return;
        }
        if button == MouseButton::Left && !self.desktop.modifiers.shift_key() {
            let Some(w) = &self.window else { return };
            // Winit exposes confined capture plus raw DeviceEvent on Windows.
            match w
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| w.set_cursor_grab(CursorGrabMode::Confined))
            {
                Ok(()) => {
                    self.pointer.cancel();
                    self.mouse_position = None;
                    w.set_cursor_visible(false);
                    self.desktop.grabbed = true;
                    return;
                }
                Err(e) => tracing::debug!(%e,"relative look unavailable, dragging"),
            }
        }
        self.desktop.drag = Some(button);
    }
    pub(super) fn desktop_event(&mut self, event: &WindowEvent) -> bool {
        self.check_look();
        match event {
            WindowEvent::ModifiersChanged(m) => self.desktop.modifiers = m.state(),
            WindowEvent::Focused(false) | WindowEvent::Occluded(true) => {
                self.desktop.modifiers = ModifiersState::empty();
                self.release_look();
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => {
                if self.desktop.grabbed && event.physical_key == PhysicalKey::Code(KeyCode::Escape)
                {
                    self.release_look();
                    return true;
                }
                if self.desktop.modifiers.alt_key()
                    && !self.desktop.modifiers.control_key()
                    && matches!(
                        event.physical_key,
                        PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter)
                    )
                {
                    if !event.repeat
                        && self.input_focused
                        && !self.exit_requested
                        && !self.suspended
                    {
                        self.release_look();
                        self.pointer.cancel();
                        if let Some(w) = &self.window {
                            w.set_fullscreen(
                                w.fullscreen()
                                    .is_none()
                                    .then_some(Fullscreen::Borderless(None)),
                            );
                        }
                    }
                    return true;
                }
            }
            WindowEvent::MouseInput { .. }
            | WindowEvent::CursorMoved { .. }
            | WindowEvent::CursorLeft { .. }
                if self.desktop.grabbed =>
            {
                return true;
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button,
                ..
            } if self.desktop.drag == Some(*button) => {
                self.desktop.drag = None;
                return true;
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_drag_and_lock_have_distinct_units() {
        assert_eq!(degrees([100., -40.], None), [12., -4.]);
        assert_eq!(degrees([200., -80.], Some(2.)), [25., -8.]);
        assert_eq!(degrees([100., -40.], Some(1.)), [25., -8.]);
    }
    #[test]
    fn source_wrap_pitch_and_sensitivity_depend_on_foot_view() {
        let look = |yaw, pitch, right, down, foot, sensitivity| {
            let mut game = sop_core::play::Game::default();
            game.orbit(yaw, pitch);
            game.look_around(right, down, foot, sensitivity)
                .then_some([game.orbit_yaw, game.orbit_pitch])
        };
        let a = look(0., 0., 90., -100., true, 200.).unwrap();
        assert_eq!(a, [-180_f64.to_radians(), 82_f64.to_radians()]);
        assert_eq!(
            look(0., 0., 90., -100., false, 200.).unwrap(),
            [-90_f64.to_radians(), 60_f64.to_radians()]
        );
        assert_eq!(
            look(0., 0., -1081., 100., false, 25.).unwrap(),
            [1_f64.to_radians(), -60_f64.to_radians()]
        );
        assert!(look(0., 0., f64::NAN, 0., true, 100.).is_none());
    }
}
