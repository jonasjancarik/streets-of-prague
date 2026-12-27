//! Shared Source "First-person controls" (settings.ts walkSettings, streetView.ts
//! firstPersonOptions/lookAround): Field of view, Look sensitivity and Walking
//! camera. Rules and a structured view-model only: no storage, clock, camera or
//! input authority. The host applies an edit through the shared preference
//! store (Source setFirstPersonOptions) and reads the stored values into its own
//! eye camera and look input. "Shorter view in VR" is a VR-only Source row; no
//! Rust host draws that view yet, so it is not offered here and its stored value
//! is kept untouched by every edit.
use crate::persistence::preferences::{FirstPersonEdit, FirstPersonPrefs, Lang, Motion};
use crate::settings::{Key, Save};

pub const ITEMS: usize = 3;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Row {
    FieldOfView,
    LookSensitivity,
    WalkingCamera,
}
pub const ORDER: [Row; ITEMS] = [Row::FieldOfView, Row::LookSensitivity, Row::WalkingCamera];
/// settings.ts `ranges`: low, high, step.
pub const FOV: [f64; 3] = [45., 80., 1.];
pub const SENSITIVITY: [f64; 3] = [25., 200., 5.];
/// Source select order (settings.ts `motions`).
pub const MOTIONS: [Motion; 3] = [Motion::Device, Motion::Gentle, Motion::Steady];

/// What the two Source sliders show: the stored value snapped to the slider's
/// range and step, as an `<input type=range>` presents it.
pub fn displayed(prefs: &FirstPersonPrefs) -> (u8, u8) {
    (
        sop_core::money::js_round(prefs.fov.clamp(FOV[0], FOV[1])) as u8,
        (sop_core::money::js_round(prefs.sensitivity.clamp(SENSITIVITY[0], SENSITIVITY[1]) / 5.)
            * 5.) as u8,
    )
}

/// streetView.ts lookAround: on foot in first person a look turns by
/// sensitivity/100; any other view, a seat or a ride turns at 1.
pub fn look_scale(prefs: &FirstPersonPrefs, eye_on_foot: bool) -> f64 {
    if eye_on_foot {
        prefs.sensitivity / 100.
    } else {
        1.
    }
}

/// Source main.ts eye lens: on foot in first person the Field of view, else
/// the host's own lens.
pub fn fov(prefs: &FirstPersonPrefs, eye_on_foot: bool, other: f64) -> f64 {
    if eye_on_foot { prefs.fov } else { other }
}

/// One control step. Sliders move by their step and stop at their ends; the
/// select stops at its first/last option on the arrows and Enter cycles it.
/// None when nothing would change (no redundant Source write).
pub fn step(row: Row, key: Key, prefs: &FirstPersonPrefs) -> Option<FirstPersonEdit> {
    let (fov, sensitivity) = displayed(prefs);
    match (row, key) {
        (_, Key::Up | Key::Down) => None,
        (Row::WalkingCamera, _) => {
            let at = MOTIONS.iter().position(|m| *m == prefs.motion).unwrap_or(0);
            let next = match key {
                Key::Activate => (at + 1) % MOTIONS.len(),
                Key::Left => at.saturating_sub(1),
                _ => (at + 1).min(MOTIONS.len() - 1),
            };
            (next != at).then_some(FirstPersonEdit {
                motion: Some(MOTIONS[next]),
                ..Default::default()
            })
        }
        (_, Key::Activate) => None,
        (Row::FieldOfView, _) => {
            let value = (f64::from(fov) + if key == Key::Left { -FOV[2] } else { FOV[2] })
                .clamp(FOV[0], FOV[1]);
            (value != prefs.fov).then_some(FirstPersonEdit {
                fov: Some(value),
                ..Default::default()
            })
        }
        (Row::LookSensitivity, _) => {
            let delta = if key == Key::Left {
                -SENSITIVITY[2]
            } else {
                SENSITIVITY[2]
            };
            let value = (f64::from(sensitivity) + delta).clamp(SENSITIVITY[0], SENSITIVITY[1]);
            (value != prefs.sensitivity).then_some(FirstPersonEdit {
                sensitivity: Some(value),
                ..Default::default()
            })
        }
    }
}

/// A control's own value, as Source's slider `oninput` (Number(slider.value))
/// and select `onchange` pass it on. A non-number or unknown option is refused;
/// range/rounding stay setFirstPersonOptions' (the shared preference edit).
pub fn set(row: Row, value: &str, prefs: &FirstPersonPrefs) -> Option<FirstPersonEdit> {
    let number = || value.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    let edit = match row {
        Row::FieldOfView => FirstPersonEdit {
            fov: Some(number()?),
            ..Default::default()
        },
        Row::LookSensitivity => FirstPersonEdit {
            sensitivity: Some(number()?),
            ..Default::default()
        },
        Row::WalkingCamera => FirstPersonEdit {
            motion: Some(Motion::parse(value)?),
            ..Default::default()
        },
    };
    let next = prefs.applied(edit);
    (next.fov != prefs.fov || next.sensitivity != prefs.sensitivity || next.motion != prefs.motion)
        .then_some(edit)
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Choice {
    pub id: &'static str,
    pub label: &'static str,
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(tag = "kind")]
pub enum Control {
    /// Source `<input type=range>`; `value` is what the slider shows.
    Range {
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        unit: &'static str,
    },
    /// Source `<select>`; `value` is the chosen option id.
    Select {
        value: &'static str,
        options: [Choice; 3],
    },
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Item {
    pub row: Row,
    pub label: &'static str,
    pub selected: bool,
    pub control: Control,
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Items {
    pub page: &'static str,
    pub title: [&'static str; 2],
    pub rows: [Item; ITEMS],
    /// Where these apply (Source shows the group only for First person).
    pub scope: &'static str,
    /// What "Use device setting" resolves to on this platform, when chosen.
    pub device: Option<&'static str>,
    pub message: &'static str,
    pub hints: [&'static str; 2],
}

/// The nested page's selection; the host's Settings panel keeps the pause.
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
    /// Opens on Field of view, as the Source group lists it first.
    pub fn open(&mut self) {
        self.open = true;
        self.selected = 0;
    }
    /// Escape/B/Back; returns whether it was open.
    pub fn close(&mut self) -> bool {
        std::mem::replace(&mut self.open, false)
    }
    /// Pointer/touch: a row's control was used or tapped.
    pub fn focus(&mut self, row: Row) -> bool {
        let at = ORDER.iter().position(|r| *r == row).unwrap() as u8;
        if !self.open || self.selected == at {
            return false;
        }
        self.selected = at;
        true
    }
    pub fn input(&mut self, key: Key, prefs: &FirstPersonPrefs) -> Option<FirstPersonEdit> {
        if !self.open {
            return None;
        }
        let n = ITEMS as u8;
        match key {
            Key::Down => self.selected = (self.selected + 1) % n,
            Key::Up => self.selected = (self.selected + n - 1) % n,
            _ => return step(self.selected(), key, prefs),
        }
        None
    }
    pub fn items(
        &self,
        prefs: &FirstPersonPrefs,
        reduced_motion: Option<bool>,
        save: Save,
    ) -> Items {
        let t = |en| text(self.lang, en);
        let (fov, sensitivity) = displayed(prefs);
        let options = [
            ("device", "Use device setting"),
            ("gentle", "Gentle movement"),
            ("steady", "Keep steady"),
        ]
        .map(|(id, label)| Choice {
            id,
            label: t(label),
        });
        let control = |row| match row {
            Row::FieldOfView => Control::Range {
                value: f64::from(fov),
                min: FOV[0],
                max: FOV[1],
                step: FOV[2],
                unit: "°",
            },
            Row::LookSensitivity => Control::Range {
                value: f64::from(sensitivity),
                min: SENSITIVITY[0],
                max: SENSITIVITY[1],
                step: SENSITIVITY[2],
                unit: "%",
            },
            Row::WalkingCamera => Control::Select {
                value: prefs.motion.as_str(),
                options,
            },
        };
        Items {
            page: "FirstPerson",
            title: [t("SETTINGS - GAME PAUSED"), t("First-person controls")],
            rows: std::array::from_fn(|i| {
                let row = ORDER[i];
                Item {
                    row,
                    label: t(match row {
                        Row::FieldOfView => "Field of view",
                        Row::LookSensitivity => "Look sensitivity",
                        Row::WalkingCamera => "Walking camera",
                    }),
                    selected: self.open && i == usize::from(self.selected),
                    control: control(row),
                }
            }),
            scope: t("ON FOOT - FIRST PERSON VIEW ONLY"),
            device: (prefs.motion == Motion::Device).then(|| {
                t(match reduced_motion {
                    Some(true) => "DEVICE ASKS FOR LESS MOTION - KEPT STEADY",
                    Some(false) => "DEVICE ALLOWS MOTION - GENTLE MOVEMENT",
                    None => "NO DEVICE SETTING FOUND - GENTLE MOVEMENT",
                })
            }),
            message: t(match save {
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

/// Source cs.ts for the Source labels; the native first-person panel's own
/// Czech for its status lines; everything else as the Settings rows have it.
pub fn text(lang: Lang, en: &'static str) -> &'static str {
    if lang == Lang::En {
        return en;
    }
    match en {
        "SETTINGS SAVE AUTOMATICALLY" => "Nastavení se ukládá automaticky",
        "CHANGES SAVED" => "Změny uloženy",
        "CHANGES LAST THIS SESSION" => "Změny platí do ukončení hry",
        "COULD NOT SAVE SETTINGS" => "Nastavení se nepodařilo uložit",
        "ENTER CHOOSE - ESC BACK" => "ENTER POTVRDIT - ESC ZPĚT",
        "UP DOWN SELECT - LEFT RIGHT CHANGE" => "NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA",
        "First-person controls" => "Ovládání z první osoby",
        "Field of view" => "Zorné pole",
        "Look sensitivity" => "Citlivost rozhlížení",
        "Walking camera" => "Kamera při chůzi",
        "Use device setting" => "Podle nastavení zařízení",
        "Gentle movement" => "Mírné pohupování",
        "Keep steady" => "Bez pohupování",
        "ON FOOT - FIRST PERSON VIEW ONLY" => "JEN PĚŠKY V POHLEDU Z PRVNÍ OSOBY",
        "DEVICE ASKS FOR LESS MOTION - KEPT STEADY" => "Zařízení žádá méně pohybu - bez pohupování",
        "DEVICE ALLOWS MOTION - GENTLE MOVEMENT" => "Zařízení pohyb povoluje - mírné pohupování",
        "NO DEVICE SETTING FOUND - GENTLE MOVEMENT" => {
            "Nastavení zařízení nezjištěno - mírné pohupování"
        }
        _ => crate::settings::text(lang, en),
    }
}

#[cfg(test)]
#[path = "first_person/tests.rs"]
mod tests;
