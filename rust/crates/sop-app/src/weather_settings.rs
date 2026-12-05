//! Source Settings > Game > Weather (settings.ts row) and the Source save
//! `weather` keys, applied only through Core Weather. It holds no clock,
//! random stream, storage or renderer: the host owns the one Weather inside
//! Progress and steps it with its simulation clock.
//!
//! Source main.ts setupSettings: `get: weather.fixed ? weather.kind : 'auto'`,
//! `set: k === 'auto' ? weather.fixed = false : weather.set(k)`. A chosen kind
//! is gradual (no settle) and ends Live following; Changing only clears
//! `fixed` (a Live start keeps following). The choice is not a preference:
//! Source keeps it in the saved game's `weather: {kind, fixed}`.
use crate::persistence::{SaveData, SavePatch, preferences::Lang};
use anyhow::{Context, Result};
use sop_core::weather::{KINDS, Kind, Weather};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Source 'auto', labelled 'Changing'.
    Auto,
    Fixed(Kind),
}
/// Source chip order: 'auto', then KINDS (Mist included, as Source lists it).
pub const CHOICES: [Choice; 7] = [
    Choice::Auto,
    Choice::Fixed(KINDS[0]),
    Choice::Fixed(KINDS[1]),
    Choice::Fixed(KINDS[2]),
    Choice::Fixed(KINDS[3]),
    Choice::Fixed(KINDS[4]),
    Choice::Fixed(KINDS[5]),
];
impl Choice {
    /// The Source row id: 'auto' or the Kind key.
    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Fixed(Kind::Clear) => "clear",
            Self::Fixed(Kind::Cloudy) => "cloudy",
            Self::Fixed(Kind::Rain) => "rain",
            Self::Fixed(Kind::Storm) => "storm",
            Self::Fixed(Kind::Mist) => "mist",
            Self::Fixed(Kind::Snow) => "snow",
        }
    }
    pub fn parse(id: &str) -> Option<Self> {
        if id == "auto" {
            return Some(Self::Auto);
        }
        Kind::parse(id).map(Self::Fixed)
    }
    /// settings.ts WEATHER labels and t('Changing'), cs.ts for Czech.
    pub fn label(self, lang: Lang) -> &'static str {
        let cs = lang == Lang::Cs;
        match self {
            Self::Auto => if cs { "Proměnlivé" } else { "Changing" },
            Self::Fixed(Kind::Clear) => if cs { "Jasno" } else { "Clear" },
            Self::Fixed(Kind::Cloudy) => if cs { "Oblačno" } else { "Cloudy" },
            Self::Fixed(Kind::Rain) => if cs { "Déšť" } else { "Rain" },
            Self::Fixed(Kind::Storm) => if cs { "Bouřka" } else { "Thunderstorm" },
            Self::Fixed(Kind::Mist) => if cs { "Mlha" } else { "Mist" },
            Self::Fixed(Kind::Snow) => if cs { "Sníh" } else { "Snow" },
        }
    }
    fn index(self) -> usize {
        CHOICES.iter().position(|c| *c == self).unwrap_or(0)
    }
    /// A choice that can bring falling rain or snow (Changing may roll them).
    fn precipitates(self) -> bool {
        matches!(
            self,
            Self::Auto | Self::Fixed(Kind::Rain | Kind::Storm | Kind::Snow)
        )
    }
}

/// Source row getter.
pub fn current(weather: &Weather) -> Choice {
    if weather.fixed {
        Choice::Fixed(weather.kind())
    } else {
        Choice::Auto
    }
}

/// Source row setter. Returns whether the row's value changed (a press on
/// the chosen chip writes nothing, as the chip row is already selected).
pub fn apply(weather: &mut Weather, choice: Choice) -> bool {
    if current(weather) == choice {
        return false;
    }
    match choice {
        Choice::Auto => weather.fixed = false,
        Choice::Fixed(kind) => weather.set(kind, false),
    }
    true
}

/// Source chip row by keys: Left/Right stop at the ends, Enter cycles like a
/// press. Up/Down are row moves (this page has the one row). None: no change.
pub fn input(key: crate::settings::Key, now: Choice) -> Option<Choice> {
    use crate::settings::Key;
    let at = now.index();
    let next = match key {
        Key::Up | Key::Down => return None,
        Key::Activate => (at + 1) % CHOICES.len(),
        Key::Left => at.checked_sub(1)?,
        Key::Right => (at + 1 < CHOICES.len()).then_some(at + 1)?,
    };
    (next != at).then_some(CHOICES[next])
}

/// The Game tab, row label and the page notes (Source cs.ts where it has one).
pub fn text(lang: Lang, en: &'static str) -> &'static str {
    if lang == Lang::En {
        return en;
    }
    match en {
        "Game" => "Hra",
        "Weather" => "Počasí",
        "SAVED WITH THE GAME" => "Volba se ukládá s hrou",
        "FALLING RAIN AND SNOW ARE NOT SHOWN YET" => "Padající déšť a sníh zatím nejsou vidět",
        _ => en,
    }
}

/// The page note: where the host has no falling rain/snow picture, say so for
/// every choice that can bring it; otherwise where the choice is kept.
pub fn message(choice: Choice, precipitation_drawn: bool, lang: Lang) -> &'static str {
    text(
        lang,
        if choice.precipitates() && !precipitation_drawn {
            "FALLING RAIN AND SNOW ARE NOT SHOWN YET"
        } else {
            "SAVED WITH THE GAME"
        },
    )
}

/// Structured page for hosts that present Settings as accessible widgets:
/// the same item shape as the main rows, with the Source chips listed.
pub fn items(choice: Choice, precipitation_drawn: bool, lang: Lang) -> serde_json::Value {
    let t = |en| crate::settings::text(lang, en);
    let options: Vec<_> = CHOICES
        .iter()
        .map(|c| serde_json::json!({"id":c.id(),"label":c.label(lang),"selected":*c==choice}))
        .collect();
    serde_json::json!({
        "page": "Game",
        "title": [t("SETTINGS - GAME PAUSED"), text(lang, "Game")],
        "rows": [{"row":"Weather","id":"weather","label":text(lang,"Weather"),"value":choice.label(lang),
            "selected":true,"editable":true,"options":options}],
        "message": message(choice, precipitation_drawn, lang),
        "hints": [t("UP DOWN SELECT - LEFT RIGHT CHANGE"), t("ENTER CHOOSE - ESC BACK")],
    })
}

/// Source save capture over an imported document: only `weather.kind` and
/// `weather.fixed` belong to the live owner; sibling raw metadata stays.
pub fn save_patches(weather: &Weather) -> Result<[SavePatch; 2]> {
    let kind = serde_json::to_string(&weather.kind())?;
    Ok([
        SavePatch::from_raw(&["weather", "kind"], &kind),
        SavePatch::from_raw(
            &["weather", "fixed"],
            if weather.fixed { "true" } else { "false" },
        ),
    ])
}

/// Source main.ts load: `weather.begin(fixed ? kind : automaticWeather(kind),
/// clock.t); weather.fixed = fixed`. Live following is never saved.
pub fn restore(weather: &mut Weather, data: &SaveData, clock: f64) -> Result<()> {
    let kind = data
        .field_value(&["weather", "kind"])?
        .and_then(|v| v.as_str().and_then(Kind::parse))
        .context("saved weather kind")?;
    let fixed = data
        .field_value(&["weather", "fixed"])?
        .and_then(|v| v.as_bool())
        .context("saved weather fixed")?;
    weather.begin(
        if fixed { kind } else { kind.automatic() },
        clock,
        false,
        0.,
    )?;
    weather.fixed = fixed;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Key;
    use sop_core::season::Season;

    fn clear() -> Weather {
        Weather::new(Some(Kind::Clear), 43200., Season::at(180.).unwrap(), 11).unwrap()
    }
    fn step(w: &mut Weather, clock: &mut f64, seconds: f64, mut draw: impl FnMut() -> f64) {
        for _ in 0..(seconds * 60.).round() as usize {
            *clock += 1. / 60.;
            w.update(1. / 60., *clock, 1. / 60., 0., Season::at(180.).unwrap(), &mut draw)
                .unwrap();
        }
    }

    #[test]
    fn source_chip_order_ids_labels_and_keys() {
        assert_eq!(CHOICES.map(Choice::id), ["auto", "clear", "cloudy", "rain", "storm", "mist", "snow"]);
        for c in CHOICES {
            assert_eq!(Choice::parse(c.id()), Some(c));
            assert!(c.label(Lang::Cs).chars().count() <= 12);
        }
        assert_eq!(Choice::parse("live"), None, "Live is a start-screen choice, not this row");
        let rain = Choice::Fixed(Kind::Rain);
        assert_eq!(input(Key::Right, Choice::Fixed(Kind::Clear)), Some(Choice::Fixed(Kind::Cloudy)));
        assert_eq!(input(Key::Right, Choice::Fixed(Kind::Cloudy)), Some(rain));
        assert_eq!(input(Key::Left, Choice::Auto), None);
        assert_eq!(input(Key::Right, Choice::Fixed(Kind::Snow)), None);
        assert_eq!(input(Key::Activate, Choice::Fixed(Kind::Snow)), Some(Choice::Auto));
        assert_eq!(input(Key::Down, rain), None);
        assert_eq!(rain.label(Lang::Cs), "Déšť");
        assert_eq!(Choice::Fixed(Kind::Storm).label(Lang::En), "Thunderstorm");
        let page = items(rain, false, Lang::Cs);
        assert_eq!(page["rows"][0]["value"], "Déšť");
        assert_eq!(page["rows"][0]["options"].as_array().unwrap().len(), 7);
        assert_eq!(page["message"], "Padající déšť a sníh zatím nejsou vidět");
        assert_eq!(message(Choice::Fixed(Kind::Cloudy), false, Lang::En), "SAVED WITH THE GAME");
        assert_eq!(message(rain, true, Lang::En), "SAVED WITH THE GAME");
    }

    #[test]
    fn chosen_rain_is_gradual_and_reaches_the_shared_conditions() {
        let mut w = clear();
        let mut clock = 43200.;
        let before = w.conditions();
        assert!(apply(&mut w, Choice::Fixed(Kind::Rain)));
        assert!(!apply(&mut w, Choice::Fixed(Kind::Rain)), "same chip writes nothing");
        assert_eq!((w.kind(), w.fixed, w.live), (Kind::Rain, true, false));
        assert_eq!(w.conditions().rain, before.rain, "settings set() is gradual");
        let mut draws = 0;
        step(&mut w, &mut clock, 19., || {
            draws += 1;
            0.5
        });
        assert_eq!(w.conditions().rain, 0., "rain waits for cloud > 0.8");
        step(&mut w, &mut clock, 41., || {
            draws += 1;
            0.5
        });
        let c = w.conditions();
        assert!(c.cloud > 0.99 && c.rain > 0.9 && c.wet > 0. && c.storm == 0., "{c:?}");
        assert_eq!(draws, 0, "no lightning draw without a storm");
        assert_eq!(current(&w), Choice::Fixed(Kind::Rain));
        assert!(apply(&mut w, Choice::Auto));
        assert_eq!((w.kind(), w.fixed), (Kind::Rain, false));
    }

    #[test]
    fn storm_draws_only_the_ambient_lightning_stream() {
        let mut w = clear();
        let mut clock = 43200.;
        let next = w.next_at();
        apply(&mut w, Choice::Fixed(Kind::Storm));
        let mut draws = 0u32;
        step(&mut w, &mut clock, 60., || {
            draws += 1;
            0.999_999
        });
        assert!(w.conditions().storm > 0.3 && draws > 0 && w.conditions().strikes == 0);
        assert_eq!(w.next_at(), next, "fixed weather never rolls the forecast stream");
        step(&mut w, &mut clock, 1. / 60., || 0.);
        assert_eq!(w.conditions().strikes, 1);
        assert!(w.conditions().flash > 0.);
    }

    #[test]
    fn live_start_keeps_following_under_changing_and_ends_on_a_kind() {
        let mut w = clear();
        w.request_live();
        assert_eq!(current(&w), Choice::Auto);
        assert!(!apply(&mut w, Choice::Auto));
        assert!(w.live);
        assert!(apply(&mut w, Choice::Fixed(Kind::Snow)));
        assert!(!w.live && w.fixed);
    }

    #[test]
    fn save_keys_and_restore_follow_source_fallbacks() {
        let raw = r#"{"v":2,"area":"ujezd","at":1700000000000,"lat":50.08,"lon":14.407,"heading":90,"street":"Újezd","car":null,"money":250,"ticket":null,"health":100,"heat":0,"clock":36000,"weather":{"kind":"mist","fixed":false,"note":{"text":"\udfff"}},"jobs":{"done":{},"failed":0,"earned":0},"rep":{},"opaque":"\ud800"}"#;
        let crate::persistence::Check::Ok(data) = crate::persistence::check(raw, "ujezd") else {
            panic!("valid Source save");
        };
        let mut w = clear();
        restore(&mut w, &data, 36000.).unwrap();
        assert_eq!((w.kind(), w.fixed, w.live), (Kind::Cloudy, false, false), "automaticWeather(mist)");
        assert_eq!(w.last_at(), 36000.);
        w.set(Kind::Snow, false);
        let saved = data.patched(save_patches(&w).unwrap()).unwrap();
        assert_eq!(saved.field_value(&["weather", "kind"]).unwrap(), Some(serde_json::json!("snow")));
        assert_eq!(saved.field_value(&["weather", "fixed"]).unwrap(), Some(serde_json::json!(true)));
        assert_eq!(saved.field_raw(&["weather", "note"]).unwrap().unwrap().get(), r#"{"text":"\udfff"}"#);
        let mut again = clear();
        restore(&mut again, &saved, 36000.).unwrap();
        assert_eq!((again.kind(), again.fixed), (Kind::Snow, true));
        assert_eq!(again.conditions().cover, 1., "Source begin settles the ground");
    }
}
