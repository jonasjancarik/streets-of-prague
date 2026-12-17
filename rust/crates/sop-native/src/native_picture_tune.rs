//! src/dev.ts PICTURE_SLIDERS. The explicit developer launch owns the keys.
//! The live picture changes without switching tier or allocating another pass.
use crate::{App, native_audio_preferences::Persistence, native_post_main::PostState};
use sop_app::persistence::preferences::Lang;
use sop_render::lighting::GradeTune;
use winit::keyboard::KeyCode;

const BASE: [f64; 8] = [1., 1., 1., 0., 4., 1., 0., 0.];
const KEYS: [&str; 8] = ["exposure", "look", "sat", "contrast", "vignette", "blur", "gradHard", "gradSoft"];
const LIMITS: [(f64, f64, f64); 8] = [
    (0.25, 2.5, 0.01),
    (0., 4., 0.05),
    (0., 2., 0.01),
    (-0.4, 0.6, 0.01),
    (0., 12., 0.05),
    (0., 4., 0.05),
    (0., 1., 0.01),
    (0., 1., 0.01),
];
const EN: [&str; 8] = [
    "Brightness",
    "Mood of the hour",
    "Colour",
    "Contrast",
    "Dark corners",
    "Motion blur",
    "Top grad - hard edge",
    "Top grad - soft edge",
];
const CS: [&str; 8] = [
    "Jas",
    "N\u{e1}lada dne",
    "Barvy",
    "Kontrast",
    "Tmav\u{e9} rohy",
    "Rozmaz\u{e1}n\u{ed} pohybu",
    "Horn\u{ed} filtr - ostr\u{fd}",
    "Horn\u{ed} filtr - jemn\u{fd}",
];

pub(super) struct Picture {
    values: [f64; 8],
    selected: Option<usize>,
    logged: bool,
}
impl Default for Picture {
    fn default() -> Self {
        Self {
            values: BASE,
            selected: None,
            logged: false,
        }
    }
}
impl Picture {
    pub(super) fn load(saved: Option<&str>, legacy: Option<&str>) -> Self {
        let mut picture = Self::default();
        let Ok(data) = serde_json::from_str::<serde_json::Value>(saved.unwrap_or("null")) else {
            return picture;
        };
        if let Some(old) = legacy
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
        {
            picture.values[5] = old.clamp(0., 4.);
        }
        for (i, key) in KEYS.iter().enumerate() {
            if let Some(value) = data
                .get(*key)
                .and_then(|v| v.as_f64())
                .filter(|v| v.is_finite())
            {
                let (min, max, _) = LIMITS[i];
                let value = value.clamp(min, max);
                // Grade uniforms must be representable on the GPU.
                picture.values[i] = if value.abs() < f64::from(f32::MIN_POSITIVE) {
                    0.
                } else {
                    value
                };
            }
        }
        picture
    }
    fn saved(&self) -> Option<String> {
        (self.values != BASE).then(|| {
            let map: serde_json::Map<_, _> = KEYS
                .iter()
                .zip(self.values)
                .map(|(key, value)| ((*key).to_owned(), value.into()))
                .collect();
            serde_json::Value::Object(map).to_string()
        })
    }
    pub(super) fn grade(&self) -> GradeTune {
        let [exposure, look, sat, contrast, ..] = self.values;
        GradeTune {
            exposure,
            look,
            sat,
            contrast,
        }
    }
    pub(super) fn apply_post(&self, post: &mut PostState) {
        post.vignette_strength = self.values[4];
        post.blur_strength = self.values[5];
        post.graduated = [self.values[6],self.values[7]];
    }
    fn edit(&mut self, key: KeyCode, shift: bool) -> Option<usize> {
        if key == KeyCode::F4 {
            let i = self.selected.map_or(0, |i| (i + 1) % KEYS.len());
            self.selected = Some(i);
            return Some(i);
        }
        let i = self.selected?;
        let (min, max, step) = LIMITS[i];
        match key {
            KeyCode::BracketLeft | KeyCode::BracketRight => {
                let delta = if key == KeyCode::BracketRight {
                    step
                } else {
                    -step
                };
                self.values[i] = ((self.values[i] + delta) * 100.)
                    .round()
                    .clamp(min * 100., max * 100.)
                    / 100.;
            }
            KeyCode::Backslash if shift => self.values = BASE,
            KeyCode::Backslash => self.values[i] = BASE[i],
            _ => return None,
        }
        Some(i)
    }
}
impl App {
    pub(super) fn picture_key(&mut self, key: KeyCode) -> bool {
        if self.game.paused {
            return false;
        }
        let before = self.picture_tune.values;
        let Some(i) = self.picture_tune.edit(key, self.desktop.shift_held()) else {
            return false;
        };
        let cs = self.pause_menu.status().language == Lang::Cs;
        let label = if cs { CS[i] } else { EN[i] };
        let mut note = format!("F4  {label}  {:.2}   [ ]   \\", self.picture_tune.values[i]);
        if self.picture_tune.values != before {
            self.picture_tune.apply_post(&mut self.post);
            let saved = self.picture_tune.saved();
            let receipt = self
                .audio_preferences
                .save_picture_controls(saved.as_deref());
            if matches!(receipt, Persistence::Disabled | Persistence::Failed) {
                note.push_str(if cs { "  neulo\u{17e}eno" } else { "  unsaved" });
            }
            self.settings_receipt = Some(receipt);
            if !self.picture_tune.logged {
                self.statistics
                    .did(crate::native_statistics::Event::DeveloperPicture);
                self.picture_tune.logged = true;
            }
        }
        self.ticket_notice.show(&note);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        true
    }
}

#[test]
fn legacy_blur_compact_storage_and_individual_reset() {
    let mut picture = Picture::load(Some(r#"{"sat":5,"contrast":-1,"look":false}"#), Some("3.5"));
    assert_eq!(picture.grade().sat, 2.);
    assert_eq!(picture.grade().contrast, -0.4);
    let mut post = PostState::from_options("tier", "off", "tier").unwrap();
    picture.apply_post(&mut post);
    assert_eq!(post.settings().blur_strength, 3.5);
    assert!(!post.settings().motion_blur);
    assert_eq!(picture.edit(KeyCode::BracketLeft, false), None);
    for i in 0..6 {
        assert_eq!(picture.edit(KeyCode::F4, false), Some(i));
    }
    picture.edit(KeyCode::BracketRight, false);
    let saved = picture.saved().unwrap();
    let restored = Picture::load(Some(&saved), Some("0"));
    assert_eq!(restored.values[5], 3.55);
    picture.edit(KeyCode::Backslash, false);
    assert_eq!(picture.values[5], 1.);
    assert!(picture.saved().is_some());
    picture.edit(KeyCode::Backslash, true);
    assert!(picture.saved().is_none());
    assert_eq!(picture.values[4],4.);
    let tuned=Picture::load(Some(r#"{"gradHard":0.55,"gradSoft":2,"vignette":11}"#),None);
    tuned.apply_post(&mut post);
    assert_eq!(post.settings().graduated,[0.55,1.]);
    assert_eq!(post.settings().vignette_strength,11.);
}
