//! src/dev.ts driving sliders. Keep the two arcade keys on round trip.
use crate::{App, native_audio_preferences::Persistence};
use sop_app::persistence::preferences::Lang;
use sop_core::vehicle::DriverTune;
use winit::keyboard::KeyCode;
const KEYS: [&str; 10] = [
    "accel", "vmax", "brake", "grip", "radius", "response", "drag", "weather", "fade", "turn",
];
const EN: [&str; 8] = [
    "Acceleration",
    "Top speed",
    "Brakes",
    "Grip",
    "Turning circle",
    "Steering response",
    "Coasting drag",
    "Rain and snow",
];
const CS: [&str; 8] = [
    "Zrychlen\u{ed}",
    "Nejvy\u{161}\u{161}\u{ed} rychlost",
    "Brzdy",
    "P\u{159}ilnavost",
    "Polom\u{11b}r zat\u{e1}\u{10d}en\u{ed}",
    "Odezva \u{159}\u{ed}zen\u{ed}",
    "Odpor p\u{159}i dojezdu",
    "D\u{e9}\u{161}\u{165} a sn\u{ed}h",
];
pub(super) struct Driving {
    values: [f64; 10],
    selected: Option<usize>,
    position: i32,
    logged: bool,
}
impl Default for Driving {
    fn default() -> Self {
        Self {
            values: [1.; 10],
            selected: None,
            position: 0,
            logged: false,
        }
    }
}
impl Driving {
    pub(super) fn load(saved: Option<&str>) -> Self {
        let mut out = Self::default();
        if let Some(data) = saved.and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()) {
            for (i, key) in KEYS.iter().enumerate() {
                if let Some(v) = data
                    .get(*key)
                    .and_then(|v| v.as_f64())
                    .filter(|v| v.is_finite())
                {
                    out.values[i] = v.clamp(if i == 7 { 0. } else { 0.1 }, 10.);
                }
            }
        }
        out
    }
    fn saved(&self) -> String {
        serde_json::Value::Object(
            KEYS.into_iter()
                .zip(self.values)
                .map(|(k, v)| (k.to_owned(), v.into()))
                .collect(),
        )
        .to_string()
    }
    pub(super) fn tune(&self) -> DriverTune {
        let [
            accel,
            vmax,
            brake,
            grip,
            radius,
            response,
            drag,
            weather,
            ..,
        ] = self.values;
        DriverTune {
            accel,
            vmax,
            brake,
            grip,
            radius,
            response,
            drag,
            weather,
        }
    }
    fn edit(&mut self, key: KeyCode, shift: bool) -> Option<usize> {
        if key == KeyCode::F4 {
            if !shift {
                self.selected = None;
                return None;
            }
            let i = self.selected.map_or(0, |i| (i + 1) % EN.len());
            self.selected = Some(i);
            self.position = if i == 7 {
                (self.values[i] * 20.).round() as i32
            } else {
                (self.values[i].log10() * 100.).round() as i32
            };
            return Some(i);
        }
        let i = self.selected?;
        match key {
            KeyCode::Backslash => {
                if shift {
                    self.values = [1.; 10];
                } else {
                    self.values[i] = 1.;
                }
                self.position = if i == 7 { 20 } else { 0 };
            }
            KeyCode::BracketLeft | KeyCode::BracketRight => {
                // Keep the unrounded position between presses, including 1.00 -> 1.02.
                let next = self.position + if key == KeyCode::BracketLeft { -1 } else { 1 };
                if i == 7 {
                    self.position = next.clamp(0, 100);
                    self.values[i] = f64::from(self.position) / 20.;
                } else {
                    self.position = next.clamp(-100, 100);
                    let raw = 10f64.powf(f64::from(self.position) / 100.);
                    self.values[i] = format!("{raw:.1e}").parse().ok()?;
                }
            }
            _ => return None,
        }
        Some(i)
    }
}
impl App {
    pub(super) fn driving_key(&mut self, key: KeyCode) -> bool {
        if self.game.paused {
            return false;
        }
        let shift = self.desktop.shift_held();
        if (key == KeyCode::F4 && shift)
            || (self.driving_tune.selected.is_some()
                && matches!(
                    key,
                    KeyCode::BracketLeft | KeyCode::BracketRight | KeyCode::Backslash
                ))
        {
            #[cfg(feature = "rapier-physics")]
            if self.r2_prefix.is_some() {
                return true;
            }
            if self.city_continuation.is_some() {
                return true;
            }
        }
        let before = self.driving_tune.values;
        let Some(i) = self.driving_tune.edit(key, shift) else {
            return false;
        };
        let cs = self.pause_menu.status().language == Lang::Cs;
        let label = if cs { CS[i] } else { EN[i] };
        let mut note = format!(
            "Shift+F4  {label}  {:.2}x   [ ]   \\",
            self.driving_tune.values[i]
        );
        if before != self.driving_tune.values {
            let receipt = self
                .audio_preferences
                .save_driving_controls(&self.driving_tune.saved());
            if matches!(receipt, Persistence::Disabled | Persistence::Failed) {
                note.push_str(if cs { "  neulo\u{17e}eno" } else { "  unsaved" });
            }
            self.settings_receipt = Some(receipt);
            if !self.driving_tune.logged {
                self.statistics
                    .did(crate::native_statistics::Event::DeveloperDriving);
                self.driving_tune.logged = true;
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
fn log_cursor_and_compatibility_keys() {
    let mut d = Driving::load(Some(r#"{"weather":-1,"fade":2,"turn":99}"#));
    assert_eq!(d.tune().weather, 0.);
    d.edit(KeyCode::F4, true);
    for _ in 0..3 {
        d.edit(KeyCode::BracketRight, false);
    }
    assert_eq!(d.tune().accel, 1.1);
    let copy = Driving::load(Some(&d.saved()));
    assert_eq!(copy.values, d.values);
    assert_eq!(&copy.values[8..], &[2., 10.]);
    d.edit(KeyCode::Backslash, true);
    assert_eq!(d.tune(), DriverTune::default());
}
