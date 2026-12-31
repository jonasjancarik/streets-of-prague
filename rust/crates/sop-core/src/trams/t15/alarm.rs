//! One-shot alert on the vehicle clock. DPP lists the dot-key readouts,
//! but gives no sequence for the alarm. This one edits a minute of day.
use super::{Page, Panel};

#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Alarm {
    pub clock_min: u16,
    pub target: Option<u16>,
    pub draft: u16,
    pub ringing_s: f64,
}

impl Alarm {
    pub fn tick(&mut self, clock: f64, dt: f64) {
        let now = (clock.rem_euclid(86400.) / 60.) as u16;
        self.ringing_s = (self.ringing_s - dt).max(0.);
        if let Some(target) = self.target {
            // The clock wraps at the end of the simulation week. Also
            // allow for a skipped minute without triggering twice or
            // interpreting a small backward correction as almost a day.
            let elapsed = (now + 1440 - self.clock_min) % 1440;
            let until = (target + 1440 - self.clock_min) % 1440;
            if elapsed < 720 && until > 0 && until <= elapsed {
                self.target = None;
                self.ringing_s = 8.;
            }
        }
        self.clock_min = now;
    }
    pub(super) fn edit(&mut self) {
        self.draft = self.target.unwrap_or((self.clock_min + 5) % 1440);
    }
    pub(super) fn turn(&mut self, down: bool) {
        self.draft = (self.draft + if down { 1439 } else { 1 }) % 1440;
    }
    pub(super) fn confirm(&mut self) {
        self.target = (self.target != Some(self.draft)).then_some(self.draft);
        self.ringing_s = 0.;
    }
}

impl Panel {
    /// Lower readout, 12 bits. The two other dot-key sheets replace it
    /// with a signed temperature or the alarm editor. All six stop bits
    /// are still available to the route terminal.
    pub fn small_readout(&self) -> u32 {
        match self.page {
            Page::Outside => {
                (self.equipment.outside_c * 10.).round().clamp(-512., 511.) as i32 as u32 & 1023
            }
            Page::Alarm => {
                u32::from(self.alarm.draft)
                    | (u32::from(self.alarm.target == Some(self.alarm.draft)) << 11)
            }
            _ => (self.trip_m / 100.) as u32 & 4095,
        }
    }
    /// The upper counter starts at handover. The bank does not contain
    /// lifetime mileage. Show whole km above and tenths below, as on U11.
    pub fn counter_word(&self) -> u16 {
        let km = ((self.mileage_m / 1000.) as u32 & 1023) as u16;
        let high = ((self.trip_m / 100.) as u32 >> 12) as u16;
        km | (u16::from(self.alarm.target.is_some()) << 10)
            | (u16::from(self.alarm.ringing_s > 0.) << 11)
            | (high << 12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trams::t15::{Controller, DisplayKey as Key, Supply};

    #[test]
    fn dot_cycles_instruments_without_resetting_distance_or_losing_the_sign() {
        let mut c = Controller::default();
        let p = &mut c.panel;
        p.trip_m = 413_488.;
        p.mileage_m = 423_918.;
        p.equipment.outside_c = -12.75;
        p.display(Key::Trip, 0.);
        assert_eq!(p.page, Page::Trip);
        assert_eq!(p.counter_word() & 1023, 423);
        assert_eq!(
            (u32::from(p.counter_word()) & 0xf000) | p.small_readout(),
            4134
        );
        p.display(Key::Trip, 0.);
        assert_eq!(p.page, Page::Outside);
        assert_eq!(p.small_readout(), 1024 - 128);
        p.display(Key::Trip, 0.);
        assert_eq!(p.page, Page::Alarm);
        p.display(Key::Trip, 0.);
        assert_eq!(p.page, Page::Gauges);
        assert_eq!(p.trip_m, 413_488.);
        p.display(Key::Trip, 0.);
        p.display(Key::Enter, 0.);
        assert_eq!(p.small_readout(), 0);
        assert_eq!(p.counter_word(), 423);
    }

    #[test]
    fn alarm_uses_the_same_minute_as_the_clock_and_rings_only_once_on_wrap() {
        let mut c = Controller::default();
        let p = &mut c.panel;
        p.alarm.tick(604_800. - 4. * 60., 0.);
        let open = |p: &mut Panel| {
            for _ in 0..3 {
                p.display(Key::Trip, 0.);
            }
            assert_eq!(p.page, Page::Alarm);
        };
        open(p);
        assert_eq!(p.alarm.draft, 1);
        p.display(Key::Down, 0.);
        p.display(Key::Down, 0.);
        assert_eq!(p.alarm.draft, 1439);
        p.display(Key::Up, 0.);
        p.display(Key::Enter, 0.);
        assert_eq!(p.alarm.target, Some(0));
        p.alarm.tick(604_799.99, 0.1);
        assert_eq!(p.alarm.ringing_s, 0.);
        p.alarm.tick(0., 0.01);
        assert_eq!(p.alarm.target, None);
        assert_eq!(p.alarm.ringing_s, 8.);
        p.alarm.tick(9., 9.);
        assert_eq!(p.alarm.ringing_s, 0.);
        open(p);
        p.display(Key::Enter, 0.);
        open(p);
        assert_eq!(p.small_readout(), 2048 + 5);
        p.display(Key::Enter, 0.);
        assert_eq!(p.alarm.target, None);
        open(p);
        p.display(Key::Enter, 0.);
        p.power(Supply::Standby, 0.);
        p.power(Supply::Off, 0.);
        assert_eq!(p.alarm.target, None);
    }
}
