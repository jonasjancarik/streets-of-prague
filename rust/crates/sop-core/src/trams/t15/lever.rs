//! Commands from the left-hand master controller. The intermediate
//! position is a power controller, separate from the LCD speed limiter.
use super::{Controller, Panel, Supply};

/// A physical grip has a little free play. The mouse / touch capture
/// resolves this from travel in window units, independently of zoom.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Lever {
    #[default]
    Coast,
    Detent,
    Feather,
    Rail(u8),
    Proportional(f64),
}

impl Lever {
    pub fn from_travel(y: f64) -> Self {
        match y {
            a if a > 0.075 && a <= 0.205 => Self::Detent,
            a if a > 0.205 => Self::Proportional(((a - 0.205) / 0.795).min(1.)),
            a if a <= -1.30 => Self::Rail(2),
            a if a <= -1.13 => Self::Rail(1),
            a if a < -0.17 => Self::Proportional(((a + 0.17) / 0.83).max(-1.)),
            a if a < -0.075 => Self::Feather,
            _ => Self::Coast,
        }
    }

    pub fn value(self) -> f64 {
        match self {
            Self::Coast => 0.,
            Self::Detent => 0.14,
            Self::Feather => -0.12,
            Self::Rail(_) => -1.,
            Self::Proportional(a) => a,
        }
    }
}

impl Panel {
    pub fn flash_lights(&mut self) {
        // The left end button extinguishes a latched high beam.
        self.flash = if self.high_beam { 0. } else { 0.45 };
        self.high_beam = false;
    }

    pub fn full_beam(&self) -> bool {
        self.high_beam || self.flash > 0.
    }
}

impl Controller {
    /// The cab switch is separate from all passenger door releases.
    /// Closing is always possible. A stopped car on a downhill roll
    /// release or with a live traction request is not yet parked.
    pub fn request_cab(&mut self, open: bool, speed: f64) {
        if !open
            || (speed == 0.
                && self.grip_position(speed) == -1.
                && self.panel.supply != Supply::Disconnected
                && !self.panel.starting())
        {
            self.panel.cab_open = open;
        }
    }

    /// A rightward tap has a single effect. Passenger exchange itself
    /// stays with the door command owner, including warning and obstruction.
    pub fn tip_right(&mut self, speed: f64, open: bool, locked: bool) -> bool {
        let p = &mut self.panel;
        if p.supply != Supply::Traction {
            return false;
        }
        p.tilt = 0.36;
        if p.vigilance.warning() {
            p.vigilance.acknowledge();
        } else if speed > 0. {
            p.limit = 0;
        } else if open || p.cab_open {
            // The controller can be tipped even when only the driver's
            // door is open. Do not release the holding brake on this tap.
            p.cab_open = false;
            return open;
        } else if !locked
            && !p.interlocked()
            && !p.vigilance.tripped
            && !self.rescue_latched
            && !self.emergency_latched
            && self.grade < 0.
        {
            self.roll_release = 0.42;
        }
        false
    }

    pub fn rail_stage(&self) -> u8 {
        self.panel.rail_stage.max(self.lever_rail)
    }
    pub fn grip_position(&self, speed: f64) -> f64 {
        if self.lever_rail > 0 {
            return -1. - 0.115 * f64::from(self.lever_rail);
        }
        if self.small_brake.is_some() && self.handle <= 0. {
            return -0.12;
        }
        if self.cruise.is_some() && self.handle >= 0. {
            return 0.14;
        }
        if speed < 0.015 && self.handle <= 0. && self.roll_release <= 0. {
            -1.
        } else {
            self.handle
        }
    }

    /// The intermediate position applies only enough traction to reach
    /// walking speed or maintain the entry speed. It never commands braking
    /// on a descent. Resistance and gradient are from the same integrator.
    pub(super) fn governed_thrust(&mut self, speed: f64, dt: f64) -> f64 {
        let kmh = *self.cruise.get_or_insert((speed * 3.6).max(5.));
        let error = kmh / 3.6 - speed;
        let support = (self.resistance(speed) + self.mass() * 9.81 * self.grade)
            / self.available(speed).max(1.);
        let target = (support + error * 0.94).clamp(0., 1.);
        // Entering with the handle fully forward must not carry the old
        // acceleration beyond the captured speed as the controller settles.
        let room = (support
            + error.max(0.) * self.mass() / (self.available(speed).max(1.) * dt.max(0.001)))
        .max(0.);
        self.handle = self.handle.min(room);
        target
    }

    /// A small pull near coast holds entry speed on falling grades.
    /// On a rising grade the brake relaxes and cannot call for power.
    pub(super) fn feather(&mut self, speed: f64) -> f64 {
        let at = *self.small_brake.get_or_insert(speed * 3.6);
        let downhill = -(self.resistance(speed) + self.mass() * 9.81 * self.grade) / 68_000.;
        -(downhill + (speed - at / 3.6) * 0.82).clamp(0., 1.)
    }
    pub(super) fn resistance(&self, speed: f64) -> f64 {
        1_500. + 5. * speed * speed
    }
    pub(super) fn available(&self, speed: f64) -> f64 {
        self.panel.drive_force(speed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_dead_band_and_detent() {
        assert_eq!(Lever::from_travel(0.03), Lever::Coast);
        assert_eq!(Lever::from_travel(0.14), Lever::Detent);
        assert_eq!(Lever::from_travel(-1.01), Lever::Proportional(-1.));
        assert_eq!(Lever::from_travel(2.), Lever::Proportional(1.));
        assert!(Lever::from_travel(0.265).value() < 0.1);
    }
    #[test]
    fn walking_speed_cruise_and_speed_ceiling_behave_differently_downhill() {
        let mut c = Controller::default();
        let mut v = 0.;
        let detent =
            |c: &mut Controller, speed: f64| c.advance(speed, 1. / 60., 0., false, Lever::Detent);
        for _ in 0..600 {
            v = detent(&mut c, v);
        }
        assert!((v * 3.6 - 5.).abs() < 0.01);
        assert_eq!(c.cruise, Some(5.));
        c.step(v, 1. / 60., 0., false);
        assert_eq!(c.cruise, None);
        c.grade = 0.025;
        c.handle = 1.;
        v = 8.;
        for _ in 0..600 {
            v = detent(&mut c, v);
        }
        assert!((v - 8.).abs() < 0.01);
        c.grade = -0.043;
        for _ in 0..180 {
            v = detent(&mut c, v);
            assert_eq!(c.electric_n + c.mechanical_n, 0.);
        }
        assert!(v > 8.85);
        c.panel.select_speed(30);
        for _ in 0..300 {
            v = detent(&mut c, v);
        }
        assert!(v * 3.6 < 31. && c.electric_n > 0.);
        assert!(!c.tip_right(v, false, false));
        assert_eq!(c.panel.limit, 0);
    }
    #[test]
    fn small_brake_uses_no_power_and_two_rail_positions_are_momentary() {
        let mut c = Controller::default();
        c.grade = -0.04;
        let mut v = 9.;
        for _ in 0..300 {
            v = c.advance(v, 1. / 60., 0., false, Lever::from_travel(-0.12));
        }
        assert!((v - 9.).abs() < 0.03 && c.electric_n > 0.);
        c.grade = 0.04;
        for _ in 0..120 {
            v = c.advance(v, 1. / 60., 0., false, Lever::Feather);
            assert!(c.handle <= 0.);
        }
        assert!(v < 8.5);
        for (pull, force) in [(-1., 0.), (-1.17, 37_500.), (-1.33, 75_000.), (0., 0.)] {
            c.advance(v, 1. / 60., 0., false, Lever::from_travel(pull));
            assert_eq!(c.rail_n, force);
            assert!(!c.emergency_latched);
        }
    }
    #[test]
    fn jamb_and_tip_obey_the_parked_position_and_the_whole_door_stroke() {
        let mut c = Controller::default();
        c.grade = -0.024;
        c.request_cab(true, 0.01);
        assert!(!c.panel.cab_open);
        c.handle = 0.1;
        c.request_cab(true, 0.);
        assert!(!c.panel.cab_open);
        c.handle = 0.;
        c.roll_release = 0.2;
        c.request_cab(true, 0.);
        assert!(!c.panel.cab_open);
        c.roll_release = 0.;
        c.request_cab(true, 0.);
        assert!(c.panel.cab_open);
        c.tick_panel(0.5);
        assert_eq!(c.panel.cab_stroke, 0.5);
        assert!(!c.tip_right(0., false, false));
        assert!(!c.panel.cab_open);
        assert_eq!(c.roll_release, 0.);
        c.tick_panel(0.25);
        assert!(c.panel.interlocked());
        assert_eq!(c.step(0., 1. / 60., 1., false), 0.);
        c.request_cab(true, 0.);
        assert!(c.tip_right(0., true, true));
        assert!(!c.panel.cab_open);
        c.tick_panel(0.26);
        assert_eq!(c.panel.cab_stroke, 0.);
        assert!(!c.panel.interlocked());
        c.panel.supply = Supply::Disconnected;
        c.request_cab(true, 0.);
        assert!(!c.panel.cab_open);
    }

    #[test]
    fn lateral_tap_performs_one_action_and_respects_interlocks() {
        let mut c = Controller::default();
        c.panel.limit = 15;
        c.panel.vigilance.idle = 125.;
        assert!(!c.tip_right(5., false, false));
        assert_eq!(c.panel.limit, 15);
        assert_eq!(c.panel.vigilance.idle, 0.);
        c.grade = -0.025;
        assert!(c.tip_right(0., true, true));
        assert_eq!(c.roll_release, 0.);
        c.tip_right(0., false, true);
        assert_eq!(c.roll_release, 0.);
        c.tip_right(0., false, false);
        assert!(c.step(0., 0.025, 0., false) > 0.);
        c.park();
        assert_eq!(c.step(0., 0.025, 0., false), 0.);
        c.grade = 0.015;
        c.tip_right(0., false, false);
        assert_eq!(c.step(0., 0.025, 0., false), 0.);
        c.panel.flash_lights();
        assert!(c.panel.full_beam());
        c.tick_panel(0.55);
        assert!(!c.panel.full_beam());
        c.panel.high_beam = true;
        c.panel.flash_lights();
        assert!(!c.panel.full_beam());
    }
}
