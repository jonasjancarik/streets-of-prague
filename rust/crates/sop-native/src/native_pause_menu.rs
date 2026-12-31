//! Native pause controls. The host owns actual storage/restore work, input
//! clearing, the audio context and scene replacement. No replacement save DTO.
#[path = "native_ui_language.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Pause and save children also compile independently in existing test carriers; Lang is the same canonical re-export"
)]
pub mod language;
use language::{Lang, text};
const ROWS: usize = 16;
const WIDTH: usize = 112;
/// Resume, Save, Load, Weather, Difficulty, Vibration, Language, New game,
/// Main menu, Quit. The first item is on row 4.
const ITEMS: u8 = 10;
const FIRST: usize = 4;
const LABELS: [[&str; ITEMS as usize]; 2] = [
    ["Resume", "Save game", "Load game", "Weather", "Difficulty", "Controller vibration", "Language", "New game", "Main menu", "Quit to desktop"],
    ["Pokračovat", "Uložit hru", "Načíst hru", "Počasí", "Obtížnost", "Vibrace ovladače", "Jazyk", "Nová hra", "Hlavní nabídka", "Ukončit hru"],
];
#[cfg(test)] // Frozen first-menu API checks; runtime uses source timestamped slots.
#[allow(dead_code)] // Used by the separately compiled original menu harness.
pub const MANUAL_SLOT: &str = "hand:1";
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Gate {
    Ready,
    ProfileDisabled,
    Preparing,
    Busy,
    ResumeFirst,
    Unsettled,
    Aircraft,
    Line9,
    Unsupported,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Operation {
    Idle,
    Saving,
    Loading,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Notice {
    None,
    Saved,
    Loaded,
    NoSave,
    ReadFailed,
    WriteFailed,
    StorageFull,
    UnsupportedSave,
    ConfirmNew,
    ConfirmReturn,
    ConfirmQuitUnsaved,
    Unavailable(Gate),
}
/// Source `haptics` preference as the selected controller can honour it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum Vibration {
    #[default]
    On,
    Off,
    /// On, but the reader or the selected controller has no force feedback.
    Unsupported,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub save: Gate,
    pub load: Gate,
    pub operation: Operation,
}
impl Snapshot {
    fn return_gate(self) -> Gate {
        if matches!(self.save, Gate::Aircraft|Gate::Line9) { self.load } else { self.save }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Vibration,
    Difficulty,
    Up,
    Down,
    Activate,
    Close,
    Sound,
    Language,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    Opened,
    Closed { restore_pause: bool },
    Blocked,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Difficulty,
    /// One step towards easier or harder.
    DifficultyStep(i8),
    /// Set vibration, or flip it when no side was named.
    Vibration(Option<bool>),
    Ignored,
    Consumed,
    Resume { restore_pause: bool },
    SaveManual,
    LoadManual,
    AudioSettings,
    WeatherSettings,
    Language,
    Quit,
    QuitUnsaved,
    NewGame,
    ReturnToMenu,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub difficulty:sop_core::police::GunDifficulty,
    pub language: Lang,
    pub language_receipt: Option<language::Receipt>,
    pub open: bool,
    pub selected: u8,
    pub notice: Notice,
    pub revision: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DisplayKey {
    language_receipt: Option<language::Receipt>,
    selected: u8,
    notice: Notice,
    snapshot: Snapshot,
}
pub struct Menu {
    difficulty:sop_core::police::GunDifficulty,
    vibration: Vibration,
    weather: &'static str,
    lang: Lang,
    language_receipt: Option<language::Receipt>,
    open: bool,
    prior_pause: bool,
    selected: u8,
    notice: Notice,
    cache: Option<DisplayKey>,
    lines: [String; ROWS],
    confirm_new_until: Option<std::time::Instant>,
    revision: u64,
}
impl Default for Menu {
    fn default() -> Self {
        Self {
            difficulty:Default::default(),
            vibration: Vibration::default(),
            weather: "",
            lang: Lang::En,
            language_receipt: None,
            open: false,
            prior_pause: false,
            selected: 0,
            notice: Notice::None,
            cache: None,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH)),
            confirm_new_until: None,
            revision: 0,
        }
    }
}
impl Menu {
    fn cancel_new(&mut self){self.confirm_new_until=None;if matches!(self.notice,Notice::ConfirmNew|Notice::ConfirmReturn|Notice::ConfirmQuitUnsaved){self.notice=Notice::None;self.cache=None;}}
    fn expire_new(&mut self,now:std::time::Instant){if self.confirm_new_until.is_some_and(|until|now>=until){self.cancel_new();}}
    pub fn report_difficulty(&mut self,value:sop_core::police::GunDifficulty){
        if self.difficulty!=value{self.difficulty=value;self.cache=None;}
    }
    /// The Source `haptics` key as the controller can honour it.
    pub fn report_vibration(&mut self, value: Vibration) {
        if self.vibration != value {
            self.vibration = value;
            self.cache = None;
        }
    }
    /// Name of the weather in the city, already in the menu's language.
    pub fn report_weather(&mut self, name: &'static str) {
        if self.weather != name {
            self.weather = name;
            self.cache = None;
        }
    }
    #[allow(
        dead_code,
        reason = "Host reports actual permission-checked write outcome"
    )]
    pub fn report_language(&mut self, receipt: language::Receipt) {
        self.language_receipt = Some(receipt);
    }
    #[allow(
        dead_code,
        reason = "Integration owner applies actual startup profile language"
    )]
    pub fn set_language(&mut self, lang: Lang) {
        if self.lang != lang {
            self.cancel_new();
            self.lang = lang;
            self.cache = None;
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    /// Source row ownership beside the writer below (the first item is row4).
    /// Shortcuts are hit only on the exact footer written by this panel.
    pub fn pointer_footer(&self,row:usize)->Option<&str>{
        (self.open&&self.cache.is_some()&&row==ROWS-1).then(||self.lines[row].as_str())
    }
    pub fn pointer_item(&self,row:usize)->Option<usize>{
        (self.open&&self.cache.is_some()).then_some(row.checked_sub(FIRST)?).filter(|i|*i<usize::from(ITEMS))
    }
    pub fn pointer_focus(&mut self,item:usize)->bool{
        if !self.open||item>=usize::from(ITEMS)||usize::from(self.selected)==item{return false;}
        self.cancel_new();self.selected=item as u8;if matches!(self.notice,Notice::Unavailable(_)){self.notice=Notice::None;} self.cache=None; true
    }
    pub fn status(&self) -> Status {
        Status {
            difficulty:self.difficulty,
            language: self.lang,
            language_receipt: self.language_receipt,
            open: self.open,
            selected: self.selected,
            notice: self.notice,
            revision: self.revision,
        }
    }
    pub fn toggle(&mut self, prior_pause: bool, operation: Operation) -> Transition {
        if self.open {
            return self
                .close(operation)
                .map_or(Transition::Blocked, |restore_pause| Transition::Closed {
                    restore_pause,
                });
        }
        if operation == Operation::Loading {
            return Transition::Blocked;
        }
        self.open = true;
        self.prior_pause = prior_pause;
        self.cache = None;
        Transition::Opened
    }
    /// A read/placement in progress owns the pause until its actual outcome.
    pub fn close(&mut self, operation: Operation) -> Option<bool> {
        self.cancel_new();
        if !self.open || operation == Operation::Loading {
            return None;
        }
        self.open = false;
        self.cache = None;
        Some(self.prior_pause)
    }
    /// An installed restored/replacement Game is the new pause authority.
    pub fn dismiss(&mut self) {
        self.cancel_new();
        self.open = false;
        self.prior_pause = false;
        self.selected = 0;
        self.notice = Notice::None;
        self.cache = None;
    }
    pub fn report(&mut self, notice: Notice) {
        self.notice = notice;
    }
    pub fn input(&mut self,key:Key,snapshot:Snapshot)->Action {self.input_at(key,snapshot,std::time::Instant::now())}
    fn input_at(&mut self, key: Key, snapshot: Snapshot, now:std::time::Instant) -> Action {
        self.expire_new(now);
        if key!=Key::Activate {self.cancel_new();}
        if !self.open {
            return Action::Ignored;
        }
        if snapshot.operation == Operation::Loading {
            return Action::Consumed;
        }
        match key {
            Key::Up | Key::Down => {
                self.selected = if key == Key::Down {
                    (self.selected + 1) % ITEMS
                } else {
                    (self.selected + ITEMS - 1) % ITEMS
                };
                if matches!(self.notice, Notice::Unavailable(_)) {
                    self.notice = Notice::None;
                }
                Action::Consumed
            }
            Key::Sound => Action::AudioSettings,
            Key::Difficulty => Action::Difficulty,
            Key::Vibration => Action::Vibration(None),
            Key::Language => Action::Language,
            Key::Left | Key::Right => {
                let on = key == Key::Right;
                match self.selected {
                    4 => Action::DifficultyStep(if on { 1 } else { -1 }),
                    5 => Action::Vibration(Some(on)),
                    6 => Action::Language,
                    _ => Action::Consumed,
                }
            }
            Key::Close => self.resume(snapshot.operation),
            Key::Activate => match self.selected {
                0 => self.resume(snapshot.operation),
                1 | 2 => {
                    let gate = if snapshot.operation == Operation::Saving {
                        Gate::Busy
                    } else if self.selected == 1 {
                        snapshot.save
                    } else {
                        snapshot.load
                    };
                    if gate != Gate::Ready {
                        self.report(Notice::Unavailable(gate));
                        return Action::Consumed;
                    }
                    self.report(Notice::None);
                    if self.selected == 1 {
                        Action::SaveManual
                    } else {
                        Action::LoadManual
                    }
                }
                3 => Action::WeatherSettings,
                4 => Action::Difficulty,
                5 => Action::Vibration(None),
                6 => Action::Language,
                9 if snapshot.save == Gate::ResumeFirst && snapshot.operation == Operation::Idle => {
                    if self.notice == Notice::ConfirmQuitUnsaved && self.confirm_new_until.is_some() {
                        self.cancel_new();
                        Action::QuitUnsaved
                    } else {
                        self.confirm_new_until = Some(now + std::time::Duration::from_secs(3));
                        self.report(Notice::ConfirmQuitUnsaved);
                        Action::Consumed
                    }
                }
                9 => Action::Quit,
                _ => {
                    let gate=if self.selected==8{snapshot.return_gate()}else{snapshot.load};
                    if snapshot.operation!=Operation::Idle||gate!=Gate::Ready {
                        self.cancel_new();self.report(Notice::Unavailable(if snapshot.operation!=Operation::Idle{Gate::Busy}else{gate}));return Action::Consumed;
                    }
                    if self.confirm_new_until.is_some_and(|until|now<until){self.cancel_new();if self.selected==8{Action::ReturnToMenu}else{Action::NewGame}}
                    else{self.confirm_new_until=Some(now+std::time::Duration::from_secs(3));self.report(if self.selected==8{Notice::ConfirmReturn}else{Notice::ConfirmNew});Action::Consumed}
                },
            },
        }
    }
    fn resume(&mut self, operation: Operation) -> Action {
        self.close(operation)
            .map_or(Action::Consumed, |restore_pause| Action::Resume {
                restore_pause,
            })
    }
    /// Retained player-facing text. No disk queries, schema copies, formatting
    /// of raw errors/paths, or per-frame allocation on an unchanged snapshot.
    pub fn rows(&mut self, snapshot: Snapshot) -> &[String] {
        self.expire_new(std::time::Instant::now());
        let key = DisplayKey {
            language_receipt: self.language_receipt,
            selected: self.selected,
            notice: self.notice,
            snapshot,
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
        let t = |en: &'static str, translated: &'static str| if cs { translated } else { en };
        self.lines[0].push_str(text(self.lang, "GAME PAUSED"));
        self.lines[1].push_str(match self.language_receipt {
            None | Some(language::Receipt::Stored) => "",
            Some(language::Receipt::SessionOnly) => t("Language for this run only", "Jazyk jen pro tuto hru"),
            Some(language::Receipt::WriteFailed) => t("Language could not be saved", "Jazyk se nepodařilo uložit"),
        });
        let idle = snapshot.operation == Operation::Idle;
        let gate = |item: u8| match item {
            1 => snapshot.save,
            2 | 7 => snapshot.load,
            8 => snapshot.return_gate(),
            _ => Gate::Ready,
        };
        use sop_core::police::GunDifficulty;
        for (i, label) in LABELS[usize::from(cs)].into_iter().enumerate() {
            let line = &mut self.lines[FIRST + i];
            line.push_str(if i == usize::from(self.selected) { " - " } else { "   " });
            line.push_str(label);
            let value = match i {
                3 => self.weather,
                4 => match self.difficulty {
                    GunDifficulty::Easy => t("Easy", "Lehká"),
                    GunDifficulty::Normal => t("Normal", "Normální"),
                    GunDifficulty::Hard => t("Hard", "Těžká"),
                },
                5 if self.vibration == Vibration::Off => t("Off", "Vypnuto"),
                5 => t("On", "Zapnuto"),
                6 => t("English", "Čeština"),
                _ => "",
            };
            if !value.is_empty() {
                line.push_str("  ");
                line.push_str(value);
            }
            // Endings read by sop_render's `split_menu_mark`.
            line.push_str(match i {
                1 | 2 | 7 | 8 if !idle || gate(i as u8) != Gate::Ready => " [-]",
                3 => " [>]",
                4..=6 => " [<] [>]",
                _ => "",
            });
        }
        let about = match self.selected {
            0 => t("Go back to the street.", "Zpátky do ulic."),
            1 => t("Save where you are, your money and your car.", "Uloží vaše místo, peníze a auto."),
            2 => t("Open a saved game, or delete, export and import one.", "Otevře uloženou hru. Hry tu můžete i smazat, vyvézt a načíst ze souboru."),
            3 => t("Pick the weather, or let it change by itself.", "Vyberte počasí, nebo ho nechte měnit samo."),
            4 => t("How well the police aim when they shoot.", "Jak přesně policie střílí."),
            5 if self.vibration == Vibration::Unsupported => t("This controller doesn't vibrate, or none is connected.", "Tento ovladač nevibruje, nebo žádný není připojený."),
            5 => t("The controller shakes in crashes and on rough roads.", "Ovladač se třese při nárazech a na nerovné silnici."),
            6 => t("Přepne hru do češtiny.", "Switches the game to English."),
            7 => t("Start again from the beginning.", "Začne hru od začátku."),
            8 => t("Leave this game and go to the title screen.", "Opustí hru a vrátí se na úvodní obrazovku."),
            _ => t("Close Streets of Prague.", "Zavře Streets of Prague."),
        };
        let message = match snapshot.operation {
            Operation::Loading => "LOADING GAME",
            Operation::Saving => "SAVING GAME",
            Operation::Idle => match self.notice {
                Notice::Saved => "GAME SAVED",
                Notice::Loaded => "GAME LOADED",
                Notice::NoSave => "NO MANUAL SAVE YET",
                Notice::ReadFailed => "COULD NOT READ THE SAVE",
                Notice::WriteFailed => "COULD NOT SAVE THE GAME",
                Notice::StorageFull => "STORAGE FULL - FREE SPACE AND RETRY",
                Notice::UnsupportedSave => "THIS SAVE IS NOT SUPPORTED YET",
                Notice::Unavailable(g) => gate_message(g),
                Notice::ConfirmNew | Notice::ConfirmReturn if snapshot.save == Gate::Line9 => t("Press Enter again to leave this duty. Your saved game will be kept.", "Dalším stiskem Enter ukončíš službu. Uložená hra zůstane beze změny."),
                Notice::ConfirmNew => t("Press Enter again to start over. Anything you haven't saved is lost.", "Stiskněte znovu Enter a hra začne od začátku. Neuložený postup se ztratí."),
                Notice::ConfirmReturn if snapshot.save == Gate::Aircraft => t("You can't save in the air. Press Enter again to leave without saving.", "Ve vzduchu nejde ukládat. Dalším stiskem Enter odejdete bez uložení."),
                Notice::ConfirmReturn => t("Press Enter again to go to the main menu.", "Stiskněte znovu Enter a vrátíte se do hlavní nabídky."),
                Notice::ConfirmQuitUnsaved => t("Can't save now. Confirm again to quit without saving.", "Teď nelze uložit. Dalším potvrzením ukončíte hru bez uložení."),
                Notice::None => gate_message(gate(self.selected)),
            },
        };
        self.lines[2].push_str(if message.is_empty() { about } else { text(self.lang, message) });
        self.lines[ROWS - 1].push_str(match self.selected {
            4..=6 => t("UP DOWN Select - LEFT RIGHT Change - ESC Resume", "NAHORU DOLŮ Výběr - VLEVO VPRAVO Změna - ESC Pokračovat"),
            _ => t("UP DOWN Select - ENTER Choose - ESC Resume", "NAHORU DOLŮ Výběr - ENTER Potvrdit - ESC Pokračovat"),
        });
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= WIDTH));
        &self.lines
    }
}
fn gate_message(gate: Gate) -> &'static str {
    match gate {
        Gate::Ready => "",
        Gate::ProfileDisabled => "SAVING IS OFF FOR THIS RUN",
        Gate::Preparing => "GAME IS STILL GETTING READY",
        Gate::Busy => "PLEASE WAIT FOR THE CURRENT SAVE",
        Gate::ResumeFirst => "RESUME PLAY BRIEFLY AND TRY AGAIN",
        Gate::Line9 => "DUTY SAVING IS OFF",
        Gate::Aircraft => "GET OUT OF THE HELICOPTER BEFORE SAVING",
        Gate::Unsettled => "WAIT UNTIL YOU ARE BACK IN THE GAME",
        Gate::Unsupported => "NOT AVAILABLE IN THIS GAME YET",
    }
}

#[cfg(test)]
mod localized_tests {
    use super::*;
    #[test]
    fn stalled_quit_requires_a_fresh_confirmation_and_leaves_save_gate_intact() {
        let held = Snapshot { save: Gate::ResumeFirst, load: Gate::ResumeFirst, operation: Operation::Idle };
        let mut menu = Menu::default();
        menu.toggle(false, Operation::Idle);
        menu.input(Key::Up, held);
        let now = std::time::Instant::now();
        assert_eq!(menu.input_at(Key::Activate, held, now), Action::Consumed);
        assert_eq!(menu.status().notice, Notice::ConfirmQuitUnsaved);
        let later = now + std::time::Duration::from_secs(4);
        assert_eq!(menu.input_at(Key::Activate, held, later), Action::Consumed);
        menu.input_at(Key::Up, held, later);
        menu.input_at(Key::Down, held, later);
        assert_eq!(menu.input_at(Key::Activate, held, later), Action::Consumed);
        assert_eq!(menu.input_at(Key::Activate, held, later), Action::QuitUnsaved);
        assert_eq!(menu.input_at(Key::Activate, Snapshot { save: Gate::Ready, ..held }, later), Action::Quit);
    }
    #[test]
    fn paused_partial_tick_cannot_save_load_restart_or_confirm_return() {
        let held = Snapshot { save: Gate::ResumeFirst, load: Gate::ResumeFirst, operation: Operation::Idle };
        let ready = Snapshot { save: Gate::Ready, load: Gate::Ready, ..held };
        for lang in [Lang::En, Lang::Cs] {
            for item in [1, 2, 7, 8] {
                let mut menu = Menu::default();
                menu.toggle(false, Operation::Idle);
                menu.set_language(lang);
                for _ in 0..item { menu.input(Key::Down, ready); }
                if item >= 7 { assert_eq!(menu.input(Key::Activate, ready), Action::Consumed); }
                assert_eq!(menu.input(Key::Activate, held), Action::Consumed);
                assert_eq!(menu.status().notice, Notice::Unavailable(Gate::ResumeFirst));
                let hint = &menu.rows(held)[2];
                assert!(hint.contains(if lang == Lang::En { "RESUME PLAY" } else { "Pokračuj" }));
                assert!(hint.chars().count() <= WIDTH);
                if item >= 7 { assert_eq!(menu.input(Key::Activate, ready), Action::Consumed); }
                assert_eq!(menu.input(Key::Close, held), Action::Resume { restore_pause: false });
            }
        }
    }
    #[test]
    fn line9_protects_the_auto_slot_and_allows_return_or_load() {
        let duty = Snapshot { save: Gate::Line9, load: Gate::Ready, operation: Operation::Idle };
        for lang in [Lang::Cs, Lang::En] {
            let mut menu = Menu::default();
            menu.toggle(false, Operation::Idle);
            menu.set_language(lang);
            menu.pointer_focus(1);
            assert_eq!(menu.input(Key::Activate, duty), Action::Consumed);
            assert_eq!(menu.status().notice, Notice::Unavailable(Gate::Line9));
            let message = text(lang, gate_message(Gate::Line9));
            assert!(menu.rows(duty).iter().any(|row| row.contains(message)));
            menu.pointer_focus(2);
            assert_eq!(menu.input(Key::Activate, duty), Action::LoadManual);
            menu.pointer_focus(8);
            assert_eq!(menu.input(Key::Activate, duty), Action::Consumed);
            assert_eq!(menu.status().notice, Notice::ConfirmReturn);
            assert!(menu.rows(duty)[2].contains(if lang == Lang::Cs {"beze změny"}else{"will be kept"}));
            assert_eq!(menu.input(Key::Activate, duty), Action::ReturnToMenu);
        }
    }

    #[test]
    fn in_flight_save_notice_does_not_block_load_or_quit() {
        let flight = Snapshot { save: Gate::Aircraft, load: Gate::Ready, operation: Operation::Idle };
        let mut menu = Menu::default();
        for lang in [Lang::Cs, Lang::En] {
            menu.toggle(false, Operation::Idle);
            menu.set_language(lang);
            menu.pointer_focus(1);
            assert_eq!(menu.input(Key::Activate, flight), Action::Consumed);
            assert_eq!(menu.status().notice, Notice::Unavailable(Gate::Aircraft));
            let message = text(lang, gate_message(Gate::Aircraft));
            assert!(menu.rows(flight).iter().any(|row| row.contains(message)));
            menu.pointer_focus(2);
            assert_eq!(menu.input(Key::Activate, flight), Action::LoadManual);
            menu.pointer_focus(9);
            assert_eq!(menu.input(Key::Activate, flight), Action::Quit);
            menu.pointer_focus(8);
            assert_eq!(menu.input(Key::Activate, flight), Action::Consumed);
            assert_eq!(menu.status().notice, Notice::ConfirmReturn);
            assert!(menu.rows(flight)[2].contains(if lang == Lang::Cs { "bez uložení" } else { "without saving" }));
            assert_eq!(menu.input(Key::Activate, flight), Action::ReturnToMenu);
            let busy = Snapshot { operation: Operation::Saving, ..flight };
            assert_eq!(menu.input(Key::Activate, busy), Action::Consumed);
            assert_eq!(menu.status().notice, Notice::Unavailable(Gate::Busy));
            menu.input(Key::Close, flight);
        }
    }

    #[test]
    fn return_menu_confirmation_uses_save_gate_and_owns_its_row_not_footer() {
        use std::time::{Duration,Instant};
        let ready=Snapshot{save:Gate::Ready,load:Gate::Ready,operation:Operation::Idle};
        let mut menu=Menu::default();menu.toggle(false,Operation::Idle);
        menu.pointer_focus(8);
        let now=Instant::now();
        assert_eq!(menu.input_at(Key::Activate,ready,now),Action::Consumed);
        assert_eq!(menu.status().notice,Notice::ConfirmReturn);
        assert_eq!(menu.rows(ready)[12]," - Main menu");
        assert_eq!(menu.pointer_item(12),Some(8));
        assert_eq!(menu.pointer_item(13),Some(9));
        assert_eq!(menu.pointer_item(14),None);
        assert!(menu.pointer_footer(13).is_none());
        assert!(menu.pointer_footer(15).unwrap().starts_with("UP DOWN"));
        assert_eq!(menu.input_at(Key::Activate,ready,now+Duration::from_secs(3)),Action::Consumed);
        assert_eq!(menu.input_at(Key::Activate,ready,now+Duration::from_secs(4)),Action::ReturnToMenu);
        menu.input_at(Key::Activate,ready,now+Duration::from_secs(5));
        menu.pointer_focus(7);menu.pointer_focus(8);
        assert_eq!(menu.input_at(Key::Activate,ready,now+Duration::from_secs(5)),Action::Consumed,"focus change cancels Return");
        for gate in [Gate::ProfileDisabled,Gate::Preparing,Gate::Busy,Gate::Unsettled,Gate::Unsupported] {
            assert_eq!(menu.input_at(Key::Activate,Snapshot{save:gate,..ready},now+Duration::from_secs(5)),Action::Consumed);
            assert_eq!(menu.status().notice,Notice::Unavailable(gate));
            assert_eq!(menu.input_at(Key::Activate,ready,now+Duration::from_secs(5)),Action::Consumed);
        }
        menu.input_at(Key::Close,ready,now);menu.toggle(false,Operation::Idle);
        assert_eq!(menu.input_at(Key::Activate,ready,now),Action::Consumed,"close cancels Return");
        menu.set_language(Lang::Cs);
        assert_eq!(menu.rows(ready)[12]," - Hlavní nabídka");
        assert!(menu.rows(ready).iter().all(|l|l.chars().count()<=WIDTH));
        // Exact retained host text/header footprint; renderer already funds its
        // unchanged32-row bank. One additional row owns one String header+48B.
        assert!(menu.lines.iter().all(|l|l.capacity()<=WIDTH*4));
        println!("pause_menu_bytes={} row_headers={} text_capacity={} rows={}",std::mem::size_of::<Menu>(),ROWS*std::mem::size_of::<String>(),menu.lines.iter().map(String::capacity).sum::<usize>(),ROWS);
    }
    #[test]
    fn new_game_requires_current_two_press_confirmation_and_idle_profile() {
        use std::time::{Duration, Instant};
        let ready=Snapshot{save:Gate::Ready,load:Gate::Ready,operation:Operation::Idle};
        let mut menu=Menu::default();menu.toggle(false,Operation::Idle);
        assert!(menu.pointer_focus(7));
        let now=Instant::now();
        assert_eq!(menu.input_at(Key::Activate,ready,now),Action::Consumed);
        assert_eq!(menu.status().notice,Notice::ConfirmNew);
        assert_eq!(menu.rows(ready)[11]," - New game");
        assert_eq!(menu.pointer_item(11),Some(7));
        assert_eq!(menu.pointer_item(12),Some(8));
        assert_eq!(menu.input_at(Key::Activate,ready,now+Duration::from_secs(3)),Action::Consumed,"expired press rearms rather than executes");
        assert_eq!(menu.input_at(Key::Activate,ready,now+Duration::from_secs(4)),Action::NewGame);
        assert_eq!(menu.status().notice,Notice::None);
        menu.input_at(Key::Activate,ready,now+Duration::from_secs(5));
        menu.input_at(Key::Up,ready,now+Duration::from_secs(5));
        menu.input_at(Key::Down,ready,now+Duration::from_secs(5));
        assert_eq!(menu.input_at(Key::Activate,ready,now+Duration::from_secs(5)),Action::Consumed,"moving focus cancels confirmation");
        let busy=Snapshot{operation:Operation::Saving,..ready};
        assert_eq!(menu.input_at(Key::Activate,busy,now+Duration::from_secs(5)),Action::Consumed);
        assert_eq!(menu.status().notice,Notice::Unavailable(Gate::Busy));
        assert_eq!(menu.input_at(Key::Activate,ready,now+Duration::from_secs(5)),Action::Consumed,"busy refusal cancels old confirmation");
        menu.set_language(Lang::Cs);
        assert_eq!(menu.input_at(Key::Activate,ready,now+Duration::from_secs(5)),Action::Consumed);
        assert_eq!(menu.rows(ready)[11]," - Nová hra");
        assert!(menu.rows(ready).iter().all(|l|l.chars().count()<=WIDTH));
        menu.close(Operation::Idle);menu.toggle(false,Operation::Idle);
        assert_eq!(menu.input_at(Key::Activate,ready,now+Duration::from_secs(5)),Action::Consumed,"close cancels confirmation");
        assert_eq!(menu.input_at(Key::Activate,Snapshot{load:Gate::ProfileDisabled,..ready},now+Duration::from_secs(5)),Action::Consumed);
        assert_eq!(menu.status().notice,Notice::Unavailable(Gate::ProfileDisabled));
    }
    #[test]
    fn czech_pause_cache_all_status_widths_and_same_actual_actions() {
        let ready = Snapshot {
            save: Gate::Ready,
            load: Gate::Ready,
            operation: Operation::Idle,
        };
        let mut menu = Menu::default();
        menu.toggle(true, Operation::Idle);
        menu.set_language(Lang::Cs);
        assert_eq!(menu.rows(ready)[4], " - Pokračovat");
        assert_eq!(menu.rows(ready)[5], "   Uložit hru");
        let revision = menu.status().revision;
        menu.set_language(Lang::Cs);
        menu.rows(ready);
        assert_eq!(menu.status().revision, revision);
        for notice in [
            Notice::Saved,
            Notice::Loaded,
            Notice::NoSave,
            Notice::ReadFailed,
            Notice::WriteFailed,
            Notice::StorageFull,
            Notice::UnsupportedSave,
        ] {
            menu.report(notice);
            assert!(
                menu.rows(ready)
                    .iter()
                    .all(|row| row.chars().count() <= WIDTH)
            );
        }
        for gate in [
            Gate::ProfileDisabled,
            Gate::Preparing,
            Gate::Busy,
            Gate::Unsettled,
            Gate::Unsupported,
        ] {
            menu.report(Notice::Unavailable(gate));
            assert!(
                menu.rows(Snapshot {
                    save: gate,
                    load: gate,
                    ..ready
                })
                .iter()
                .all(|row| row.chars().count() <= WIDTH)
            );
        }
        menu.input(Key::Down, ready);
        assert_eq!(menu.input(Key::Activate, ready), Action::SaveManual);
        menu.set_language(Lang::En);
        assert_eq!(menu.rows(ready)[5], " - Save game");
        for (item, action) in [
            (2, Action::LoadManual), (3, Action::WeatherSettings), (4, Action::Difficulty),
            (5, Action::Vibration(None)), (6, Action::Language),
        ] {
            menu.input(Key::Down, ready);
            assert_eq!(menu.status().selected, item);
            assert_eq!(menu.input(Key::Activate, ready), action);
        }
        menu.pointer_focus(9);
        assert_eq!(menu.input(Key::Activate, ready), Action::Quit);
        menu.input(Key::Down, ready);
        assert_eq!(menu.status().selected, 0, "ten items wrap");
        assert_eq!(
            menu.input(Key::Close, ready),
            Action::Resume {
                restore_pause: true
            }
        );
    }
    #[test]
    fn options_show_their_value_and_change_with_left_and_right() {
        use sop_core::police::GunDifficulty;
        let ready = Snapshot { save: Gate::Ready, load: Gate::Ready, operation: Operation::Idle };
        let mut menu = Menu::default();
        menu.toggle(false, Operation::Idle);
        for lang in [Lang::En, Lang::Cs] {
            menu.set_language(lang);
            menu.report_weather(if lang == Lang::En { "Changing" } else { "Proměnlivé" });
            for difficulty in [GunDifficulty::Easy, GunDifficulty::Normal, GunDifficulty::Hard] {
                menu.report_difficulty(difficulty);
                for v in [Vibration::On, Vibration::Off, Vibration::Unsupported] {
                    menu.report_vibration(v);
                    for item in 0..ITEMS {
                        menu.pointer_focus(usize::from(item));
                        let rows = menu.rows(ready);
                        assert!(rows.iter().all(|l| l.chars().count() <= WIDTH));
                        assert!(!rows[2].is_empty() && rows[3].is_empty() && rows[14].is_empty());
                        assert_eq!(rows.iter().filter(|l| l.starts_with(" - ")).count(), 1);
                    }
                }
            }
        }
        menu.set_language(Lang::En);
        menu.report_weather("Changing");
        menu.report_vibration(Vibration::Off);
        menu.report_difficulty(GunDifficulty::Normal);
        menu.pointer_focus(0);
        let rows = menu.rows(ready);
        assert_eq!(rows[7], "   Weather  Changing [>]");
        assert_eq!(rows[8], "   Difficulty  Normal [<] [>]");
        assert_eq!(rows[9], "   Controller vibration  Off [<] [>]");
        assert_eq!(rows[10], "   Language  English [<] [>]");
        assert_eq!(menu.input(Key::Right, ready), Action::Consumed, "commands ignore arrows");
        for (item, left, right) in [
            (4, Action::DifficultyStep(-1), Action::DifficultyStep(1)),
            (5, Action::Vibration(Some(false)), Action::Vibration(Some(true))),
            (6, Action::Language, Action::Language),
        ] {
            menu.pointer_focus(item);
            assert_eq!(menu.input(Key::Left, ready), left);
            assert_eq!(menu.input(Key::Right, ready), right);
        }
        assert_eq!(menu.input(Key::Vibration, ready), Action::Vibration(None));
    }
    #[test]
    fn unavailable_items_are_marked_and_say_why() {
        let held = Snapshot { save: Gate::Aircraft, load: Gate::Ready, operation: Operation::Idle };
        let mut menu = Menu::default();
        menu.toggle(false, Operation::Idle);
        menu.pointer_focus(1);
        assert_eq!(menu.rows(held)[5], " - Save game [-]");
        assert_eq!(menu.rows(held)[6], "   Load game");
        assert_eq!(menu.rows(held)[2], "GET OUT OF THE HELICOPTER BEFORE SAVING");
    }
}
