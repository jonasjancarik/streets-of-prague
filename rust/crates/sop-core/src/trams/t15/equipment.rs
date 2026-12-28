//! Auxiliary panel under the APEX. Key order and modes follow DPP's
//! July 2012 handbook, pp. 6 and 11. The thermal model, set points and
//! collector travel time are approximate game parameters.
use super::Supply;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[repr(u8)]
pub enum Mode {
    #[default]
    Auto,
    Air,
    Cool,
    Heat,
}

/// The two exterior glasses move independently and receive the same rain
/// and heater demand. The windscreen has its own mist and wiper.
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct MirrorGlass {
    pub water: f32,
    pub warmth: f32,
    /// Actual pan and tilt in switch steps, including travel between stops.
    pub trim: [[f32; 2]; 2],
    #[serde(skip)]
    repeat_s: f64,
    #[serde(skip)]
    exposed: bool,
}

impl MirrorGlass {
    // Game timings. A short tap is one small correction. After a short
    // delay the next step starts as soon as the motor reaches the last.
    const STEP_S: f64 = 0.12;

    pub(super) fn tap(&mut self) {
        self.repeat_s = 0.32;
    }

    pub(super) fn repeat(&mut self, dt: f64) -> i8 {
        self.repeat_s -= dt;
        if self.repeat_s > 1e-9 {
            return 0;
        }
        let count = (1. + ((1e-9 - self.repeat_s) / Self::STEP_S).floor()).min(16.);
        self.repeat_s = (self.repeat_s + count * Self::STEP_S).max(0.);
        count as i8
    }

    pub(super) fn travel(&mut self, targets: [[i8; 2]; 2], dt: f32) {
        let step = dt / Self::STEP_S as f32;
        for (now, target) in self
            .trim
            .iter_mut()
            .flatten()
            .zip(targets.into_iter().flatten())
        {
            let error = f32::from(target) - *now;
            *now += error.clamp(-step, step);
        }
    }

    pub(in crate::trams) fn advance(&mut self, dt: f32, rain: f32, heater: bool) {
        let precipitation = rain.clamp(0., 1.);
        if !self.exposed {
            self.water = precipitation;
            self.exposed = true;
        }
        let (target, tau) = if heater { (1., 18.) } else { (0., 54.) };
        self.warmth += (target - self.warmth) * (dt / tau).min(1.);
        // Heating drains the film. During a shower new beads still hit
        // the glass. After the shower the unheated surface dries slowly.
        let goal = precipitation * (1. - 0.83 * self.warmth);
        let rate = if self.water < goal {
            0.25
        } else {
            0.012 + 0.19 * self.warmth
        };
        self.water += (goal - self.water) * (dt * rate).min(1.);
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Equipment {
    pub enabled: bool,
    pub mode: Mode,
    /// 0 = automatic, values 1..3 override just this function.
    pub fan: u8,
    pub vents: u8,
    pub recirculate: bool,
    pub trim: i8,
    pub cabin_c: f32,
    pub salon_c: f32,
    pub outside_c: f32,
    pub blower: f32,
    /// Estimated time to cool the heating elements after a heat request.
    pub cooling_s: f32,
    pub mist: f32,
    pub mirror: MirrorGlass,
    pub salon_auto: bool,
    pub backup_lamps: bool,
    pub collector_up: bool,
    pub collector: f32,
    pub reboot: f32,
    pub passengers: bool,
}
impl Default for Equipment {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: Mode::Auto,
            fan: 0,
            vents: 0,
            recirculate: false,
            trim: 0,
            cabin_c: 22.,
            salon_c: 20.,
            outside_c: 13.,
            blower: 0.25,
            cooling_s: 0.,
            mist: 0.,
            mirror: MirrorGlass::default(),
            salon_auto: true,
            backup_lamps: false,
            collector_up: true,
            collector: 1.,
            reboot: 0.,
            passengers: false,
        }
    }
}

impl Equipment {
    /// The game weather has no thermometer. Approximate a diurnal air
    /// temperature, using the active season and precipitation only.
    pub fn ambient(day: f64, clock: f64, wet: f64, snow: f64) -> f32 {
        let season = ((day - 198.) * std::f64::consts::TAU / 365.).cos();
        let sun = ((clock - 15. * 3600.) * std::f64::consts::TAU / 86400.).cos();
        let t = 10.4 + 10.9 * season + 4.3 * sun - wet * 2.7;
        if snow > 0.1 {
            t.min(1.) as f32
        } else {
            t as f32
        }
    }
    pub fn powered(&self) -> bool {
        self.collector_up && self.collector >= 1.
    }
    pub fn request_collector(&mut self, raised: bool, speed: f64, supply: Supply) {
        if speed == 0. && supply != Supply::Disconnected {
            self.collector_up = raised;
        }
    }
    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
        if self.enabled {
            self.mode = Mode::Auto;
            self.fan = 0;
            self.vents = 0;
            self.recirculate = false;
        }
    }
    pub fn next_mode(&mut self) {
        if self.enabled {
            self.mode = match self.mode {
                Mode::Auto => Mode::Air,
                Mode::Air => Mode::Cool,
                Mode::Cool => Mode::Heat,
                Mode::Heat => Mode::Auto,
            };
        }
    }
    pub fn offset(&mut self, delta: i8) {
        if self.enabled && self.mode == Mode::Auto {
            self.trim = self.trim.saturating_add(delta).clamp(-4, 4);
        }
    }
    pub fn target(&self) -> f32 {
        (21. + (self.outside_c - 20.).max(0.) * 0.25 + self.trim as f32).round()
    }
    pub fn running(&self, supply: Supply) -> bool {
        self.powered() && supply == Supply::Traction
    }
    pub fn in_salon(&self, supply: Supply) -> u8 {
        if !self.running(supply) || !self.salon_auto {
            0
        } else if self.salon_c < 19. {
            2
        } else {
            1
        }
    }
    pub(super) fn tick(&mut self, dt: f32, supply: Supply, door: f32, heater: bool, wet: f32) {
        // A 2.5 s reset ends at 150 fixed updates. Repeated f32
        // subtraction can otherwise leave the touch panel locked for an
        // extra frame at the boundary, depending on tick subdivision.
        self.reboot = (self.reboot - dt).max(0.);
        if self.reboot < 0.00001 {
            self.reboot = 0.;
        }
        if supply != Supply::Disconnected {
            let goal = if self.collector_up { 1. } else { 0. };
            let t = dt / 2.2;
            self.collector += (goal - self.collector).clamp(-t, t);
        }
        let on = self.running(supply) && self.enabled;
        let error = self.target() - self.cabin_c;
        let demand = match self.mode {
            Mode::Auto => (error * 0.4).clamp(-1., 1.),
            Mode::Air => 0.,
            Mode::Cool => -1.,
            Mode::Heat => 1.,
        };
        // The DPP shutdown sequence allows the heaters to cool before
        // disconnecting the battery. Heat storage and times are estimates.
        let heating = (on && demand > 0.05) || self.in_salon(supply) == 2;
        self.cooling_s = if heating {
            (self.cooling_s + dt * 2.).min(30.)
        } else {
            (self.cooling_s - dt).max(0.)
        };
        let request = if !on {
            if self.cooling_s > 0. && supply != Supply::Disconnected {
                0.4
            } else {
                0.
            }
        } else if self.fan > 0 {
            self.fan as f32 / 3.
        } else {
            0.23 + 0.77 * demand.abs()
        };
        self.blower += (request - self.blower) * (dt / 0.85).min(1.);
        let fresh = if self.recirculate { 0.1 } else { 1. };
        let air = 0.0014 + 0.008 * door + 0.002 * fresh * self.blower;
        let heating = if on { demand * self.blower * 0.235 } else { 0. };
        let t = dt.min(5.);
        self.cabin_c = (self.cabin_c
            + t * ((self.outside_c - self.cabin_c) * air + heating + 0.003))
            .clamp(5., 40.);
        let loss = 0.001 + if self.passengers { 0.008 } else { 0. };
        let warm = if self.in_salon(supply) == 2 {
            0.059
        } else {
            0.
        };
        self.salon_c =
            (self.salon_c + t * ((self.outside_c - self.salon_c) * loss + warm)).clamp(0., 42.);
        // Defogging is distinct from the external sweep. Rooted at the
        // windshield perimeter, it responds to fresh air and glass heat.
        let wind = if self.vents == 1 {
            1.
        } else if self.vents == 0 {
            0.8
        } else {
            0.22
        };
        let damp =
            (wet * 0.67 + ((self.cabin_c - self.outside_c - 8.) / 25.).max(0.)).clamp(0., 1.);
        let clear = if heater {
            1.
        } else {
            self.blower * wind * (0.6 + fresh * 1.9)
        };
        let film = (damp - clear).clamp(0., 1.);
        self.mist += (film - self.mist) * (dt / if film < self.mist { 4. } else { 46. }).min(1.);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_rain_beads_the_mirrors_and_heat_clears_the_film_over_time() {
        let mut dry = MirrorGlass::default();
        for heat in [false, true] {
            for _ in 0..600 {
                dry.advance(1. / 60., 0., heat);
            }
            assert_eq!(dry.water, 0.);
        }
        let mut rain = MirrorGlass::default();
        rain.advance(1. / 60., 1., false);
        assert_eq!(rain.water, 1.);
        rain.advance(1. / 60., 1., true);
        assert!(rain.water > 0.999);
        for _ in 0..3600 {
            rain.advance(1. / 60., 1., true);
        }
        assert!((0.16..0.25).contains(&rain.water));
        let heated = rain;
        for _ in 0..3600 {
            rain.advance(1. / 60., 1., false);
        }
        assert!(rain.water > heated.water + 0.35);
        let mut cleared = rain;
        for _ in 0..1800 {
            rain.advance(1. / 60., 0., false);
            cleared.advance(1. / 60., 0., true);
        }
        assert!(cleared.water < 0.03 && rain.water > cleared.water * 3.);
    }

    #[test]
    fn auto_trim_manual_cycle_and_direction_have_distinct_effects() {
        let mut a = Equipment::default();
        for _ in 0..5 {
            a.offset(1);
        }
        assert_eq!(a.trim, 4);
        a.next_mode();
        a.offset(-1);
        assert_eq!(a.trim, 4);
        assert_eq!(a.mode, Mode::Air);
        let mut cold = a;
        cold.next_mode();
        let mut hot = cold;
        hot.next_mode();
        for c in [&mut cold, &mut hot, &mut a] {
            for _ in 0..120 {
                c.tick(0.1, Supply::Traction, 0., false, 0.);
            }
        }
        assert!(cold.cabin_c < a.cabin_c && a.cabin_c < hot.cabin_c);
        hot.next_mode();
        assert_eq!(hot.mode, Mode::Auto);
        let mut a = Equipment {
            fan: 2,
            recirculate: true,
            vents: 2,
            outside_c: 2.,
            ..Equipment::default()
        };
        a.toggle();
        for _ in 0..150 {
            a.tick(0.1, Supply::Traction, 0., false, 1.);
        }
        assert!(a.mist > 0.25);
        a.toggle();
        assert_eq!((a.vents, a.fan, a.recirculate), (0, 0, false));
        for _ in 0..150 {
            a.tick(0.1, Supply::Traction, 0., true, 1.);
        }
        assert!(a.mist < 0.01);
    }
    #[test]
    fn passenger_display_accepts_touch_at_the_end_of_its_reset() {
        let mut e = Equipment {
            reboot: 2.5,
            ..Equipment::default()
        };
        for _ in 0..149 {
            e.tick(1. / 60., Supply::Traction, 0., false, 0.);
        }
        assert!(e.reboot > 0.);
        e.tick(1. / 60., Supply::Traction, 0., false, 0.);
        assert_eq!(e.reboot, 0.);
    }

    #[test]
    fn opening_the_circuit_cuts_power_until_the_shoe_reaches_the_wire() {
        let mut a = Equipment::default();
        a.request_collector(false, 1., Supply::Traction);
        assert!(a.powered());
        a.request_collector(false, 0., Supply::Traction);
        assert!(!a.powered());
        a.tick(3., Supply::Traction, 0., false, 0.);
        assert_eq!(a.collector, 0.);
        a.request_collector(true, 0., Supply::Disconnected);
        assert!(!a.collector_up);
        a.request_collector(true, 0., Supply::Standby);
        a.tick(2., Supply::Traction, 0., false, 0.);
        assert!(!a.powered());
        assert_eq!(a.in_salon(Supply::Traction), 0);
        a.tick(0.3, Supply::Traction, 0., false, 0.);
        assert!(a.powered());
        assert_eq!(a.in_salon(Supply::Traction), 1);
    }
}
