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
const WIDTH: usize = 48;
const ITEMS: u8 = 9;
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
        if self.save == Gate::Aircraft { self.load } else { self.save }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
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
    Ignored,
    Consumed,
    Resume { restore_pause: bool },
    SaveManual,
    LoadManual,
    AudioSettings,
    WeatherSettings,
    /// Source Display/Controls rows (sop_app::settings), nested like saved games.
    Settings,
    Language,
    Quit,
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
    lang: Lang,
    language_receipt: Option<language::Receipt>,
    open: bool,
    prior_pause: bool,
    selected: u8,
    notice: Notice,
    cache: Option<DisplayKey>,
    lines: [String; ROWS],
    /// First glyph column of the vibration control on the last footer row.
    vibration_col: usize,
    confirm_new_until: Option<std::time::Instant>,
    revision: u64,
}
impl Default for Menu {
    fn default() -> Self {
        Self {
            difficulty:Default::default(),
            vibration: Vibration::default(),
            lang: Lang::En,
            language_receipt: None,
            open: false,
            prior_pause: false,
            selected: 0,
            notice: Notice::None,
            cache: None,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH)),
            vibration_col: 0,
            confirm_new_until: None,
            revision: 0,
        }
    }
}
impl Menu {
    fn cancel_new(&mut self){self.confirm_new_until=None;if matches!(self.notice,Notice::ConfirmNew|Notice::ConfirmReturn){self.notice=Notice::None;self.cache=None;}}
    fn expire_new(&mut self,now:std::time::Instant){if self.confirm_new_until.is_some_and(|until|now>=until){self.cancel_new();}}
    pub fn report_difficulty(&mut self,value:sop_core::police::GunDifficulty){
        if self.difficulty!=value{self.difficulty=value;self.cache=None;}
    }
    /// V or a click on its footer span flips the Source `haptics` key in the
    /// host, LEFT/RIGHT (also controller D-pad/stick) set it off/on; shown
    /// beside difficulty.
    pub fn report_vibration(&mut self, value: Vibration) {
        if self.vibration != value {
            self.vibration = value;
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
        (self.open&&self.cache.is_some()&&(matches!(row,13..=15))).then(||self.lines[row].as_str())
    }
    pub fn pointer_item(&self,row:usize)->Option<usize>{
        (self.open&&self.cache.is_some()).then_some(row.checked_sub(4)?).filter(|i|*i<usize::from(ITEMS))
    }
    /// The vibration control's own span on the written last footer row (from
    /// its V to the row end); the difficulty span before it stays D.
    pub fn pointer_vibration(&self,row:usize,column:usize)->bool{
        self.open&&self.cache.is_some()&&row==ROWS-1&&self.vibration_col>0&&column>=self.vibration_col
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
            Key::Language => Action::Language,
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
                3 => Action::AudioSettings,
                4 => Action::WeatherSettings,
                5 => Action::Settings,
                6 => Action::Quit,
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
        self.lines[0].push_str(text(self.lang, "GAME PAUSED"));
        self.lines[1].push_str(text(
            self.lang,
            match self.language_receipt {
                None => "MANUAL SAVE",
                Some(language::Receipt::Stored) => "LANGUAGE SAVED",
                Some(language::Receipt::SessionOnly) => "LANGUAGE - THIS RUN ONLY",
                Some(language::Receipt::WriteFailed) => "LANGUAGE CHANGED - COULD NOT SAVE",
            },
        ));
        for (i, label) in [
            "RESUME",
            "SAVE GAME",
            "LOAD GAME",
            "SOUND SETTINGS - F10",
            "WEATHER",
            "SETTINGS",
            "QUIT GAME",
            "NEW GAME",
            "RETURN TO MAIN MENU",
        ]
        .into_iter()
        .enumerate()
        {
            let line = &mut self.lines[i + 4];
            line.push_str(if i == usize::from(self.selected) {
                " - "
            } else {
                "   "
            });
            line.push_str(if label=="RETURN TO MAIN MENU"{if self.lang==Lang::Cs{"ZPĚT DO HLAVNÍ NABÍDKY"}else{label}}else if label=="NEW GAME"{if self.lang==Lang::Cs{"NOVÁ HRA"}else{"NEW GAME"}}else if label=="WEATHER"&&self.lang==Lang::Cs{"POČASÍ"}else{text(self.lang,label)});
            let gate = match i {
                1 => Some(snapshot.save),
                2 | 7 => Some(snapshot.load),
                8 => Some(snapshot.return_gate()),
                _ => None,
            };
            if gate.is_some_and(|g| g != Gate::Ready)
                || (matches!(i,1|2|7|8) && snapshot.operation != Operation::Idle)
            {
                line.push_str(text(self.lang, " - UNAVAILABLE"));
            }
        }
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
                Notice::ConfirmNew => "NEW GAME - PRESS AGAIN WITHIN 3 S",
                Notice::ConfirmReturn => "MAIN MENU - PRESS AGAIN WITHIN 3 S",
                Notice::None => {
                    let gate = match self.selected {
                        1 => snapshot.save,
                        2 | 7 => snapshot.load,
                        8 => snapshot.return_gate(),
                        _ => Gate::Ready,
                    };
                    gate_message(gate)
                }
            },
        };
        self.lines[2].push_str(if self.notice == Notice::ConfirmReturn && snapshot.save == Gate::Aircraft && snapshot.operation == Operation::Idle {
            if self.lang == Lang::Cs {"BEZ ULOŽENÍ - ZNOVU STISKNI DO 3 S"} else {"LEAVE WITHOUT SAVING - AGAIN IN 3 S"}
        } else if self.notice==Notice::ConfirmReturn&&self.lang==Lang::Cs{"HLAVNÍ NABÍDKA - ZNOVU STISKNI DO 3 S"}else if self.notice==Notice::ConfirmNew&&self.lang==Lang::Cs{"NOVÁ HRA - ZNOVU STISKNI DO 3 S"}else{text(self.lang, message)});
        self.lines[13].push_str(text(self.lang, "UP DOWN SELECT - ENTER CHOOSE"));
        self.lines[13].push_str(if self.lang==Lang::Cs{" | F1 NÁPOVĚDA"}else{" | F1 HELP"});
        self.lines[14].push_str(text(self.lang, "ESC RESUME - F10 SOUND - F11 CAMERA"));
        self.lines[14].push_str(if self.lang == Lang::En {
            " | L ČEŠTINA"
        } else {
            " | L ENGLISH"
        });
        self.lines[15].push_str(match(self.lang,self.difficulty){
            (Lang::En,sop_core::police::GunDifficulty::Easy)=>"D DIFFICULTY: EASY",
            (Lang::En,sop_core::police::GunDifficulty::Normal)=>"D DIFFICULTY: NORMAL",
            (Lang::En,sop_core::police::GunDifficulty::Hard)=>"D DIFFICULTY: HARD",
            (Lang::Cs,sop_core::police::GunDifficulty::Easy)=>"D OBTÍŽNOST: LEHKÁ",
            (Lang::Cs,sop_core::police::GunDifficulty::Normal)=>"D OBTÍŽNOST: NORMÁLNÍ",
            (Lang::Cs,sop_core::police::GunDifficulty::Hard)=>"D OBTÍŽNOST: TĚŽKÁ",
        });
        self.lines[15].push_str(" | ");
        self.vibration_col = self.lines[15].chars().count();
        // LEFT is off and RIGHT is on (arrows or controller D-pad/stick); the
        // label names the side that changes it. N/A is still the on preference.
        self.lines[15].push_str(match (self.lang, self.vibration) {
            (Lang::En, Vibration::On) => "V/LEFT VIBRATION: ON",
            (Lang::En, Vibration::Off) => "V/RIGHT VIBRATION: OFF",
            (Lang::En, Vibration::Unsupported) => "V/LEFT VIBRATION: N/A",
            (Lang::Cs, Vibration::On) => "V/VLEVO VIBRACE: ZAP",
            (Lang::Cs, Vibration::Off) => "V/VPRAVO VIBRACE: VYP",
            (Lang::Cs, Vibration::Unsupported) => "V/VLEVO VIBRACE: NELZE",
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
        Gate::Aircraft => "GET OUT OF THE HELICOPTER BEFORE SAVING",
        Gate::Unsettled => "WAIT UNTIL YOU ARE BACK IN THE GAME",
        Gate::Unsupported => "NOT AVAILABLE IN THIS GAME YET",
    }
}

#[cfg(test)]
mod localized_tests {
    use super::*;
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
            menu.pointer_focus(6);
            assert_eq!(menu.input(Key::Activate, flight), Action::Quit);
            menu.pointer_focus(8);
            assert_eq!(menu.input(Key::Activate, flight), Action::Consumed);
            assert_eq!(menu.status().notice, Notice::ConfirmReturn);
            assert!(menu.rows(flight)[2].contains(if lang == Lang::Cs { "BEZ ULOŽENÍ" } else { "WITHOUT SAVING" }));
            assert_eq!(menu.input(Key::Activate, flight), Action::ReturnToMenu);
            let busy = Snapshot { operation: Operation::Saving, ..flight };
            assert_eq!(menu.input(Key::Activate, busy), Action::Consumed);
            assert_eq!(menu.status().notice, Notice::Unavailable(Gate::Busy));
            menu.input(Key::Close, flight);
        }
    }

    #[test]
    fn return_menu_confirmation_uses_save_gate_and_owns_ninth_row_not_footer() {
        use std::time::{Duration,Instant};
        let ready=Snapshot{save:Gate::Ready,load:Gate::Ready,operation:Operation::Idle};
        let mut menu=Menu::default();menu.toggle(false,Operation::Idle);
        menu.pointer_focus(8);
        let now=Instant::now();
        assert_eq!(menu.input_at(Key::Activate,ready,now),Action::Consumed);
        assert_eq!(menu.status().notice,Notice::ConfirmReturn);
        assert_eq!(menu.rows(ready)[12]," - RETURN TO MAIN MENU");
        assert_eq!(menu.pointer_item(12),Some(8));
        assert_eq!(menu.pointer_item(13),None);
        assert!(menu.pointer_footer(12).is_none());
        assert!(menu.pointer_footer(13).unwrap().starts_with("UP DOWN"));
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
        assert_eq!(menu.rows(ready)[12]," - ZPĚT DO HLAVNÍ NABÍDKY");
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
        assert_eq!(menu.rows(ready)[11]," - NEW GAME");
        assert_eq!(menu.pointer_item(11),Some(7));
        assert_eq!(menu.pointer_item(12),Some(8));
        assert_eq!(menu.pointer_item(13),None);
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
        assert_eq!(menu.rows(ready)[11]," - NOVÁ HRA");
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
        assert_eq!(menu.rows(ready)[9], "   Nastavení");
        assert!(include_str!("../../../../src/cs.ts").contains("Settings: 'Nastavení'"));
        menu.input(Key::Down, ready);
        assert_eq!(menu.input(Key::Activate, ready), Action::SaveManual);
        menu.set_language(Lang::En);
        assert_eq!(menu.rows(ready)[5], " - SAVE GAME");
        for _ in 0..4 {
            menu.input(Key::Down, ready);
        }
        assert_eq!(menu.rows(ready)[9], " - SETTINGS");
        assert_eq!(menu.input(Key::Activate, ready), Action::Settings);
        menu.input(Key::Down, ready);
        assert_eq!(menu.input(Key::Activate, ready), Action::Quit);
        menu.input(Key::Down, ready);
        assert_eq!(menu.status().selected, 7, "existing Quit keeps index six");
        menu.input(Key::Down, ready);
        assert_eq!(menu.status().selected, 8, "Return follows existing New");
        menu.input(Key::Down, ready);
        assert_eq!(menu.status().selected, 0, "nine items wrap");
        menu.input(Key::Down, ready);
        assert_eq!(
            menu.input(Key::Close, ready),
            Action::Resume {
                restore_pause: true
            }
        );
        assert_eq!(menu.status().language, Lang::En);
        for lang in [Lang::En, Lang::Cs] {
            menu.set_language(lang);
            for v in [Vibration::On, Vibration::Off, Vibration::Unsupported] {
                menu.report_vibration(v);
                menu.report_difficulty(sop_core::police::GunDifficulty::Normal);
                assert!(menu.rows(ready)[15].chars().count() <= WIDTH);
            }
        }
        menu.set_language(Lang::En);
        menu.report_vibration(Vibration::Off);
        assert_eq!(menu.toggle(false, Operation::Idle), Transition::Opened);
        assert!(!menu.pointer_vibration(15, 23), "no span before the rows are written");
        assert_eq!(menu.rows(ready)[15], "D DIFFICULTY: NORMAL | V/RIGHT VIBRATION: OFF");
        assert!(!menu.pointer_vibration(15, 21), "the separator stays with D");
        assert!(menu.pointer_vibration(15, 23) && menu.pointer_vibration(15, 44));
        assert!(!menu.pointer_vibration(14, 30) && !menu.pointer_vibration(4, 30));
        menu.set_language(Lang::Cs);
        menu.report_vibration(Vibration::Unsupported);
        assert_eq!(menu.rows(ready)[15], "D OBTÍŽNOST: NORMÁLNÍ | V/VLEVO VIBRACE: NELZE");
        assert!(!menu.pointer_vibration(15, 23) && menu.pointer_vibration(15, 24));
        menu.input(Key::Close, ready);
        assert!(!menu.pointer_vibration(15, 30), "closed menu owns no span");
    }
}
