//! Desktop equivalents of testkit.ts pointer lock and streetView.lookAround.
//! Relative motion and CSS-pixel drag are mutually exclusive.
use crate::{App, View, native_pointer::Panel};
use winit::{
    event::{ElementState, MouseButton, WindowEvent},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
    window::{CursorGrabMode, Fullscreen},
};

// main.ts assigns eyes.onFoot and clamps pitch every frame. Boarding
// doesn't require a new mouse or controller input to leave the walking lens.
pub(super) fn constrain_pitch(view: View, walking_eye: bool, pitch: &mut f64) {
    if view != View::Overhead && !walking_eye {
        let limit = 60_f64.to_radians();
        *pitch = pitch.clamp(-limit, limit);
    }
}

// Match a reference photograph without changing the saved walking lens.
pub(super) fn eye_fov(raw: &str) -> Result<f64, &'static str> {
    raw.parse::<f64>().ok().filter(|v| valid_eye_fov(*v))
        .ok_or("expected a vertical field of view from 8 to 80 degrees")
}

pub(super) fn valid_eye_fov(degrees: f64) -> bool {
    (8.0..=80.0).contains(&degrees)
}

pub(super) fn seat_or_walking_fov(walking_eye: bool, preference: f64, lens: Option<f64>) -> f64 {
    if walking_eye { lens.unwrap_or(preference) } else { 55. }
}

#[derive(Default)]
pub(super) struct Desktop {
    pub grabbed: bool,
    pub drag: Option<MouseButton>,
    modifiers: ModifiersState,
    idle: Idle,
    pressed_here: std::collections::HashSet<KeyCode>,
}
// main.ts lets movement and Shift reach gameplay during a phone call.
// Other fresh presses belong to the conversation. Existing holds survive
// until release, even when the call starts between key-down and key-up.
pub(super) fn phone_key(
    held: &mut std::collections::HashSet<KeyCode>,
    key: KeyCode,
    state: ElementState,
) {
    if state == ElementState::Released {
        held.remove(&key);
    } else if matches!(key, KeyCode::KeyW | KeyCode::KeyA | KeyCode::KeyS | KeyCode::KeyD
        | KeyCode::ArrowUp | KeyCode::ArrowLeft | KeyCode::ArrowDown | KeyCode::ArrowRight
        | KeyCode::ShiftLeft | KeyCode::ShiftRight) {
        held.insert(key);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SearchKey {
    Text,
    Paste,
    Ignore,
}

impl Desktop {
    // main.ts KeyV leaves OS shortcuts alone. Apply only to physical
    // keyboard presses, never a pointer or controller camera action.
    fn modified_view(&self, key: PhysicalKey) -> bool {
        key == PhysicalKey::Code(KeyCode::KeyV)
            && (self.modifiers.control_key() || self.modifiers.super_key() || self.modifiers.alt_key())
    }

    pub(super) fn search_key(&self, key: KeyCode, repeat: bool) -> SearchKey {
        let m = self.modifiers;
        // AltGr can arrive as Ctrl+Alt. On a Czech keyboard AltGr+V
        // types @. It must never ask the OS for clipboard contents.
        if !m.super_key() && (m.alt_key() || !m.control_key()) {
            SearchKey::Text
        } else if key == KeyCode::KeyV && !repeat && !m.alt_key()
            && (!m.super_key() || cfg!(target_os = "macos") && !m.control_key())
        {
            SearchKey::Paste
        } else {
            SearchKey::Ignore
        }
    }
    pub(super) fn shift_held(&self) -> bool { self.modifiers.shift_key() }
    fn release_keyboard(&mut self) {
        self.modifiers = ModifiersState::empty();
        self.pressed_here.clear();
    }

    // winit replays held keys on focus gain on Windows and X11. Source clears
    // input on blur. Let releases through, but never let a replay or its OS
    // repeats interact, confirm a menu, or turn the throttle back on.
    pub(super) fn keyboard_event(
        &mut self,
        key: PhysicalKey,
        state: ElementState,
        repeat: bool,
        synthetic: bool,
        active: bool,
    ) -> bool {
        if state == ElementState::Released {
            if let PhysicalKey::Code(code) = key {
                self.pressed_here.remove(&code);
            }
            return true;
        }
        if synthetic || !active {
            return false;
        }
        if let PhysicalKey::Code(code) = key {
            if repeat {
                return self.pressed_here.contains(&code);
            }
            self.pressed_here.insert(code);
        }
        true
    }
}
// Source cursor.ts starts its wall timer only on movement or a mouse
// press. Never compete with relative-look capture for OS cursor ownership.
#[derive(Default)]
struct Idle {
    last: Option<std::time::Instant>,
    hidden: bool,
}
impl Idle {
    fn wake(&mut self, at: Option<std::time::Instant>) -> bool {
        self.last = at;
        std::mem::take(&mut self.hidden)
    }
    fn due(&self, now: std::time::Instant) -> bool {
        self.last
            .is_some_and(|t| now.saturating_duration_since(t) >= std::time::Duration::from_secs(3))
    }
    fn poll(&mut self, now: std::time::Instant, blocked: bool) -> Option<bool> {
        if !self.due(now) {
            return None;
        }
        if blocked {
            self.last = Some(now);
        }
        let hidden = !blocked;
        if self.hidden == hidden {
            return None;
        }
        self.hidden = hidden;
        Some(!hidden)
    }
}

fn degrees(delta: [f64; 2], dpr: Option<f64>) -> [f64; 2] {
    match dpr {
        Some(scale) => [delta[0] * 0.25 / scale, delta[1] * 0.2 / scale],
        None => [delta[0] * 0.12, delta[1] * 0.1],
    }
}

impl App {
    fn cursor_wake(&mut self, inside: bool) {
        if self.desktop.idle.wake(inside.then(std::time::Instant::now))
            && !self.desktop.grabbed
            && let Some(w) = self.window.as_ref().and_then(|v| v.window())
        {
            w.set_cursor_visible(true);
        }
    }
    pub(super) fn idle_cursor(&mut self) {
        if self.desktop.grabbed || self.desktop.idle.last.is_none() {
            return;
        }
        let now = std::time::Instant::now();
        if !self.desktop.idle.due(now) {
            return;
        }
        let blocked = self.pointer_panel() != Panel::None
            || self.game.paused
            || self.navigation_map.active()
            || self.metro_trip.active()
            || self.missions.as_ref().is_some_and(|m| m.dialog_active())
            || self.suspended
            || self.occluded
            || self.gpu.is_none()
            || self.desktop.drag.is_some()
            || self.photo_drag.is_some()
            || self.exit_after_source.is_some()
            || !self.cursor_over_game();
        if let Some(visible) = self.desktop.idle.poll(now, blocked)
            && let Some(w) = self.window.as_ref().and_then(|v| v.window())
        {
            w.set_cursor_visible(visible);
        }
    }
    pub(super) fn cancel_desktop_input(&mut self) {
        self.cursor_wake(false);
        self.release_look();
        self.pointer.cancel();
        self.navigation_map.cancel_touch();
        self.desktop.release_keyboard();
    }
    pub(super) fn walking_eye(&self) -> bool {
        self.game.view == View::Eye && self.walking_street_view()
    }
    pub(super) fn walking_street_view(&self) -> bool {
        matches!(self.game.view, View::Eye | View::Third)
            && !self.game.driving
            && !self.player_air.active()
            && !self.surface_ride()
            // metro.view() is absent while choosing a station.
            && self.metro_trip.trip.is_none()
    }
    pub(super) fn street_look(&mut self, right: f64, down: f64) {
        if self.game.view == View::Overhead {
            return;
        }
        if !self.metro_trip.active() && self.metro_look(right, down) {
            return;
        }
        let foot = self.walking_eye();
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
    pub(super) fn toggle_fullscreen(&mut self) {
        self.release_look();
        self.pointer.cancel();
        if let Some(w) = self.window.as_ref().and_then(|v| v.window()) {
            let on = w.fullscreen().is_none();
            w.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
            if self.options.interactive_display() {
                self.audio_preferences.save_fullscreen(on);
            }
        }
    }
    pub(super) fn release_look(&mut self) {
        self.desktop.drag = None;
        self.mouse_position = None;
        if std::mem::take(&mut self.desktop.grabbed)
            && let Some(w) = self.window.as_ref().and_then(|v| v.window())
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
            let Some(w) = self.window.as_ref().and_then(|v| v.window()) else { return };
            // Winit exposes confined capture plus raw DeviceEvent on Windows.
            match w
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| w.set_cursor_grab(CursorGrabMode::Confined))
            {
                Ok(()) => {
                    self.pointer.cancel();
                    self.mouse_position = None;
                    self.desktop.idle.wake(None);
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
        if !self.desktop.grabbed {
            match event {
                WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    ..
                } => self.cursor_wake(true),
                WindowEvent::CursorLeft { .. } => self.cursor_wake(false),
                _ => {}
            }
        }
        match event {
            WindowEvent::ModifiersChanged(m) => self.desktop.modifiers = m.state(),
            WindowEvent::Focused(false) | WindowEvent::Occluded(true) => {
                self.cancel_desktop_input();
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => {
                if !self.navigation_map.search_active() && self.desktop.modified_view(event.physical_key) {
                    return true;
                }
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
                        self.toggle_fullscreen();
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
    fn paste_and_altgr_never_change_camera_or_replay_clipboard() {
        use ModifiersState as M;
        let mut d = Desktop::default();
        for (mods, action, blocked) in [
            (M::empty(), SearchKey::Text, false),
            (M::SHIFT, SearchKey::Text, false),
            (M::CONTROL, SearchKey::Paste, true),
            (M::CONTROL | M::SHIFT, SearchKey::Paste, true),
            (M::CONTROL | M::ALT, SearchKey::Text, true),
            (M::ALT, SearchKey::Text, true),
            (M::SUPER, if cfg!(target_os = "macos") { SearchKey::Paste } else { SearchKey::Ignore }, true),
            (M::SUPER | M::ALT, SearchKey::Ignore, true),
        ] {
            d.modifiers = mods;
            assert_eq!(d.modified_view(PhysicalKey::Code(KeyCode::KeyV)), blocked);
            assert!(!d.modified_view(PhysicalKey::Code(KeyCode::KeyW)));
            assert_eq!(d.search_key(KeyCode::KeyV, false), action);
            assert_ne!(d.search_key(KeyCode::KeyV, true), SearchKey::Paste);
            assert_ne!(d.search_key(KeyCode::KeyC, false), SearchKey::Paste);
        }
        d.release_keyboard();
        assert_eq!(d.search_key(KeyCode::KeyV, false), SearchKey::Text);
    }

    #[test]
    fn bumper_pressed_during_phone_waits_for_a_new_gameplay_press() {
        use crate::native_gamepad::{Context, Raw, State};
        let mut pad = State::default();
        let mut held = std::collections::HashSet::new();
        for (in_call, down, active) in [
            (true,true,false), (false,true,false), (false,false,false),
            (false,true,true), (true,true,true), (true,false,false),
        ] {
            let frame = pad.poll(Some(Raw { id: 2, buttons: u16::from(down) << 5, ..Default::default() }),
                true, Context::Gameplay, false, 1./60.);
            for change in frame.changes() {
                if in_call {
                    phone_key(&mut held, change.key, if change.down { ElementState::Pressed } else { ElementState::Released });
                } else if change.down {
                    held.insert(change.key);
                } else {
                    held.remove(&change.key);
                }
            }
            assert_eq!(pad.key_down(KeyCode::KeyF), down);
            assert_eq!(held.contains(&KeyCode::KeyF), active);
        }
    }

    #[test]
    fn phone_allows_walking_and_driving_but_never_starts_an_action() {
        use ElementState::{Pressed, Released};
        let mut held = std::collections::HashSet::new();
        for key in [KeyCode::KeyF, KeyCode::Space, KeyCode::KeyE, KeyCode::Enter,
            KeyCode::KeyQ, KeyCode::KeyX, KeyCode::KeyR] {
            phone_key(&mut held, key, Pressed);
            assert!(!held.contains(&key));
            held.insert(key);
            phone_key(&mut held, key, Pressed);
            assert!(held.contains(&key));
            phone_key(&mut held, key, Released);
            assert!(held.is_empty());
        }
        for key in [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD,
            KeyCode::ArrowUp, KeyCode::ArrowLeft, KeyCode::ArrowDown, KeyCode::ArrowRight,
            KeyCode::ShiftLeft, KeyCode::ShiftRight] {
            phone_key(&mut held, key, Pressed);
            assert!(held.contains(&key));
            phone_key(&mut held, key, Released);
            assert!(held.is_empty());
        }
    }

    #[test]
    fn focus_replay_and_repeats_cannot_start_actions_or_advance_menus() {
        use ElementState::{Pressed, Released};
        for code in [KeyCode::KeyW, KeyCode::KeyQ, KeyCode::Enter, KeyCode::Escape, KeyCode::ArrowDown] {
            let k = PhysicalKey::Code(code);
            let mut d = Desktop::default();
            assert!(d.keyboard_event(k, Pressed, false, false, true));
            assert!(d.keyboard_event(k, Pressed, true, false, true));
            d.modifiers = ModifiersState::ALT;
            d.release_keyboard();
            assert!(d.modifiers.is_empty());
            assert!(!d.keyboard_event(k, Pressed, true, false, true));
            assert!(!d.keyboard_event(k, Pressed, false, false, false));
            assert!(d.keyboard_event(k, Released, false, true, false));
            assert!(!d.keyboard_event(k, Pressed, false, true, true));
            assert!(!d.keyboard_event(k, Pressed, true, false, true));
            assert!(d.keyboard_event(k, Released, false, false, true));
            assert!(d.keyboard_event(k, Pressed, false, false, true));
            assert!(d.keyboard_event(k, Released, false, false, true));
            assert!(!d.keyboard_event(k, Pressed, true, false, true));
        }
    }
    #[test]
    fn idle_mouse_tracks_wall_time_and_never_owns_look_or_panel_visibility() {
        let mut idle = Idle::default();
        let start = std::time::Instant::now();
        let at = |ms| start + std::time::Duration::from_millis(ms);
        assert_eq!(idle.poll(at(5000), false), None);
        assert!(!idle.wake(Some(start)));
        assert_eq!(idle.poll(at(2999), false), None);
        assert_eq!(idle.poll(at(3000), false), Some(false));
        assert_eq!(idle.poll(at(3100), false), None);
        assert_eq!(idle.poll(at(3200), true), Some(true));
        assert_eq!(idle.poll(at(6200), true), None);
        assert_eq!(idle.poll(at(9199), false), None);
        assert_eq!(idle.poll(at(9200), false), Some(false));
        assert!(idle.wake(Some(at(9300))));
        assert_eq!(idle.poll(at(12299), false), None);
        assert_eq!(idle.poll(at(12300), false), Some(false));
        assert!(idle.wake(None));
        assert_eq!(idle.poll(at(20000), false), None);
    }
    #[test]
    fn photograph_lens_stays_on_foot_and_never_replaces_the_saved_setting() {
        let tele = eye_fov("19.5").unwrap();
        assert_eq!(seat_or_walking_fov(true, 65., Some(tele)), 19.5);
        assert_eq!(seat_or_walking_fov(false, 65., Some(tele)), 55.);
        assert_eq!(seat_or_walking_fov(true, 65., None), 65.);
        assert!(eye_fov("8").is_ok() && eye_fov("80").is_ok());
        for bad in ["NaN", "inf", "0", "7.9", "80.1", ""] {
            assert!(eye_fov(bad).is_err());
        }
    }

    #[test]
    fn boarding_without_look_leaves_walking_lens_and_disembarking_restores_it() {
        for sign in [-1., 1.] {
            let mut pitch = sign * 82_f64.to_radians();
            for (view, walking, expected) in [
                (View::Eye, true, 82_f64),
                (View::Overhead, false, 82.),
                (View::Eye, false, 60.),
                (View::Eye, true, 60.),
            ] {
                constrain_pitch(view, walking, &mut pitch);
                assert_eq!(pitch, sign * expected.to_radians());
                assert_eq!(seat_or_walking_fov(walking, 80., None), if walking { 80. } else { 55. });
            }
            pitch = sign * 81_f64.to_radians();
            constrain_pitch(View::Third, false, &mut pitch);
            assert_eq!(pitch, sign * 60_f64.to_radians());
            pitch = sign * 0.525;
            constrain_pitch(View::Eye, false, &mut pitch);
            assert_eq!(pitch, sign * 0.525);
        }
    }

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
