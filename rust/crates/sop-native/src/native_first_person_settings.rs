//! Cached native controls for Source firstPersonOptions. Main owns exclusive
//! input/pause and applies these values only to on-foot Eye camera/mouse input.
use crate::native_audio_preferences::{Persistence, ProfileMode};
use sop_app::persistence::preferences::{FirstPersonEdit, FirstPersonPrefs, Lang};
use std::fmt::Write;

pub const ROWS: usize = 10;
pub const WIDTH: usize = 48;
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
    pub fn input(&mut self, key: Key, prefs: &FirstPersonPrefs) -> Action {
        if !self.open {
            return Action::Ignored;
        }
        match key {
            Key::Up | Key::Down => {
                self.selected ^= 1;
                Action::Consumed
            }
            Key::Activate => Action::Consumed,
            Key::Left | Key::Right => {
                let delta = if key == Key::Left { -1. } else { 1. };
                let (fov, sensitivity) = displayed(prefs);
                let edit = if self.selected == 0 {
                    let value = (f64::from(fov) + delta).clamp(45., 80.);
                    if value == prefs.fov {
                        return Action::Consumed;
                    }
                    FirstPersonEdit {
                        fov: Some(value),
                        ..Default::default()
                    }
                } else {
                    let value = (f64::from(sensitivity) + delta * 5.).clamp(25., 200.);
                    if value == prefs.sensitivity {
                        return Action::Consumed;
                    }
                    FirstPersonEdit {
                        sensitivity: Some(value),
                        ..Default::default()
                    }
                };
                Action::Edit(edit)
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
        }
        self.lines[6].push_str(match (cs, save) {
            (false, Save::Automatic) => "SETTINGS SAVE AUTOMATICALLY",
            (false, Save::Stored) => "CHANGES SAVED",
            (false, Save::SessionOnly) => "CHANGES LAST THIS SESSION",
            (false, Save::Failed) => "COULD NOT SAVE SETTINGS",
            (true, Save::Automatic) => "Nastavení se ukládá automaticky",
            (true, Save::Stored) => "Změny uloženy",
            (true, Save::SessionOnly) => "Změny platí jen pro tuto hru",
            (true, Save::Failed) => "Nastavení se nepodařilo uložit",
        });
        self.lines[7].push_str(if cs {
            "NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA"
        } else {
            "UP DOWN SELECT - LEFT RIGHT CHANGE"
        });
        self.lines[8].push_str(if cs {
            "F11 NEBO ESC ZAVŘÍT"
        } else {
            "F11 OR ESC CLOSE"
        });
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= WIDTH));
        &self.lines
    }
}

#[cfg(test)]
#[path = "native_first_person_settings/tests.rs"]
mod tests;
