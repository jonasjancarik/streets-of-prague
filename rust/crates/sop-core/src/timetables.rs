//! Source tram/metro schedule arithmetic only. No transit movement or identities.
use crate::{
    clock::{Clock, TimetableKind, WEEK, week_wrap},
    money::{js_max, js_min, js_round},
};

pub const MEAN_SPEED: f64 = 5.5;
pub const MANAGE: f64 = 2.0;

#[derive(Clone, Debug)]
pub struct HourlySchedule {
    weekday: [f64; 24],
    saturday: [f64; 24],
    sunday: [f64; 24],
}

impl HourlySchedule {
    /// Extraction is deliberately narrower than the source's shallow JSON parser.
    /// Negative finite rates retain their source arithmetic; missing/nonfinite
    /// entries are not admitted as a runnable schedule.
    pub fn new(weekday: [f64; 24], saturday: [f64; 24], sunday: [f64; 24]) -> Option<Self> {
        weekday
            .iter()
            .chain(&saturday)
            .chain(&sunday)
            .all(|v| v.is_finite())
            .then_some(Self {
                weekday,
                saturday,
                sunday,
            })
    }

    pub fn row(&self, kind: TimetableKind) -> &[f64; 24] {
        match kind {
            TimetableKind::Weekday => &self.weekday,
            TimetableKind::Saturday => &self.saturday,
            TimetableKind::Sunday => &self.sunday,
        }
    }

    pub fn per_hour(&self, clock: &Clock) -> Option<f64> {
        self.at(clock.kind(), clock.hour())
    }

    fn at(&self, kind: TimetableKind, hour: f64) -> Option<f64> {
        if !(0.0..24.0).contains(&hour) || hour.fract() != 0.0 {
            return None;
        }
        Some(self.row(kind)[hour as usize])
    }

    /// Source Metro.opens scans the current day's row even across midnight.
    /// This is not a calendar-aware next-departure search.
    pub fn metro_opens(&self, clock: &Clock) -> Option<f64> {
        for h in 1..=24 {
            let hour = (clock.hour() + f64::from(h)) % 24.0;
            if self.at(clock.kind(), hour).is_some_and(|rate| rate > 0.0) {
                return Some(hour);
            }
        }
        None
    }
}

#[derive(Clone, Debug)]
pub struct TramTimetable {
    pub night: bool,
    pub per_hour: Option<HourlySchedule>,
}

impl TramTimetable {
    pub fn trips_per_hour(&self, clock: &Clock) -> Option<f64> {
        if let Some(table) = &self.per_hour {
            return table.per_hour(clock);
        }
        let night = clock.hour() < 5.0;
        Some(if self.night == night {
            if night { 3.0 } else { 7.5 }
        } else {
            0.0
        })
    }

    /// Source scalar target; callers must bound it before any allocation/spawn.
    /// Keeping it floating point avoids unchecked float-to-count conversions.
    pub fn target(&self, path_length: f64, clock: &Clock) -> f64 {
        let n = self.trips_per_hour(clock).unwrap_or(f64::NAN);
        if n > 0.0 {
            js_max(1.0, js_round((path_length * n) / (MEAN_SPEED * 3_600.0)))
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TramScheduleUpdate {
    pub clock_step: f64,
    /// Call lay before manage. Its owner must retain rider/driven/forPlayer trams.
    pub relayout: bool,
    pub manage: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct TramScheduleClock {
    pub clock_t: f64,
    pub manage_t: f64,
}

impl TramScheduleClock {
    pub fn new(clock: &Clock) -> Self {
        Self {
            clock_t: clock.t,
            manage_t: 0.0,
        }
    }

    /// The prefix of source Trams.update, before any geometry or movement work.
    pub fn update(&mut self, clock: &Clock, dt: f64) -> TramScheduleUpdate {
        let step = week_wrap(clock.t - self.clock_t);
        self.clock_t = clock.t;
        let relayout = js_min((step - dt).abs(), WEEK - step) > 120.0;
        self.manage_t -= dt;
        let manage = self.manage_t < 0.0;
        if manage {
            self.manage_t = MANAGE;
        }
        TramScheduleUpdate {
            clock_step: step,
            relayout,
            manage,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MetroClockProgress {
    pub t: f64,
}

impl MetroClockProgress {
    /// Exact source Metro.moveTo rule. Caller owns ride/skip/arrival transitions.
    pub fn move_to(&mut self, clock: &mut Clock, t: f64) {
        clock.advance(js_max(0.0, t - self.t));
        self.t = js_max(self.t, t);
    }
}
