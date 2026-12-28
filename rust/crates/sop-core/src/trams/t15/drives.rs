//! Drive pairs on the four bogies. See the 2012 manual, pp. 12–14,
//! and docs/tram-15t-references.md for the simulator adaptations.
use super::{Page, Panel, Supply};

#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Drives {
    /// Each bit disconnects the two motors of one axle, A1 .. D2.
    isolated: u8,
    selected: u8,
    hp: bool,
}

impl Drives {
    pub fn isolated(self) -> u8 {
        self.isolated
    }
    pub fn selected(self) -> u8 {
        self.selected
    }
    pub fn hp_enabled(self) -> bool {
        self.hp
    }
    pub fn needs_hp(self) -> bool {
        (3..=7).contains(&self.isolated.count_ones())
    }

    pub(super) fn inhibited(self) -> bool {
        self.isolated == u8::MAX || (self.needs_hp() && !self.hp)
    }

    /// The table on the F screen is by *axle count*, not motor count.
    pub fn max_kmh(self) -> u8 {
        match self.isolated.count_ones() {
            0..=2 => 60,
            3..=5 => 40,
            6..=7 => 20,
            _ => 0,
        }
    }

    pub(super) fn powered_share(self) -> f64 {
        f64::from(self.isolated.count_zeros()) / 8.
    }

    /// Short-term reserve of the in-service motors is an estimate.
    /// Adhesion is bounded separately on just the powered wheelsets.
    pub(super) fn available_share(self) -> f64 {
        (self.powered_share() * 1.12).min(1.)
    }

    pub(super) fn brake(self, demand: f64, limit: f64, speed: f64, emergency: bool) -> (f64, f64) {
        let blend = (speed / 1.6).min(1.);
        let request = demand.min(limit);
        let electric = demand
            .min(68_000. * self.available_share())
            .min(limit * self.powered_share())
            * blend;
        // With one or two groups out there is no extra disc substitution
        // under ordinary braking. Retain the low-speed mechanical blend.
        let mechanical = if emergency || self.isolated == 0 || self.isolated.count_ones() >= 3 {
            request - electric
        } else {
            request * (1. - blend)
        };
        (electric, mechanical)
    }

    pub(super) fn reset_hp(&mut self) {
        self.hp = false;
    }
    pub(super) fn scroll(&mut self, down: bool) {
        self.selected = (self.selected + if down { 1 } else { 7 }) % 8;
    }
}

impl Panel {
    // Fault hardware isn't modelled. At rest in Standby the operator
    // picks a pair on F instead of waiting for a real fault report.
    fn can_isolate(&self, speed: f64) -> bool {
        speed == 0. && self.page == Page::Drive && self.supply == Supply::Standby
    }

    pub fn toggle_pair(&mut self, speed: f64) {
        if !self.can_isolate(speed) {
            return;
        }
        self.drives.isolated ^= 1 << self.drives.selected;
        // Each new configuration needs fresh confirmation, including
        // recovery after all eight pairs had been disconnected.
        self.drives.hp = false;
    }

    pub fn confirm_hp(&mut self, speed: f64) {
        if self.can_isolate(speed) && self.drives.needs_hp() {
            self.drives.hp = !self.drives.hp;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Controller, DisplayKey};
    use super::*;
    fn configured(n: u32) -> Drives {
        Drives {
            isolated: ((1u16 << n) - 1) as u8,
            ..Drives::default()
        }
    }

    #[test]
    fn only_a_stationary_standby_page_can_change_a_drive() {
        let mut c = Controller::default();
        let p = &mut c.panel;
        p.toggle_pair(0.);
        p.page = Page::Drive;
        p.toggle_pair(0.);
        assert_eq!(p.drives.isolated(), 0);
        p.power(Supply::Standby, 0.);
        p.toggle_pair(0.001);
        assert_eq!(p.drives.isolated(), 0);
        p.display(DisplayKey::Up, 0.);
        p.toggle_pair(0.);
        assert_eq!(p.drives.isolated(), 128);
        p.display(DisplayKey::Down, 0.);
        p.toggle_pair(0.);
        assert_eq!(p.drives.isolated(), 129);
        p.confirm_hp(0.);
        assert!(!p.drives.hp);
        p.display(DisplayKey::Down, 0.);
        p.toggle_pair(0.);
        assert!(p.drives.inhibited());
        p.power(Supply::Traction, 0.);
        p.confirm_hp(0.);
        assert!(p.interlocked());
        p.power(Supply::Standby, 0.);
        p.confirm_hp(0.);
        p.power(Supply::Traction, 0.);
        assert!(!p.interlocked());
        p.power(Supply::Standby, 0.);
        p.toggle_pair(0.);
        assert_eq!(p.drives.isolated(), 129);
        assert!(!p.drives.hp);
    }

    #[test]
    fn drive_table_and_newton_balance() {
        for n in 0..=8 {
            let d = configured(n);
            assert_eq!(d.max_kmh(), [60, 60, 60, 40, 40, 40, 20, 20, 0][n as usize]);
            assert_eq!(d.inhibited(), n >= 3);
            let (ed, disc) = d.brake(68_000., 94_000., 8., false);
            if n == 1 || n == 2 {
                assert!(ed < 68_000. && ed > 68_000. * d.powered_share());
                assert_eq!(disc, 0.);
            } else {
                assert_eq!(ed + disc, 68_000.);
            }
            if n >= 3 {
                assert!(disc > 0.);
            }
            let (e, b) = d.brake(68_000., 49_000., 8., true);
            assert_eq!(e + b, 49_000.);
            assert!(e <= 49_000. * d.powered_share());
            assert_eq!(d.brake(68_000., 49_000., 0., false), (0., 49_000.));
        }
    }

    #[test]
    fn reduced_drives_cannot_demand_full_power_or_clear_the_hp_ceiling() {
        for n in [3, 6, 8] {
            let mut c = Controller::default();
            c.panel.drives = configured(n);
            assert_eq!(c.step(0., 0.3, 1., false), 0.);
            c.panel.power(Supply::Standby, 0.);
            c.panel.page = Page::Drive;
            c.panel.confirm_hp(0.);
            c.panel.power(Supply::Traction, 0.);
            c.panel.select_speed(55);
            let max = f64::from(c.panel.drives.max_kmh()) / 3.6;
            let mut v = 0.;
            for _ in 0..4200 {
                v = c.step(v, 1. / 60., 1., false);
                assert!(v <= max + 1e-8);
            }
            if n == 8 {
                assert_eq!(v, 0.);
            } else {
                assert!(v > max - 0.31, "{n}: {v}");
            }
        }
    }
}
