//! Shared Source Settings > Sound (settings.ts `panels.sound`): Sound, Car
//! radio, Noise cancelling and the Mixer, one slider per Source bus from 0 to
//! 200 % in steps of 5. Rules and a structured view-model only: no storage,
//! audio context, output or input authority. The host applies each returned
//! edit through the shared preference store (Source Sound.toggle, setRadio,
//! setAnc, setVolume) and then its own output graph.
//!
//! A row the host cannot apply stays visible and read-only with its stored
//! value (Car radio without a radio owner). A mixer group the host has no
//! producer for keeps a working slider, because Source stores and applies the
//! bus volume whether or not anything plays on it; its note says so.
use crate::persistence::preferences::{AudioPrefs, BUSES, Bus, Lang, PreferenceEdit};
use crate::settings::{Key, Save, on_off};

pub const ITEMS: usize = 3 + BUSES.len();
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Row {
    Sound,
    CarRadio,
    NoiseCancelling,
    Mix(Bus),
}
/// settings.ts order: Sound, Car radio, Noise cancelling, then the Mixer in
/// Source BUSES order.
pub const ORDER: [Row; ITEMS] = [
    Row::Sound,
    Row::CarRadio,
    Row::NoiseCancelling,
    Row::Mix(Bus::Engine),
    Row::Mix(Bus::Tyres),
    Row::Mix(Bus::Traffic),
    Row::Mix(Bus::Horns),
    Row::Mix(Bus::Trams),
    Row::Mix(Bus::City),
    Row::Mix(Bus::Weather),
    Row::Mix(Bus::Radio),
    Row::Mix(Bus::Bangs),
];
/// settings.ts mixer slider: min 0, max 200, step 5 (percent).
pub const MIX: [f64; 3] = [0., 200., 5.];
impl Row {
    /// Stable control id for the page (`sound`, `radio`, `anc`, `mix.<bus>`).
    pub fn id(self) -> &'static str {
        match self {
            Self::Sound => "sound",
            Self::CarRadio => "radio",
            Self::NoiseCancelling => "anc",
            Self::Mix(b) => match b {
                Bus::Engine => "mix.engine",
                Bus::Tyres => "mix.tyres",
                Bus::Traffic => "mix.traffic",
                Bus::Horns => "mix.horns",
                Bus::Trams => "mix.trams",
                Bus::City => "mix.city",
                Bus::Weather => "mix.weather",
                Bus::Radio => "mix.radio",
                Bus::Bangs => "mix.bangs",
            },
        }
    }
    pub fn parse(id: &str) -> Option<Self> {
        ORDER.into_iter().find(|r| r.id() == id)
    }
    /// settings.ts labels; MIX for the mixer groups.
    fn label(self) -> &'static str {
        match self {
            Self::Sound => "Sound",
            Self::CarRadio => "Car radio",
            Self::NoiseCancelling => "Noise cancelling",
            Self::Mix(b) => match b {
                Bus::Engine => "Engine",
                Bus::Tyres => "Tyres",
                Bus::Traffic => "Traffic around you",
                Bus::Horns => "Horns and sirens",
                Bus::Trams => "Trams",
                Bus::City => "City and birds",
                Bus::Weather => "Rain and wind",
                Bus::Radio => "Car radio",
                Bus::Bangs => "Bangs",
            },
        }
    }
}

/// What the slider shows: Source assigns Math.round(volume * 100) to its
/// step-5 range, which snaps to the nearest step (the native panel's rule).
pub fn slider_percent(volume: f64) -> u8 {
    let percent = sop_core::money::js_round(volume.clamp(0., 2.) * 100.);
    (sop_core::money::js_round(percent / 5.) * 5.).clamp(0., 200.) as u8
}

/// What this host can apply and actually sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Supports {
    /// A live car radio owner reads the Car radio choice.
    pub radio: bool,
    /// Per Source bus (BUSES order): the host has an actual producer on it.
    pub fed: [bool; 9],
}
/// Whether the host's sound output can play (native Sound settings Output).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Output {
    /// The context and the shared graph are prepared.
    Ready,
    /// The browser starts sound only after a key press, click or tap.
    AwaitingGesture,
    /// The context runs; recordings or the shared graph are still preparing.
    Loading,
    /// The context could not start, or the shared graph was refused.
    Error,
}
#[derive(Clone, Copy, Debug)]
pub struct Snapshot<'a> {
    pub prefs: &'a AudioPrefs,
    pub output: Output,
    pub supports: Supports,
    pub save: Save,
}

/// One control step, as the Source chips and slider take keys. On/off rows
/// follow the Settings chips (Left On, Right Off, Enter flips); sliders move
/// by 5 % from what they show and stop at the ends. None when nothing would
/// change (no redundant Source write) or the row is read-only here.
pub fn step(row: Row, key: Key, prefs: &AudioPrefs, supports: Supports) -> Option<PreferenceEdit> {
    let dir: i8 = match key {
        Key::Up | Key::Down => return None,
        Key::Left => -1,
        Key::Right => 1,
        Key::Activate => 0,
    };
    match row {
        Row::Sound => on_off(prefs.on, dir).map(|_| PreferenceEdit::ToggleSound),
        Row::CarRadio if supports.radio => on_off(prefs.radio_on, dir).map(PreferenceEdit::Radio),
        Row::CarRadio => None,
        Row::NoiseCancelling => on_off(prefs.anc, dir).map(PreferenceEdit::Anc),
        Row::Mix(_) if dir == 0 => None,
        Row::Mix(bus) => {
            let old = slider_percent(prefs.volume(bus));
            let next = (i16::from(old) + i16::from(dir) * MIX[2] as i16).clamp(0, 200) as u8;
            (next != old).then_some(PreferenceEdit::Volume(bus, f64::from(next) / 100.))
        }
    }
}

/// A control's own value, as Source's chip `onclick` and slider `oninput`
/// (Number(slider.value) / 100) pass it on. A non-number or unknown value is
/// refused; clamping stays the shared preference edit's.
pub fn set(
    row: Row,
    value: &str,
    prefs: &AudioPrefs,
    supports: Supports,
) -> Option<PreferenceEdit> {
    let toggle = || match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    };
    match row {
        Row::Sound => (toggle()? != prefs.on).then_some(PreferenceEdit::ToggleSound),
        Row::CarRadio if supports.radio => {
            let on = toggle()?;
            (on != prefs.radio_on).then_some(PreferenceEdit::Radio(on))
        }
        Row::CarRadio => None,
        Row::NoiseCancelling => {
            let on = toggle()?;
            (on != prefs.anc).then_some(PreferenceEdit::Anc(on))
        }
        Row::Mix(bus) => {
            let percent = value.trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
            let n = percent / 100.;
            let stored = if n == 0. { 0. } else { n.clamp(0., 2.) };
            (stored != prefs.volume(bus)).then_some(PreferenceEdit::Volume(bus, n))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(tag = "kind")]
pub enum Control {
    /// Source onOff chips.
    Toggle {
        value: bool,
        on: &'static str,
        off: &'static str,
    },
    /// Source mixer `<input type=range>`; `value` is what the slider shows.
    Range {
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        unit: &'static str,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Item {
    pub row: Row,
    pub id: &'static str,
    pub label: &'static str,
    pub selected: bool,
    pub editable: bool,
    pub control: Control,
    /// Why a row is read-only, or that nothing plays on a mixer group here.
    pub note: Option<&'static str>,
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Items {
    pub page: &'static str,
    pub title: [&'static str; 2],
    pub rows: [Item; ITEMS],
    /// settings.ts mixer heading.
    pub mixer: &'static str,
    /// The output line: off, waiting for a gesture, loading, ready or failed.
    pub status: &'static str,
    pub retry: Option<&'static str>,
    pub message: &'static str,
    pub hints: [&'static str; 2],
}

/// The Sound page's selection; the host's Settings panel keeps the pause.
pub struct Panel {
    lang: Lang,
    open: bool,
    selected: u8,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            lang: Lang::En,
            open: false,
            selected: 0,
        }
    }
}
impl Panel {
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn selected(&self) -> Row {
        ORDER[usize::from(self.selected)]
    }
    pub fn set_language(&mut self, lang: Lang) {
        self.lang = lang;
    }
    /// Opens on Sound, the first row Source lists.
    pub fn open(&mut self) {
        self.open = true;
        self.selected = 0;
    }
    /// Returns whether it was open.
    pub fn close(&mut self) -> bool {
        std::mem::replace(&mut self.open, false)
    }
    /// Pointer/touch: a row's control was used or tapped.
    pub fn focus(&mut self, row: Row) -> bool {
        let Some(at) = ORDER.iter().position(|r| *r == row) else {
            return false;
        };
        if !self.open || usize::from(self.selected) == at {
            return false;
        }
        self.selected = at as u8;
        true
    }
    pub fn input(
        &mut self,
        key: Key,
        prefs: &AudioPrefs,
        supports: Supports,
    ) -> Option<PreferenceEdit> {
        if !self.open {
            return None;
        }
        let n = ITEMS as u8;
        match key {
            Key::Down => self.selected = (self.selected + 1) % n,
            Key::Up => self.selected = (self.selected + n - 1) % n,
            _ => return step(self.selected(), key, prefs, supports),
        }
        None
    }
    pub fn items(&self, s: Snapshot<'_>) -> Items {
        let t = |en| text(self.lang, en);
        let p = s.prefs;
        let toggle = |value| Control::Toggle {
            value,
            on: t("On"),
            off: t("Off"),
        };
        Items {
            page: "Sound",
            title: [t("SETTINGS - GAME PAUSED"), t("Sound")],
            rows: std::array::from_fn(|i| {
                let row = ORDER[i];
                let (control, editable, note) = match row {
                    Row::Sound => (toggle(p.on), true, None),
                    Row::CarRadio => (
                        toggle(p.radio_on),
                        s.supports.radio,
                        (!s.supports.radio)
                            .then(|| t("NO CAR RADIO HERE YET - STORED CHOICE KEPT")),
                    ),
                    Row::NoiseCancelling => (toggle(p.anc), true, None),
                    Row::Mix(bus) => (
                        Control::Range {
                            value: f64::from(slider_percent(p.volume(bus))),
                            min: MIX[0],
                            max: MIX[1],
                            step: MIX[2],
                            unit: "%",
                        },
                        true,
                        (!s.supports.fed[bus as usize])
                            .then(|| t("NOTHING PLAYS IN THIS GROUP HERE YET")),
                    ),
                };
                Item {
                    row,
                    id: row.id(),
                    label: t(row.label()),
                    selected: self.open && i == usize::from(self.selected),
                    editable,
                    control,
                    note,
                }
            }),
            mixer: t("Mixer"),
            status: t(match s.output {
                Output::Error => "COULD NOT START SOUND",
                _ if !p.on => "SOUND OFF",
                Output::Ready => "SOUND OUTPUT READY",
                Output::AwaitingGesture => "PRESS A KEY OR TAP TO START SOUND",
                Output::Loading => "SOUND IS LOADING",
            }),
            retry: (s.output == Output::Error).then(|| t("TURN SOUND ON AND PRESS A KEY TO RETRY")),
            message: t(match s.save {
                Save::Automatic => "SETTINGS SAVE AUTOMATICALLY",
                Save::Stored => "CHANGES SAVED",
                Save::SessionOnly => "CHANGES LAST THIS SESSION",
                Save::Failed => "COULD NOT SAVE SETTINGS",
            }),
            hints: [
                t("UP DOWN SELECT - LEFT RIGHT CHANGE"),
                t("ENTER CHOOSE - ESC BACK"),
            ],
        }
    }
}

/// Source cs.ts for the Source labels; the native Sound panel's Czech for its
/// status lines; everything else as the Settings rows have it.
pub fn text(lang: Lang, en: &'static str) -> &'static str {
    if lang == Lang::En {
        return en;
    }
    match en {
        "Sound" => "Zvuk",
        "Car radio" => "Rádio v autě",
        "Noise cancelling" => "Potlačení hluku",
        "Mixer" => "Hlasitost zvuků",
        "Engine" => "Motor",
        "Tyres" => "Pneumatiky",
        "Traffic around you" => "Doprava kolem vás",
        "Horns and sirens" => "Klaksony a sirény",
        "Trams" => "Tramvaje",
        "City and birds" => "Město a ptáci",
        "Rain and wind" => "Déšť a vítr",
        "Bangs" => "Výstřely, výbuchy a nárazy",
        "COULD NOT START SOUND" => "Zvuk se nepodařilo spustit",
        "SOUND OFF" => "Zvuk vypnutý",
        "SOUND OUTPUT READY" => "Zvuk je připravený",
        "PRESS A KEY OR TAP TO START SOUND" => "Stiskni klávesu nebo klepni pro spuštění zvuku",
        "SOUND IS LOADING" => "Zvuk se načítá",
        "TURN SOUND ON AND PRESS A KEY TO RETRY" => "Zapni zvuk a stiskni klávesu pro další pokus",
        "NO CAR RADIO HERE YET - STORED CHOICE KEPT" => {
            "Rádio v autě tu zatím není - uložená volba zůstává"
        }
        "NOTHING PLAYS IN THIS GROUP HERE YET" => "V této skupině tu zatím nic nehraje",
        "CHANGES SAVED" => "Změny uloženy",
        "CHANGES LAST THIS SESSION" => "Změny platí jen pro tuto hru",
        "COULD NOT SAVE SETTINGS" => "Nastavení se nepodařilo uložit",
        _ => crate::settings::text(lang, en),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn prefs() -> AudioPrefs {
        AudioPrefs {
            on: true,
            volumes: [1.; 9],
            anc: false,
            radio_on: true,
        }
    }
    const NONE: Supports = Supports {
        radio: false,
        fed: [true, true, false, false, false, true, true, false, true],
    };
    #[test]
    fn source_rows_steps_and_gates() {
        let mut p = prefs();
        assert_eq!(ORDER.len(), 12);
        assert!(ORDER.iter().all(|r| Row::parse(r.id()) == Some(*r)));
        // Switches: Left off, Right on, Enter flips; no redundant write.
        assert!(step(Row::Sound, Key::Right, &p, NONE).is_none());
        assert!(matches!(
            step(Row::Sound, Key::Left, &p, NONE),
            Some(PreferenceEdit::ToggleSound)
        ));
        assert!(matches!(
            step(Row::NoiseCancelling, Key::Activate, &p, NONE),
            Some(PreferenceEdit::Anc(true))
        ));
        // No radio owner: read-only, the stored intent is never written.
        assert!(step(Row::CarRadio, Key::Activate, &p, NONE).is_none());
        assert!(set(Row::CarRadio, "off", &p, NONE).is_none());
        // Sliders snap to what they show and stop at the ends.
        p.volumes[Bus::City as usize] = 0.33;
        assert_eq!(slider_percent(0.33), 35);
        assert!(
            matches!(step(Row::Mix(Bus::City), Key::Right, &p, NONE), Some(PreferenceEdit::Volume(Bus::City, v)) if v == 0.4)
        );
        p.volumes[Bus::City as usize] = 2.;
        assert!(step(Row::Mix(Bus::City), Key::Right, &p, NONE).is_none());
        assert!(step(Row::Mix(Bus::City), Key::Activate, &p, NONE).is_none());
        assert!(
            matches!(set(Row::Mix(Bus::Weather), "55", &p, NONE), Some(PreferenceEdit::Volume(Bus::Weather, v)) if v == 0.55)
        );
        assert!(set(Row::Mix(Bus::Weather), "100", &p, NONE).is_none());
        assert!(set(Row::Mix(Bus::Weather), "loud", &p, NONE).is_none());
        let mut panel = Panel::default();
        assert!(panel.input(Key::Down, &p, NONE).is_none());
        panel.open();
        for _ in 0..ITEMS {
            panel.input(Key::Up, &p, NONE);
        }
        assert_eq!(panel.selected(), Row::Sound);
        assert!(panel.focus(Row::Mix(Bus::Bangs)) && panel.selected() == Row::Mix(Bus::Bangs));
        let items = panel.items(Snapshot {
            prefs: &p,
            output: Output::AwaitingGesture,
            supports: NONE,
            save: Save::Automatic,
        });
        assert_eq!(items.status, "PRESS A KEY OR TAP TO START SOUND");
        assert!(!items.rows[1].editable && items.rows[1].note.is_some());
        assert!(items.rows[5].note.is_some() && items.rows[3].note.is_none());
        assert!(items.rows[11].selected);
        panel.set_language(Lang::Cs);
        let cs = panel.items(Snapshot {
            prefs: &p,
            output: Output::Error,
            supports: NONE,
            save: Save::Stored,
        });
        assert_eq!(cs.rows[8].label, "Město a ptáci");
        assert_eq!(cs.status, "Zvuk se nepodařilo spustit");
        assert!(cs.retry.is_some());
    }
}
