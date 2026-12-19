//! Keyboard HUD for the live native audio controls. Main owns pause/input,
//! preference application, context gestures and actual output availability.
use crate::{
    audio,
    native_audio_preferences::{Persistence, ProfileMode, Receipt, RuntimeOutcome},
};
use sop_app::persistence::preferences::{AudioPrefs, Bus, Lang, PreferenceEdit};
use sop_app::persistence::{preferences::PersistenceOutcome, radio_preferences::{Change, Distribution, EditError, Policy}};
use sop_app::sound::radio::STATIONS;
use std::fmt::Write;
const ROWS: usize = 14;
const NOTE_ROWS: usize = 5;
const WIDTH: usize = 48;
const CONTROLS: u8 = 10;
const VOLUME_BUSES: [Bus; 8] = [
    Bus::Engine,
    Bus::Tyres,
    Bus::City,
    Bus::Weather,
    Bus::Traffic,
    Bus::Horns,
    Bus::Trams,
    Bus::Bangs,
];
// Source assigns Math.round(volume*100) to its min0/max200/step5 range.
// Snap the display/control position, never normalize preferences during a read.
fn slider_percent(value: f64) -> u8 {
    let percent = sop_core::money::js_round(value.clamp(0., 2.) * 100.);
    (sop_core::money::js_round(percent / 5.) * 5.).clamp(0., 200.) as u8
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Activate,
    Mute,
}
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Ignored,
    Consumed,
    Sound(bool),
    Edit(PreferenceEdit),
    Stations(Change<'static>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    Opened,
    Closed { restore_pause: bool },
}
#[derive(Clone, Copy, Debug)]
pub enum Output {
    Ready,
    AwaitingGesture,
    Loading,
    Reconnecting,
    Error,
}
#[derive(Clone, Copy)]
pub struct Snapshot<'a> {
    pub prefs: &'a AudioPrefs,
    pub effective_on: bool,
    pub output: Output,
    pub profile: ProfileMode,
    pub last: Option<Receipt>,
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
    selected: u8,
    on: bool,
    effective: bool,
    volumes: [u8; 8],
    anc: bool,
    output: u8,
    save: Save,
    apply_failed: bool,
    radio_available: bool,
    radio_on: bool,
    radio_volume: u8,
}
pub struct Panel {
    policy: Policy,
    station_save: Option<Result<PersistenceOutcome, EditError>>,
    lang: Lang,
    open: bool,
    previous_pause: bool,
    selected: u8,
    cache: Option<DisplayKey>,
    lines: [String; ROWS + NOTE_ROWS],
    revision: u64,
    radio_available: bool,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            policy: Policy::default(),
            station_save: None,
            lang: Lang::En,
            open: false,
            previous_pause: false,
            selected: 0,
            cache: None,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH)),
            revision: 0,
            radio_available: false,
        }
    }
}
impl Panel {
    #[allow(dead_code, reason = "Host applies the same cached pause-menu language")]
    pub fn set_language(&mut self, lang: Lang) {
        if self.lang != lang {
            self.lang = lang;
            self.cache = None;
        }
    }
    /// Only call true for an attached real radio owner. Failed station/network
    /// availability still permits these working controls to recover the owner.
    #[allow(dead_code, reason = "Live radio host wiring is integration-owned")]
    pub fn set_radio_available(&mut self, available: bool) {
        if self.radio_available != available {
            // The two radio controls precede Trams and Bangs. Keep focus
            // on the same bus when a real radio attaches or detaches.
            self.selected = match (available, self.selected) {
                (true, 8..=9) => self.selected + 2,
                (false, 10..=11) => self.selected - 2,
                (false, 8..) => 7,
                _ => self.selected,
            };
            self.radio_available = available;
            self.cache = None;
        }
    }
    pub fn sync_stations(&mut self, policy: Policy, result: Option<Result<PersistenceOutcome, EditError>>) {
        self.policy = policy;
        self.station_save = result;
        self.cache = None;
    }
    fn control_count(&self) -> u8 {
        CONTROLS + if self.radio_available { 3 + STATIONS.len() as u8 } else { 0 }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn selection(&self) -> usize {
        usize::from(self.selected)
    }
    pub fn row_count(&self) -> usize {
        if self.selected >= 12 { ROWS + NOTE_ROWS } else { ROWS }
    }
    pub fn revision(&self) -> u64 {
        self.revision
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
    /// A replacement Game owns its own pause value. Do not restore old pause.
    pub fn dismiss(&mut self) {
        self.open = false;
        self.previous_pause = false;
        self.selected = 0;
        self.cache = None;
    }
    /// Shortcuts are hit only on the exact footer written by this panel.
    pub fn pointer_footer(&self,row:usize)->Option<&str>{
        (self.open&&self.cache.is_some()&&(row==13)).then(||self.lines[row].as_str())
    }
    pub fn pointer_item(&self,row:usize)->Option<usize>{
        let local=row.checked_sub(3)?;
        let item=usize::from(self.selected).saturating_sub(7)+local;
        (self.open&&self.cache.is_some()&&local<8&&item<usize::from(self.control_count())).then_some(item)
    }
    pub fn pointer_focus(&mut self,item:usize)->bool{
        if !self.open||item>=usize::from(self.control_count())||usize::from(self.selected)==item{return false;}
        self.selected=item as u8; self.cache=None; true
    }
    pub(super) fn set_position(&self, position: f64, prefs: &AudioPrefs) -> Option<PreferenceEdit> {
        if !position.is_finite() { return None; }
        let bus = self.volume_bus()?;
        let target = (position.clamp(0., 1.) * 40.).round() as i16;
        self.adjust(target - i16::from(slider_percent(prefs.volume(bus))) / 5, prefs)
    }
    // Preserve the established F10 radio indices on radio-capable hosts.
    fn control_index(&self, item: usize) -> usize {
        if !self.radio_available && item >= 8 { item + 2 } else { item }
    }
    pub(super) fn volume_item(&self, item: usize) -> Option<Bus> {
        match self.control_index(item) {
            i @ 1..=6 => Some(VOLUME_BUSES[i - 1]),
            9 => Some(Bus::Radio),
            i @ 10..=11 => Some(VOLUME_BUSES[i - 4]),
            _ => None,
        }
    }
    fn volume_bus(&self) -> Option<Bus> {
        if !self.open { return None; }
        self.volume_item(self.selection())
    }
    pub(super) fn adjust(&self, steps: i16, prefs: &AudioPrefs) -> Option<PreferenceEdit> {
        let bus = self.volume_bus()?;
        let old = slider_percent(prefs.volume(bus));
        let next = (i32::from(old) + i32::from(steps) * 5).clamp(0, 200) as u8;
        (old != next).then(|| PreferenceEdit::Volume(bus, f64::from(next) / 100.))
    }
    pub fn input(&mut self, key: Key, prefs: &AudioPrefs) -> Action {
        if !self.open {
            return Action::Ignored;
        }
        match key {
            Key::Up => {
                self.selected = (self.selected + self.control_count() - 1) % self.control_count();
                Action::Consumed
            }
            Key::Down => {
                self.selected = (self.selected + 1) % self.control_count();
                Action::Consumed
            }
            Key::Mute => Action::Sound(!prefs.on),
            Key::Left | Key::Right | Key::Activate => {
                let target = |value: bool| match key {
                    Key::Left => false,
                    Key::Right => true,
                    _ => !value,
                };
                match self.control_index(self.selection()) {
                    12 => {
                        let audience = self.policy.distribution == Distribution::Audience;
                        if target(audience) == audience { return Action::Consumed; }
                        Action::Stations(Change::Distribution(if audience { Distribution::Random } else { Distribution::Audience }))
                    }
                    i @ 13.. => {
                        let index = i - 13;
                        let old = self.policy.allowed[index];
                        let allowed = target(old);
                        if old == allowed { return Action::Consumed; }
                        Action::Stations(Change::Allowed { id: STATIONS[index].id, allowed })
                    }
                    0 => {
                        let on = target(prefs.on);
                        if on == prefs.on {
                            Action::Consumed
                        } else {
                            Action::Sound(on)
                        }
                    }
                    7 => {
                        let on = target(prefs.anc);
                        if on == prefs.anc {
                            Action::Consumed
                        } else {
                            Action::Edit(PreferenceEdit::Anc(on))
                        }
                    }
                    8 => {
                        let on = target(prefs.radio_on);
                        if on == prefs.radio_on {
                            Action::Consumed
                        } else {
                            Action::Edit(PreferenceEdit::Radio(on))
                        }
                    }
                    _ if key == Key::Activate => Action::Consumed,
                    _ => self.adjust(if key == Key::Right { 1 } else { -1 }, prefs)
                        .map_or(Action::Consumed, Action::Edit),
                }
            }
        }
    }
    /// Cached text only. This borrows real settings/status; it neither owns a
    /// preference schema nor writes storage/commands/context state.
    pub fn rows(&mut self, s: Snapshot<'_>) -> &[String] {
        let save = match s.profile {
            ProfileMode::Disabled => Save::SessionOnly,
            ProfileMode::Unavailable => Save::Failed,
            ProfileMode::Ready => match s.last.map(|r| r.persistence) {
                Some(Persistence::Stored) => Save::Stored,
                Some(Persistence::Failed) => Save::Failed,
                _ => Save::Automatic,
            },
        };
        let station_row = self.selected >= 12;
        let save = if station_row && s.profile == ProfileMode::Ready {
            match self.station_save {
                Some(Ok(PersistenceOutcome::Stored)) => Save::Stored,
                Some(Ok(PersistenceOutcome::Failed)) => Save::Failed,
                _ => Save::Automatic,
            }
        } else { save };
        let key = DisplayKey {
            selected: self.selected,
            on: s.prefs.on,
            effective: s.effective_on,
            volumes: VOLUME_BUSES.map(|b| slider_percent(s.prefs.volume(b))),
            anc: s.prefs.anc,
            output: match s.output {
                Output::Ready => 0,
                Output::AwaitingGesture => 1,
                Output::Loading => 2,
                Output::Error => 3,
                Output::Reconnecting => 4,
            },
            save,
            apply_failed: if station_row { self.station_save.is_some_and(|r| r.is_err()) } else { s.last.is_some_and(|r| {
                matches!(
                    r.runtime,
                    RuntimeOutcome::Parameter(audio::MixSubmit::Full | audio::MixSubmit::Invalid)
                        | RuntimeOutcome::RadioRejected(_)
                )
            }) },
            radio_available: self.radio_available,
            radio_on: s.prefs.radio_on,
            radio_volume: slider_percent(s.prefs.volume(Bus::Radio)),
        };
        if self.cache == Some(key) {
            return &self.lines[..self.row_count()];
        }
        self.cache = Some(key);
        self.revision = self.revision.saturating_add(1);
        for line in &mut self.lines {
            line.clear();
        }
        let t = |en| text(self.lang, en);
        self.lines[0].push_str(t("SOUND SETTINGS - GAME PAUSED"));
        self.lines[1].push_str(t(if key.output == 3 {
            "COULD NOT START SOUND"
        } else if key.on && !key.effective {
            "SOUND MUTED FOR THIS RUN"
        } else if !key.on {
            "SOUND OFF"
        } else {
            match s.output {
                Output::Ready => "SOUND OUTPUT READY",
                Output::Reconnecting => "RECONNECTING SOUND OUTPUT",
                Output::AwaitingGesture => "PRESS A KEY TO START SOUND",
                Output::Loading => "SOUND IS LOADING",
                Output::Error => unreachable!(),
            }
        }));
        if key.output == 3 {
            self.lines[2].push_str(t("TURN SOUND ON AND PRESS A KEY TO RETRY"));
        } else if key.apply_failed {
            self.lines[2].push_str(t("COULD NOT APPLY SOUND CHANGE"));
        }
        let first = usize::from(key.selected).saturating_sub(7);
        if station_row && self.lines[2].is_empty() && !self.policy.allowed.contains(&true) {
            self.lines[2].push_str(t("NO STATIONS SELECTED"));
        }
        if self.lines[2].is_empty() {
            write!(
                self.lines[2],
                "{}-{} {} {} {}",
                first + 1,
                (first + 8).min(usize::from(self.control_count())),
                t("OF"),
                self.control_count(),
                t("SETTINGS")
            )
            .unwrap();
        }
        for (row, (index, label)) in [
            "SOUND",
            "ENGINE",
            "TYRES",
            "CITY",
            "WEATHER",
            "TRAFFIC",
            "HORNS",
            "NOISE CANCELLATION",
            "CAR RADIO",
            "RADIO VOLUME",
            "TRAMS",
            "BANGS",
            "NEW CARS",
        ]
        .into_iter()
        .chain(STATIONS.iter().map(|s| s.name))
        .enumerate()
        .filter(|(index, _)| key.radio_available || !matches!(index, 8 | 9))
        .map(|(_, label)| label)
        .take(usize::from(self.control_count()))
        .enumerate()
        .skip(first)
        .take(8)
        .enumerate()
        {
            let control = self.control_index(index);
            let line = &mut self.lines[row + 3];
            line.push_str(if index == usize::from(key.selected) {
                " - "
            } else {
                "   "
            });
            write!(line, "{:<19}  ", t(label)).unwrap();
            match control {
                0 => line.push_str(t(if key.on { "ON" } else { "OFF" })),
                7 => line.push_str(t(if key.anc { "ON" } else { "OFF" })),
                8 => line.push_str(t(if key.radio_on { "ON" } else { "OFF" })),
                12 => line.push_str(t(match self.policy.distribution {
                    Distribution::Random => "EQUAL CHANCE",
                    Distribution::Audience => "BY AUDIENCE",
                })),
                i @ 13.. => line.push_str(t(if self.policy.allowed[i - 13] { "ON" } else { "OFF" })),
                9 => write!(line, "{:3} %", key.radio_volume).unwrap(),
                i @ 10..=11 => write!(line, "{:3} %", key.volumes[i - 4]).unwrap(),
                i => write!(line, "{:3} %", key.volumes[i - 1]).unwrap(),
            };
            line.push_str(" [<] [>]");
        }
        self.lines[11].push_str(t(match key.save {
            Save::Automatic => "SETTINGS SAVE AUTOMATICALLY",
            Save::Stored => "CHANGES SAVED",
            Save::SessionOnly => "CHANGES LAST THIS SESSION",
            Save::Failed => "COULD NOT SAVE SETTINGS",
        }));
        self.lines[12].push_str(t("TAB SELECT - LEFT RIGHT CHANGE - HOME END LIMITS"));
        self.lines[13].push_str(t("ENTER TOGGLE - F10 OR ESC CLOSE"));
        // Keep the command rows stable for focus, shortcuts and UI Automation.
        // settings.ts shows the distribution explanation and station policy
        // inside the radio disclosure. Here they follow the focused setting.
        if station_row {
            let note = match (self.selected, self.policy.distribution, self.lang) {
                (12, Distribution::Audience, Lang::En) => [
                    "Stations with more daily listeners appear more",
                    "often, using audience figures published in May",
                    "2026. Stations without comparable figures get",
                    "the same small chance. Cars you have already",
                    "used keep their station.",
                ],
                (12, Distribution::Audience, Lang::Cs) => [
                    "Stanice s více denními posluchači hrají častěji",
                    "podle údajů zveřejněných v květnu 2026. Stanice",
                    "bez srovnatelných údajů mají stejnou malou",
                    "šanci. Auta, ve kterých jste už jeli, si svou",
                    "stanici ponechají.",
                ],
                (12, _, Lang::En) => [
                    "Each selected station has an equal chance.",
                    "Cars you have already used keep their station.", "", "", "",
                ],
                (12, _, Lang::Cs) => [
                    "Každá vybraná stanice má stejnou šanci.",
                    "Auta, ve kterých jste už jeli, si svou stanici",
                    "ponechají.", "", "",
                ],
                (_, _, Lang::En) => [
                    "Choose the stations you want to hear.",
                    "Unchecked stations are skipped in every car.", "", "", "",
                ],
                (_, _, Lang::Cs) => [
                    "Vyberte stanice, které chcete poslouchat.",
                    "Nezaškrtnuté stanice se v žádném autě nehrají.", "", "", "",
                ],
            };
            for (row, line) in self.lines[ROWS..].iter_mut().zip(note) {
                row.push_str(line);
            }
            if self.selected > 12 && !self.policy.allowed.contains(&true) {
                self.lines[17].push_str(t("No stations selected. Select a station to"));
                self.lines[18].push_str(t("hear the radio again."));
            }
        }
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= WIDTH));
        &self.lines[..self.row_count()]
    }
}
fn text(lang: Lang, en: &str) -> &str {
    if lang == Lang::En {
        return en;
    }
    match en {
        "SOUND SETTINGS - GAME PAUSED" => "Nastavení zvuku - hra pozastavena",
        "NEW CARS" => "Stanice v novém autě",
        "EQUAL CHANCE" => "Stejná šance",
        "BY AUDIENCE" => "Dle posluchačů",
        "NO STATIONS SELECTED" => "Není vybrána žádná stanice",
        "No stations selected. Select a station to" => "Není vybraná žádná stanice. Vyberte alespoň",
        "hear the radio again." => "jednu, aby rádio mohlo znovu hrát.",
        "SOUND" => "Zvuk",
        "ENGINE" => "Motor",
        "TYRES" => "Pneumatiky",
        "CITY" => "Město a ptáci",
        "WEATHER" => "Déšť a vítr",
        "TRAFFIC" => "Doprava kolem vás",
        "HORNS" => "Klaksony a sirény",
        "TRAMS" => "Tramvaje",
        "BANGS" => "Výstřely, výbuchy a nárazy",
        "NOISE CANCELLATION" => "Potlačení hluku",
        "CAR RADIO" => "Rádio v autě",
        "RADIO VOLUME" => "Hlasitost rádia",
        "ON" => "Zapnutý",
        "OFF" => "Vypnutý",
        "OF" => "z",
        "SETTINGS" => "nastavení",
        "RECONNECTING SOUND OUTPUT" => "Obnovuji zvukový výstup",
        "COULD NOT START SOUND" => "Zvuk se nepodařilo spustit",
        "SOUND MUTED FOR THIS RUN" => "Zvuk je pro tuto hru ztlumený",
        "SOUND OFF" => "Zvuk vypnutý",
        "SOUND OUTPUT READY" => "Zvuk je připravený",
        "PRESS A KEY TO START SOUND" => "Stiskni klávesu pro spuštění zvuku",
        "SOUND IS LOADING" => "Zvuk se načítá",
        "TURN SOUND ON AND PRESS A KEY TO RETRY" => "Zapni zvuk a stiskni klávesu pro další pokus",
        "COULD NOT APPLY SOUND CHANGE" => "Změnu zvuku se nepodařilo použít",
        "SETTINGS SAVE AUTOMATICALLY" => "Nastavení se ukládá automaticky",
        "CHANGES SAVED" => "Změny uloženy",
        "CHANGES LAST THIS SESSION" => "Změny platí jen pro tuto hru",
        "COULD NOT SAVE SETTINGS" => "Nastavení se nepodařilo uložit",
        "TAB SELECT - LEFT RIGHT CHANGE - HOME END LIMITS" => "TAB VÝBĚR - VLEVO VPRAVO ZMĚNA - HOME END MEZE",
        "ENTER TOGGLE - F10 OR ESC CLOSE" => "ENTER PŘEPNOUT - F10 NEBO ESC ZAVŘÍT",
        _ => en,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jumps_only_edit_a_focused_range() {
        let mut p = Panel::default();
        p.toggle(true);
        assert!(p.adjust(200, &prefs()).is_none());
        p.input(Key::Down, &prefs());
        assert!(matches!(p.set_position(0.626, &prefs()), Some(PreferenceEdit::Volume(Bus::Engine, 1.25))));
        assert!(p.set_position(f64::NAN, &prefs()).is_none());
        assert!(matches!(p.adjust(200, &prefs()), Some(PreferenceEdit::Volume(Bus::Engine, 2.0))));
        assert!(matches!(p.adjust(-200, &prefs()), Some(PreferenceEdit::Volume(Bus::Engine, 0.0))));
    }
    #[test]
    fn source_two_hundred_percent_range_and_czech_rows_keep_real_control_identity() {
        let mut p = Panel::default();
        let mut prefs = prefs();
        p.toggle(true);
        p.set_language(Lang::Cs);
        p.set_radio_available(true);
        p.input(Key::Down, &prefs);
        prefs.volumes[Bus::Engine as usize] = 1.5;
        assert!(
            matches!(p.input(Key::Right,&prefs),Action::Edit(PreferenceEdit::Volume(Bus::Engine,v)) if (v-1.55).abs()<1e-12)
        );
        prefs.volumes[Bus::Engine as usize] = 2.;
        assert!(matches!(p.input(Key::Right, &prefs), Action::Consumed));
        prefs.volumes[Bus::Engine as usize] = 1.234;
        assert!(
            p.rows(snapshot(&prefs))
                .iter()
                .any(|r| r.contains("Motor") && r.contains("125 %"))
        );
        assert_eq!(
            prefs.volume(Bus::Engine),
            1.234,
            "render normalized the saved value"
        );
        assert!(
            matches!(p.input(Key::Right,&prefs),Action::Edit(PreferenceEdit::Volume(Bus::Engine,v)) if v==1.30)
        );
        prefs.volumes[Bus::Engine as usize] = 2.;
        assert!(
            p.rows(snapshot(&prefs))
                .iter()
                .any(|r| r.contains("Motor") && r.contains("200 %"))
        );
        for _ in 0..8 {
            p.input(Key::Down, &prefs);
        }
        assert_eq!(p.selection(), 9);
        prefs.volumes[Bus::Radio as usize] = 1.5;
        assert!(
            matches!(p.input(Key::Right,&prefs),Action::Edit(PreferenceEdit::Volume(Bus::Radio,v)) if (v-1.55).abs()<1e-12)
        );
        let rows = p.rows(snapshot(&prefs));
        assert!(
            rows.iter()
                .any(|r| r.contains("Hlasitost rádia") && r.contains("150 %"))
        );
        assert!(rows.iter().all(|r| {
            r.chars().count() <= WIDTH
                && r.chars()
                    .all(|c| c.is_ascii() || "ÁČĎÉĚÍŇÓŘŠŤÚŮÝŽáčďéěíňóřšťúůýž".contains(c))
        }));
        let revision = p.revision();
        p.set_language(Lang::Cs);
        p.rows(snapshot(&prefs));
        assert_eq!(p.revision(), revision);
        let failed = Receipt {
            persistence: Persistence::Failed,
            runtime: RuntimeOutcome::Parameter(audio::MixSubmit::Full),
            context: sop_app::sound::ContextRequest::None,
            host_sync_required: false,
        };
        assert_eq!(
            p.rows(Snapshot {
                last: Some(failed),
                profile: ProfileMode::Ready,
                ..snapshot(&prefs)
            })[11],
            "Nastavení se nepodařilo uložit"
        );
        p.set_language(Lang::En);
        assert_eq!(p.selection(), 9);
        assert_eq!(p.close(), Some(true));
        let cs = include_str!("../../../../src/cs.ts");
        assert!(cs.contains("'Noise cancelling': 'Potlačení hluku'"));
        let source = include_str!("../../../../src/settings.ts");
        assert!(source.contains("slider.max = '200'; slider.step = '5'"));
    }
    #[test]
    fn actual_radio_capability_adds_working_scroll_rows_and_keeps_engine_first() {
        let prefs = prefs();
        let mut panel = Panel::default();
        panel.toggle(false);
        panel.input(Key::Down, &prefs);
        assert_eq!(panel.selection(), 1);
        panel.set_radio_available(true);
        for _ in 0..7 {
            panel.input(Key::Down, &prefs);
        }
        assert_eq!(panel.selection(), 8);
        assert!(matches!(
            panel.input(Key::Left, &prefs),
            Action::Edit(PreferenceEdit::Radio(false))
        ));
        panel.input(Key::Down, &prefs);
        assert_eq!(panel.selection(), 9);
        assert!(
            matches!(panel.input(Key::Left,&prefs),Action::Edit(PreferenceEdit::Volume(Bus::Radio,v))if v==0.95)
        );
        let rows = panel.rows(snapshot(&prefs));
        assert_eq!(rows.len(), 14);
        assert!(rows.iter().any(|r| r.contains("CAR RADIO")));
        assert!(rows.iter().any(|r| r.contains("RADIO VOLUME")));
        assert!(rows.iter().all(|r| r.is_ascii() && r.len() <= WIDTH));
        let revision = panel.revision();
        panel.rows(snapshot(&prefs));
        assert_eq!(panel.revision(), revision);
        panel.set_radio_available(false);
        assert_eq!(panel.selection(), 7);
        assert!(
            !panel
                .rows(snapshot(&prefs))
                .iter()
                .any(|r| r.contains("RADIO"))
        );
    }
    #[test]
    fn radio_policy_notes_follow_focus_language_and_cached_changes() {
        let prefs = prefs();
        let mut p = Panel::default();
        p.toggle(false);
        p.set_radio_available(true);
        for lang in [Lang::En, Lang::Cs] {
            p.set_language(lang);
            p.pointer_focus(12);
            for distribution in [Distribution::Random, Distribution::Audience] {
                p.sync_stations(Policy { distribution, allowed: [true; 10] }, None);
                let rows = p.rows(snapshot(&prefs));
                assert_eq!(rows.len(), 19);
                assert!(rows.iter().all(|l| l.chars().count() <= WIDTH));
                assert_eq!(rows[14..].join(" ").contains("2026"), distribution == Distribution::Audience);
                assert_eq!(p.rows(snapshot(&prefs)).len(), 19);
                assert_eq!(p.pointer_item(10), Some(12));
                assert_eq!(p.pointer_item(14), None);
            }
            p.pointer_focus(13);
            assert!(p.rows(snapshot(&prefs))[18].is_empty());
            p.sync_stations(Policy { distribution: Distribution::Random, allowed: [false; 10] }, None);
            assert!(!p.rows(snapshot(&prefs))[18].is_empty());
            p.pointer_focus(11);
            assert_eq!(p.rows(snapshot(&prefs)).len(), 14);
        }
    }

    #[test]
    fn station_rows_scroll_and_target_the_real_source_ids() {
        let prefs = prefs();
        let mut p = Panel::default();
        p.toggle(false);
        p.set_radio_available(true);
        assert!(p.pointer_focus(12));
        assert!(matches!(p.input(Key::Right,&prefs),Action::Stations(Change::Distribution(Distribution::Audience))));
        let policy = Policy { distribution: Distribution::Audience, allowed: [false; 10] };
        p.sync_stations(policy, Some(Ok(PersistenceOutcome::Failed)));
        assert!(matches!(p.input(Key::Right,&prefs),Action::Consumed));
        for (i,s) in STATIONS.iter().enumerate() {
            p.input(Key::Down, &prefs);
            for lang in [Lang::En, Lang::Cs] {
                p.set_language(lang);
                let mut snap = snapshot(&prefs);
                snap.profile = ProfileMode::Ready;
                let rows = p.rows(snap);
                assert!(rows[10].contains(s.name));
                assert!(rows[2].contains(text(lang, "NO STATIONS SELECTED")));
                assert!(rows[11].contains(text(lang, "COULD NOT SAVE SETTINGS")));
                assert_eq!(p.pointer_item(10),Some(13+i));
                assert!(matches!(p.input(Key::Activate,&prefs),Action::Stations(Change::Allowed{id,allowed:true}) if id==s.id));
            }
        }
        p.input(Key::Down,&prefs);
        assert_eq!(p.selection(),0);
    }
    fn prefs() -> AudioPrefs {
        AudioPrefs {
            on: true,
            volumes: [1.; 9],
            anc: false,
            radio_on: true,
        }
    }
    fn snapshot(prefs: &AudioPrefs) -> Snapshot<'_> {
        Snapshot {
            prefs,
            effective_on: prefs.on,
            output: Output::Ready,
            profile: ProfileMode::Disabled,
            last: None,
        }
    }
    #[test]
    fn opening_closing_and_scene_replacement_preserve_pause_ownership() {
        let mut p = Panel::default();
        assert!(!p.is_open());
        assert!(matches!(p.input(Key::Mute, &prefs()), Action::Ignored));
        for prior in [false, true] {
            assert_eq!(p.toggle(prior), Transition::Opened);
            assert!(p.is_open());
            assert_eq!(p.close(), Some(prior));
            assert_eq!(p.close(), None);
        }
        p.toggle(true);
        p.input(Key::Down, &prefs());
        p.dismiss();
        assert!(!p.is_open());
        assert_eq!(p.selection(), 0);
        assert_eq!(p.close(), None);
        assert_eq!(p.toggle(false), Transition::Opened);
        assert_eq!(
            p.toggle(true),
            Transition::Closed {
                restore_pause: false
            }
        );
    }
    #[test]
    fn keys_select_only_live_controls_and_return_canonical_preference_edits() {
        let mut p = Panel::default();
        let prefs = prefs();
        p.toggle(false);
        assert!(matches!(p.input(Key::Left, &prefs), Action::Sound(false)));
        assert!(matches!(p.input(Key::Right, &prefs), Action::Consumed));
        p.input(Key::Down, &prefs);
        assert_eq!(p.selection(), 1);
        assert!(
            matches!(p.input(Key::Left,&prefs),Action::Edit(PreferenceEdit::Volume(Bus::Engine,v)) if (v-0.95).abs()<1e-12)
        );
        assert!(
            matches!(p.input(Key::Right,&prefs),Action::Edit(PreferenceEdit::Volume(Bus::Engine,v)) if (v-1.05).abs()<1e-12)
        );
        assert!(matches!(p.input(Key::Activate, &prefs), Action::Consumed));
        for bus in [
            Bus::Tyres,
            Bus::City,
            Bus::Weather,
            Bus::Traffic,
            Bus::Horns,
        ] {
            p.input(Key::Down, &prefs);
            assert!(
                matches!(p.input(Key::Left,&prefs),Action::Edit(PreferenceEdit::Volume(b,_)) if b==bus)
            );
        }
        p.input(Key::Down, &prefs);
        assert!(matches!(
            p.input(Key::Activate, &prefs),
            Action::Edit(PreferenceEdit::Anc(true))
        ));
        for (index, bus) in [(8, Bus::Trams), (9, Bus::Bangs)] {
            p.input(Key::Down, &prefs);
            for enabled in [false, true, false] {
                p.set_radio_available(enabled);
                assert_eq!(p.selection(), index + if enabled { 2 } else { 0 });
                assert_eq!(p.volume_bus(), Some(bus));
                assert!(matches!(p.set_position(0.75, &prefs), Some(PreferenceEdit::Volume(b, v)) if b == bus && v == 1.5));
                for lang in [Lang::Cs, Lang::En] {
                    p.set_language(lang);
                    assert!(p.rows(snapshot(&prefs))[10].contains("100 %"));
                    assert_eq!(p.pointer_item(10), Some(p.selection()));
                }
            }
        }
        p.input(Key::Down, &prefs);
        assert_eq!(p.selection(), 0);
        p.input(Key::Up, &prefs);
        assert_eq!(p.selection(), 9);
        assert!(matches!(p.input(Key::Mute, &prefs), Action::Sound(false)));
    }
    #[test]
    fn cached_glyph_safe_rows_report_real_storage_and_output_results() {
        let mut p = Panel::default();
        let prefs = prefs();
        p.toggle(false);
        let s = snapshot(&prefs);
        let first = p.rows(s).as_ptr();
        assert_eq!(p.rows(s).len(), 14);
        assert!(p.rows(s)[8].contains("TRAFFIC"));
        assert!(p.rows(s)[9].contains("HORNS"));
        let revision = p.revision();
        for _ in 0..10000 {
            assert_eq!(p.rows(s).as_ptr(), first);
        }
        assert_eq!(p.revision(), revision);
        assert!(p.rows(s).iter().all(|l| {
            l.len() <= WIDTH
                && l.strip_suffix(" [<] [>]").unwrap_or(l).bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b" -/.:%".contains(&b))
        }));
        assert!(p.rows(s)[3..11].iter().all(|line| line.ends_with(" [<] [>]")));
        assert_eq!(p.rows(s)[11], "CHANGES LAST THIS SESSION");
        let failed = Receipt {
            persistence: Persistence::Failed,
            runtime: RuntimeOutcome::Parameter(audio::MixSubmit::Full),
            context: sop_app::sound::ContextRequest::None,
            host_sync_required: false,
        };
        let rows = p.rows(Snapshot {
            profile: ProfileMode::Ready,
            last: Some(failed),
            ..s
        });
        assert_eq!(rows[11], "COULD NOT SAVE SETTINGS");
        assert_eq!(rows[2], "COULD NOT APPLY SOUND CHANGE");
        let rows = p.rows(Snapshot {
            output: Output::Error,
            ..s
        });
        assert_eq!(rows[1], "COULD NOT START SOUND");
        assert!(!rows.iter().any(|l| l.contains("private")));
        assert_eq!(
            p.rows(Snapshot { output: Output::Reconnecting, ..s })[1],
            "RECONNECTING SOUND OUTPUT"
        );
        assert_eq!(
            p.rows(Snapshot {
                effective_on: false,
                ..s
            })[1],
            "SOUND MUTED FOR THIS RUN"
        );
        assert_eq!(
            p.rows(Snapshot {
                output: Output::AwaitingGesture,
                ..s
            })[1],
            "PRESS A KEY TO START SOUND"
        );
        assert_eq!(
            p.rows(Snapshot {
                output: Output::Loading,
                ..s
            })[1],
            "SOUND IS LOADING"
        );
    }
    #[test]
    fn actual_session_edits_persist_and_reload_without_a_fake_audio_backend() {
        use crate::native_audio_preferences::Session;
        use sop_app::{
            persistence::preferences::{LoadContext, ViewFlags},
            sound::SourceContextClock,
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap()
            .join(".codex-attachments")
            .join(format!(
                "audio-settings-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        let context = || LoadContext {
            lang_query: None,
            host_language: "en",
            view_flags: ViewFlags::default(),
        };
        let mut session = Session::load(Some(&root), false, context());
        let mut clock = SourceContextClock::new(session.audio().on);
        let (sound, _voice) = audio::traffic_test_support::context();
        session.attach(&sound, session.initial_mix()).unwrap();
        let clock_before = (clock.on(), clock.running());
        let mut panel = Panel::default();
        panel.toggle(false);
        panel.input(Key::Down, session.audio());
        let before = session.audio().volume(Bus::Engine);
        let Action::Edit(edit) = panel.input(Key::Right, session.audio()) else {
            panic!("expected volume edit")
        };
        let receipt = session.apply(edit, &mut clock, Some(&sound)).unwrap();
        assert_eq!(receipt.persistence, Persistence::Stored);
        assert_eq!(
            receipt.runtime,
            RuntimeOutcome::Parameter(audio::MixSubmit::Queued)
        );
        assert_eq!(receipt.context, sop_app::sound::ContextRequest::None);
        assert_eq!((clock.on(), clock.running()), clock_before);
        let rows = panel.rows(Snapshot {
            prefs: session.audio(),
            effective_on: session.effective_on(),
            output: Output::AwaitingGesture,
            profile: session.profile_mode(),
            last: Some(receipt),
        });
        assert_eq!(rows[11], "CHANGES SAVED");
        for _ in 0..4 {
            panel.input(Key::Down, session.audio());
        }
        for bus in [Bus::Traffic, Bus::Horns] {
            let Action::Edit(edit) = panel.input(Key::Left, session.audio()) else {
                panic!("volume control missing")
            };
            assert!(matches!(edit,PreferenceEdit::Volume(b,_) if b==bus));
            assert_eq!(
                session
                    .apply(edit, &mut clock, Some(&sound))
                    .unwrap()
                    .persistence,
                Persistence::Stored
            );
            panel.input(Key::Down, session.audio());
        }
        let reloaded = Session::load(Some(&root), false, context());
        assert!((reloaded.audio().volume(Bus::Engine) - (before + 0.05).min(2.)).abs() < 1e-12);
        assert_eq!(reloaded.audio().volume(Bus::Traffic), 0.95);
        assert_eq!(reloaded.audio().volume(Bus::Horns), 0.95);
        let mut transient = Session::load(None, false, context());
        let mut clock = SourceContextClock::new(transient.audio().on);
        let receipt = transient
            .apply(PreferenceEdit::Anc(true), &mut clock, None)
            .unwrap();
        assert_eq!(receipt.persistence, Persistence::Disabled);
    }
}
