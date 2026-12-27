//! Cached native controls for Source firstPersonOptions. Main owns exclusive
//! input/pause and applies these values only to on-foot Eye camera/mouse input.
//! Rows follow Source "First-person controls": field of view, look sensitivity
//! and walking camera (device/gentle/steady, in the Source select order).
use crate::native_audio_preferences::{Persistence, ProfileMode};
use sop_app::persistence::preferences::{FirstPersonEdit, FirstPersonPrefs, Lang, Motion};
use std::fmt::Write;

pub const ROWS: usize = 10;
pub const WIDTH: usize = 64;
const ITEMS: u8 = 3;
const MOTIONS: [Motion; 3] = [Motion::Device, Motion::Gentle, Motion::Steady];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Activate,
}
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Ignored,
    Consumed,
    Edit(FirstPersonEdit),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    Opened,
    Closed { restore_pause: bool },
}
#[derive(Clone, Copy)]
pub struct Snapshot<'a> {
    pub prefs: &'a FirstPersonPrefs,
    pub profile: ProfileMode,
    pub last: Option<Persistence>,
    /// Platform reduce-motion request; None where no such setting is readable.
    pub reduced_motion: Option<bool>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Save {
    Automatic,
    Stored,
    SessionOnly,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DisplayKey {
    fov: u8,
    sensitivity: u8,
    motion: Motion,
    reduced_motion: Option<bool>,
    selected: u8,
    save: Save,
}
pub struct Panel {
    lang: Lang,
    open: bool,
    previous_pause: bool,
    selected: u8,
    cache: Option<DisplayKey>,
    lines: [String; ROWS],
    revision: u64,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            lang: Lang::En,
            open: false,
            previous_pause: false,
            selected: 0,
            cache: None,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH * 4)),
            revision: 0,
        }
    }
}
fn displayed(prefs: &FirstPersonPrefs) -> (u8, u8) {
    (
        sop_core::money::js_round(prefs.fov.clamp(45., 80.)) as u8,
        (sop_core::money::js_round(prefs.sensitivity.clamp(25., 200.) / 5.) * 5.) as u8,
    )
}
impl Panel {
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn selection(&self) -> usize {
        usize::from(self.selected)
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn set_language(&mut self, lang: Lang) {
        if self.lang != lang {
            self.lang = lang;
            self.cache = None;
        }
    }
    pub fn toggle(&mut self, game_paused: bool) -> Transition {
        if let Some(restore_pause) = self.close() {
            Transition::Closed { restore_pause }
        } else {
            self.open = true;
            self.previous_pause = game_paused;
            self.cache = None;
            Transition::Opened
        }
    }
    pub fn close(&mut self) -> Option<bool> {
        if !self.open {
            return None;
        }
        self.open = false;
        self.cache = None;
        Some(self.previous_pause)
    }
    /// Whole scene replacement discards the old pause lease.
    pub fn dismiss(&mut self) {
        self.open = false;
        self.previous_pause = false;
        self.selected = 0;
        self.cache = None;
    }
    /// Shortcuts are hit only on the exact footer written by this panel.
    pub fn pointer_footer(&self,row:usize)->Option<&str>{
        (self.open&&self.cache.is_some()&&(row==9)).then(||self.lines[row].as_str())
    }
    pub fn pointer_item(&self,row:usize)->Option<usize>{
        (self.open&&self.cache.is_some()).then_some(row.checked_sub(3)?).filter(|i|*i<usize::from(ITEMS))
    }
    pub fn pointer_focus(&mut self,item:usize)->bool{
        if !self.open||item>=usize::from(ITEMS)||usize::from(self.selected)==item{return false;}
        self.selected=item as u8; self.cache=None; true
    }
    pub(super) fn adjust(&self, steps: i16, prefs: &FirstPersonPrefs) -> Option<FirstPersonEdit> {
        if !self.open || self.selected > 1 { return None; }
        let (fov, sensitivity) = displayed(prefs);
        let mut edit = FirstPersonEdit::default();
        if self.selected == 0 {
            let value = (f64::from(fov) + f64::from(steps)).clamp(45., 80.);
            if value == prefs.fov { return None; }
            edit.fov = Some(value);
        } else {
            let value = (f64::from(sensitivity) + f64::from(steps) * 5.).clamp(25., 200.);
            if value == prefs.sensitivity { return None; }
            edit.sensitivity = Some(value);
        }
        Some(edit)
    }
    /// A point on the slider track, from 0 to 1.
    pub(super) fn set_position(&self, position: f64, prefs: &FirstPersonPrefs) -> Option<FirstPersonEdit> {
        if !position.is_finite() { return None; }
        let position = position.clamp(0., 1.);
        let (fov, sensitivity) = displayed(prefs);
        let steps = if self.selected == 0 {
            (45. + position * 35.).round() as i16 - i16::from(fov)
        } else {
            (5. + position * 35.).round() as i16 - i16::from(sensitivity) / 5
        };
        self.adjust(steps, prefs)
    }
    pub fn input(&mut self, key: Key, prefs: &FirstPersonPrefs) -> Action {
        if !self.open {
            return Action::Ignored;
        }
        if self.selected == 2 && matches!(key, Key::Left | Key::Right | Key::Activate) {
            let at = MOTIONS.iter().position(|m| *m == prefs.motion).unwrap_or(0);
            let next = match key {
                // Enter cycles; arrows stop at the select's first/last option.
                Key::Activate => (at + 1) % MOTIONS.len(),
                Key::Left => at.saturating_sub(1),
                _ => (at + 1).min(MOTIONS.len() - 1),
            };
            return if next == at {
                Action::Consumed
            } else {
                Action::Edit(FirstPersonEdit {
                    motion: Some(MOTIONS[next]),
                    ..Default::default()
                })
            };
        }
        match key {
            Key::Up | Key::Down => {
                self.selected = if key == Key::Down {
                    (self.selected + 1) % ITEMS
                } else {
                    (self.selected + ITEMS - 1) % ITEMS
                };
                Action::Consumed
            }
            Key::Activate => Action::Consumed,
            Key::Left | Key::Right => {
                self.adjust(if key == Key::Right { 1 } else { -1 }, prefs)
                    .map_or(Action::Consumed, Action::Edit)
            }
        }
    }
    /// No storage, clock or gameplay operations. All UTF-8 row storage is cold.
    pub fn rows(&mut self, s: Snapshot<'_>) -> &[String] {
        let save = match s.profile {
            ProfileMode::Disabled => Save::SessionOnly,
            ProfileMode::Unavailable => Save::Failed,
            ProfileMode::Ready => match s.last {
                Some(Persistence::Stored) => Save::Stored,
                Some(Persistence::Failed) => Save::Failed,
                _ => Save::Automatic,
            },
        };
        let (fov, sensitivity) = displayed(s.prefs);
        let key = DisplayKey {
            fov,
            sensitivity,
            motion: s.prefs.motion,
            reduced_motion: s.reduced_motion,
            selected: self.selected,
            save,
        };
        if self.cache == Some(key) {
            return &self.lines;
        }
        self.cache = Some(key);
        self.revision = self.revision.saturating_add(1);
        for line in &mut self.lines {
            line.clear();
        }
        let cs = self.lang == Lang::Cs;
        self.lines[0].push_str(if cs {
            "KAMERA Z PRVNÍ OSOBY - HRA POZASTAVENA"
        } else {
            "FIRST PERSON CAMERA - GAME PAUSED"
        });
        self.lines[1].push_str(if cs {
            "JEN PĚŠKY V POHLEDU Z PRVNÍ OSOBY"
        } else {
            "ON FOOT - FIRST PERSON VIEW ONLY"
        });
        for (i, label, value, unit) in [
            (
                0,
                if cs { "Zorné pole" } else { "Field of view" },
                fov,
                if cs { "stupňů" } else { "degrees" },
            ),
            (
                1,
                if cs {
                    "Citlivost rozhlížení"
                } else {
                    "Look sensitivity"
                },
                sensitivity,
                "%",
            ),
        ] {
            write!(
                self.lines[i + 3],
                "{} {:<20} {:3} {unit}",
                if self.selection() == i { " -" } else { "  " },
                label,
                value
            )
            .unwrap();
            self.lines[i+3].push_str(" [<] [>]");
        }
        // Source select labels (settings.ts) and their cs.ts translations.
        write!(
            self.lines[5],
            "{} {:<20} {}",
            if self.selection() == 2 { " -" } else { "  " },
            if cs { "Kamera při chůzi" } else { "Walking camera" },
            match (cs, s.prefs.motion) {
                (false, Motion::Device) => "Use device setting",
                (false, Motion::Gentle) => "Gentle movement",
                (false, Motion::Steady) => "Keep steady",
                (true, Motion::Device) => "Podle nastavení zařízení",
                (true, Motion::Gentle) => "Mírné pohupování",
                (true, Motion::Steady) => "Bez pohupování",
            }
        )
        .unwrap();
        self.lines[5].push_str(" [<] [>]");
        // Native-only: what "device" currently resolves to on this platform.
        if self.selection() < 2 {
            self.lines[6].push_str(match (self.selection(), cs) {
                (0, false) => "How much you see at once. Higher values show more to the sides.",
                (0, true) => "Jak široký záběr vidíte. Vyšší hodnota ukáže víc do stran.",
                (_, false) => "How far the view turns when you move the mouse or stick.",
                _ => "Jak moc se pohled otočí při pohybu myší nebo páčkou.",
            });
        } else if s.prefs.motion == Motion::Device {
            self.lines[6].push_str(match (cs, s.reduced_motion) {
                (false, Some(true)) => "DEVICE ASKS FOR LESS MOTION - KEPT STEADY",
                (false, Some(false)) => "DEVICE ALLOWS MOTION - GENTLE MOVEMENT",
                (false, None) => "NO DEVICE SETTING FOUND - GENTLE MOVEMENT",
                (true, Some(true)) => "Zařízení žádá méně pohybu - bez pohupování",
                (true, Some(false)) => "Zařízení pohyb povoluje - mírné pohupování",
                (true, None) => "Nastavení zařízení nezjištěno - mírné pohupování",
            });
        } else {
            self.lines[6].push_str(if cs { "Jak se pohled pohupuje při chůzi." } else { "How much the view moves with your steps." });
        }
        self.lines[7].push_str(match (cs, save) {
            (false, Save::Automatic) => "SETTINGS SAVE AUTOMATICALLY",
            (false, Save::Stored) => "CHANGES SAVED",
            (false, Save::SessionOnly) => "CHANGES LAST THIS SESSION",
            (false, Save::Failed) => "COULD NOT SAVE SETTINGS",
            (true, Save::Automatic) => "Nastavení se ukládá automaticky",
            (true, Save::Stored) => "Změny uloženy",
            (true, Save::SessionOnly) => "Změny platí jen pro tuto hru",
            (true, Save::Failed) => "Nastavení se nepodařilo uložit",
        });
        self.lines[9].push_str(if cs {
            "NAHORU DOLŮ Výběr - VLEVO VPRAVO Změna - ESC Zpět"
        } else {
            "UP DOWN Select - LEFT RIGHT Change - ESC Back"
        });
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= WIDTH));
        &self.lines
    }
}

#[cfg(test)]
#[path = "native_first_person_settings/tests.rs"]
mod tests;
