//! Shared view-model for the Source Settings rows a Rust host actually applies.
//! It holds no storage, clock, camera or gameplay authority: the host reports the
//! current values and what it can apply, then applies returned edits through the
//! canonical preference owner. Labels are the Source settings.ts/cs.ts strings;
//! native-only status and keyboard hints are listed beside them. A Source row a
//! host cannot apply stays visible with its stored value and an explicit gate,
//! never an editable control without effect.
use crate::persistence::preferences::{Lang, SourceView};
use std::fmt::Write;

pub const ROWS: usize = 12;
pub const WIDTH: usize = 48;
const ITEMS: u8 = 6;
const FIRST_ROW: usize = 3;
const MESSAGE_ROW: usize = FIRST_ROW + ITEMS as usize;
/// Widest Source label: Czech "Rozmazání pohybem při jízdě" (27).
const LABEL: usize = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Activate,
}
/// Rows in panel order: Source Controls camera rows, the Source Display pair
/// (Motion blur when driving, Minimap), then the Controls rows that are gates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Row {
    CameraView,
    FirstPerson,
    MotionBlur,
    Minimap,
    CarHandling,
    CrashSlowMo,
}
pub const ORDER: [Row; ITEMS as usize] = [
    Row::CameraView,
    Row::FirstPerson,
    Row::MotionBlur,
    Row::Minimap,
    Row::CarHandling,
    Row::CrashSlowMo,
];
/// Source chip order, without VR: no Rust host presents a headset view here.
const VIEWS: [SourceView; 3] = [SourceView::Overhead, SourceView::First, SourceView::Third];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    View(SourceView),
    MotionBlur(bool),
    Minimap(bool),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Ignored,
    Consumed,
    Edit(Edit),
    /// Same first-person controls panel as F11, reachable from a controller.
    OpenFirstPerson,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Save {
    Automatic,
    Stored,
    SessionOnly,
    Failed,
}
/// Which Source settings this host can actually apply right now. A false flag
/// keeps the row visible, read-only, with the stored value preserved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Supports {
    /// The host has the first-person field of view/look/walking camera panel.
    pub first_person: bool,
    /// The host draws a driving motion-blur pass that reads the preference.
    pub motion_blur: bool,
    /// The host draws a minimap that the preference shows or hides.
    pub minimap: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// The host's current camera, not the stored intent.
    pub view: SourceView,
    /// False while another owner (map, ride, flight) holds the camera.
    pub view_available: bool,
    /// Source motionBlurOn(): stored choice unless this run asked it off.
    pub motion_blur: bool,
    pub minimap: bool,
    /// Stored Source value; no Rust crash camera consumes it yet.
    pub crash_slow_mo: bool,
    pub supports: Supports,
    pub save: Save,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DisplayKey {
    snapshot: Snapshot,
    selected: u8,
}
pub struct Panel {
    lang: Lang,
    open: bool,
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
            selected: 0,
            cache: None,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH * 4)),
            revision: 0,
        }
    }
}
/// Source onOff chip order is On, Off: Left picks On, Right picks Off, Enter
/// flips. Returns the new value only when it differs (no redundant write).
fn on_off(current: bool, step: i8) -> Option<bool> {
    let on = match step {
        0 => !current,
        -1 => true,
        _ => false,
    };
    (on != current).then_some(on)
}
impl Panel {
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn selected(&self) -> Row {
        ORDER[usize::from(self.selected)]
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn language(&self) -> Lang {
        self.lang
    }
    pub fn set_language(&mut self, lang: Lang) {
        if self.lang != lang {
            self.lang = lang;
            self.cache = None;
        }
    }
    /// Nested under the host's pause, which keeps the pause lease and prior state.
    pub fn open(&mut self) {
        self.open = true;
        self.cache = None;
    }
    /// Back to the pause menu; returns whether the panel was open.
    pub fn close(&mut self) -> bool {
        let was = self.open;
        self.open = false;
        self.cache = None;
        was
    }
    /// Whole scene replacement discards the menu stack.
    pub fn dismiss(&mut self) {
        self.open = false;
        self.selected = 0;
        self.cache = None;
    }
    pub fn input(&mut self, key: Key, s: Snapshot) -> Action {
        if !self.open {
            return Action::Ignored;
        }
        let step: i8 = match key {
            Key::Up | Key::Down => {
                self.selected = if key == Key::Down {
                    (self.selected + 1) % ITEMS
                } else {
                    (self.selected + ITEMS - 1) % ITEMS
                };
                return Action::Consumed;
            }
            Key::Left => -1,
            Key::Right => 1,
            Key::Activate => 0,
        };
        match self.selected() {
            Row::CameraView => {
                if !s.view_available {
                    return Action::Consumed;
                }
                let at = VIEWS.iter().position(|v| *v == s.view);
                let next = match (at, step) {
                    // Enter cycles like a chip press; arrows stop at the ends.
                    (Some(i), 0) => (i + 1) % VIEWS.len(),
                    (Some(i), -1) if i > 0 => i - 1,
                    (Some(i), 1) if i + 1 < VIEWS.len() => i + 1,
                    (Some(_), _) => return Action::Consumed,
                    // An imported VR intent: any press picks a supported view.
                    (None, _) => VIEWS.len() - 1,
                };
                Action::Edit(Edit::View(VIEWS[next]))
            }
            Row::FirstPerson if s.supports.first_person && step == 0 => Action::OpenFirstPerson,
            Row::MotionBlur if s.supports.motion_blur => on_off(s.motion_blur, step)
                .map_or(Action::Consumed, |on| Action::Edit(Edit::MotionBlur(on))),
            Row::Minimap if s.supports.minimap => on_off(s.minimap, step)
                .map_or(Action::Consumed, |on| Action::Edit(Edit::Minimap(on))),
            _ => Action::Consumed,
        }
    }
    /// Retained text rows. No storage, clock or camera work; unchanged
    /// snapshots return the same storage without formatting.
    pub fn rows(&mut self, snapshot: Snapshot) -> &[String] {
        let key = DisplayKey {
            snapshot,
            selected: self.selected,
        };
        if self.cache == Some(key) {
            return &self.lines;
        }
        self.cache = Some(key);
        self.revision = self.revision.saturating_add(1);
        for line in &mut self.lines {
            line.clear();
        }
        let t = |en| text(self.lang, en);
        self.lines[0].push_str(t(TITLE[0]));
        self.lines[1].push_str(t(TITLE[1]));
        for (i, row) in ORDER.into_iter().enumerate() {
            let (label, value) = cell(row, snapshot);
            let line = &mut self.lines[FIRST_ROW + i];
            line.push_str(if i == usize::from(self.selected) {
                " - "
            } else {
                "   "
            });
            let label = t(label);
            line.push_str(label);
            for _ in label.chars().count()..LABEL {
                line.push(' ');
            }
            let _ = write!(line, " {}", t(value));
        }
        let note = message(self.selected(), snapshot);
        self.lines[MESSAGE_ROW].push_str(t(note));
        self.lines[MESSAGE_ROW + 1].push_str(t(HINTS[0]));
        self.lines[MESSAGE_ROW + 2].push_str(t(HINTS[1]));
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= WIDTH));
        &self.lines
    }
    /// The same rows, localized and structured, for hosts that present them
    /// as accessible widgets (browser listbox) instead of HUD text.
    pub fn items(&self, snapshot: Snapshot) -> Items {
        let t = |en| text(self.lang, en);
        Items {
            title: TITLE.map(t),
            rows: std::array::from_fn(|i| {
                let row = ORDER[i];
                let (label, value) = cell(row, snapshot);
                Item {
                    row,
                    label: t(label),
                    value: t(value),
                    selected: i == usize::from(self.selected),
                    editable: editable(row, snapshot),
                }
            }),
            message: t(message(self.selected(), snapshot)),
            hints: HINTS.map(t),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Item {
    pub row: Row,
    pub label: &'static str,
    pub value: &'static str,
    pub selected: bool,
    /// False for a gate: the value is shown, never changed by this host.
    pub editable: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Items {
    pub title: [&'static str; 2],
    pub rows: [Item; ITEMS as usize],
    pub message: &'static str,
    pub hints: [&'static str; 2],
}
const TITLE: [&str; 2] = ["SETTINGS - GAME PAUSED", "DISPLAY AND CONTROLS"];
const HINTS: [&str; 2] = [
    "UP DOWN SELECT - LEFT RIGHT CHANGE",
    "ENTER CHOOSE - ESC BACK",
];
/// English label and value keys for one row.
fn cell(row: Row, s: Snapshot) -> (&'static str, &'static str) {
    let on = |v: bool| if v { "On" } else { "Off" };
    match row {
        Row::CameraView => (
            "Camera view",
            match s.view {
                SourceView::Overhead => "From above",
                SourceView::First => "First person",
                SourceView::Third => "Third person",
                SourceView::Vr => "VR",
            },
        ),
        Row::FirstPerson => (
            "First-person controls",
            if s.supports.first_person { "F11" } else { "-" },
        ),
        Row::MotionBlur => ("Motion blur when driving", on(s.motion_blur)),
        Row::Minimap => ("Minimap", on(s.minimap)),
        Row::CarHandling => ("Car handling", "Physical"),
        Row::CrashSlowMo => ("Crash slow motion", on(s.crash_slow_mo)),
    }
}
/// Whether `Panel::input` can produce an edit or action for this row now.
fn editable(row: Row, s: Snapshot) -> bool {
    match row {
        Row::CameraView => s.view_available,
        Row::FirstPerson => s.supports.first_person,
        Row::MotionBlur => s.supports.motion_blur,
        Row::Minimap => s.supports.minimap,
        Row::CarHandling | Row::CrashSlowMo => false,
    }
}
fn message(selected: Row, s: Snapshot) -> &'static str {
    let gated = "NOT AVAILABLE IN THIS GAME YET";
    match selected {
        Row::CameraView if !s.view_available => "CAMERA CANNOT CHANGE RIGHT NOW",
        Row::FirstPerson if s.supports.first_person => {
            "ENTER OPENS FIELD OF VIEW AND WALKING CAMERA"
        }
        Row::CarHandling => "PHYSICAL IS THE ONLY HANDLING",
        row if !editable(row, s) => gated,
        _ => match s.save {
            Save::Automatic => "SETTINGS SAVE AUTOMATICALLY",
            Save::Stored => "CHANGES SAVED",
            Save::SessionOnly => "CHANGES LAST THIS SESSION",
            Save::Failed => "COULD NOT SAVE SETTINGS",
        },
    }
}
/// Source cs.ts strings for Source labels; native status/hints beside them.
pub fn text(lang: Lang, en: &'static str) -> &'static str {
    if lang == Lang::En {
        return en;
    }
    match en {
        // Source settings.ts labels, exactly as cs.ts translates them.
        "Camera view" => "Pohled kamery",
        "From above" => "Shora",
        "First person" => "Z první osoby",
        "Third person" => "Z třetí osoby",
        "First-person controls" => "Ovládání z první osoby",
        "Motion blur when driving" => "Rozmazání pohybem při jízdě",
        "Minimap" => "Minimapa",
        "On" => "Zapnutý",
        "Off" => "Vypnutý",
        "Car handling" => "Jízdní model",
        "Physical" => "Fyzikální",
        "Crash slow motion" => "Zpomalení při nehodě",
        // Native panel status and keyboard hints.
        "SETTINGS - GAME PAUSED" => "Nastavení - hra pozastavena",
        "DISPLAY AND CONTROLS" => "Obraz a ovládání",
        "CAMERA CANNOT CHANGE RIGHT NOW" => "Kameru teď nelze změnit",
        "ENTER OPENS FIELD OF VIEW AND WALKING CAMERA" => {
            "ENTER otevře zorné pole a kameru při chůzi"
        }
        "PHYSICAL IS THE ONLY HANDLING" => "Jediný jízdní model je fyzikální",
        "NOT AVAILABLE IN THIS GAME YET" => "V této hře zatím nedostupné",
        "SETTINGS SAVE AUTOMATICALLY" => "Nastavení se ukládá automaticky",
        "CHANGES SAVED" => "Změny uloženy",
        "CHANGES LAST THIS SESSION" => "Změny platí jen pro tuto hru",
        "COULD NOT SAVE SETTINGS" => "Nastavení se nepodařilo uložit",
        "UP DOWN SELECT - LEFT RIGHT CHANGE" => "NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA",
        "ENTER CHOOSE - ESC BACK" => "ENTER POTVRDIT - ESC ZPĚT",
        _ => en,
    }
}

#[cfg(test)]
#[path = "settings/tests.rs"]
mod tests;
