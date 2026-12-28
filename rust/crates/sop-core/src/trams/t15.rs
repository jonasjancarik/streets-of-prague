//! Line 9 driving prototype. SI units, estimated curves, not certified vehicle data.
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Controller {
    pub handle: f64,
    pub emergency_latched: bool,
    pub panel: Panel,
    pub brightness: i8,
    pub pressed: u8,
    pub feedback_left: f64,
    pub grade: f64,
    pub emergency: bool,
    pub wet: f64,
    pub adhesion_limited: bool,
    pub electric_n: f64,
    pub mechanical_n: f64,
    pub rail_n: f64,
    pub acceleration: f64,
}

#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Panel {
    pub night: bool,
    pub automatic: bool,
    pub lamp_test: f64,
    pub limit: u8,
    pub right: bool,
    pub mirrors: [[i8; 2]; 2],
}
impl Panel {
    pub fn adjust(&mut self, axis: usize, delta: i8) {
        let v = &mut self.mirrors[self.right as usize][axis];
        *v = (*v + delta).clamp(-8, 8);
    }
}
impl Controller {
    pub fn feedback(&mut self, button: u8) {
        self.pressed = button;
        self.feedback_left = 0.24;
    }

    pub fn tick_panel(&mut self, dt: f64) {
        self.panel.lamp_test = (self.panel.lamp_test - dt).max(0.);
        self.feedback_left = (self.feedback_left - dt).max(0.);
        if self.feedback_left == 0. {
            self.pressed = 0;
        }
    }

    pub fn park(&mut self) {
        *self = Self {
            panel: self.panel,
            brightness: self.brightness,
            emergency_latched: self.emergency_latched,
            emergency: self.emergency_latched,
            pressed: self.pressed,
            feedback_left: self.feedback_left,
            grade: self.grade,
            wet: self.wet,
            ..Self::default()
        };
    }

    pub fn step(&mut self, speed: f64, dt: f64, movement: f64, emergency: bool) -> f64 {
        // Keyboard commands slew through the range; neutral returns to coast.
        let mut target = movement.clamp(-1., 1.);
        // Selected speed is a ceiling, never a request to accelerate.
        if self.panel.limit != 0 {
            let error = f64::from(self.panel.limit) / 3.6 - speed;
            target = target.min((error * 1.6).clamp(-1., 1.));
        }
        let rate = if target == 0. || self.handle * target < 0. {
            3.5
        } else {
            1.4
        };
        let emergency = emergency || self.emergency_latched;
        self.emergency = emergency;
        self.handle = if emergency {
            -1.
        } else {
            self.handle + (target - self.handle).clamp(-rate * dt, rate * dt)
        };
        // Representative loaded mass, constant force followed by a power limit.
        let mass = 48_000.;
        let traction = self.handle.max(0.) * 58_000_f64.min(720_000. / speed.max(1.));
        let demand = (-self.handle).max(0.) * 68_000.;
        // Wheel/rail force saturates on wet rail. Magnetic track brakes don't
        // transmit force through the driven wheels.
        let limit = mass * 9.81 * (0.20 - 0.10 * self.wet.clamp(0., 1.));
        self.adhesion_limited = traction.max(demand) > limit;
        let brake = demand.min(limit);
        self.electric_n = brake * (speed / 1.6).min(1.);
        self.mechanical_n = brake - self.electric_n;
        self.rail_n = if emergency { 75_000. } else { 0. };
        let resistance = 1_500. + 5. * speed * speed;
        let force =
            traction.min(limit) - self.electric_n - self.mechanical_n - self.rail_n - resistance;
        let a = force / mass - 9.81 * self.grade;
        // Automatic hold at zero; a downhill grade cannot start a parked tram.
        let next = if speed == 0. && self.handle <= 0. {
            0.
        } else {
            (speed + a * dt).clamp(0., 19.)
        };
        self.acceleration = if dt > 0. { (next - speed) / dt } else { 0. };
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speed_selection_and_mirrors_survive_a_stop() {
        let mut c = Controller::default();
        c.panel.limit = 15;
        for _ in 0..15 {
            c.panel.adjust(0, -1);
        }
        c.park();
        assert_eq!(c.panel.mirrors, [[-8, 0], [0, 0]]);
        let mut v = 0.;
        for _ in 0..900 {
            v = c.step(v, 1. / 60., 1., false);
        }
        assert!((v * 3.6 - 15.).abs() < 0.3);
        assert!(c.step(v, 0.2, -1., false) < v);
    }
    #[test]
    fn mushroom_holds_through_door_cycle() {
        let mut c = Controller {
            emergency_latched: true,
            brightness: -2,
            ..Default::default()
        };
        c.feedback(8);
        assert!(c.step(5., 0.1, 1., false) < 5.);
        c.park();
        assert_eq!(c.step(0., 0.2, 1., false), 0.);
        assert_eq!(c.brightness, -2);
        c.tick_panel(0.3);
        assert_eq!(c.pressed, 0);
        c.emergency_latched = false;
        assert!(c.step(0., 0.5, 1., false) > 0.);
    }
    #[test]
    fn coast_and_hold() {
        let mut c = Controller::default();
        let dt = 1. / 60.;
        assert!(c.step(10., dt, 0., false) < 10.);
        c.grade = -0.04;
        assert!(c.step(10., dt, 0., false) > 10.);
        assert_eq!(c.step(0., dt, 0., false), 0.);
        c.step(0., dt, 1., false);
        assert!(c.handle > 0. && c.handle < 0.1);
        c.park();
        assert_eq!(c.handle, 0.);
    }
    #[test]
    fn wet_rail_and_low_speed_blending() {
        let mut dry = Controller::default();
        let mut wet = Controller {
            wet: 1.,
            ..Default::default()
        };
        assert!(wet.step(10., 1., -1., false) > dry.step(10., 1., -1., false));
        assert!(wet.adhesion_limited && !dry.adhesion_limited);
        assert_eq!(dry.mechanical_n, 0.);
        dry.step(0.8, 0.01, -1., true);
        assert_eq!(dry.electric_n, dry.mechanical_n);
        assert!(dry.rail_n > 0.);
    }
    #[test]
    fn service_and_emergency_stops() {
        let stop = |emergency, hz| {
            let mut c = Controller::default();
            let mut v = 40. / 3.6;
            let mut metres = 0.;
            for _ in 0..(hz * 15) {
                v = c.step(v, 1. / hz as f64, -1., emergency);
                metres += v / hz as f64;
                if v == 0. {
                    return metres;
                }
            }
            panic!("did not stop")
        };
        let normal = stop(false, 60);
        let emergency = stop(true, 60);
        assert!(emergency > 15. && emergency < normal && normal < 55.);
        assert!((stop(false, 120) - normal).abs() < 0.2);
    }
}
