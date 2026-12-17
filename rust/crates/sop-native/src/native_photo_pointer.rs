//! Source photo.ts range inputs and buttons on the actual native Photo HUD.
use crate::{
    App,
    native_photo::{END, track_start},
    native_pointer::Panel,
};
use sop_app::mvp::{PhotoAction as Action, PointerInput as Input, TouchPhase as Phase};
use sop_render::HudLayout;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Owner {
    Left,
    Right,
    Finger(u64),
}

#[derive(Clone, Copy)]
enum Target {
    Camera(bool),
    Control(usize),
    Panel,
}
pub(super) struct Contact {
    owner: Owner,
    last: [f64; 2],
    target: Target,
}
fn track(l: &HudLayout, row: usize) -> Option<[f64; 2]> {
    // Use the centres of the two end markers. Never stretch a clipped
    // slider to fill the window and silently change its input scale.
    let [a, _, b, _] = l.span_rect(row, track_start(row), END)?;
    (b - a == (END - track_start(row)) as f64 * 12.).then_some([a + 6., b - 6.])
}
fn hit(l: &HudLayout, [x, y]: [f64; 2]) -> Option<usize> {
    let (row, col) = l.cell_at(x, y)?;
    match row {
        1..=3 if col >= track_start(row) && col < END && track(l, row).is_some() => Some(row),
        4 | 5 => Some(row),
        _ => None,
    }
}
fn slide(row: usize, x: f64, [a, b]: [f64; 2]) -> Option<Action> {
    let fraction = ((x - a) / (b - a)).clamp(0., 1.);
    match row {
        1 => Some(Action::Time {
            minutes: (fraction * 287.).round() * 5.,
        }),
        2 => Some(Action::Tilt {
            degrees: (fraction * 75.).round(),
        }),
        3 => Some(Action::Rotation {
            degrees: (fraction * 360.).round() - 180.,
        }),
        _ => None,
    }
}
fn event(
    capture: &mut Option<Contact>,
    owner: Owner,
    phase: Phase,
    pos: [f64; 2],
    surface: Option<(&HudLayout, bool)>,
    turn: bool,
    dpr: f64,
) -> Option<Action> {
    let (layout, panel) = surface.unzip();
    let panel = panel.unwrap_or(false);
    if capture.as_ref().is_some_and(|c| c.owner != owner) {
        return None;
    }
    if matches!(phase, Phase::Cancel) || !pos.into_iter().all(f64::is_finite) {
        *capture = None;
        return None;
    }
    if matches!(phase, Phase::Start) {
        if capture.is_some() {
            return None;
        }
        let target = if panel {
            if owner == Owner::Right {
                Target::Panel
            } else {
                layout
                    .and_then(|l| hit(l, pos))
                    .map_or(Target::Panel, Target::Control)
            }
        } else {
            Target::Camera(turn)
        };
        *capture = Some(Contact {
            owner,
            last: pos,
            target,
        });
    }
    let c = capture.as_mut()?;
    let last = std::mem::replace(&mut c.last, pos);
    let target = c.target;
    let end = matches!(phase, Phase::End);
    if end {
        *capture = None;
    }
    match target {
        Target::Camera(turn) if pos != last => Some(Action::Drag {
            dx: (pos[0] - last[0]) / dpr,
            dy: (pos[1] - last[1]) / dpr,
            turn,
        }),
        Target::Control(row @ 1..=3) if matches!(phase, Phase::Start) || pos[0] != last[0] => {
            slide(row, pos[0], track(layout?, row)?)
        }
        Target::Control(row) if end && panel && hit(layout?, pos) == Some(row) => match row {
            4 => Some(Action::Save { path: None }),
            5 => Some(Action::Back),
            _ => None,
        },
        _ => None,
    }
}
impl App {
    pub(super) fn photo_contact(&mut self, owner: Owner, phase: Phase, pos: [f64; 2]) {
        if !self.photo.free()
            || (!self.photo.active() && matches!(owner, Owner::Finger(_)))
            || self.pointer_panel() != Panel::None
            || self.occluded
            || self.suspended
            || self.navigation_map.active()
        {
            self.photo_drag = None;
            return;
        }
        let Some(window) = self.window.as_ref() else {
            self.photo_drag = None;
            return;
        };
        let size = window.inner_size();
        let dpr = window.scale_factor();
        let renderer = self.gpu.as_ref().map(|g| &g.renderer);
        let layout = if !self.photo.active() || self.photo.hidden() {
            None
        } else {
            let Some(l) = renderer.and_then(|r| r.hud_layout()).filter(|l| {
                (l.width, l.height) == (size.width, size.height)
                    && renderer
                        .and_then(|r| r.hud_lines())
                        .is_some_and(|lines| self.photo.owns_rows(lines))
            }) else {
                self.photo_drag = None;
                return;
            };
            Some(l)
        };
        let panel = layout.is_some()
            && renderer
                .and_then(|r| r.hud_status())
                .is_some_and(|h| h.contains_pixel(pos[0], pos[1]));
        let turn = owner == Owner::Right || (owner == Owner::Left && self.desktop.shift_held());
        if matches!(phase, Phase::Start) && self.photo_drag.is_none() {
            self.pad.keyboard_used();
            self.profiler.input(if matches!(owner, Owner::Finger(_)) {
                "touch"
            } else {
                "mouse"
            });
            self.audio_gesture();
        }
        let action = event(
            &mut self.photo_drag,
            owner,
            phase,
            pos,
            layout.as_ref().map(|l| (l, panel)),
            turn,
            dpr,
        );
        if matches!(phase, Phase::Start)
            && let Some(Contact {
                owner: actual,
                target: Target::Control(row),
                ..
            }) = &self.photo_drag
            && *actual == owner
        {
            let _ = self.photo.select(
                self.scene_epoch,
                *row as i32 - 1 - self.photo.selected() as i32,
            );
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
        if let Some(action) = action {
            self.photo_error = self.photo_action(action).err().map(|e| format!("{e:#}"));
        }
    }
    pub(super) fn photo_pointer(&mut self, input: Input, right: bool) {
        let button = if right { Owner::Right } else { Owner::Left };
        let (owner, phase) = match input {
            Input::Leave | Input::Cancel => {
                if !matches!(
                    self.photo_drag.as_ref().map(|c| c.owner),
                    Some(Owner::Finger(_))
                ) {
                    self.photo_drag = None;
                }
                self.mouse_position = None;
                return;
            }
            Input::Move { x, y } => {
                self.mouse_position = Some((x, y));
                let Some(c) = &self.photo_drag else {
                    return;
                };
                if matches!(c.owner, Owner::Finger(_)) {
                    return;
                }
                (c.owner, Phase::Move)
            }
            Input::Press => (button, Phase::Start),
            Input::Release => (button, Phase::End),
            Input::Wheel { delta_y } => {
                let _ = self.overhead_wheel(delta_y);
                return;
            }
        };
        if let Some((x, y)) = self.mouse_position {
            self.photo_contact(owner, phase, [x, y]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Phase::*;
    fn layout() -> HudLayout {
        let mut l = HudLayout {
            width: 960,
            height: 640,
            revision: 1,
            rows: 8,
            columns: [0; 32],
            start_card: false,
            offer_dock: None,
            board: None, pause: None,
            advances: [[0;128];32],
        };
        l.columns[..8].copy_from_slice(&[48, 48, 48, 48, 14, 18, 44, 20]);
        l
    }
    #[test]
    fn exact_photo_range_steps_and_clipped_track() {
        let mut l = layout();
        for (row, n) in [(1, 287), (2, 75), (3, 360)] {
            let [a, b] = track(&l, row).unwrap();
            for i in 0..=n {
                let x = a + (b - a) * f64::from(i) / f64::from(n);
                let mut c = None;
                let output = event(
                    &mut c,
                    Owner::Left,
                    Start,
                    [x, 22. + 20. * row as f64],
                    Some((&l, true)),
                    false,
                    1.,
                );
                match output.unwrap() {
                    Action::Time { minutes } => assert_eq!((row, minutes), (1, f64::from(i * 5))),
                    Action::Tilt { degrees } => assert_eq!((row, degrees), (2, f64::from(i))),
                    Action::Rotation { degrees } => {
                        assert_eq!((row, degrees), (3, f64::from(i - 180)))
                    }
                    _ => panic!(),
                }
            }
        }
        l.width = 500;
        assert_eq!(hit(&l, [300., 42.]), None);
        assert_eq!(hit(&layout(), [55., 42.]), None);
    }
    #[test]
    fn only_current_button_owner_can_save_or_return() {
        let l = layout();
        for (y, save) in [(102., true), (122., false)] {
            for (end, at, layout, ok) in [
                (Cancel, y, Some(&l), false),
                (End, y, None, false),
                (End, 222. - y, Some(&l), false),
                (End, y, Some(&l), true),
            ] {
                let mut c = None;
                let f = Owner::Finger(9);
                assert!(event(&mut c, f, Start, [55., y], Some((&l, true)), false, 1.).is_none());
                assert!(
                    event(
                        &mut c,
                        Owner::Finger(8),
                        End,
                        [55., y],
                        Some((&l, true)),
                        false,
                        1.
                    )
                    .is_none()
                );
                let result = event(
                    &mut c,
                    f,
                    end,
                    [55., at],
                    layout.map(|l| (l, true)),
                    false,
                    1.,
                );
                assert_eq!(result.is_some(), ok);
                if ok {
                    assert!(matches!(
                        (save, result),
                        (true, Some(Action::Save { path: None })) | (false, Some(Action::Back))
                    ));
                }
                assert!(c.is_none());
            }
        }
    }
    #[test]
    fn captured_slider_cannot_pan_and_camera_drag_cannot_save() {
        let mut c = None;
        let l = layout();
        let f = Owner::Finger(0);
        event(&mut c, f, Start, [300., 62.], Some((&l, true)), false, 2.);
        assert!(matches!(
            event(&mut c, f, Move, [900., 400.], Some((&l, false)), false, 2.),
            Some(Action::Tilt { degrees: 75. })
        ));
        assert!(matches!(
            event(&mut c, f, End, [55., 102.], Some((&l, true)), false, 2.),
            Some(Action::Tilt { degrees: 0. })
        ));
        event(
            &mut c,
            Owner::Right,
            Start,
            [755., 402.],
            Some((&l, false)),
            true,
            2.,
        );
        assert!(matches!(
            event(
                &mut c,
                Owner::Right,
                End,
                [55., 102.],
                Some((&l, true)),
                false,
                2.
            ),
            Some(Action::Drag {
                dx: -350.,
                dy: -150.,
                turn: true
            })
        ));
    }
}
