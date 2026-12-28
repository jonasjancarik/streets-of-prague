//! Lumped DC feeder for the driven 15T. Vehicle and supply limits come
//! from the Libeňský most calculation in docs/tram-15t-references.md.
//! Resistance, efficiencies, battery capacity and appliance draws are
//! estimates. There is no substation or neighbouring-train simulation.
use super::{Exterior, Panel, Supply};

const OPEN_V: f64 = 648.;
const FEED_OHM: f64 = 0.04;
const MAX_LINE_A: f64 = 1200.;
const MAX_IN_W: f64 = 720_000.;
const MAX_AUX_W: f64 = 60_000.;
const DRIVE_EFF: f64 = 0.91;
const RETURN_EFF: f64 = 0.78;
const BATTERY_WH: f64 = 2400.;
const START_N: f64 = 58_000.;

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Electrical {
    pub line_v: f32,
    pub battery_v: f32,
    /// Positive at the collector when drawing, negative when returning.
    pub line_a: f32,
    pub aux_kw: f32,
    pub charging: bool,
    pub charge: f64,
    pub drawn_kwh: f64,
    pub returned_kwh: f64,
}

impl Default for Electrical {
    fn default() -> Self {
        Self {
            line_v: OPEN_V as f32,
            battery_v: 27.6,
            line_a: 0.,
            aux_kw: 0.,
            charging: true,
            charge: 0.91,
            drawn_kwh: 0.,
            returned_kwh: 0.,
        }
    }
}

impl Electrical {
    pub fn low_battery(&self) -> bool {
        self.battery_v > 0. && self.battery_v < 21.5
    }
    /// Two small meters. Reserve zero for a dead supply. Over the range
    /// actually driven by the solver the quantisation is at most 5 V / 0.5 V.
    pub fn meters(&self) -> u8 {
        let wire = if self.line_v == 0. {
            0
        } else {
            ((self.line_v - 540.) / 10.).round().clamp(1., 15.) as u8
        };
        let battery = (self.battery_v - 16.).round().clamp(0., 15.) as u8;
        wire | (battery << 4)
    }
    pub(super) fn disconnect(&mut self) {
        self.line_v = 0.;
        self.line_a = 0.;
        self.battery_v = 0.;
        self.aux_kw = 0.;
        self.charging = false;
    }
}

impl Panel {
    // At nominal 600 V the line and vehicle input ceilings coincide.
    // Apply the 1200 A limit to the whole draw, conservatively including
    // the auxiliaries, so the same ceiling governs power and indication.
    fn intake_w() -> f64 {
        MAX_IN_W.min((OPEN_V - MAX_LINE_A * FEED_OHM) * MAX_LINE_A)
    }
    fn on_line(&self) -> bool {
        self.equipment.powered()
            && matches!(self.supply, Supply::Standby | Supply::Traction)
            && self.point != 1
    }
    fn low_voltage_w(&self) -> f64 {
        let lights = match self.exterior {
            Exterior::Off => 0.,
            Exterior::Position => 110.,
            Exterior::Dipped => {
                if self.full_beam() {
                    520.
                } else {
                    330.
                }
            }
        };
        let rack = if self.starting() { 420. } else { 275. };
        let cooling = if self.equipment.cooling_s > 0. && self.supply != Supply::Traction {
            480.
        } else {
            0.
        };
        let doors = if self.equipment.passengers { 380. } else { 0. };
        let wipe = if self.sweep.phase > 0. { 115. } else { 0. };
        // Kovoplast Z 600 (2318) inserts in the two Z 605 mirror heads,
        // each rated 30 W at 24 V. This is a load on the battery bus too.
        let mirrors = if self.heaters[1] > 0. { 2. * 30. } else { 0. };
        rack + lights + cooling + doors + wipe + mirrors + f64::from(self.cabin.min(2)) * 44.
    }
    fn charger_w(&self) -> f64 {
        ((1. - self.electrical.charge) * 10_000.).clamp(0., 900.)
    }
    fn auxiliary_w(&self) -> f64 {
        let e = &self.equipment;
        let blower = if e.running(self.supply) && e.enabled {
            f64::from(e.blower)
        } else {
            0.
        };
        let saloon = match e.in_salon(self.supply) {
            2 => 37_000.,
            1 => 3_800.,
            _ => 0.,
        };
        let heating = if self.heaters[0] > 0. { 1_800. } else { 0. }
            + if self.heaters[2] > 0. { 600. } else { 0. };
        (self.low_voltage_w() + 2_500. + 6_200. * blower + saloon + heating + self.charger_w())
            .min(MAX_AUX_W)
    }

    pub(super) fn drive_force(&self, speed: f64) -> f64 {
        let power = (Self::intake_w() - self.auxiliary_w()) * DRIVE_EFF;
        START_N.min(power / speed.max(1.)) * self.drives.available_share()
    }

    pub(super) fn meter(&mut self, dt: f64, wheel_w: f64) {
        if self.supply == Supply::Disconnected {
            self.electrical.disconnect();
            return;
        }
        let line = self.on_line();
        let wired = self.equipment.powered();
        let low_w = self.low_voltage_w();
        let aux = if line { self.auxiliary_w() } else { low_w };
        let charge_w = self.charger_w();
        let e = &mut self.electrical;
        e.aux_kw = (aux / 1_000.) as f32;
        e.charging = line;
        if line {
            let machine = if wheel_w > 0. {
                wheel_w / DRIVE_EFF
            } else {
                wheel_w * RETURN_EFF
            };
            let net = (machine + aux).clamp(-MAX_IN_W, Self::intake_w());
            // Solve P = I(U0 - RI) on the low-current branch. This form
            // also works at zero current and during regeneration.
            let amps = 2. * net / (OPEN_V + (OPEN_V * OPEN_V - 4. * FEED_OHM * net).sqrt());
            e.line_a = amps as f32;
            e.line_v = (OPEN_V - FEED_OHM * amps) as f32;
            e.drawn_kwh += net.max(0.) * dt / 3_600_000.;
            e.returned_kwh += (-net).max(0.) * dt / 3_600_000.;
            e.charge = (e.charge + dt * charge_w * 0.88 / (BATTERY_WH * 3600.)).min(1.);
            e.battery_v = 27.6;
        } else {
            // A currentless point still has a live wire. Without a receptive
            // line the electric brake dissipates heat rather than feeding it.
            e.line_a = 0.;
            e.line_v = if wired { OPEN_V as f32 } else { 0. };
            e.charge = (e.charge - dt * low_w / (BATTERY_WH * 3600.)).max(0.);
            let knee = (1. - e.charge / 0.15).max(0.);
            e.battery_v = (24. + 1.4 * e.charge - 6.5 * knee * knee - low_w * 0.00055) as f32;
            if e.battery_v < 18. {
                // Automatic undervoltage protection bypasses the operator's
                // shutdown sequence. Keep the energy counters and residual SOC.
                self.supply = Supply::Off;
                self.equipment.cooling_s = 0.;
                self.power(Supply::Disconnected, 0.);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trams::t15::Controller;
    #[test]
    fn both_mirror_heaters_draw_once_on_the_low_voltage_bus() {
        let mut p = Panel::default();
        p.supply = Supply::Standby;
        let low = p.low_voltage_w();
        let total = p.auxiliary_w();
        p.heaters[1] = 60.;
        assert_eq!(p.low_voltage_w() - low, 60.);
        assert!((p.auxiliary_w() - total - 60.).abs() < 1e-6);
        p.heaters[1] = 0.;
        assert_eq!(p.low_voltage_w(), low);
    }

    #[test]
    fn propulsion_sags_the_line_and_regeneration_lifts_it() {
        let mut c = Controller::default();
        c.handle = 1.;
        c.step(15., 0.1, 1., false);
        let a = c.panel.electrical;
        assert!(a.line_v >= 600. && a.line_v < 620.);
        assert!(a.line_a > 1100. && a.line_a <= 1200.);
        assert!((a.drawn_kwh - f64::from(a.line_v * a.line_a) * 0.1 / 3_600_000.).abs() < 1e-7);
        c.handle = -1.;
        c.step(15., 0.1, -1., false);
        let b = c.panel.electrical;
        assert!(b.line_v > OPEN_V as f32 && b.line_a < 0.);
        assert_eq!(b.drawn_kwh, a.drawn_kwh);
        assert!(b.returned_kwh > 0.);
        assert!((a.meters() & 15) < (b.meters() & 15));
        c.panel.point_pulse(false);
        c.step(10., 0.1, -1., false);
        let off = c.panel.electrical;
        assert!(c.electric_n > 0.);
        assert_eq!(off.line_a, 0.);
        assert_eq!(off.returned_kwh, b.returned_kwh);
        assert!(!off.charging && off.line_v > 0.);
    }
    #[test]
    fn only_electric_wheel_work_can_return_power() {
        let mut c = Controller::default();
        c.rescue_latched = true;
        c.step(12., 0.1, 0., false);
        assert!(c.mechanical_n > 0. && c.rail_n > 0.);
        assert_eq!(c.panel.electrical.returned_kwh, 0.);
        let aux = c.panel.electrical.aux_kw;
        c.panel.heat(0);
        c.park_tick(1., 0.);
        assert!(c.panel.electrical.aux_kw > aux);
        assert!(c.panel.electrical.drawn_kwh > 0.);
        c.panel.power(Supply::Standby, 0.);
        c.park_tick(1., 0.);
        assert!(c.panel.electrical.charging);
    }
    #[test]
    fn collector_loss_discharges_and_a_low_battery_warns_before_cutoff() {
        let mut c = Controller::default();
        c.panel
            .equipment
            .request_collector(false, 0., Supply::Traction);
        c.tick_panel(3.);
        let before = c.panel.electrical.charge;
        c.step(0., 1., 1., false);
        let off = c.panel.electrical;
        assert!(off.charge < before && !off.charging);
        assert_eq!(off.meters() & 15, 0);
        assert_eq!(off.drawn_kwh, 0.);
        c.panel.electrical.charge = 0.035;
        c.park_tick(1., 0.);
        assert!(c.panel.electrical.low_battery());
        c.panel.electrical.charge = 0.001;
        c.park_tick(60., 0.);
        assert_eq!(c.panel.supply, Supply::Disconnected);
        assert_eq!(c.panel.electrical.meters(), 0);
    }
}
