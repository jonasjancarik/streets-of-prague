//! Source dev.ts mist controls. Geometry changes invalidate the bank cache.
//! Density, haze and drift only affect current frame uniforms.
use crate::{App, native_audio_preferences::Persistence};
use sop_app::persistence::preferences::Lang;
use sop_render::local_mist::{Mode, Sheets, Volume};
use sop_world::local_mist::Banks;
use winit::keyboard::KeyCode;
type Slider = (&'static str, &'static str, &'static str, f64, f64, f64, f64);
const SLIDERS: [Slider; 25] = [
    (
        "most",
        "Thickness",
        "Hustota",
        0.,
        0.6,
        0.01,
        Sheets::SOURCE.most,
    ),
    (
        "from",
        "Clear air between banks",
        "Mezery mezi p\u{e1}sy",
        0.2,
        1.,
        0.01,
        Sheets::SOURCE.from,
    ),
    (
        "soft",
        "Soft edges",
        "M\u{11b}kkost okraj\u{16f}",
        0.01,
        0.6,
        0.01,
        Sheets::SOURCE.soft,
    ),
    ("haze", "Haze everywhere", "Opar", 0., 0.6, 0.01, 0.06),
    (
        "bankSize",
        "Bank size",
        "Velikost p\u{e1}s\u{16f}",
        40.,
        800.,
        10.,
        Sheets::SOURCE.bank_size,
    ),
    (
        "wispSize",
        "Wisp size",
        "Velikost pruh\u{16f}",
        8.,
        150.,
        1.,
        Sheets::SOURCE.wisp_size,
    ),
    (
        "fineSize",
        "Fine detail size",
        "Jemn\u{e9} detaily",
        3.,
        50.,
        1.,
        Sheets::SOURCE.fine_size,
    ),
    (
        "bankShare",
        "Banks stand out",
        "V\u{fd}raznost p\u{e1}s\u{16f}",
        0.,
        1.2,
        0.01,
        Sheets::SOURCE.bank_share,
    ),
    (
        "wispShare",
        "Wisps stand out",
        "V\u{fd}raznost pruh\u{16f}",
        0.,
        1.2,
        0.01,
        Sheets::SOURCE.wisp_share,
    ),
    (
        "low",
        "Lowest sheet",
        "Nejni\u{17e}\u{161}\u{ed} vrstva",
        0.,
        5.,
        0.1,
        Sheets::SOURCE.low,
    ),
    (
        "high",
        "Top of the mist",
        "Horn\u{ed} okraj mlhy",
        2.,
        40.,
        0.5,
        Sheets::SOURCE.high,
    ),
    (
        "thin",
        "Thinner towards the top",
        "\u{158}\u{ed}dnut\u{ed} s v\u{fd}\u{161}kou",
        0.,
        0.8,
        0.01,
        Sheets::SOURCE.thin,
    ),
    (
        "sheets",
        "Sheets",
        "Po\u{10d}et vrstev",
        2.,
        14.,
        1.,
        Sheets::SOURCE.sheets,
    ),
    (
        "speed",
        "Drift speed",
        "Rychlost pohybu",
        0.,
        8.,
        0.1,
        Sheets::SOURCE.speed,
    ),
    (
        "density",
        "Thickness",
        "Hustota",
        0.,
        1.5,
        0.01,
        Volume::SOURCE.density,
    ),
    (
        "river",
        "More mist over water",
        "Mlha nad vodou",
        0.,
        1.,
        0.05,
        Banks::SOURCE.river,
    ),
    (
        "width",
        "Bank width",
        "\u{160}\u{ed}\u{159}ka p\u{e1}su",
        8.,
        100.,
        1.,
        Banks::SOURCE.width,
    ),
    (
        "length",
        "Bank length",
        "D\u{e9}lka p\u{e1}su",
        8.,
        100.,
        1.,
        Banks::SOURCE.length,
    ),
    (
        "spacing",
        "Distance between banks",
        "Rozestup p\u{e1}s\u{16f}",
        24.,
        160.,
        1.,
        Banks::SOURCE.spacing,
    ),
    (
        "low",
        "Bottom above ground",
        "Spodn\u{ed} okraj",
        0.,
        3.,
        0.05,
        Banks::SOURCE.low,
    ),
    (
        "high",
        "Top above ground",
        "Horn\u{ed} okraj",
        0.5,
        8.,
        0.1,
        Banks::SOURCE.high,
    ),
    (
        "edge",
        "Soft edges",
        "M\u{11b}kkost okraj\u{16f}",
        0.05,
        0.8,
        0.01,
        Volume::SOURCE.edge,
    ),
    (
        "noiseSize",
        "Wisp size",
        "Velikost pruh\u{16f}",
        2.,
        30.,
        0.5,
        Volume::SOURCE.noise_size,
    ),
    (
        "speed",
        "Drift speed",
        "Rychlost pohybu",
        0.,
        3.,
        0.05,
        Volume::SOURCE.speed,
    ),
    (
        "steps",
        "Detail along the view",
        "Po\u{10d}et vzork\u{16f}",
        8.,
        16.,
        1.,
        Volume::SOURCE.steps,
    ),
];
const HAZE: usize = 3;
const VOLUME: usize = 14;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Mist {
    pub(super) mode: Mode,
    values: [f64; 25],
    // Zero selects the mode, positive numbers select a slider.
    selected: Option<usize>,
}
impl Default for Mist {
    fn default() -> Self {
        Self {
            mode: Mode::Sheets,
            values: SLIDERS.map(|s| s.6),
            selected: None,
        }
    }
}
impl Mist {
    pub(super) fn load(saved: Option<&str>, requested: Option<Mode>) -> Self {
        let mut m = Self::default();
        if let Some(data) = saved.and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()) {
            m.mode = data["mode"]
                .as_str()
                .and_then(|s| s.parse().ok())
                .unwrap_or_default();
            for (i, &(key, _, _, min, max, _, _)) in SLIDERS.iter().enumerate() {
                let source = if i < VOLUME { &data } else { &data["volume"] };
                if let Some(v) = source[key].as_f64().filter(|v| v.is_finite()) {
                    m.values[i] = v.clamp(min, max);
                }
            }
        }
        if let Some(mode) = requested {
            m.mode = mode;
        }
        m
    }
    fn saved(&self) -> String {
        let mut data = serde_json::json!({"mode":self.mode.to_string(),"volume":{}});
        for (i, s) in SLIDERS.iter().enumerate() {
            let target = if i < VOLUME {
                &mut data
            } else {
                &mut data["volume"]
            };
            target[s.0] = self.values[i].into();
        }
        data.to_string()
    }
    pub(super) fn haze(&self) -> f64 {
        self.values[HAZE]
    }
    pub(super) fn sheets(&self) -> Sheets {
        Sheets {
            most: self.values[0],
            from: self.values[1],
            soft: self.values[2],
            bank_size: self.values[4],
            wisp_size: self.values[5],
            fine_size: self.values[6],
            bank_share: self.values[7],
            wisp_share: self.values[8],
            low: self.values[9],
            high: self.values[10],
            thin: self.values[11],
            sheets: self.values[12],
            speed: self.values[13],
        }
    }
    pub(super) fn volume(&self) -> Volume {
        Volume {
            density: self.values[14],
            edge: self.values[21],
            noise_size: self.values[22],
            speed: self.values[23],
            steps: self.values[24],
        }
    }
    pub(super) fn banks(&self) -> Banks {
        Banks {
            river: self.values[15],
            width: self.values[16],
            length: self.values[17],
            spacing: self.values[18],
            low: self.values[19],
            high: self.values[20],
        }
    }
    fn edit(&mut self, key: KeyCode, shift: bool) -> bool {
        if key == KeyCode::F4 {
            self.selected = None;
            return false;
        }
        if key == KeyCode::Backquote {
            self.selected = Some(self.selected.map_or(0, |current| {
                (current..SLIDERS.len())
                    .find(|&i| i == HAZE || (i < VOLUME) == (self.mode == Mode::Sheets))
                    .map_or(0, |i| i + 1)
            }));
            return true;
        }
        let Some(n) = self.selected else {
            return false;
        };
        match key {
            KeyCode::Backslash if shift => {
                *self = Self::default();
                self.selected = Some(0);
            }
            KeyCode::Backslash if n == 0 => self.mode = Mode::Sheets,
            KeyCode::Backslash => self.values[n - 1] = SLIDERS[n - 1].6,
            KeyCode::BracketLeft | KeyCode::BracketRight if n == 0 => {
                self.mode = if key == KeyCode::BracketRight {
                    Mode::Volume
                } else {
                    Mode::Sheets
                }
            }
            KeyCode::BracketLeft | KeyCode::BracketRight => {
                let (_, _, _, min, max, step, _) = SLIDERS[n - 1];
                let delta = if key == KeyCode::BracketRight {
                    step
                } else {
                    -step
                };
                self.values[n - 1] =
                    (((self.values[n - 1] + delta) * 100.).round() / 100.).clamp(min, max);
            }
            _ => return false,
        }
        true
    }
    fn label(&self, cs: bool) -> String {
        let mode = match (self.mode, cs) {
            (Mode::Sheets, false) => "Layered banks",
            (Mode::Sheets, true) => "Vrstvy mlhy",
            (Mode::Volume, false) => "Local volumes",
            (Mode::Volume, true) => "M\u{ed}stn\u{ed} mlha",
        };
        if let Some(n) = self.selected.and_then(|n| n.checked_sub(1)) {
            let s = SLIDERS[n];
            format!(
                "{mode}  {}  {:.2}   [ ]   \\",
                if cs { s.2 } else { s.1 },
                self.values[n]
            )
        } else {
            format!("{mode}   [ ]   \\")
        }
    }
}
impl App {
    pub(super) fn mist_key(&mut self, key: KeyCode) -> bool {
        let before = self.mist_tune;
        if self.game.paused || !self.mist_tune.edit(key, self.desktop.shift_held()) {
            return false;
        }
        let cs = self.pause_menu.status().language == Lang::Cs;
        let mut note = self.mist_tune.label(cs);
        if self.mist_tune.values != before.values || self.mist_tune.mode != before.mode {
            let receipt = self
                .audio_preferences
                .save_mist_controls(&self.mist_tune.saved());
            if matches!(receipt, Persistence::Disabled | Persistence::Failed) {
                note.push_str(if cs { "  neulo\u{17e}eno" } else { "  unsaved" });
            }
            self.settings_receipt = Some(receipt);
        }
        self.ticket_notice.show(&note);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        true
    }
}
#[test]
fn nested_mist_profile_and_visible_rows() {
    let mut m = Mist::load(
        Some(r#"{"mode":"volume","haze":0.9,"low":1,"volume":{"low":2,"spacing":176,"steps":4}}"#),
        None,
    );
    assert_eq!(m.haze(), 0.6);
    assert_eq!(m.sheets().low, 1.);
    assert_eq!(m.banks().low, 2.);
    assert_eq!(m.banks().spacing, 160.);
    assert_eq!(m.volume().steps, 8.);
    assert_eq!(
        Mist::load(Some(&m.saved()), Some(Mode::Sheets)).mode,
        Mode::Sheets
    );
    for i in [0, HAZE + 1, VOLUME + 1] {
        m.edit(KeyCode::Backquote, false);
        assert_eq!(m.selected, Some(i));
    }
    m.edit(KeyCode::Backslash, true);
    assert_eq!(m.banks(), Banks::SOURCE);
    assert_eq!(m.mode, Mode::Sheets);
}
