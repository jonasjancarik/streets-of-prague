//! Called once at the native event-loop boundary, also when a UIA client
//! only inspects the tree and hasn't subscribed to notifications.
use super::controls::*;
use crate::{App, native_pointer::Panel};
use sop_app::{
    mvp::{AudioSettingsAction, FirstPersonSettingsAction, PauseMenuAction, SettingsAction},
    settings::Row,
};
use winit::event_loop::ActiveEventLoop;

fn setting(row: Row, value: &str) -> Kind {
    use Row::*;
    match row {
        FirstPerson | Graphics | Levels | Surfaces | Quality | KeepLevel | SwitchAuto | QualityBack | ShadowBack
        | MaterialBack | RoofControls | RoofBack | PopulationControls | PopulationBack => {
            Kind::Button
        }
        Minimap | CrashSlowMo | Statistics | Glow | MotionBlur | MaterialLook | CloseRelief
        | StreetDetail | RoofDetail | RoofClutter | CanopyLeaves | LightBeams | CarProbe => {
            boolean(value).map_or(Kind::Choice, Kind::Switch)
        }
        _ => Kind::Choice,
    }
}

impl App {
    fn uia_picture(&self) -> Option<Picture> {
        if self.options.scripted
            || self.suspended
            || self.occluded
            || !self.input_focused
            || self.exit_requested
            || self.transfer.busy()
            || self.initializing
        {
            return None;
        }
        if !self.pause_menu.is_open()
            && !self.settings_panel.is_open()
            && !self.audio_settings.is_open()
            && !self.first_person_settings.is_open()
        {
            return None;
        }
        let panel = self.pointer_panel();
        let (first, count) = match panel {
            Panel::Pause
                if self.pause_snapshot().operation
                    != crate::native_pause_menu::Operation::Loading =>
            {
                (4, 9)
            }
            Panel::Settings if !self.settings_panel.population_entry_active() => (3, 9),
            Panel::Audio => (3, 8),
            Panel::Camera => (3, 3),
            _ => return None,
        };
        let renderer = &self.gpu.as_ref()?.renderer;
        let rows = renderer.hud_lines()?;
        let layout = renderer.hud_layout()?;
        let window = self.window.as_ref()?;
        let size = window.inner_size();
        if (size.width, size.height) != (layout.width, layout.height)
            || layout.start_card
            || rows.len() != usize::from(layout.rows)
            || rows.len()
                != match panel {
                    Panel::Pause => 16,
                    Panel::Audio => self.audio_settings.row_count(),
                    Panel::Camera => 10,
                    _ => 15,
                }
        {
            return None;
        }
        let origin = window.inner_position().ok()?;
        let (x, y) = (f64::from(origin.x), f64::from(origin.y));
        let (width, height) = (f64::from(size.width), f64::from(size.height));
        let snapshot = (panel == Panel::Settings).then(|| self.settings_snapshot());
        let settings = snapshot.map(|s| self.settings_panel.items(s));
        let pending = panel == Panel::Settings
            && (self.manual_quality_pending() || self.auto_quality_pending());
        let mut picture = Picture {
            panel,
            page: settings.as_ref().map_or(0, |s| s.page as u8),
            bounds: [x, y, x + width, y + height],
            controls: Vec::with_capacity(count),
        };
        for row in first..first + count {
            let item = match panel {
                Panel::Settings => self.settings_panel.pointer_item(row),
                Panel::Audio => self.audio_settings.pointer_item(row),
                Panel::Camera => self.first_person_settings.pointer_item(row),
                Panel::Pause => self.pause_menu.pointer_item(row),
                _ => None,
            };
            let Some(item) = item else { continue };
            let bus = if panel == Panel::Audio {
                self.audio_settings.volume_item(item)
            } else {
                None
            };
            let text = rows.get(row)?;
            let focused = text.starts_with(" - ");
            let line = text
                .strip_prefix(" - ")
                .or_else(|| text.strip_prefix("   "))?;
            let (name, value, kind, enabled, selected) = match panel {
                Panel::Settings => {
                    let s = settings.as_ref()?.rows.get(item)?;
                    // Reject previous frames during asynchronous page/value changes.
                    if line.strip_prefix(s.label)?.trim() != s.value {
                        return None;
                    }
                    let kind = setting(s.row, s.value);
                    // Quality can be arrow-only when Enter has no admitted
                    // submenu. Never advertise an activation in that case.
                    let enter = s.row != Row::Quality
                        || snapshot.is_some_and(|s| {
                            let a = s.supports;
                            a.shadows
                                || a.sharpness
                                || a.textures
                                || a.crowd_density
                                || a.traffic_density
                        });
                    let enabled = s.editable && enter && (!pending || kind == Kind::Button);
                    (s.label.into(), s.value.into(), kind, enabled, s.selected)
                }
                Panel::Audio | Panel::Camera => {
                    let (name, value, kind) = mixer(panel, item, bus, line)?;
                    let selected = if panel == Panel::Audio {
                        self.audio_settings.selection()
                    } else {
                        self.first_person_settings.selection()
                    };
                    (name, value, kind, true, item == selected)
                }
                Panel::Pause => {
                    let disabled =
                        line.ends_with(" - UNAVAILABLE") || line.ends_with(" - Nedostupné");
                    (
                        line.into(),
                        String::new(),
                        Kind::Button,
                        !disabled,
                        item == usize::from(self.pause_menu.status().selected),
                    )
                }
                _ => return None,
            };
            if selected != focused || name.is_empty() {
                return None;
            }
            let [l, t, r, b] = layout.row_rect(row)?;
            let rect = [
                l.max(0.) + x,
                t.max(0.) + y,
                r.min(width) + x,
                b.min(height) + y,
            ];
            if rect[2] <= rect[0] || rect[3] <= rect[1] {
                continue;
            }
            picture.controls.push(Control {
                item,
                bus,
                name,
                value,
                kind,
                enabled,
                focused,
                rect,
            });
        }
        (!picture.controls.is_empty()).then_some(picture)
    }

    pub(crate) fn uia_settings(&mut self, event_loop: &ActiveEventLoop) {
        let Some(link) = &self.live_status.link else {
            return;
        };
        let picture = self.uia_picture().unwrap_or_default();
        let panel = picture.panel;
        let page = picture.page;
        if !picture.controls.is_empty()
            && let Some(window) = &self.window
        {
            link.status.wake.get_or_init(|| {
                let window = std::sync::Arc::downgrade(window);
                Box::new(move || {
                    if let Some(window) = window.upgrade() {
                        window.request_redraw();
                    }
                })
            });
        }
        link.publish_controls(picture, self.live_status.listening);
        // UIA can call back synchronously during event delivery. Release all
        // provider locks before running ordinary game commands or redrawing.
        let request = link.status.controls.lock().ok().and_then(|mut t| t.take());
        let Some((control, action)) = request else {
            return;
        };
        if panel != self.pointer_panel() {
            return;
        }
        self.pointer.invalidate();
        self.pad.keyboard_used();
        match panel {
            Panel::Settings => {
                self.settings_panel.pointer_focus(control.item);
            }
            Panel::Audio => {
                if self.audio_settings.volume_item(control.item) != control.bus {
                    return;
                }
                self.audio_settings.pointer_focus(control.item);
                if self.audio_settings.selection() != control.item {
                    return;
                }
            }
            Panel::Camera => {
                self.first_person_settings.pointer_focus(control.item);
            }
            Panel::Pause => {
                self.pause_menu.pointer_focus(control.item);
            }
            _ => return,
        }
        let result = match (action, panel) {
            (Action::Activate, Panel::Settings) => {
                self.settings_panel_action(SettingsAction::Activate)
            }
            (Action::Activate, Panel::Audio) => self.settings_action(AudioSettingsAction::Activate),
            (Action::Activate, Panel::Camera) => {
                self.first_person_settings_action(FirstPersonSettingsAction::Activate)
            }
            (Action::Activate, Panel::Pause) => {
                self.pause_action(PauseMenuAction::Activate, event_loop)
            }
            (Action::Set(value), Panel::Audio) => {
                if let Some(edit) = self
                    .audio_settings
                    .set_position(f64::from(value) / 200., self.audio_preferences.audio())
                {
                    self.audio_preference(edit)
                } else {
                    Ok(())
                }
            }
            (Action::Set(target), Panel::Camera) => {
                let Kind::Slider { value, step, .. } = control.kind else {
                    return;
                };
                if let Some(edit) = self.first_person_settings.adjust(
                    ((target - value) / step) as i16,
                    self.audio_preferences.first_person(),
                ) {
                    self.audio_preferences
                        .apply_first_person(edit)
                        .map(|receipt| self.first_person_receipt = Some(receipt))
                        .map_err(|error| anyhow::anyhow!("camera preferences: {error:?}"))
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            tracing::warn!(%error,"UI Automation settings action refused");
        }
        if (self.pointer_panel() != panel
            || (panel == Panel::Settings
                && (self.settings_panel.page() as u8 != page
                    || self.settings_panel.population_entry_active())))
            && let Some(link) = &self.live_status.link
        {
            link.publish_controls(Picture::default(), self.live_status.listening);
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
