//! Source `src/clock.ts` rules. The host supplies Prague civil time; no OS clock,
//! locale formatter or timezone database is required by shared simulation code.

pub const DAY: f64 = 86_400.0;
pub const WEEK: f64 = 7.0 * DAY;

#[derive(Clone, Copy, Debug)]
pub struct PragueTime {
    /// Monday = 0, Sunday = 6, as returned by the source Prague formatter.
    pub day: i32,
    pub seconds: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ClockOptions<'a> {
    pub time: Option<&'a str>,
    pub day: Option<&'a str>,
    /// Presence of `?night`, regardless of its string value.
    pub night: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimetableKind {
    Weekday,
    Saturday,
    Sunday,
}

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub t: f64,
    pub linked_time: bool,
}

impl Clock {
    pub fn new(options: ClockOptions<'_>, now: PragueTime) -> Self {
        let linked_night = options.night && options.time.is_none();
        let time = options.time.and_then(parse_linked_time);
        let seconds = time.unwrap_or(if linked_night { 5_400.0 } else { now.seconds });
        let day = options
            .day
            .and_then(|day| day.get(..3))
            .and_then(|day| {
                ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
                    .iter()
                    .position(|candidate| day.eq_ignore_ascii_case(candidate))
            })
            .map_or(f64::from(now.day), |day| day as f64);
        Self {
            t: day * DAY + seconds,
            linked_time: linked_night || time.is_some(),
        }
    }

    pub fn set_time(&mut self, seconds: f64) {
        self.t = self.day() * DAY + seconds;
    }

    pub fn advance(&mut self, dt: f64) {
        self.t = week_wrap(self.t + dt);
    }

    // Float results deliberately retain source behavior for non-normalized t.
    pub fn day(&self) -> f64 {
        (self.t / DAY).floor()
    }
    pub fn hour(&self) -> f64 {
        ((self.t % DAY) / 3_600.0).floor()
    }
    pub fn minute(&self) -> f64 {
        ((self.t % 3_600.0) / 60.0).floor()
    }
    pub fn kind(&self) -> TimetableKind {
        match self.day() {
            5.0 => TimetableKind::Saturday,
            6.0 => TimetableKind::Sunday,
            _ => TimetableKind::Weekday,
        }
    }
    pub fn night(&self) -> bool {
        self.hour() >= 22.0 || self.hour() < 6.0
    }
}

pub(crate) fn week_wrap(seconds: f64) -> f64 {
    ((seconds % WEEK) + WEEK) % WEEK
}

fn parse_linked_time(time: &str) -> Option<f64> {
    let bytes = time.as_bytes();
    // Exactly /^(\d{1,2})[:.](\d{2})$/; neither field is range-checked.
    let separator = bytes.len().checked_sub(3)?;
    if !(separator == 1 || separator == 2)
        || !matches!(bytes[separator], b':' | b'.')
        || !bytes[..separator].iter().all(u8::is_ascii_digit)
        || !bytes[separator + 1..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let hour: u32 = time[..separator].parse().ok()?;
    let minute: u32 = time[separator + 1..].parse().ok()?;
    Some(f64::from(hour % 24) * 3_600.0 + f64::from(minute) * 60.0)
}
