//! Cold read-only display of source-validated saves. Never a restore qualifier.
use jiff::{Timestamp, tz::TimeZone};
use sop_app::persistence::{SaveData, Storage, preferences::Lang};
use sop_core::money::js_round;

const TEXT: usize = 96;
const RAW_TEXT_BYTES: usize = 4096;
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Summary {
    pub place: String,
    pub facts: String,
    pub saved: String,
    pub vehicle: String,
    pub condition: String,
    pub czech: bool,
}
pub struct Formatting {
    lang: Lang,
    zone: Option<TimeZone>,
    now: f64,
}
impl Formatting {
    pub fn read(store: &impl Storage) -> Self {
        // Same nullish stored-language rule as source i18n; the native host's
        // existing fallback is English. No query/language preference is written.
        let lang = super::language::read(store);
        Self::with_language(lang)
    }
    pub fn with_language(lang: Lang) -> Self {
        Self {
            lang,
            zone: TimeZone::get("Europe/Prague").ok(),
            now: Timestamp::now().as_millisecond() as f64,
        }
    }
    pub fn language(&self) -> Lang {
        self.lang
    }
    fn t<'a>(&self, en: &'a str, cs: &'a str) -> &'a str {
        if self.lang == Lang::Cs { cs } else { en }
    }
    pub fn describe(&self, data: &SaveData) -> Summary {
        let in_car = data
            .field_raw(&["car"])
            .ok()
            .flatten()
            .is_some_and(|s| s.get().trim() != "null");
        let mut place = text(data, &["street"], self.lang)
            .unwrap_or_else(|| self.t("Somewhere in Prague", "Někde v Praze").into());
        if !in_car {
            place = bounded(&place, 30);
            place.push_str(self.t(" - on foot", " - pěšky"));
        }
        let clock = data.clock() as u32;
        let money = number(data, &["money"]).unwrap();
        let facts = format!(
            "{:02}:{:02} | {} | {}",
            clock / 3600 % 24,
            clock / 60 % 60,
            self.money(money),
            self.age(data.at())
        );
        let vehicle = if in_car {
            let kind = text(data, &["car", "type"], self.lang).unwrap_or_else(|| {
                self.t("Vehicle text unavailable", "Název vozidla nedostupný")
                    .into()
            });
            // A label describes actual saved identity, not permission to load
            // that model. Exact named variants remain present when decodable.
            match text(data, &["car", "variant"], self.lang) {
                Some(variant) => format!("{kind} - {variant}"),
                None => kind,
            }
        } else {
            self.t("on foot", "pěšky").into()
        };
        let health = js_round(number(data, &["health"]).unwrap());
        let ticket = if data
            .field_raw(&["ticket"])
            .ok()
            .flatten()
            .is_some_and(|s| s.get().trim() != "null")
        {
            let from = number(data, &["ticket", "from"]).unwrap();
            let minutes = number(data, &["ticket", "minutes"]).unwrap();
            let used = ((data.clock() - from) % 604800. + 604800.) % 604800.;
            let left = minutes * 60. - used;
            if !left.is_finite() {
                self.t("Ticket time unavailable", "Čas jízdenky nedostupný")
                    .into()
            } else if left <= 0. {
                self.t("Ticket expired", "Jízdenka neplatí").into()
            } else {
                format!(
                    "{} {:.0} min",
                    self.t("Ticket", "Jízdenka"),
                    (left / 60.).ceil()
                )
            }
        } else {
            self.t("No ticket", "Bez jízdenky").into()
        };
        Summary {
            place: bounded(&place, 40),
            facts: bounded(&facts, 46),
            saved: self.saved_at(data.at()),
            vehicle: bounded(&vehicle, TEXT),
            condition: bounded(
                &format!("{} {}% | {ticket}", self.t("HP", "Zdraví"), compact(health)),
                TEXT,
            ),
            czech: self.lang == Lang::Cs,
        }
    }
    fn saved_at(&self, at: f64) -> String {
        // JS Date TimeClip truncates milliseconds and rejects +/-8.64e15;
        // Jiff's narrower actual supported range is also an explicit display gate.
        let z = (at.abs() <= 8.64e15)
            .then(|| Timestamp::from_millisecond(at.trunc() as i64).ok())
            .flatten()
            .zip(self.zone.as_ref())
            .map(|(t, z)| t.to_zoned_datetime(z.clone()));
        match z {
            Some(z) => format!(
                "{:04}-{:02}-{:02} {:02}:{:02}",
                z.year(),
                z.month(),
                z.day(),
                z.hour(),
                z.minute()
            ),
            None => self.t("Date unavailable", "Datum nedostupné").into(),
        }
    }
    fn money(&self, n: f64) -> String {
        let value = js_round(n);
        if value.abs() >= 1e15 {
            return format!("{value:.2e} Kč");
        }
        format!("{} Kč", self.grouped(value))
    }
    fn grouped(&self, value: f64) -> String {
        let digits = format!("{:.0}", value.abs());
        let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 6);
        if value < 0. {
            out.push('-');
        }
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(if self.lang == Lang::Cs { ' ' } else { ',' });
            }
            out.push(c);
        }
        out
    }
    fn age(&self, at: f64) -> String {
        let min = js_round((self.now - at) / 60000.).max(0.);
        if !min.is_finite() {
            return self.t("Age unavailable", "Stáří nedostupné").into();
        }
        // save.ts ago uses Intl.RelativeTimeFormat with numeric:auto.
        // Round minutes first, then choose the unit before rounding again.
        if min < 1. {
            return self.t("now", "nyní").into();
        }
        let (n, singular, plural, cs) = if min < 60. {
            (min, "minute", "minutes", if min == 1. { "minutou" } else { "minutami" })
        } else if min < 1440. {
            let hours = js_round(min / 60.);
            (hours, "hour", "hours", if hours == 1. { "hodinou" } else { "hodinami" })
        } else {
            let days = js_round(min / 1440.);
            if days == 1. {
                return self.t("yesterday", "včera").into();
            }
            if days == 2. && self.lang == Lang::Cs {
                return "předevčírem".into();
            }
            (days, "day", "days", "dny")
        };
        let digits = if n < 1e9 { self.grouped(n) } else { compact(n) };
        if self.lang == Lang::Cs {
            format!("před {digits} {cs}")
        } else {
            let unit = if n == 1. { singular } else { plural };
            format!("{digits} {unit} ago")
        }
    }
}
fn compact(n: f64) -> String {
    if n.abs() < 1e9 {
        format!("{n:.0}")
    } else {
        format!("{n:.1e}")
    }
}
fn number(data: &SaveData, path: &[&str]) -> Option<f64> {
    data.field_value(path).ok().flatten()?.as_f64()
}
fn text(data: &SaveData, path: &[&str], lang: Lang) -> Option<String> {
    let raw = data.field_raw(path).ok().flatten()?;
    if raw.get().len() > RAW_TEXT_BYTES {
        return Some(super::language::text(lang, "[text too long]").into());
    }
    match serde_json::from_str::<Option<String>>(raw.get()) {
        Ok(Some(s)) => Some(bounded(&s, TEXT)),
        Ok(None) => None,
        Err(_) => Some(super::language::text(lang, "[text unavailable]").into()),
    }
}
pub fn bounded(text: &str, max: usize) -> String {
    let mut chars = text.chars();
    let mut out: String = chars
        .by_ref()
        .take(max)
        .map(|c| {
            if c.is_control() || c == '\u{a0}' || c == '\u{202f}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    if chars.next().is_some() && max > 0 {
        out.pop();
        out.push('.');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saves::tests::{capture, game, root};
    use serde_json::json;
    use sop_app::persistence::{self, FileStorage, SavePatch};

    #[test]
    fn save_age_uses_source_rounding_and_relative_day_names() {
        for (minutes, en, cs) in [
            (-1., "now", "nyní"),
            (0.5, "1 minute ago", "před 1 minutou"),
            (59.5, "1 hour ago", "před 1 hodinou"),
            (90., "2 hours ago", "před 2 hodinami"),
            (1439., "24 hours ago", "před 24 hodinami"),
            (1440., "yesterday", "včera"),
            (2160., "2 days ago", "předevčírem"),
            (1_440_000., "1,000 days ago", "před 1 000 dny"),
        ] {
            for (lang, expected) in [(Lang::En, en), (Lang::Cs, cs)] {
                let f = Formatting { lang, now: 0., zone: None };
                assert_eq!(f.age(-minutes * 60_000.), expected);
            }
        }
    }

    #[test]
    fn source_clock_money_age_and_prague_dst_with_read_only_ticket_week_wrap() {
        let root = root();
        let mut store = FileStorage::open(&root).unwrap();
        store.set_item("lang", "CS-cz").unwrap();
        let mut f = Formatting::read(&store);
        let before: Timestamp = "2026-03-29T00:30:00Z".parse().unwrap();
        let after: Timestamp = "2026-03-29T01:30:00Z".parse().unwrap();
        assert_eq!(
            f.saved_at(before.as_millisecond() as f64),
            "2026-03-29 01:30"
        );
        assert_eq!(
            f.saved_at(after.as_millisecond() as f64),
            "2026-03-29 03:30"
        );
        assert_eq!(f.saved_at(1e20), "Datum nedostupné");
        f.now = after.as_millisecond() as f64;
        let data = capture(&game())
            .patched([
                SavePatch::set(&["at"], json!(f.now - 90_000.)),
                SavePatch::set(&["clock"], json!(5.)),
                SavePatch::set(&["street"], json!("Malostranské náměstí")),
                SavePatch::set(&["money"], json!(12345.5)),
                SavePatch::set(&["health"], json!(99.6)),
                SavePatch::set(&["car", "type"], json!("sedan")),
                SavePatch::set(&["car", "variant"], json!("Schade|Avanta|1.4 T")),
                SavePatch::from_raw(
                    &["ticket"],
                    r#"{"from":604790,"minutes":30,"opaque":"\ud800"}"#,
                ),
            ])
            .unwrap();
        let raw = persistence::encode(&data).unwrap();
        let s = f.describe(&data);
        assert!(s.czech);
        assert_eq!(s.place, "Malostranské náměstí");
        assert_eq!(s.facts, "00:00 | 12 346 Kč | před 2 minutami");
        assert_eq!(s.vehicle, "sedan - Schade|Avanta|1.4 T");
        assert_eq!(s.condition, "Zdraví 100% | Jízdenka 30 min");
        assert_eq!(persistence::encode(&data).unwrap(), raw);
        assert_eq!(store.get_item("lang").unwrap().as_deref(), Some("CS-cz"));
        store.set_item("lang", "").unwrap();
        assert_eq!(Formatting::read(&store).money(12345.5), "12,346 Kč");
        assert_eq!(Formatting::read(&store).money(-0.4), "0 Kč");
        let expired = data
            .patched([SavePatch::set(&["ticket", "minutes"], json!(0.1))])
            .unwrap();
        assert!(f.describe(&expired).condition.ends_with("Jízdenka neplatí"));
    }

    #[test]
    fn opaque_and_oversized_text_is_display_only_and_scalar_bounded() {
        let store = FileStorage::open(root()).unwrap();
        let f = Formatting::read(&store);
        let data = capture(&game())
            .patched([
                SavePatch::from_raw(&["street"], r#""\ud800""#),
                SavePatch::set(&["car", "variant"], json!("Ž".repeat(5000))),
            ])
            .unwrap();
        let raw = persistence::encode(&data).unwrap();
        let s = f.describe(&data);
        assert_eq!(s.place, "[text unavailable]");
        assert!(s.vehicle.ends_with("[text too long]"));
        assert_eq!(persistence::encode(&data).unwrap(), raw);
        let mut foot = game();
        foot.driving = false;
        let foot = capture(&foot)
            .patched([SavePatch::set(&["street"], json!("Ž".repeat(400)))])
            .unwrap();
        let s = f.describe(&foot);
        assert!(s.place.ends_with(" - on foot"));
        assert!(s.place.chars().count() <= 40);
        assert_eq!(bounded("a\n\u{a0}b", 4), "a  b");
    }
}
