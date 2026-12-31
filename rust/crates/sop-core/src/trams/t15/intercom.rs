//! Three independent passenger intercom stations. DPP training notes p. 12
//! give the indication and repeat time. A passenger on a blocked platform
//! calling after a third reversal is a game event, not vehicle automation.
use super::Supply;

#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Intercom {
    /// 1, 2 and 3 from front to rear. Zero means no passenger on the line.
    pub station: u8,
    pub lifted: bool,
    pub travel: f32,
    pub waiting: u8,
    #[serde(skip)]
    previous: u8,
    elapsed: f64,
}

impl Intercom {
    pub fn toggle(&mut self) {
        if self.lifted {
            self.station = 0;
            self.elapsed = 0.;
        }
        self.lifted = !self.lifted;
        self.next_call();
    }

    fn next_call(&mut self) {
        if self.station == 0 && self.waiting != 0 {
            self.station = self.waiting.trailing_zeros() as u8 + 1;
            self.waiting &= self.waiting - 1;
            self.elapsed = 0.;
        }
    }

    fn request(&mut self, doors: u8) {
        for section in 0..3 {
            if doors & (3 << (section * 2)) != 0 && self.station != section + 1 {
                self.waiting |= 1 << section;
            }
        }
        self.next_call();
    }

    pub(in crate::trams) fn advance(&mut self, dt: f64, held: u8, supply: Supply) {
        if matches!(supply, Supply::Disconnected | Supply::Off) {
            *self = Self::default();
            return;
        }
        if self.station != 0 && !self.lifted {
            self.elapsed = (self.elapsed + dt) % 60.;
        }
        self.request(held & !self.previous);
        self.previous = held;
        let target = if self.lifted { 1. } else { 0. };
        let step = (dt as f32 * 3.2).min(1.);
        self.travel += (target - self.travel).clamp(-step, step);
    }

    /// The sound generator enforces its own envelope on pickup.
    pub fn ringing(&self) -> bool {
        self.station != 0 && !self.lifted && self.elapsed < 0.68
    }

    /// The receiver, pointer and coil use the same four-bit lift. Show
    /// the calling station only while unanswered. A lamp check lights 8.
    pub fn picture(&self, test: bool) -> u8 {
        let travel = self.travel * self.travel * (3. - 2. * self.travel);
        let digit = if test {
            8
        } else if !self.lifted && self.elapsed.fract() < 0.54 {
            self.station
        } else {
            0
        };
        (digit << 4) | (travel * 15.).round() as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_call_per_section_flashes_until_answered_and_repeats_after_a_minute() {
        for door in 0..6 {
            let mut tel = Intercom::default();
            let held = 1 << door;
            let number = 1 + door / 2;
            let power = Supply::Traction;
            tel.advance(0.1, held, power);
            assert_eq!(tel.picture(false) >> 4, number);
            assert!(tel.ringing());
            tel.advance(0.75, held, power);
            assert_eq!(tel.picture(false), 0);
            assert!(!tel.ringing());
            tel.advance(58.5, 0, power);
            assert!(!tel.ringing());
            tel.advance(0.75, held, power);
            assert!(tel.ringing());
            tel.toggle();
            assert!(!tel.ringing());
            assert_eq!(tel.station, number);
            assert_eq!(tel.picture(false) >> 4, 0);
            tel.advance(0.15, held, power);
            assert!((6..=8).contains(&(tel.picture(false) & 15)));
            tel.advance(0.30, held, power);
            assert_eq!(tel.picture(false), 15);
            assert_eq!(tel.picture(true), 0x8f);
            tel.toggle();
            tel.advance(0.35, held, power);
            assert_eq!((tel.station, tel.waiting, tel.picture(false)), (0, 0, 0));
            tel.advance(0.1, 0, power);
            tel.advance(0.1, held, power);
            assert!(tel.ringing());
        }
    }

    #[test]
    fn simultaneous_calls_keep_the_active_line_and_power_loss_clears_the_rack() {
        let mut tel = Intercom::default();
        tel.advance(0.1, 32, Supply::Traction);
        tel.advance(0.1, 63, Supply::Traction);
        assert_eq!((tel.station, tel.waiting), (3, 3));
        tel.toggle();
        tel.advance(1., 63, Supply::Traction);
        assert_eq!((tel.station, tel.waiting), (3, 3));
        tel.toggle();
        assert_eq!((tel.station, tel.waiting), (1, 2));
        assert!(tel.ringing());
        tel.toggle();
        tel.toggle();
        assert_eq!((tel.station, tel.waiting), (2, 0));
        tel.advance(0.1, 63, Supply::Disconnected);
        assert!(!tel.ringing());
        assert_eq!(tel.picture(false), 0);
        assert_eq!((tel.station, tel.waiting), (0, 0));
    }
}
