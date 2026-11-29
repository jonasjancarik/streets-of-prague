//! Host wall time only. Shared Clock advances simulation seconds independently.
use anyhow::{Context, Result};
use jiff::{Timestamp, tz::TimeZone};
use sop_core::clock::PragueTime;
#[derive(Clone, Copy, Debug)]
pub struct PragueNow {
    pub at_millis: i64,
    pub time: PragueTime,
    pub season_day: u16,
}
pub struct PragueClock {
    zone: TimeZone,
}
impl PragueClock {
    pub fn new() -> Result<Self> {
        Ok(Self {
            zone: TimeZone::get("Europe/Prague").context("Prague timezone database")?,
        })
    }
    pub fn now(&self) -> Result<PragueNow> {
        self.at(Timestamp::try_from(std::time::SystemTime::now())
            .context("system time outside supported range")?)
    }
    fn at(&self, instant: Timestamp) -> Result<PragueNow> {
        let z = instant.to_zoned_datetime(self.zone.clone());
        // Source season.ts uses a non-leap month table, even in leap years.
        const BEFORE: [u16; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
        Ok(PragueNow {
            at_millis: instant.as_millisecond(),
            time: PragueTime {
                day: z.weekday().to_monday_zero_offset() as i32,
                seconds: f64::from(z.hour()) * 3600.
                    + f64::from(z.minute()) * 60.
                    + f64::from(z.second()),
            },
            season_day: (BEFORE[z.month() as usize - 1] + z.day() as u16).min(365),
        })
    }
    #[cfg(test)]
    fn at_millis(&self, millis: i64) -> Result<PragueNow> {
        self.at(Timestamp::from_millisecond(millis)?)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[derive(serde::Deserialize)]
    struct Case {
        millis: i64,
        day: i32,
        seconds: f64,
        season_day: u16,
    }
    #[derive(serde::Deserialize)]
    struct Golden {
        cases: Vec<Case>,
    }
    #[test]
    fn prague_host_time_matches_actual_source_intl_including_dst_and_leap_dates() {
        let source: Golden =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/prague-time.json"))
                .unwrap();
        let clock = PragueClock::new().unwrap();
        for c in source.cases {
            let n = clock.at_millis(c.millis).unwrap();
            assert_eq!(n.at_millis, c.millis);
            assert_eq!(n.time.day, c.day, "{} weekday", c.millis);
            assert_eq!(n.time.seconds, c.seconds, "{} clock", c.millis);
            assert_eq!(n.season_day, c.season_day, "{} season", c.millis);
        }
    }
}
