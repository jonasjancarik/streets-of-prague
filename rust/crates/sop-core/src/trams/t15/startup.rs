//! Historical DPP 15T desk sequence, pp. 2 and 16 of the training booklet.
//! Count contact time on the simulation clock. A short click, two separate
//! presses, a pause or the presentation frame rate cannot shortcut the boot.
use super::{Panel, Supply};

const CONNECT_S: f64 = 5.;
const BOOT_S: f64 = 60.;
// The faults section on printed page 12 gives the same approximate
// duration for the emergency cooling override as the protected on button.
const FORCE_S: f64 = CONNECT_S;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize)]
pub enum BatteryKey {
    #[default]
    Released,
    On,
    Off,
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Startup {
    pub key: BatteryKey,
    pub held_s: f64,
    pub boot_s: f64,
    pub pending_off: bool,
}

impl Panel {
    pub fn starting(&self) -> bool {
        self.startup.boot_s > 0.
    }

    /// The unpowered switch still travels. Only a parked, eligible car
    /// accumulates contact time. Releasing ON has no switching effect.
    pub(crate) fn hold_battery(&mut self, key: BatteryKey, parked: bool, dt: f64) {
        use BatteryKey::{Off, On, Released};
        let startup = &mut self.startup;
        if key != startup.key {
            startup.key = key;
            startup.held_s = 0.;
        }
        let eligible = (key == On && self.supply == Supply::Disconnected)
            || (key == Off && self.supply == Supply::Off);
        if key == Released || !parked || !eligible {
            startup.held_s = 0.;
            return;
        }
        startup.held_s += dt;
        if key == On && startup.held_s + 1e-8 >= CONNECT_S {
            self.supply = Supply::Off;
            startup.held_s = 0.;
            startup.boot_s = BOOT_S;
        } else if key == Off && startup.held_s + 1e-8 >= FORCE_S {
            self.equipment.cooling_s = 0.;
            self.power(Supply::Disconnected, 0.);
        }
    }

    pub(super) fn tick_startup(&mut self, dt: f64) {
        let start = &mut self.startup;
        start.boot_s = (start.boot_s - dt).max(0.);
        if start.boot_s < 1e-8 {
            start.boot_s = 0.;
        }
        if start.pending_off && self.equipment.cooling_s == 0. {
            self.power(Supply::Disconnected, 0.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trams::t15::{Controller, Mode};
    fn cold() -> Controller {
        let mut c = Controller::default();
        c.panel.power(Supply::Off, 0.);
        c.panel.power(Supply::Disconnected, 0.);
        c
    }

    #[test]
    fn short_contacts_and_an_unparked_controller_cannot_start_a_cold_desk() {
        let mut c = cold();
        let p = &mut c.panel;
        for _ in 0..3 {
            p.hold_battery(BatteryKey::On, true, 4.99);
            p.hold_battery(BatteryKey::Released, true, 0.);
        }
        p.hold_battery(BatteryKey::On, false, 6.);
        assert_eq!(p.startup.held_s, 0.);
        for state in [Supply::Off, Supply::Standby, Supply::Traction] {
            p.power(state, 0.);
            assert_eq!(p.supply, Supply::Disconnected);
        }
    }

    #[test]
    fn five_seconds_then_a_full_minute_then_standby_before_drive() {
        let mut c = cold();
        for n in 1..=300 {
            c.tick_panel(1. / 60.);
            c.panel.hold_battery(BatteryKey::On, true, 1. / 60.);
            assert_eq!(c.panel.starting(), n == 300);
        }
        assert_eq!(c.panel.supply, Supply::Off);
        assert_eq!(c.panel.startup.boot_s, 60.);
        for n in 1..=3600 {
            c.panel.hold_battery(BatteryKey::Released, true, 1. / 60.);
            c.panel.power(Supply::Standby, 0.);
            assert_eq!(c.step(0., 1. / 60., 1., false), 0.);
            c.tick_panel(1. / 60.);
            assert_eq!(c.panel.starting(), n < 3600);
        }
        c.panel.power(Supply::Traction, 0.);
        assert_eq!(c.panel.supply, Supply::Off);
        c.panel.power(Supply::Standby, 0.);
        c.panel.power(Supply::Traction, 0.);
        assert!(c.step(0., 0.2, 1., false) > 0.);
    }

    #[test]
    fn heater_cooldown_can_finish_be_cancelled_or_be_overridden() {
        let mut c = Controller::default();
        c.panel.equipment.mode = Mode::Heat;
        c.tick_panel(24.);
        c.panel.power(Supply::Disconnected, 0.);
        assert_eq!(c.panel.supply, Supply::Traction);
        c.panel.power(Supply::Off, 0.);
        c.panel.power(Supply::Disconnected, 0.);
        assert!(c.panel.startup.pending_off);
        c.tick_panel(2.);
        assert_eq!(c.panel.supply, Supply::Off);
        assert!(c.panel.equipment.blower > 0.);
        let mut resumed = c;
        resumed.panel.power(Supply::Standby, 0.);
        resumed.tick_panel(60.);
        assert_eq!(resumed.panel.supply, Supply::Standby);
        let mut forced = c;
        forced.panel.hold_battery(BatteryKey::Off, true, FORCE_S);
        assert_eq!(forced.panel.supply, Supply::Disconnected);
        c.tick_panel(60.);
        assert_eq!(c.panel.supply, Supply::Disconnected);
        assert!(!c.panel.startup.pending_off);
    }
}
