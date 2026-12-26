//! Cached saved-games UI. The host owns pause, worker jobs and scene replacement.
use crate::saves::catalog::language::{Lang, text};
use crate::saves::catalog::{Catalog, Entry, Issue};
use std::{fmt::Write, time::Duration};
const ROWS: usize = 14;
const WIDTH: usize = 64;
const PAGE: usize = 5;
const CONFIRM: Duration = Duration::from_secs(3);
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Operation {
    Idle,
    Reading,
    Saving,
    Deleting,
    Loading,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub enabled: bool,
    pub operation: Operation,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Activate,
    Delete,
    Refresh,
    Back,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Consumed,
    Refresh,
    Export,
    Import,
    Load { slot: String, revision: [u8; 32] },
    Delete { slot: String, revision: [u8; 32] },
    Back,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Notice {
    None,
    Deleted,
    ReadFailed,
    WriteFailed,
    Unsupported,
    NoSave,
    PickerFailed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Intent {
    Load,
    Delete,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Control {
    Load,
    Delete,
    Export,
    Refresh,
    Import,
}
const CONTROLS: [Control; 5] = [
    Control::Load,
    Control::Delete,
    Control::Export,
    Control::Refresh,
    Control::Import,
];
#[derive(Clone, Debug, PartialEq, Eq)]
struct Confirmation {
    slot: String,
    intent: Intent,
    until: Duration,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status<'a> {
    pub language: Lang,
    pub open: bool,
    pub selected: usize,
    pub selected_slot: Option<&'a str>,
    pub entries: usize,
    pub page: usize,
    pub issue: Option<Issue>,
    pub notice: Notice,
    pub confirming: bool,
    pub revision: u64,
    pub controller_control: Option<Control>,
}
pub struct Panel {
    lang: Lang,
    open: bool,
    entries: Vec<Entry>,
    selected: usize,
    issue: Option<Issue>,
    notice: Notice,
    confirm: Option<Confirmation>,
    lines: [String; ROWS],
    cache: Option<Snapshot>,
    dirty: bool,
    revision: u64,
    controller_control: Option<Control>,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            lang: Lang::En,
            open: false,
            entries: Vec::new(),
            selected: 0,
            issue: None,
            notice: Notice::None,
            confirm: None,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH)),
            cache: None,
            dirty: true,
            revision: 0,
            controller_control: None,
        }
    }
}
impl Panel {
    pub fn set_language(&mut self, lang: Lang) {
        if self.lang != lang {
            self.lang = lang;
            self.confirm = None;
            self.dirty = true;
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn status(&self) -> Status<'_> {
        Status {
            language: self.lang,
            open: self.open,
            selected: self.selected,
            selected_slot: self.entries.get(self.selected).map(|e| e.slot.as_str()),
            entries: self.entries.len(),
            page: self.selected / PAGE,
            issue: self.issue,
            notice: self.notice,
            confirming: self.confirm.is_some(),
            revision: self.revision,
            controller_control: self.controller_control,
        }
    }
    pub fn open(&mut self) -> Action {
        self.open = true;
        self.notice = Notice::None;
        self.confirm = None;
        self.controller_control = None;
        self.dirty = true;
        Action::Refresh
    }
    pub fn dismiss(&mut self) {
        self.open = false;
        self.confirm = None;
        self.dirty = true;
    }
    /// Catalog is already bounded and source-validated on the worker. Stable
    /// identity survives refresh/reorder; changed contents reset source buttons.
    pub fn install(&mut self, catalog: Catalog) {
        if let Some(lang) = catalog.language {
            self.set_language(lang);
        }
        let slot = self.entries.get(self.selected).map(|e| e.slot.as_str());
        let selected = slot
            .and_then(|slot| catalog.entries.iter().position(|e| e.slot == slot))
            .unwrap_or(self.selected.min(catalog.entries.len().saturating_sub(1)));
        if self.entries != catalog.entries || self.issue != catalog.issue {
            self.confirm = None;
        }
        self.entries = catalog.entries;
        self.issue = catalog.issue;
        self.selected = selected;
        if self.controller_control.is_some() {
            self.controller_control = Some(self.focused_control());
        }
        self.dirty = true;
    }
    pub fn report(&mut self, notice: Notice) {
        self.notice = notice;
        self.confirm = None;
        self.dirty = true;
    }
    /// Root dispatches ordinary E here before gameplay input. Keep existing
    /// Action/Operation enums and indexed navigation unchanged for integration.
    #[allow(dead_code, reason = "Explicit export key is wired by the host")]
    pub fn export_selected(&mut self, snapshot: Snapshot) -> Option<String> {
        if !self.open || !snapshot.enabled || snapshot.operation != Operation::Idle {
            return None;
        }
        let entry = self.entries.get(self.selected).filter(|e| e.readable)?;
        let slot = entry.slot.clone();
        self.confirm = None;
        self.notice = Notice::None;
        self.dirty = true;
        Some(slot)
    }
    fn expire(&mut self, now: Duration) {
        if self.confirm.as_ref().is_some_and(|c| now >= c.until) {
            self.confirm = None;
            self.dirty = true;
        }
    }
    /// Shortcuts are hit only on the exact footer written by this panel.
    pub fn pointer_footer(&self, row: usize) -> Option<&str> {
        (self.open && !self.dirty && (matches!(row, 12 | 13))).then(|| self.lines[row].as_str())
    }
    pub fn pointer_item(&self, row: usize) -> Option<usize> {
        let local = row.checked_sub(2)? / 2;
        let item = self.selected / PAGE * PAGE + local;
        (self.open && !self.dirty && local < PAGE && item < self.entries.len()).then_some(item)
    }
    pub fn pointer_focus(&mut self, item: usize) -> bool {
        if !self.open || item >= self.entries.len() || self.selected == item {
            return false;
        }
        self.selected = item;
        self.confirm = None;
        self.notice = Notice::None;
        self.dirty = true;
        true
    }
    /// Restore the existing mouse/keyboard footer before accepting a new hit.
    /// Changing input presentation must not disarm the selected save intent.
    pub fn pointer_takeover(&mut self) -> bool {
        let changed = self.controller_control.take().is_some();
        self.dirty |= changed;
        changed
    }
    pub fn input(&mut self, key: Key, snapshot: Snapshot, now: Duration) -> Action {
        self.pointer_takeover();
        self.input_key(key, snapshot, now)
    }
    fn input_key(&mut self, key: Key, snapshot: Snapshot, now: Duration) -> Action {
        self.expire(now);
        if !self.open {
            return Action::Consumed;
        }
        if snapshot.operation != Operation::Idle {
            return Action::Consumed;
        }
        if key == Key::Back {
            self.dismiss();
            return Action::Back;
        }
        if !snapshot.enabled {
            return Action::Consumed;
        }
        if key == Key::Refresh {
            return Action::Refresh;
        }
        if matches!(key, Key::Up | Key::Down | Key::Left | Key::Right) {
            let n = self.entries.len();
            if n == 0 {
                return Action::Consumed;
            }
            self.selected = match key {
                Key::Up => (self.selected + n - 1) % n,
                Key::Down => (self.selected + 1) % n,
                Key::Left => self.selected.saturating_sub(PAGE),
                Key::Right => (self.selected + PAGE).min(n - 1),
                _ => unreachable!(),
            };
            self.confirm = None;
            self.notice = Notice::None;
            self.dirty = true;
            return Action::Consumed;
        }
        let Some(entry) = self.entries.get(self.selected) else {
            return Action::Consumed;
        };
        let intent = if key == Key::Delete {
            Intent::Delete
        } else {
            Intent::Load
        };
        if intent == Intent::Load && !entry.readable {
            return Action::Consumed;
        }
        if self
            .confirm
            .as_ref()
            .is_some_and(|c| c.slot == entry.slot && c.intent == intent)
        {
            let slot = entry.slot.clone();
            self.confirm = None;
            self.notice = Notice::None;
            self.dirty = true;
            return match intent {
                Intent::Load => Action::Load { slot, revision: entry.revision },
                Intent::Delete => Action::Delete { slot, revision: entry.revision },
            };
        }
        self.confirm = Some(Confirmation {
            slot: entry.slot.clone(),
            intent,
            until: now.saturating_add(CONFIRM),
        });
        self.notice = Notice::None;
        self.dirty = true;
        Action::Consumed
    }
    fn enabled(&self, control: Control) -> bool {
        match control {
            Control::Load | Control::Export => {
                self.entries.get(self.selected).is_some_and(|e| e.readable)
            }
            Control::Delete => !self.entries.is_empty(),
            Control::Refresh | Control::Import => true,
        }
    }
    fn focused_control(&self) -> Control {
        self.controller_control
            .filter(|&c| self.enabled(c))
            .or_else(|| CONTROLS.into_iter().find(|&c| self.enabled(c)))
            .expect("Refresh is always available")
    }
    // Wait for the first catalog before choosing the initial controller action.
    // An empty cache while reading must not select Refresh over a loadable slot.
    pub fn sync_controller(&mut self, using_pad: bool, snapshot: Snapshot) {
        if !using_pad {
            self.pointer_takeover();
        } else if self.open
            && self.controller_control.is_none()
            && snapshot.operation == Operation::Idle
            && snapshot.enabled
        {
            self.controller_control = Some(match self.confirm.as_ref().map(|c| c.intent) {
                Some(Intent::Delete) => Control::Delete,
                Some(Intent::Load) => Control::Load,
                None => self.focused_control(),
            });
            self.dirty = true;
        }
    }
    /// Source panel semantics: directions focus visible controls, A activates
    /// one, B backs out. No extra gameplay button mapping or IO authority.
    pub fn controller_input(&mut self, key: Key, snapshot: Snapshot, now: Duration) -> Action {
        if !self.open
            || !snapshot.enabled
            || snapshot.operation != Operation::Idle
            || key == Key::Back
        {
            return self.input_key(key, snapshot, now);
        }
        let mut control = self.focused_control();
        if matches!(key, Key::Left | Key::Right) {
            let mut index = CONTROLS.iter().position(|c| *c == control).unwrap();
            loop {
                index = (index
                    + if key == Key::Right {
                        1
                    } else {
                        CONTROLS.len() - 1
                    })
                    % CONTROLS.len();
                if self.enabled(CONTROLS[index]) {
                    control = CONTROLS[index];
                    break;
                }
            }
            if self.controller_control != Some(control) {
                self.confirm = None;
            }
            self.controller_control = Some(control);
            self.dirty = true;
            return Action::Consumed;
        }
        self.controller_control = Some(control);
        self.dirty = true;
        if key == Key::Activate {
            match control {
                Control::Load => self.input_key(Key::Activate, snapshot, now),
                Control::Delete => self.input_key(Key::Delete, snapshot, now),
                Control::Refresh => self.input_key(Key::Refresh, snapshot, now),
                Control::Import => {
                    self.confirm = None;
                    Action::Import
                }
                Control::Export => {
                    self.confirm = None;
                    Action::Export
                }
            }
        } else {
            let action = self.input_key(key, snapshot, now);
            self.controller_control = Some(self.focused_control());
            action
        }
    }
    /// Only confirmation expiry changes with time; identical rows retain their
    /// storage. No relative-time labels, JSON or file reads on a frame.
    pub fn rows(&mut self, snapshot: Snapshot, now: Duration) -> &[String] {
        self.expire(now);
        if !self.dirty && self.cache == Some(snapshot) {
            return &self.lines;
        }
        self.dirty = false;
        self.cache = Some(snapshot);
        self.revision = self.revision.saturating_add(1);
        for line in &mut self.lines {
            line.clear();
        }
        self.lines[0].push_str(text(self.lang, "SAVED GAMES"));
        if self.issue.is_some() {
            self.lines[0].push_str(text(self.lang, " - INCOMPLETE"));
        }
        if let Some(summary) = self
            .entries
            .get(self.selected)
            .and_then(|e| e.summary.as_ref())
        {
            let remaining = WIDTH - self.lines[0].chars().count() - 3;
            self.lines[0].push_str(" | ");
            self.lines[0].push_str(&crate::saves::catalog::summary::bounded(
                &summary.condition,
                remaining,
            ));
        }
        let first = self.selected / PAGE * PAGE;
        if self.entries.is_empty() {
            self.lines[2].push_str(text(
                self.lang,
                if self.issue.is_some() {
                    "SAVE LIST IS INCOMPLETE"
                } else {
                    "NO SAVED GAMES YET"
                },
            ));
        } else {
            write!(
                self.lines[1],
                "{}-{} {} {} - {}",
                first + 1,
                (first + PAGE).min(self.entries.len()),
                text(self.lang, "OF"),
                self.entries.len(),
                text(self.lang, "NEWEST FIRST")
            )
            .unwrap();
            if let Some(summary) = self.entries[self.selected].summary.as_ref() {
                self.lines[1].clear();
                self.lines[1].push_str(&summary.saved);
                self.lines[1].push_str(" | ");
                let remaining = WIDTH - self.lines[1].chars().count();
                self.lines[1].push_str(&crate::saves::catalog::summary::bounded(
                    &summary.vehicle,
                    remaining,
                ));
            }
        }
        for (index, entry) in self.entries.iter().enumerate().skip(first).take(PAGE) {
            let row = 2 + (index - first) * 2;
            let mark = if index == self.selected { "-" } else { " " };
            if entry.readable {
                if let Some(summary) = entry.summary.as_ref() {
                    write!(self.lines[row], "{mark} {} {}", index + 1, summary.place).unwrap();
                    self.lines[row + 1].push_str("  ");
                    self.lines[row + 1].push_str(&summary.facts);
                    continue;
                }
                let clock = (entry.clock % 86400.) as u32;
                write!(
                    self.lines[row],
                    "{mark} {} {} - {:02}:{:02} - {}",
                    text(self.lang, "SAVE"),
                    index + 1,
                    clock / 3600,
                    clock / 60 % 60,
                    text(self.lang, if entry.in_car { "CAR" } else { "ON FOOT" })
                )
                .unwrap();
                let money = sop_core::money::js_round(entry.money);
                if money.abs() < 1e9 {
                    write!(self.lines[row + 1], "  {money:.0} KC").unwrap();
                } else {
                    write!(self.lines[row + 1], "  {money:.2e} KC").unwrap();
                }
            } else {
                write!(
                    self.lines[row],
                    "{mark} {} {} - {}",
                    text(self.lang, "SAVE"),
                    index + 1,
                    text(self.lang, "CANNOT OPEN")
                )
                .unwrap();
                self.lines[row + 1].push_str(text(self.lang, "  DELETE AVAILABLE"));
            }
        }
        let message = match snapshot.operation {
            Operation::Reading => "READING SAVED GAMES",
            Operation::Saving => "SAVING GAME",
            Operation::Deleting => "DELETING SAVE",
            Operation::Loading => "LOADING GAME",
            Operation::Idle if !snapshot.enabled => "SAVING IS OFF FOR THIS RUN",
            Operation::Idle => match self.confirm.as_ref().map(|c| c.intent) {
                Some(Intent::Load) if self.controller_control.is_some() => "SURE - A AGAIN TO LOAD",
                Some(Intent::Delete) if self.controller_control.is_some() => {
                    "SURE - A AGAIN TO DELETE"
                }
                Some(Intent::Load) => "SURE - ENTER AGAIN TO LOAD",
                Some(Intent::Delete) => "SURE - D AGAIN TO DELETE",
                None => match self.notice {
                    Notice::Deleted => "SAVE DELETED",
                    Notice::ReadFailed => "COULD NOT READ THE SAVES",
                    Notice::WriteFailed => "COULD NOT UPDATE SAVED GAMES",
                    Notice::Unsupported => "THIS SAVE IS NOT SUPPORTED YET",
                    Notice::PickerFailed => "PICKER UNAVAILABLE - DROP JSON TO IMPORT",
                    Notice::NoSave => "THIS SAVE IS NO LONGER AVAILABLE",
                    Notice::None => match self.issue {
                        Some(Issue::Read) => "INCOMPLETE LIST - READ FAILED",
                        Some(Issue::Resource) => "SOME SAVES COULD NOT BE LISTED",
                        None if self.entries.is_empty() => "R REFRESH - I IMPORT OR DROP JSON",
                        None => "R REFRESH - E EXPORT - I IMPORT OR DROP JSON",
                    },
                },
            },
        };
        self.lines[12].push_str(text(self.lang, message));
        self.lines[13].push_str(text(
            self.lang,
            if self.entries.is_empty() { "ESC BACK" } else { "UP DOWN SELECT - ENTER LOAD - D DELETE - ESC BACK" },
        ));
        if let Some(control) = self.controller_control {
            // Same enabled controls as controller_input; fixed storage and width.
            self.lines[13].clear();
            for candidate in CONTROLS {
                if !self.enabled(candidate) {
                    continue;
                }
                if !self.lines[13].is_empty() {
                    self.lines[13].push(' ');
                }
                if candidate == control {
                    self.lines[13].push('(');
                }
                self.lines[13].push_str(text(
                    self.lang,
                    match candidate {
                        Control::Load => "LOAD",
                        Control::Delete => "DELETE",
                        Control::Export => "EXPORT",
                        Control::Refresh => "REFRESH",
                        Control::Import => "IMPORT",
                    },
                ));
                if candidate == control {
                    self.lines[13].push(')');
                }
            }
            if self.confirm.is_none()
                && snapshot.operation == Operation::Idle
                && snapshot.enabled
                && self.notice == Notice::None
                && self.issue.is_none()
            {
                self.lines[12].clear();
                self.lines[12].push_str(text(self.lang, "DPAD/LS MOVE - A SELECT - B BACK"));
            }
        }
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= WIDTH));
        &self.lines
    }
}

#[cfg(test)]
#[path = "native_saved_games_tests.rs"]
mod tests;
