//! Source season.ts sampled properties. Civil-time initialization belongs to the host.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Name {
    Spring,
    Summer,
    Autumn,
    Winter,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Season {
    day: f64,
    pub name: Name,
    pub leaf: f64,
    pub turn: f64,
    pub blossom: f64,
    pub festive: f64,
    pub fresh: f64,
    pub dry: f64,
    pub cold: f64,
    /// Actual SEASONS order: spring, summer, autumn, winter.
    shares: [f64; 4],
}
fn ramp(day: f64, from: f64, to: f64) -> f64 {
    let t = ((day - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Season {
    pub fn day(&self) -> f64 {
        self.day
    }
    pub fn shares(&self) -> [f64; 4] {
        self.shares
    }
    pub fn at(day: f64) -> Option<Self> {
        if !day.is_finite() || !(1. ..=365.).contains(&day) {
            return None;
        }
        let name = if !(60. ..335.).contains(&day) {
            Name::Winter
        } else if day < 152. {
            Name::Spring
        } else if day < 244. {
            Name::Summer
        } else {
            Name::Autumn
        };
        let mut shares = [0.; 4];
        let d = if day < 15. { day + 365. } else { day };
        for (a, from, b, to) in [
            (3, 15., 0, 106.),
            (0, 106., 1, 197.),
            (1, 197., 2, 288.),
            (2, 288., 3, 380.),
        ] {
            if d >= from && d < to {
                let t = (d - from) / (to - from);
                shares[a] += 1. - t;
                shares[b] += t;
            }
        }
        Some(Self {
            day,
            name,
            leaf: ramp(day, 85., 135.) * (1. - ramp(day, 288., 330.)),
            turn: ramp(day, 258., 309.),
            blossom: ramp(day, 103., 113.) * (1. - ramp(day, 124., 136.)),
            festive: if day >= 330. || day <= 6. { 1. } else { 0. },
            fresh: ramp(day, 80., 100.) * (1. - ramp(day, 140., 190.)),
            dry: ramp(day, 182., 235.) * (1. - ramp(day, 245., 275.)),
            cold: ramp(day, 305., 335.).max(1. - ramp(day, 59., 85.)),
            shares,
        })
    }
}

/// Source season.ts parseDay. The calendar deliberately uses the same
/// non-leap offsets for every year, including February 29 and day overflow.
pub fn parse_day(text: &str) -> Option<f64> {
    const BEFORE: [u16; 12] = [0,31,59,90,120,151,181,212,243,273,304,334];
    match text {
        "spring" => return Some(110.),
        "summer" => return Some(196.),
        "autumn" => return Some(293.),
        "winter" => return Some(15.),
        _ => {}
    }
    let digits = |s: &str| (1..=2).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    if let Some((month, date)) = text.split_once('-')
        && digits(month) && digits(date)
        && let (Ok(m @ 1..=12), Ok(d @ 1..=31)) = (month.parse::<usize>(), date.parse::<u16>())
    {
        return Some(f64::from((BEFORE[m - 1] + d).min(365)));
    }
    let day = crate::money::number_from_string(text);
    ((1. ..=365.).contains(&day) && day.fract() == 0.).then_some(day)
}

#[test]
fn linked_seasons_follow_source_calendar_and_number_rules() {
    for (s, day) in [("winter",15.), ("2-29",60.), ("02-31",62.), ("12-31",365.),
        ("0x10",16.), ("1e-0",1.), (" 23 ",23.), ("spring",110.)] {
        assert_eq!(parse_day(s), Some(day), "{s}");
    }
    for s in ["Winter", "1-0", "13-02", "02-32", "1.5", "366", "", "-0"] {
        assert_eq!(parse_day(s), None, "{s}");
    }
}
