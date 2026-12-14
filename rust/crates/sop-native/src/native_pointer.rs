//! Pointer input for the actual published Native HUD and Source poster.
//! Panels keep their own row/selection ownership. Clicks use native_key, hence
//! the same commands, validation, confirmations and storage/restore ownership.
use crate::*;
use sop_app::mvp::PointerInput;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Panel {
    #[default]
    None,
    Busy,
    Start,
    StartMap,
    Pause,
    Audio,
    Camera,
    Settings,
    Saves,
    Transfer,
    Help,
    MapSearch,
    Taxi,
    Weather,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Target {
    panel: Panel,
    item: Option<usize>,
    key: KeyCode,
    witness: u64,
}
#[derive(Default)]
pub(super) struct State {
    panel: Panel,
    layout: Option<sop_render::HudLayout>,
    position: Option<[f64; 2]>,
    pressed: Option<Target>,
}
impl State {
    fn release(&mut self, target: Option<Target>) -> Option<Target> {
        let pressed = self.pressed.take();
        pressed.filter(|_| pressed == target)
    }
    pub fn invalidate(&mut self) {
        self.layout = None;
        self.pressed = None;
    }
    pub fn cancel(&mut self) {
        self.invalidate();
        self.position = None;
    }
    pub fn publish(&mut self, panel: Panel, layout: Option<sop_render::HudLayout>) {
        let layout = layout.filter(|_| !matches!(panel, Panel::None | Panel::Busy));
        if panel != self.panel || layout.is_none() {
            self.pressed = None;
        }
        self.panel = panel;
        self.layout = layout;
    }
}
// Match only actual key tokens on panel-owned footer rows, in glyph columns,
// never labels elsewhere. Localized words and key descriptions share the
// preceding token's visible span. No text is converted into arbitrary commands.
fn shortcut(line: &str, column: usize) -> Option<KeyCode> {
    let key = |s: &str| {
        Some(match s {
            "ENTER" => KeyCode::Enter,
            "ESC" => KeyCode::Escape,
            "F1" => KeyCode::F1,
            "F10" => KeyCode::F10,
            "F11" => KeyCode::F11,
            "UP" | "NAHORU" => KeyCode::ArrowUp,
            "DOWN" => KeyCode::ArrowDown,
            "LEFT" | "VLEVO" => KeyCode::ArrowLeft,
            "RIGHT" | "VPRAVO" => KeyCode::ArrowRight,
            "L" => KeyCode::KeyL,
            "D" => KeyCode::KeyD,
            "R" => KeyCode::KeyR,
            "E" => KeyCode::KeyE,
            "C" => KeyCode::KeyC,
            "W" => KeyCode::KeyW,
            "U" => KeyCode::KeyU,
            "N" => KeyCode::KeyN,
            "F" => KeyCode::KeyF,
            "B" => KeyCode::KeyB,
            "S" => KeyCode::KeyS,
            "A" => KeyCode::KeyA,
            "P" => KeyCode::KeyP,
            _ => return None,
        })
    };
    let mut at = 0;
    let mut result = None;
    for token in line.split_inclusive(char::is_whitespace) {
        let word = token.trim();
        if at <= column && word.len() <= 6 && word.is_ascii() {
            let mut upper = [0u8; 6];
            for (o, i) in upper.iter_mut().zip(word.bytes()) {
                *o = i.to_ascii_uppercase();
            }
            if let Some(k) = key(std::str::from_utf8(&upper[..word.len()]).ok()?) {
                result = Some(k);
            }
        }
        at += token.chars().count();
    }
    result
}
impl App {
    /// Footer key at a glyph column. The pause menu's vibration span is its own
    /// key; a global "V" token would capture the Czech word "v" elsewhere.
    fn footer_shortcut(
        &self,
        panel: Panel,
        row: usize,
        line: &str,
        column: usize,
    ) -> Option<KeyCode> {
        if panel == Panel::Taxi {
            return self.taxi.pointer_choice(
                usize::from(self.pointer.layout?.rows),
                row,
                column,
                self.pause_menu.status().language == sop_app::persistence::preferences::Lang::Cs,
            ).map(|(key, _)| key);
        }
        if panel == Panel::Pause && self.pause_menu.pointer_vibration(row, column) {
            return Some(KeyCode::KeyV);
        }
        shortcut(line, column)
    }
    pub(super) fn pointer_panel(&self) -> Panel {
        self.visible_panel(self.input_focused)
    }
    pub(super) fn visible_panel(&self, focused: bool) -> Panel {
        if self.exit_requested || !focused {
            return Panel::Busy;
        }
        if self.start.screen.is_open() {
            return if self.start.screen.phase() != sop_app::start::Phase::Choosing {
                Panel::Busy
            } else if self.start_map_up() {
                Panel::StartMap
            } else {
                Panel::Start
            };
        }
        if self.menu_loading || self.startup_pending() {
            return Panel::Busy;
        }
        if self.navigation_map.search_active() {
            return Panel::MapSearch;
        }
        if self.controls_help.is_open() {
            Panel::Help
        }
        // These already own their ordinary pointer/camera handlers and precede
        // pause/settings in the actual HUD writer; do not activate hidden rows.
        else if self.navigation_map.active() || self.photo.active() {
            Panel::None
        } else if self.transfer.is_open() {
            Panel::Transfer
        } else if self.first_person_settings.is_open() {
            Panel::Camera
        } else if self.audio_settings.is_open() {
            Panel::Audio
        } else if self.settings_panel.is_open() {
            Panel::Settings
        } else if self.saved_games.is_open() {
            Panel::Saves
        } else if self.weather.borrow().open {
            Panel::Weather
        } else if self.pause_menu.is_open() {
            Panel::Pause
        } else if !self.game.paused && self.taxi.choices_visible() {
            Panel::Taxi
        } else {
            Panel::None
        }
    }
    fn pointer_witness(&self, panel: Panel, item: Option<usize>) -> u64 {
        match panel {
            Panel::Saves => self.saved_games.status().revision,
            Panel::Start => item
                .and_then(|i| self.start.screen.pointer_identity(i))
                .unwrap_or(u64::MAX),
            Panel::Settings => self.settings_panel.page() as u64,
            Panel::MapSearch => self.navigation_map.search().map_or(0, |s| s.revision()),
            _ => 0,
        }
    }
    fn pointer_target(&self, x: f64, y: f64) -> Option<Target> {
        let panel = self.pointer_panel();
        let state = &self.pointer;
        let layout = state.layout?;
        if panel != state.panel || matches!(panel, Panel::None | Panel::Busy) {
            return None;
        }
        let extent = self
            .gpu
            .as_ref()
            .map(|g| (g.config.width, g.config.height))?;
        let actual_window = self.window.as_ref()?.inner_size();
        if extent != (actual_window.width, actual_window.height)
            || extent != (layout.width, layout.height)
            || !x.is_finite()
            || !y.is_finite()
            || x < 0.
            || y < 0.
            || x >= f64::from(layout.width)
            || y >= f64::from(layout.height)
        {
            return None;
        }
        let actual = self.gpu.as_ref()?.renderer.hud_layout()?;
        if actual.revision != layout.revision
            || actual.columns != layout.columns
            || actual.rows != layout.rows
        {
            return None;
        }
        if panel == Panel::StartMap {
            return Some(Target {
                panel,
                item: None,
                key: KeyCode::Enter,
                witness: self.pointer_witness(panel, None),
            });
        }
        if panel == Panel::Start
            && self.start.screen.picker_open()
            && let Some(item) = self.start.portraits.pointer_tile(x, y)
        {
            return Some(Target {
                panel,
                item: Some(item),
                key: KeyCode::Enter,
                witness: self.pointer_witness(panel, Some(item)),
            });
        }
        let (row, col) = layout.cell_at(x, y)?;
        if panel == Panel::Taxi {
            let (key, witness) = self.taxi.pointer_choice(
                usize::from(layout.rows),
                row,
                col,
                self.pause_menu.status().language == sop_app::persistence::preferences::Lang::Cs,
            )?;
            return Some(Target {
                panel,
                item: None,
                key,
                witness,
            });
        }
        let (item, footer) = match panel {
            Panel::Pause => (
                self.pause_menu.pointer_item(row),
                self.pause_menu.pointer_footer(row),
            ),
            Panel::Audio => (
                self.audio_settings.pointer_item(row),
                self.audio_settings.pointer_footer(row),
            ),
            Panel::Camera => (
                self.first_person_settings.pointer_item(row),
                self.first_person_settings.pointer_footer(row),
            ),
            Panel::Settings => (
                self.settings_panel.pointer_item(row),
                self.settings_panel.pointer_footer(row),
            ),
            Panel::Saves => (
                self.saved_games.pointer_item(row),
                self.saved_games.pointer_footer(row),
            ),
            Panel::Start => (
                self.start.screen.pointer_item(row),
                self.start.screen.pointer_footer(row),
            ),
            Panel::Transfer => (None, self.transfer.pointer_footer(row)),
            Panel::Help => (None, self.controls_help.pointer_footer(row)),
            Panel::MapSearch => (
                self.navigation_map
                    .search()
                    .and_then(|s| s.pointer_item(row)),
                None,
            ),
            Panel::Weather => {
                let w = self.weather.borrow();
                return w
                    .pointer_item(row)
                    .map(|item| Target {
                        panel,
                        item: Some(item),
                        key: KeyCode::Enter,
                        witness: self.pointer_witness(panel, Some(item)),
                    })
                    .or_else(|| {
                        w.pointer_footer(row)
                            .and_then(|s| shortcut(s, col))
                            .map(|key| Target {
                                panel,
                                item: None,
                                key,
                                witness: self.pointer_witness(panel, None),
                            })
                    });
            }
            _ => return None,
        };
        if let Some(item) = item {
            // These glyphs are appended by the two actual numeric-row writers.
            let arrows = panel == Panel::Audio || (panel == Panel::Camera && item < 2);
            let n = usize::from(layout.columns[row]);
            let key = if arrows && col >= n.saturating_sub(3) {
                KeyCode::ArrowRight
            } else if arrows && (n.saturating_sub(7)..n.saturating_sub(4)).contains(&col) {
                KeyCode::ArrowLeft
            } else {
                KeyCode::Enter
            };
            Some(Target {
                panel,
                item: Some(item),
                key,
                witness: self.pointer_witness(panel, Some(item)),
            })
        } else {
            footer
                .and_then(|s| self.footer_shortcut(panel, row, s, col))
                .map(|key| Target {
                    panel,
                    item: None,
                    key,
                    witness: self.pointer_witness(panel, None),
                })
        }
    }
    fn pointer_focus(&mut self, target: Target) -> bool {
        let Some(item) = target.item else {
            return false;
        };
        match target.panel {
            Panel::Pause => self.pause_menu.pointer_focus(item),
            Panel::Audio => self.audio_settings.pointer_focus(item),
            Panel::Camera => self.first_person_settings.pointer_focus(item),
            Panel::Settings => self.settings_panel.pointer_focus(item),
            Panel::Saves => self.saved_games.pointer_focus(item),
            Panel::Start => self.start.screen.pointer_focus(item),
            Panel::Weather => self.weather.borrow_mut().pointer_focus(item),
            Panel::MapSearch => self
                .navigation_map
                .search_mut()
                .is_some_and(|s| s.focus(item)),
            _ => false,
        }
    }
    fn pointer_key(&mut self, key: KeyCode, event_loop: &ActiveEventLoop) {
        self.native_key(event_loop, key, ElementState::Pressed, false, false);
        self.native_key(event_loop, key, ElementState::Released, false, false);
        self.clear_play_input();
    }
    pub(super) fn pointer_input(
        &mut self,
        input: PointerInput,
        event_loop: &ActiveEventLoop,
    ) -> Result<bool> {
        let panel = self.pointer_panel();
        let modal = !matches!(panel, Panel::None | Panel::Taxi);
        let mut taxi_hit = false;
        match input {
            PointerInput::Cancel | PointerInput::Leave => {
                self.pointer.cancel();
                self.clear_play_input();
            }
            PointerInput::Move { x, y } => {
                anyhow::ensure!(
                    x.is_finite() && y.is_finite(),
                    "pointer coordinates must be finite physical pixels"
                );
                let saved_changed = panel == Panel::Saves && self.saved_games.pointer_takeover();
                if modal && (self.pad.using_pad() || saved_changed) {
                    self.pad.keyboard_used();
                    self.pointer.invalidate();
                }
                self.pointer.position = Some([x, y]);
                let target = self.pointer_target(x, y);
                if (modal || panel == Panel::Taxi)
                    && let Some(window) = &self.window
                {
                    window.set_cursor(if target.is_some() {
                        winit::window::CursorIcon::Pointer
                    } else {
                        winit::window::CursorIcon::Default
                    });
                }
                if let Some(target) = target
                    && self.pointer_focus(target)
                {
                    self.pointer.layout = None;
                }
            }
            PointerInput::Press => {
                self.pointer.pressed = None;
                if modal {
                    self.clear_play_input();
                    self.pad.keyboard_used();
                    if panel == Panel::Saves && self.saved_games.pointer_takeover() {
                        self.pointer.invalidate();
                    }
                    self.audio_gesture();
                }
                if let Some([x, y]) = self.pointer.position
                    && let Some(target) = self.pointer_target(x, y)
                {
                    if self.pointer_focus(target) {
                        self.pointer.layout = None;
                    }
                    if panel == Panel::Taxi {
                        taxi_hit = true;
                        self.pad.keyboard_used();
                        self.audio_gesture();
                    }
                    self.pointer.pressed = Some(target);
                }
            }
            PointerInput::Release => {
                taxi_hit = panel == Panel::Taxi && self.pointer.pressed.is_some();
                let target = self
                    .pointer
                    .position
                    .and_then(|[x, y]| self.pointer_target(x, y));
                if let Some(target) = self.pointer.release(target) {
                    if panel == Panel::StartMap {
                        if let Some([x, y]) = self.pointer.position {
                            self.map_pointer(x, y)?;
                        }
                    } else {
                        self.pointer_key(target.key, event_loop);
                    }
                }
                if modal {
                    self.clear_play_input();
                }
            }
            PointerInput::Wheel { delta_y } => {
                anyhow::ensure!(delta_y.is_finite(), "pointer wheel must be finite");
                if delta_y != 0.
                    && self.pointer.layout.is_some()
                    && self.pointer.panel == panel
                    && !matches!(
                        panel,
                        Panel::None
                            | Panel::Busy
                            | Panel::Help
                            | Panel::Transfer
                            | Panel::StartMap
                            | Panel::MapSearch
                            | Panel::Taxi
                    )
                {
                    self.pointer_key(
                        if delta_y > 0. {
                            KeyCode::ArrowDown
                        } else {
                            KeyCode::ArrowUp
                        },
                        event_loop,
                    );
                }
            }
        }
        if let Some(window) = &self.window {
            if self.pointer_panel() == Panel::None {
                window.set_cursor(winit::window::CursorIcon::Default);
            }
            if modal {
                window.request_redraw();
            }
        }
        Ok(modal || taxi_hit)
    }
    /// Called before every gameplay/camera mouse branch. Winit supplies physical
    /// CursorMoved pixels already; there is no second DPI multiplication.
    pub(super) fn pointer_window(
        &mut self,
        event: &WindowEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        use sop_app::mvp::PointerInput as P;
        let panel = self.pointer_panel();
        let modal = !matches!(panel, Panel::None | Panel::Taxi);
        let input = match event {
            WindowEvent::CursorMoved { position, .. } => Some(P::Move {
                x: position.x,
                y: position.y,
            }),
            WindowEvent::CursorLeft { .. } => Some(P::Leave),
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } if modal || panel == Panel::Taxi => Some(if *state == ElementState::Pressed {
                P::Press
            } else {
                P::Release
            }),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            } if modal => Some(P::Cancel),
            WindowEvent::MouseInput { .. } if modal => return true,
            WindowEvent::MouseWheel { delta, .. } if modal => {
                let dpr = self.window.as_ref().map_or(1., |w| w.scale_factor());
                native_overhead_zoom::wheel_delta(*delta, dpr)
                    .ok()
                    .map(|delta_y| P::Wheel { delta_y })
            }
            WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::Focused(false)
            | WindowEvent::Occluded(true) => {
                self.pointer.cancel();
                self.clear_play_input();
                return false;
            }
            WindowEvent::KeyboardInput { .. } => {
                self.pointer.invalidate();
                return false;
            }
            _ => None,
        };
        if let Some(input) = input {
            match self.pointer_input(input, event_loop) {
                Ok(true) if panel == Panel::Taxi => return true,
                Err(error) => tracing::debug!(%error,"pointer input refused"),
                _ => {}
            }
        }
        modal
            && matches!(
                event,
                WindowEvent::CursorMoved { .. }
                    | WindowEvent::CursorLeft { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
                    | WindowEvent::Touch(_)
            )
    }
    pub(super) fn pointer_status(&self) -> serde_json::Value {
        let current = self.pointer_panel();
        let layout = self.pointer.layout.filter(|l| {
            self.pointer.panel == current
                && !matches!(current, Panel::None | Panel::Busy)
                && self
                    .gpu
                    .as_ref()
                    .and_then(|g| g.renderer.hud_layout())
                    .is_some_and(|a| {
                        a.revision == l.revision
                            && a.rows == l.rows
                            && a.columns == l.columns
                            && a.width == l.width
                            && a.height == l.height
                    })
        });
        let rows:Vec<_>=layout.into_iter().flat_map(|l|(0..usize::from(l.rows)).filter_map(move|row|l.row_rect(row).map(|rect|(row,rect)))).map(|(row,rect)|{
            let target=self.pointer_target((rect[0]+rect[2])/2.,(rect[1]+rect[3])/2.);
            let text=self.gpu.as_ref().and_then(|g|g.renderer.hud_lines()).and_then(|lines|lines.get(row)).map(String::as_str).unwrap_or("");
            let item=target.and_then(|t|t.item);
            let arrows=current==Panel::Audio||(current==Panel::Camera&&item.is_some_and(|i|i<2));
            let n=text.chars().count();
            let span=|a,b|layout.and_then(|l|l.span_rect(row,a,b));
            let mut shortcuts=Vec::new();
            if current==Panel::Taxi||target.is_some_and(|t|t.item.is_none()){
                let mut start=0;let mut previous=self.footer_shortcut(current,row,text,0);
                for col in 1..=n{
                    let next=if col==n{None}else{self.footer_shortcut(current,row,text,col)};
                    if next!=previous{
                        if let Some(key)=previous{shortcuts.push(serde_json::json!({"key":format!("{key:?}"),"rect":span(start,col)}));}
                        start=col;previous=next;
                    }
                }
            }
            serde_json::json!({"row":row,"rect":rect,"text":text,"item":item,"key":target.map(|t|format!("{:?}",t.key)),"decrease":if arrows{span(n.saturating_sub(7),n.saturating_sub(4))}else{None},"increase":if arrows{span(n.saturating_sub(3),n)}else{None},"shortcuts":shortcuts})
        }).collect();
        serde_json::json!({"panel":current,"layout":layout,"rows":rows,"position":self.pointer.position,"pressed":self.pointer.pressed.is_some(),"portraits":self.start.portraits.pointer_rects(),"cpu_bytes":std::mem::size_of::<State>()})
    }
}

// Fixed host metadata only; no GPU resource, retained strings or target Vec.
const _: () = assert!(std::mem::size_of::<State>() <= 256);
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_pointer_requires_same_control_and_rejects_stale_capture() {
        let a = Target {
            panel: Panel::Saves,
            item: Some(3),
            key: KeyCode::Enter,
            witness: 0,
        };
        let b = Target { item: Some(4), ..a };
        let mut state = State {
            pressed: Some(a),
            ..Default::default()
        };
        assert_eq!(state.release(Some(b)), None);
        state.pressed = Some(a);
        assert_eq!(state.release(Some(Target { witness: 1, ..a })), None);
        state.pressed = Some(a);
        assert_eq!(state.release(Some(a)), Some(a));
        assert_eq!(state.release(Some(a)), None);
        state.pressed = Some(a);
        state.invalidate();
        assert_eq!(state.release(Some(a)), None);
        state.pressed = Some(a);
        state.publish(Panel::Busy, None);
        assert_eq!(state.release(Some(a)), None);
        assert_eq!(
            shortcut("S SOURCE CODE    A AUTOŘI ZVUKOVÝCH NAHRÁVEK", 18),
            Some(KeyCode::KeyA)
        );
        assert_eq!(
            shortcut("Enter importovat - Esc zrušit", 22),
            Some(KeyCode::Escape)
        );
        assert_eq!(shortcut("VLEVO VPRAVO ZMĚNA", 8), Some(KeyCode::ArrowRight));
        assert_eq!(shortcut("NAHORU DOLŮ VÝBĚR", 2), Some(KeyCode::ArrowUp));
        assert_eq!(
            shortcut("F PREPARE NATIVE FEEDBACK", 0),
            Some(KeyCode::KeyF)
        );
        assert_eq!(
            shortcut("U BUILD IDENTITY AND PUBLISHED VERSION", 0),
            Some(KeyCode::KeyU)
        );
        assert_eq!(shortcut("B ZKONTROLOVAT A ODESLAT", 0), Some(KeyCode::KeyB));
        assert_eq!(shortcut("NOT A FOOTER", 0), None);
    }
}
