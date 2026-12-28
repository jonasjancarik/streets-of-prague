//! Mechanical seat adjustments. The 9326 photograph shows the folded
//! right arm and two coloured tabs. Detents and travel are estimates.
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Chair {
    height: i8,
    lift_mm: f32,
    lowered: bool,
    fold: f32,
}

impl Chair {
    /// An adjustment is available at rest, including with the battery off.
    pub fn raise(&mut self, up: bool, speed: f64) {
        if speed == 0. {
            self.height = (self.height + if up { 1 } else { -1 }).clamp(-2, 2);
        }
    }

    pub fn toggle_arm(&mut self, speed: f64) {
        if speed == 0. {
            self.lowered = !self.lowered;
        }
    }

    pub(super) fn step(&mut self, dt: f32) {
        let travel = dt * 75.;
        let rotation = dt / 0.62;
        let error = f32::from(self.height) * 20. - self.lift_mm;
        self.lift_mm += error.clamp(-travel, travel);
        let target = if self.lowered { 1. } else { 0. };
        self.fold += (target - self.fold).clamp(-rotation, rotation);
    }

    /// The mesh, eye and hit tests all use the same millimetre steps.
    pub fn setting(self) -> u8 {
        (self.lift_mm + 40.).round() as u8
    }

    pub fn offset(self) -> f64 {
        (f64::from(self.setting()) - 40.) * 0.001
    }

    pub fn arm(self) -> f32 {
        let f = self.fold;
        (f * f * (3. - 2. * f) * 255.).round() / 255.
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Controller, Supply};
    use super::*;

    #[test]
    fn both_stops_and_mid_stroke_reversal_are_mechanical() {
        let mut c = Controller::default();
        c.panel.supply = Supply::Disconnected;
        assert_eq!(c.panel.chair.setting(), 40);
        for _ in 0..4 {
            c.panel.chair.raise(true, 0.);
        }
        c.panel.chair.toggle_arm(0.);
        c.tick_panel(0.31);
        let half = c.panel.chair;
        assert!((half.arm() - 0.5).abs() < 0.003);
        assert_eq!(half.setting(), 63);
        c.panel.chair.toggle_arm(0.);
        c.park();
        c.tick_panel(0.35);
        assert_eq!(c.panel.chair.arm(), 0.);
        assert_eq!(c.panel.chair.offset(), 0.040);
        for _ in 0..6 {
            c.panel.chair.raise(false, 0.);
        }
        c.panel.chair.toggle_arm(0.);
        for _ in 0..120 {
            c.tick_panel(1. / 60.);
        }
        assert_eq!(c.panel.chair.offset(), -0.040);
        assert_eq!(c.panel.chair.arm(), 1.);
    }

    #[test]
    fn both_controls_ignore_commands_under_way() {
        let mut chair = Chair::default();
        chair.raise(true, 0.1);
        chair.toggle_arm(1.);
        chair.step(2.);
        assert_eq!(chair.offset(), 0.);
        assert_eq!(chair.arm(), 0.);
    }
}
