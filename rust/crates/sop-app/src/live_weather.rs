//! Shared Source live-weather report rules. Hosts own HTTP and cancellation;
//! weather progression, fixed choices and expiry stay in Core Weather.
use sop_core::weather::Kind;

pub const MAX_REPORT_BYTES: usize = 4096;
pub const REFRESH_SECONDS: f64 = 10. * 60.;
pub const TIMEOUT_SECONDS: u64 = 4;
pub const OPEN_METEO_URL: &str = "https://api.open-meteo.com/v1/forecast?latitude=50.0875&longitude=14.4213&current=weather_code&timezone=Europe%2FPrague";

/// Same accepted ranges as src/liveweather.ts, including its deliberate broad
/// WMO ranges. Unknown/fractional/nonfinite numbers never become clear weather.
pub fn kind_of_code(code: f64) -> Option<Kind> {
    if !code.is_finite() || code.fract() != 0. || !(0. ..=99.).contains(&code) {
        return None;
    }
    match code as u8 {
        0..=2 => Some(Kind::Clear),
        3 => Some(Kind::Cloudy),
        45 | 48 => Some(Kind::Mist),
        51..=67 | 80..=82 => Some(Kind::Rain),
        71..=77 | 85 | 86 => Some(Kind::Snow),
        95..=99 => Some(Kind::Storm),
        _ => None,
    }
}

pub fn own_report(bytes: &[u8]) -> Option<Kind> {
    if bytes.len() > MAX_REPORT_BYTES {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    Kind::parse(value.get("kind")?.as_str()?)
}

pub fn open_meteo_report(bytes: &[u8]) -> Option<Kind> {
    if bytes.len() > MAX_REPORT_BYTES {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    kind_of_code(value.get("current")?.get("weather_code")?.as_f64()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_source_ranges_and_report_refusals() {
        for (code, expected) in [
            (0., Kind::Clear),
            (2., Kind::Clear),
            (3., Kind::Cloudy),
            (45., Kind::Mist),
            (48., Kind::Mist),
            (52., Kind::Rain),
            (67., Kind::Rain),
            (72., Kind::Snow),
            (82., Kind::Rain),
            (86., Kind::Snow),
            (96., Kind::Storm),
        ] {
            assert_eq!(kind_of_code(code), Some(expected));
        }
        for code in [
            -1.,
            3.5,
            4.,
            44.,
            68.,
            78.,
            83.,
            94.,
            100.,
            f64::NAN,
            f64::INFINITY,
        ] {
            assert_eq!(kind_of_code(code), None);
        }
        assert_eq!(
            own_report(r#"{"kind":"mist","source":"ČHMÚ"}"#.as_bytes()),
            Some(Kind::Mist)
        );
        assert_eq!(
            open_meteo_report(br#"{"current":{"weather_code":95}}"#),
            Some(Kind::Storm)
        );
        for bytes in [
            &b"null"[..],
            br#"{"kind":"unknown"}"#,
            br#"{"current":{"weather_code":"3"}}"#,
        ] {
            assert_eq!(own_report(bytes), None);
            assert_eq!(open_meteo_report(bytes), None);
        }
        assert_eq!(own_report(&vec![b' '; MAX_REPORT_BYTES + 1]), None);
    }
}
