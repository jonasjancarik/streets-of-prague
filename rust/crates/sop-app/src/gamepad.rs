//! Source standard-controller semantics shared by native and browser adapters.
use sop_core::driving::{Aim, Controls};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum KeyCode {
    Space,
    KeyE,
    KeyQ,
    KeyF,
    KeyR,
    KeyX,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    KeyT,
    ShiftLeft,
    ArrowRight,
    Enter,
    Escape,
    KeyB,
    KeyJ,
    KeyP,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Context {
    Gameplay,
    Panel,
    Metro,
}
const DEAD: f64 = 0.18;
const BUTTON_KEYS: [(usize, KeyCode); 11] = [
    (0, KeyCode::Space),
    (2, KeyCode::KeyE),
    (3, KeyCode::KeyQ),
    (5, KeyCode::KeyF),
    (10, KeyCode::KeyR),
    (11, KeyCode::KeyX),
    (12, KeyCode::ArrowUp),
    (13, KeyCode::ArrowDown),
    (14, KeyCode::ArrowLeft),
    (8, KeyCode::KeyT),
    (4, KeyCode::ShiftLeft),
];
#[derive(Clone, Copy, Default, PartialEq, serde::Deserialize)]
pub struct Raw {
    pub id: usize,
    /// Browser standard axes: +Y points down. Device adapter converts its axes.
    pub axes: [f64; 4],
    pub buttons: u16,
    /// LT, RT, both 0..1.
    pub triggers: [f64; 2],
}
impl Raw {
    pub fn valid(self) -> bool {
        self.axes
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= 1.)
            && self
                .triggers
                .into_iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
    }
}
#[derive(Clone, Copy)]
pub struct KeyChange {
    pub key: KeyCode,
    pub down: bool,
}
#[derive(Default)]
pub struct Frame {
    changes: [Option<KeyChange>; 32],
    count: usize,
    pub controls: Controls,
    /// Source lookAround degrees converted by the host; positive Y looks down.
    pub look_degrees: [f64; 2],
    pub zoom: f64,
    pub used: bool,
    panel_hits: u16,
    /// Right-stick drag in viewport heights. Only the focused panel may
    /// consume it. Never feed camera input back into gameplay controls.
    pub panel_drag: [f64; 2],
}
impl Frame {
    /// Hosts can expose the secondary buttons of an actual focused panel.
    /// Keep its arrows, confirm and back exclusive, including stick repeats.
    pub fn panel_shortcut(&self) -> Option<u32> {
        (self.panel_hits.count_ones() == 1 && !self.changes().any(|change| change.down))
            .then(|| self.panel_hits.trailing_zeros())
    }
    fn push(&mut self, key: KeyCode, down: bool) {
        assert!(
            self.count < self.changes.len(),
            "bounded standard pad key changes"
        );
        self.changes[self.count] = Some(KeyChange { key, down });
        self.count += 1;
    }
    fn tap(&mut self, key: KeyCode) {
        self.push(key, true);
        self.push(key, false);
    }
    pub fn changes(&self) -> impl Iterator<Item = KeyChange> + '_ {
        self.changes[..self.count].iter().flatten().copied()
    }
}
#[derive(Default)]
pub struct State {
    connected: Option<usize>,
    active: bool,
    using: bool,
    held: u16,
    latched: u16,
    down: u16,
    direction: Option<KeyCode>,
    direction_left: f64,
    focus_latch: bool,
    pub controls: Controls,
}
fn dead(v: f64) -> f64 {
    if v.abs() < DEAD {
        0.
    } else {
        v.signum() * (v.abs() - DEAD) / (1. - DEAD)
    }
}
impl State {
    pub fn focus_lost(&mut self) {
        self.suspend();
        self.focus_latch = true;
    }
    pub fn keyboard_used(&mut self) {
        self.using = false;
    }
    pub fn using_pad(&self) -> bool {
        self.using
    }
    pub fn connected(&self) -> Option<usize> {
        self.connected
    }
    pub fn key_down(&self, key: KeyCode) -> bool {
        BUTTON_KEYS
            .iter()
            .enumerate()
            .any(|(i, (_, k))| *k == key && self.down & (1 << i) != 0)
    }
    /// Called by focus/scene/menu holds before another poll. Held buttons require release.
    pub fn suspend(&mut self) {
        self.latched |= self.held;
        self.down = 0;
        self.active = false;
        self.direction = None;
        self.controls = Controls::default();
    }
    fn direction(&mut self, x: f64, y: f64, dt: f64) -> Option<KeyCode> {
        let next = if x.abs() > 0.6 {
            Some(if x > 0. {
                KeyCode::ArrowRight
            } else {
                KeyCode::ArrowLeft
            })
        } else if y.abs() > 0.6 {
            Some(if y > 0. {
                KeyCode::ArrowDown
            } else {
                KeyCode::ArrowUp
            })
        } else {
            None
        };
        if next != self.direction {
            self.direction = next;
            self.direction_left = 0.4;
            next
        } else if next.is_some() {
            self.direction_left -= dt;
            if self.direction_left <= 0. {
                self.direction_left = 0.12;
                next
            } else {
                None
            }
        } else {
            None
        }
    }
    pub fn poll(
        &mut self,
        raw: Option<Raw>,
        focused: bool,
        panel: bool,
        street: bool,
        dt: f64,
    ) -> Frame {
        let context = if panel { Context::Panel } else { Context::Gameplay };
        self.poll_context(raw, focused, context, street, dt)
    }

    pub fn poll_context(
        &mut self,
        raw: Option<Raw>,
        focused: bool,
        context: Context,
        street: bool,
        dt: f64,
    ) -> Frame {
        let mut frame = Frame {
            zoom: 1.,
            ..Default::default()
        };
        let raw = raw.filter(|r| r.valid());
        let buttons = raw.map_or(0, |r| r.buttons);
        // A window may not redraw while unfocused. Sample and latch the actual
        // buttons on the first clean resumed device read, including new presses
        // made in the background; event backpressure cannot clear this guard.
        if self.focus_latch && raw.is_some() {
            self.latched = buttons;
            self.held = buttons;
            self.focus_latch = false;
        }
        let connected = raw.map(|r| r.id);
        let mut desired = 0u16;
        if connected != self.connected {
            if self.connected.is_some() {
                // Held buttons on a replacement device are not fresh menu presses.
                self.held = buttons;
                self.latched = buttons;
            }
            self.active = false;
            self.direction = None;
        }
        self.connected = connected;
        let dt = if dt.is_finite() {
            dt.clamp(0., 0.1)
        } else {
            0.
        };
        if !focused {
            self.latched = buttons;
            self.focus_latch = true;
            self.active = false;
            self.direction = None;
        } else if let Some(raw) = raw {
            let [x, y, rx, ry] = raw.axes;
            if buttons != 0 || x.hypot(y) > 0.35 || rx.hypot(ry) > 0.35 {
                self.active = true;
                self.using = true;
                frame.used = true;
            }
            let hit = buttons & !self.held;
            let (x, y) = (dead(x), dead(y));
            if self.active {
                if context != Context::Gameplay {
                    self.latched = buttons;
                    let way = self.direction(x, y, dt).or_else(|| {
                        [
                            (12, KeyCode::ArrowUp),
                            (13, KeyCode::ArrowDown),
                            (14, KeyCode::ArrowLeft),
                            (15, KeyCode::ArrowRight),
                        ]
                        .into_iter()
                        .find(|(i, _)| hit & (1 << i) != 0)
                        .map(|(_, key)| key)
                    });
                    if let Some(key) = way {
                        frame.tap(key);
                    }
                    if context == Context::Metro {
                        // Metro accepts both Space and E. One physical sample
                        // must never confirm both a fare and a destination.
                        if hit & (1 << 9) != 0 {
                            frame.tap(KeyCode::KeyP);
                        } else if hit & 2 != 0 {
                            frame.tap(KeyCode::Escape);
                        } else if hit & 5 != 0 {
                            frame.tap(KeyCode::Enter);
                        }
                    } else {
                        frame.panel_hits = hit;
                        if hit == 0 && way.is_none() {
                            frame.panel_drag = [rx, ry].map(|v| {
                                let v = dead(v);
                                -v * v.abs() * dt
                            });
                        }
                        if hit & 1 != 0 {
                            frame.tap(KeyCode::Enter);
                        }
                        if hit & 2 != 0 {
                            frame.tap(KeyCode::Escape);
                        }
                    }
                } else {
                    self.latched &= buttons;
                    let live = buttons & !self.latched;
                    for (n, (button, _)) in BUTTON_KEYS.iter().enumerate() {
                        if live & (1 << button) != 0 {
                            desired |= 1 << n;
                        }
                    }
                    if hit & live & (1 << 1) != 0 {
                        frame.tap(KeyCode::KeyB);
                    }
                    if hit & live & (1 << 15) != 0 {
                        frame.tap(KeyCode::KeyJ);
                    }
                    if hit & live & (1 << 9) != 0 {
                        frame.tap(KeyCode::Escape);
                    }
                    let mag = x.hypot(y).min(1.);
                    frame.controls = Controls {
                        throttle: if self.latched & ((1 << 6) | (1 << 7)) != 0 {
                            0.
                        } else {
                            raw.triggers[1] - raw.triggers[0]
                        },
                        steer: -x,
                        aim: (mag > 0.).then_some(Aim {
                            h: (-y).atan2(x),
                            mag,
                        }),
                        ..Default::default()
                    };
                    self.direction = None;
                    let (rx, ry) = (dead(rx), dead(ry));
                    if street {
                        frame.look_degrees = [rx * rx.abs() * 180. * dt, ry * ry.abs() * 110. * dt];
                    } else {
                        frame.zoom = (ry * dt * 1.2).exp();
                    }
                }
            }
        } else {
            self.active = false;
            self.direction = None;
            self.latched = 0;
        }
        // Release old gameplay keys before a panel's confirmation keys are delivered.
        let mut changes = Frame {
            zoom: frame.zoom,
            controls: frame.controls,
            look_degrees: frame.look_degrees,
            used: frame.used,
            panel_hits: frame.panel_hits,
            panel_drag: frame.panel_drag,
            ..Default::default()
        };
        for (i, (_, key)) in BUTTON_KEYS.iter().enumerate() {
            if (self.down ^ desired) & (1 << i) != 0 {
                changes.push(*key, desired & (1 << i) != 0);
            }
        }
        for change in frame.changes() {
            changes.push(change.key, change.down);
        }
        self.down = desired;
        self.held = buttons;
        self.controls = changes.controls;
        changes
    }
    /// Source pad pedals/turn override nonzero keyboard values, leaving all actions shared.
    pub fn merge(&self, mut keyboard: Controls) -> Controls {
        if self.controls.throttle != 0. {
            keyboard.throttle = self.controls.throttle;
        }
        if self.controls.steer != 0. {
            keyboard.steer = self.controls.steer;
        }
        keyboard.aim = self.controls.aim;
        keyboard
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panel_drag_is_bounded_and_exclusive_to_the_visible_panel() {
        let mut pad = State::default();
        let stick = Raw { axes: [0., 0., 1., -0.1], ..raw(0) };
        let mut drag = |input, focused, context| {
            pad.poll_context(input, focused, context, false, 1.).panel_drag
        };
        use Context::{Gameplay, Metro, Panel};
        assert_eq!(drag(Some(stick), true, Panel), [-0.1, 0.]);
        assert_eq!(drag(Some(stick), false, Panel), [0.; 2]);
        assert_eq!(drag(None, true, Panel), [0.; 2]);
        assert_eq!(drag(Some(stick), true, Gameplay), [0.; 2]);
        assert_eq!(drag(Some(stick), true, Metro), [0.; 2]);
        for buttons in [1, 2, 4, 8, 16, 32, 1 << 13] {
            assert_eq!(drag(Some(Raw { buttons, ..stick }), true, Panel), [0.; 2]);
        }
    }

    #[test]
    fn panel_shortcuts_are_single_edges_scoped_to_the_current_device() {
        let mut pad = State::default();
        let press = |pad: &mut State, sample, context| {
            pad.poll_context(Some(sample), true, context, false, 1./60.).panel_shortcut()
        };
        use Context::{Gameplay, Metro, Panel};
        let x = raw(4);
        for context in [Gameplay, Metro] {
            assert_eq!(press(&mut pad, raw(0), context), None);
            assert_eq!(press(&mut pad, x, context), None);
            assert_eq!(press(&mut pad, x, Panel), None);
        }
        for button in [2, 3, 4, 5, 8] {
            press(&mut pad, raw(0), Panel);
            let held = raw(1 << button);
            assert_eq!(press(&mut pad, held, Panel), Some(button));
            pad.suspend();
            assert_eq!(press(&mut pad, held, Panel), None);
        }
        for buttons in [1, 2, 5, 6, 12, 4 | 1<<12] {
            press(&mut pad, raw(0), Panel);
            assert_eq!(press(&mut pad, raw(buttons), Panel), None);
        }
        press(&mut pad, raw(0), Panel);
        assert_eq!(press(&mut pad, Raw { axes: [0.,1.,0.,0.], ..x }, Panel), None);
        pad.focus_lost();
        assert_eq!(press(&mut pad, raw(8), Panel), None);
        assert_eq!(press(&mut pad, Raw {id: x.id+1, ..x}, Panel), None);
    }
    fn raw(buttons: u16) -> Raw {
        Raw {
            buttons,
            ..Default::default()
        }
    }
    #[test]
    fn metro_actions_do_not_repeat_or_leak_into_gameplay() {
        let mut s = State::default();
        let mut presses = |buttons, context| {
            s.poll_context(Some(raw(buttons)), true, context, true, 0.016)
                .changes().filter(|c| c.down).map(|c| c.key).collect::<Vec<_>>()
        };
        use Context::{Gameplay, Metro, Panel};
        assert_eq!(presses(4, Gameplay), [KeyCode::KeyE]);
        assert!(presses(4, Metro).is_empty());
        for (buttons, expected) in [
            (1, KeyCode::Enter), (4, KeyCode::Enter), (5, KeyCode::Enter),
            (7, KeyCode::Escape), (1 << 9, KeyCode::KeyP),
            (1 << 15, KeyCode::ArrowRight),
        ] {
            assert!(presses(0, Metro).is_empty());
            assert_eq!(presses(buttons, Metro), [expected]);
            assert!(presses(buttons, Metro).is_empty());
            assert!(presses(buttons, Gameplay).is_empty());
        }
        assert!(presses(0, Panel).is_empty());
        assert!(presses(4 | (1 << 9), Panel).is_empty());
        let replacement = Raw { id: 2, ..raw(1) };
        let f = s.poll_context(Some(replacement), true, Metro, true, 0.016);
        assert!(!f.changes().any(|c| c.down));
    }
    #[test]
    fn source_actions_are_edges_and_hold_release_is_shared() {
        let mut s = State::default();
        let f = s.poll(Some(raw((1 << 2) | (1 << 15))), true, false, true, 0.016);
        assert!(f.changes().any(|c| c.key == KeyCode::KeyE && c.down));
        assert!(f.changes().any(|c| c.key == KeyCode::KeyJ && c.down));
        assert_eq!(
            s.poll(Some(raw((1 << 2) | (1 << 15))), true, false, true, 0.016)
                .changes()
                .count(),
            0
        );
        let f = s.poll(None, true, false, true, 0.016);
        assert!(f.changes().any(|c| c.key == KeyCode::KeyE && !c.down));
        assert!(s.controls.aim.is_none());
    }
    #[test]
    fn focus_and_modal_close_require_button_release_before_gameplay() {
        let mut s = State::default();
        s.poll(Some(raw(1)), true, false, true, 0.016);
        let f = s.poll(Some(raw(1)), false, false, true, 0.016);
        assert!(f.changes().any(|c| c.key == KeyCode::Space && !c.down));
        assert_eq!(
            s.poll(Some(raw(1)), true, false, true, 0.016)
                .changes()
                .count(),
            0
        );
        s.poll(Some(raw(0)), true, true, true, 0.016);
        let f = s.poll(Some(raw(1)), true, true, true, 0.016);
        assert!(f.changes().any(|c| c.key == KeyCode::Enter && c.down));
        assert_eq!(
            s.poll(Some(raw(1)), true, false, true, 0.016)
                .changes()
                .count(),
            0
        );
        s.poll(Some(raw(0)), true, false, true, 0.016);
        assert!(
            s.poll(Some(raw(1)), true, false, true, 0.016)
                .changes()
                .any(|c| c.key == KeyCode::Space && c.down)
        );
    }
    #[test]
    fn actual_source_stick_pedals_and_look_preserve_keyboard_fallback() {
        let mut s = State::default();
        let r = Raw {
            axes: [0.18, -1., 1., 0.],
            triggers: [0.25, 0.75],
            ..raw(0)
        };
        let f = s.poll(Some(r), true, false, true, 0.05);
        assert_eq!(f.controls.throttle, 0.5);
        assert_eq!(f.controls.aim.unwrap().mag, 1.);
        assert_eq!(f.look_degrees, [9., 0.]);
        let c = s.merge(Controls {
            run: true,
            jump: true,
            ..Default::default()
        });
        assert!(c.run && c.jump);
        assert_eq!(c.throttle, 0.5);
        s.poll(
            Some(Raw {
                axes: [f64::NAN, 0., 0., 0.],
                ..raw(0)
            }),
            true,
            false,
            true,
            0.016,
        );
        assert_eq!(
            s.merge(Controls {
                throttle: 1.,
                ..Default::default()
            })
            .throttle,
            1.
        );
    }
    #[test]
    fn menu_repeat_and_device_switch_are_bounded() {
        let mut s = State::default();
        let r = Raw {
            axes: [1., 0., 0., 0.],
            ..raw(0)
        };
        assert_eq!(s.poll(Some(r), true, true, true, 0.1).changes().count(), 2);
        for _ in 0..3 {
            assert_eq!(s.poll(Some(r), true, true, true, 0.1).changes().count(), 0);
        }
        assert_eq!(s.poll(Some(r), true, true, true, 0.1).changes().count(), 0);
        assert_eq!(s.poll(Some(r), true, true, true, 0.02).changes().count(), 2);
        let f = s.poll(
            Some(Raw {
                id: 2,
                ..raw(1 << 2)
            }),
            true,
            false,
            true,
            0.016,
        );
        assert!(!f.changes().any(|c| c.key == KeyCode::KeyE && c.down));
    }
    #[test]
    fn buttons_pressed_while_no_background_frames_wait_for_release() {
        let mut s = State::default();
        s.poll(Some(raw(0)), true, false, true, 0.016);
        s.focus_lost();
        s.poll(None, true, false, true, 0.016);
        assert_eq!(
            s.poll(Some(raw(1 << 2)), true, false, true, 0.016)
                .changes()
                .count(),
            0
        );
        s.poll(Some(raw(0)), true, false, true, 0.016);
        assert!(
            s.poll(Some(raw(1 << 2)), true, false, true, 0.016)
                .changes()
                .any(|c| c.key == KeyCode::KeyE && c.down)
        );
    }
}
