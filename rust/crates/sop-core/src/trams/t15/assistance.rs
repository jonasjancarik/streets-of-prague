//! Timers for the simulated front driving desk. These run on fixed game
//! ticks, never on a paint frame or the audio callback.
use super::{Controller, Supply};

#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Vigilance {
    pub idle: f64,
    pub tripped: bool,
    last: i8,
}

impl Vigilance {
    pub fn warning(self) -> bool {
        !self.tripped && self.idle >= 120.
    }

    pub(super) fn acknowledge(&mut self) {
        if !self.tripped {
            self.idle = 0.;
        }
    }

    /// Only changes to the driver's command or a limiter key count. The
    /// simulated force controller can change torque without any driver input.
    pub(super) fn step(&mut self, dt: f64, speed: f64, movement: f64) -> bool {
        let detent = (movement * 20.).round() as i8;
        if self.tripped && speed == 0. && detent < 0 {
            self.tripped = false;
        }
        if !self.tripped {
            if speed == 0. || self.last != detent {
                self.idle = 0.;
            } else {
                self.idle = (self.idle + dt).min(130.);
                self.tripped = self.idle >= 130.;
            }
        }
        self.last = detent;
        self.tripped
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Sand {
    /// Seconds of material at continuous flow. Shared estimate for all
    /// six outlets, not a quoted hopper capacity or a mass in kilograms.
    pub remaining: f32,
    pub manual: f32,
    pub active: bool,
    boost: f32,
}

impl Default for Sand {
    fn default() -> Self {
        Self {
            remaining: Self::FULL,
            manual: 0.,
            active: false,
            boost: 0.,
        }
    }
}

impl Sand {
    const FULL: f32 = 360.;
    pub fn percent(self) -> u8 {
        (100. * self.remaining / Self::FULL).ceil().clamp(0., 100.) as u8
    }
    pub fn press(&mut self) {
        self.manual = 1.25;
    }
    pub(super) fn flow(&mut self, dt: f32, automatic: bool, enabled: bool) -> f64 {
        // A short build-up avoids an instantaneous force spike on a wet rail.
        // Boost dies away behind the vehicle once the outlets shut.
        self.active = enabled && (self.manual > 0. || automatic) && self.remaining > 0.;
        self.manual = if enabled {
            (self.manual - dt).max(0.)
        } else {
            0.
        };
        if self.active {
            let time = dt.min(self.remaining);
            self.remaining -= time;
            self.boost = (self.boost + time * 4.).min(1.);
        } else {
            self.boost = (self.boost - dt * 2.).max(0.);
        }
        f64::from(self.boost)
    }
}

impl Controller {
    /// The separate rescue circuit needs battery power even with the drive
    /// switch off. Twisting the cap alone does not remake the traction circuit.
    pub fn rescue(&mut self, speed: f64) -> bool {
        if self.panel.supply == Supply::Disconnected {
            return false;
        }
        if self.rescue_latched {
            if speed == 0. {
                self.rescue_latched = false;
                self.panel.rescue_cutout = true;
            }
            return false;
        }
        self.rescue_latched = true;
        self.panel.rescue_cutout = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_handle_change_or_limiter_key_acknowledges_vigilance() {
        let mut c = Controller::default();
        for _ in 0..1200 {
            c.step(8., 0.1, 0., false);
        }
        c.step(8., 0.01, 0., false);
        assert!(c.panel.vigilance.warning());
        c.panel.turn = 1;
        c.feedback(2);
        c.step(8., 1., 0., false);
        assert!(c.panel.vigilance.warning());
        c.panel.select_speed(30);
        assert!(!c.panel.vigilance.warning());
        c.panel.vigilance.idle = 129.;
        c.step(8., 0.1, 1., false);
        assert_eq!(c.panel.vigilance.idle, 0.);
        c.panel.vigilance.idle = 125.;
        c.panel.trim_speed(29., 1);
        assert_eq!(c.panel.vigilance.idle, 0.);
        c.step(0., 10., 0., false);
        assert_eq!(c.panel.vigilance.idle, 0.);
    }
    #[test]
    fn vigilance_brakes_without_rail_magnets_and_requires_park() {
        let mut c = Controller::default();
        c.panel.vigilance.idle = 129.95;
        let mut v = c.step(8., 0.1, 0., false);
        assert!(v < 8. && c.panel.vigilance.tripped);
        assert_eq!(c.rail_n, 0.);
        assert!(!c.emergency);
        assert_eq!(c.handle, -1.);
        for _ in 0..100 {
            v = c.step(v, 0.1, 1., false);
        }
        assert_eq!(v, 0.);
        c.park();
        c.panel.select_speed(30);
        assert_eq!(c.step(0., 0.5, 1., false), 0.);
        c.step(0., 0.1, -1., false);
        assert!(!c.panel.vigilance.tripped);
        assert!(c.step(0., 0.5, 1., false) > 0.);
    }
    #[test]
    fn rescue_needs_battery_then_twist_and_switch_at_rest() {
        let mut c = Controller::default();
        c.panel.power(Supply::Off, 0.);
        c.panel.power(Supply::Disconnected, 0.);
        assert!(!c.rescue(0.) && !c.rescue_latched);
        c.panel
            .hold_battery(crate::trams::t15::BatteryKey::On, true, 5.);
        c.tick_panel(60.);
        assert!(c.rescue(0.));
        assert!(!c.rescue(3.) && c.rescue_latched);
        c.panel.power(Supply::Traction, 0.);
        assert!(!c.rescue(0.) && !c.rescue_latched);
        c.park();
        c.panel.power(Supply::Traction, 0.);
        assert_eq!(c.step(0., 0.2, 1., false), 0.);
        c.panel.power(Supply::Standby, 0.);
        c.panel.power(Supply::Traction, 0.);
        assert!(c.step(0., 0.2, 1., false) > 0.);
    }
    #[test]
    fn sand_improves_wet_adhesion_and_only_braking_triggers_automatic_flow() {
        let mut wet = Controller {
            wet: 1.,
            ..Default::default()
        };
        let mut assisted = wet;
        assisted.panel.sand.press();
        let normal = wet.step(5., 1., 1., false);
        let improved = assisted.step(5., 1., 1., false);
        assert!(wet.adhesion_limited && !wet.panel.sand.active);
        assert!(!assisted.adhesion_limited && assisted.panel.sand.active);
        assert!(improved > normal);
        let mut empty = wet;
        empty.panel.sand.remaining = 0.;
        assert!(wet.step(8., 1., -1., false) < empty.step(8., 1., -1., false));
        assert!(wet.panel.sand.active && !empty.panel.sand.active);
        assert_eq!(empty.panel.sand.percent(), 0);
        let mut c = Controller::default();
        c.panel.sand.press();
        c.step(0., 0.5, 0., false);
        let left = c.panel.sand.remaining;
        c.park();
        assert_eq!(c.panel.sand.remaining, left);
        for _ in 0..30 {
            c.step(5., 0.1, 0., false);
        }
        assert!(!c.panel.sand.active && c.panel.sand.remaining > left - 1.);
    }
}
