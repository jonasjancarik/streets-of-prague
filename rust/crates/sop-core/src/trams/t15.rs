//! Line 9 driving prototype. SI units, estimated curves, not certified vehicle data.
mod alarm;
mod assistance;
mod chair;
mod dispatch;
mod display;
mod drives;
mod electrical;
mod ema;
mod equipment;
mod intercom;
mod lever;
mod load;
mod startup;
pub use alarm::Alarm;
pub use assistance::{Sand, Vigilance};
pub use chair::Chair;
pub use dispatch::{Channel, Radio};
pub use display::{DisplayKey, Page};
pub use drives::Drives;
pub use electrical::Electrical;
pub use ema::{Ema, Intervention};
pub use equipment::{Equipment, Mode};
pub use intercom::Intercom;
pub use lever::Lever;
pub use load::Load;
pub use startup::{BatteryKey, Startup};

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Controller {
    pub load: Load,
    pub handle: f64,
    /// A known position on the booked route. Free driving may branch off it.
    pub ema: Option<Ema>,
    /// Signed command sent to the drive groups after map supervision.
    pub effort: f32,
    /// Speed captured by the driver's intermediate detent, in km/h.
    pub cruise: Option<f64>,
    pub small_brake: Option<f64>,
    pub lever_rail: u8,
    pub roll_release: f64,
    pub emergency_latched: bool,
    pub rescue_latched: bool,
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
    /// Requested stops. The actual glass traverses to these positions.
    pub mirrors: [[i8; 2]; 2],
    pub lamp_level: i8,
    pub cabin: u8,
    pub exterior: Exterior,
    pub high_beam: bool,
    pub flash: f32,
    pub tilt: f32,
    pub fog: bool,
    pub hazards: bool,
    pub turn: i8,
    pub shade: f32,
    pub shade_target: u8,
    pub sweep: Wiper,
    pub camera: [u8; 2],
    /// 0 manual, 1..=3 automatic presets, 4 both four-way monitors.
    pub camera_auto: u8,
    pub programmed: [[u8; 2]; 4],
    /// Central display camera. Zero restores instruments.
    pub camera_lcd: u8,
    /// Overhead CCTV only. Zero switches both screens off.
    pub monitor_level: u8,
    pub page: Page,
    pub announcement: f32,
    /// 0 home, 1 upcoming stops, 2 dispatch information, 3 destination.
    pub terminal: u8,
    pub radio: Radio,
    pub intercom: Intercom,
    pub equipment: Equipment,
    pub drives: Drives,
    pub rail_stage: u8,
    pub rail_left: f32,
    /// The player inherits an energised desk when taking the shift.
    pub supply: Supply,
    pub startup: Startup,
    pub electrical: Electrical,
    pub rescue_cutout: bool,
    pub vigilance: Vigilance,
    pub sand: Sand,
    /// Continuous pressure on the demand key in the right-hand grab.
    pub demand_s: f64,
    pub cab_open: bool,
    pub cab_stroke: f32,
    pub heaters: [f32; 3],
    pub footrest: u8,
    pub chair: Chair,
    pub volume: u8,
    pub volume_left: f32,
    pub help: bool,
    pub point: u8,
    pub point_left: f32,
    pub point_held_s: f32,
    pub point_cooldown_s: f32,
    pub trip_m: f64,
    pub mileage_m: f64,
    pub alarm: Alarm,
}
#[derive(Clone, Copy, Default, PartialEq, Debug, serde::Serialize)]
pub enum Supply {
    Disconnected,
    Off,
    Standby,
    #[default]
    Traction,
}
#[derive(Clone, Copy, Default, PartialEq, Debug, serde::Serialize)]
pub enum Exterior {
    Off,
    Position,
    #[default]
    Dipped,
}

/// Phase runs from parked through one complete out-and-back stroke.
/// A change of switch speed never snaps the blade to the pillar.
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Wiper {
    pub mode: u8,
    pub phase: f32,
    pub wait: f32,
    pub washes: u8,
    /// Time left on the washer pump. The single-wipe command runs dry.
    pub spray: f32,
    pub swept: bool,
    pub parked_for: f32,
}
impl Wiper {
    pub fn select(&mut self, mode: u8) {
        self.mode = mode.min(3);
        self.wait = 0.;
    }
    pub fn single(&mut self) {
        self.washes = self.washes.max(1);
        self.wait = 0.;
    }
    pub fn wash(&mut self) {
        self.washes = 3;
        self.spray = 1.15;
        self.wait = 0.;
    }
    pub fn position(self) -> f32 {
        0.5 - 0.5 * (self.phase * std::f32::consts::TAU).cos()
    }
    fn tick(&mut self, dt: f32) {
        self.spray = (self.spray - dt).max(0.);
        if self.phase == 0. {
            self.parked_for = (self.parked_for + dt).min(6.3);
        }
        if self.wait > 0. {
            self.wait = (self.wait - dt).max(0.);
            return;
        }
        if self.phase == 0. && self.mode == 0 && self.washes == 0 {
            return;
        }
        self.phase += dt / if self.mode == 3 { 0.92 } else { 1.55 };
        if self.phase >= 1. {
            self.swept = true;
            self.parked_for = 0.;
            self.washes = self.washes.saturating_sub(1);
            if self.mode < 2 && self.washes == 0 {
                self.phase = 0.;
                if self.mode == 1 {
                    self.wait = 3.;
                }
            } else {
                self.phase = self.phase.fract();
            }
        }
    }
}

impl Panel {
    // The DPP handbook distinguishes standing, serving, pulling away and
    // running in AUTO3. Assignments are game defaults, editable per phase.
    fn traffic_phase(kmh: f64, open: bool) -> usize {
        if open {
            1
        } else if kmh == 0. {
            0
        } else if kmh <= 2. {
            2
        } else {
            3
        }
    }
    pub fn camera_pair(&self, kmh: f64, open: bool) -> [u8; 2] {
        let phase = Self::traffic_phase(kmh, open);
        match self.camera_auto {
            1 => [[4, 7], [1, 3], [2, 3], [4, 5]][phase],
            2 => [[5, 7], [1, 2], [3, 4], [4, 6]][phase],
            3 => self.programmed[phase],
            _ => self.camera,
        }
    }
    pub fn next_pair(&mut self, side: usize, kmh: f64, open: bool) {
        self.gauges();
        if self.camera_auto == 3 {
            let channel = &mut self.programmed[Self::traffic_phase(kmh, open)][side];
            *channel = *channel % 8 + 1;
        } else {
            self.camera = self.camera_pair(kmh, open);
            self.camera_auto = 0;
            self.camera[side] = self.camera[side] % 8 + 1;
        }
    }
    pub fn next_auto(&mut self) {
        self.camera_auto = self.camera_auto % 4 + 1;
        self.gauges();
    }
    pub fn next_display(&mut self, speed: f64) {
        if speed == 0. && matches!(self.supply, Supply::Traction | Supply::Standby) {
            self.page = Page::Gauges;
            self.camera_lcd = (self.camera_lcd + 1) % 9;
        }
    }

    pub fn interlocked(&self) -> bool {
        self.supply != Supply::Traction
            || !self.equipment.powered()
            || self.drives.inhibited()
            || self.rescue_cutout
            || self.cab_open
            || self.cab_stroke > 0.
            || self.point_left > 0.
    }
    pub fn power(&mut self, next: Supply, speed: f64) {
        if speed != 0. {
            return;
        }
        if self.supply == Supply::Disconnected
            || self.starting() && next != Supply::Disconnected
            || next == Supply::Traction && self.supply == Supply::Off
        {
            return;
        }
        if next == Supply::Disconnected {
            if self.supply != Supply::Off {
                return;
            }
            if self.equipment.cooling_s > 0. {
                self.startup.pending_off = true;
                return;
            }
            self.startup = Startup::default();
            self.electrical.disconnect();
        } else if next != Supply::Off {
            self.startup.pending_off = false;
        }
        // Opening the battery circuit never re-enables power on reconnection.
        self.supply = next;
        if matches!(next, Supply::Disconnected | Supply::Off) {
            self.gauges();
            self.point = 0;
            self.point_left = 0.;
            self.point_held_s = 0.;
            self.alarm = Alarm::default();
            self.intercom = Intercom::default();
            self.equipment.reboot = 0.;
            self.announcement = 0.;
            self.terminal = 0;
            self.end_radio();
        }
        if matches!(next, Supply::Standby | Supply::Off) {
            self.rescue_cutout = false;
        }
        if next == Supply::Disconnected {
            self.heaters.fill(0.);
            self.camera_lcd = 0;
            self.exterior = Exterior::Off;
            self.high_beam = false;
            self.flash = 0.;
            self.tilt = 0.;
            self.hazards = false;
            self.fog = false;
            self.turn = 0;
            self.cabin = 0;
            self.sweep = Wiper::default();
            self.lamp_test = 0.;
            self.drives.reset_hp();
        }
        if next != Supply::Traction {
            self.limit = 0;
        }
    }
    /// Leading edge only. The booked path is fixed. Free driving may
    /// request a new branch only when the electrical contact accepts it.
    pub fn point_pulse(&mut self, throw: bool) -> bool {
        self.point_held_s = 0.;
        if self.supply != Supply::Traction || !self.equipment.powered() || self.starting() {
            return false;
        }
        if throw && self.point_cooldown_s > 0. {
            // Moving the key can still inhibit traction, but it cannot
            // energise I or cancel the independent currentless contact.
            self.point_left = self.point_left.max(0.10);
            return false;
        }
        self.point = if throw { 2 } else { 1 };
        self.point_left = 0.8;
        true
    }

    /// The handbook specifies temporary loss of the throw function on
    /// a long press, without timings. Here a two second hold trips I for
    /// five seconds. Never retrigger from a held key, even after cooling.
    pub fn hold_point(&mut self, throw: bool, dt: f64) {
        if self.point_left == 0. || self.supply != Supply::Traction {
            return;
        }
        if (throw && self.point == 1) || (!throw && self.point != 1) {
            return;
        }
        self.point_left = self.point_left.max(0.05 + dt as f32);
        if self.point == 2 {
            self.point_held_s += dt as f32;
            if self.point_held_s >= 2. - 1e-5 {
                // Both the relay and the red telltale drop out. Keep
                // traction inhibited until the physical cap springs back.
                self.point = 0;
                self.point_cooldown_s = 5.;
            }
        }
    }
    pub fn heat(&mut self, index: usize) {
        let t = &mut self.heaters[index];
        *t = if *t > 0. { 0. } else { 600. };
    }
    pub fn select_speed(&mut self, kmh: u8) {
        self.vigilance.acknowledge();
        self.limit = if self.limit == kmh { 0 } else { kmh };
    }

    pub fn trim_speed(&mut self, kmh: f64, delta: i8) {
        if kmh <= 5. {
            return;
        }
        self.vigilance.acknowledge();
        let current = if self.limit == 0 {
            (kmh / 5.).round() as i32
        } else {
            i32::from(self.limit) / 5
        };
        self.limit = (current + i32::from(delta)).clamp(1, 11) as u8 * 5;
    }

    pub fn rail_button(&mut self, stage: u8) {
        self.rail_stage = stage;
        self.rail_left = 0.65;
    }

    fn tick(&mut self, dt: f32) {
        self.chair.step(dt);
        self.point_cooldown_s = (self.point_cooldown_s - dt).max(0.);
        if self.supply == Supply::Disconnected {
            return;
        }
        if !self.starting() {
            self.equipment.mirror.travel(self.mirrors, dt);
        }
        self.sweep.tick(dt);
        self.radio.tick(dt);
        self.flash = (self.flash - dt).max(0.);
        self.tilt = (self.tilt - dt).max(0.);
        let door = if self.cab_open { 1. } else { 0. };
        self.cab_stroke += (door - self.cab_stroke).clamp(-dt, dt);
        for remaining in &mut self.heaters {
            *remaining = (*remaining - dt).max(0.);
        }
        self.volume_left = (self.volume_left - dt).max(0.);
        self.point_left = (self.point_left - dt).max(0.);
        if self.point_left == 0. {
            self.point = 0;
            self.point_held_s = 0.;
        }
        let error = f32::from(self.shade_target) * 0.25 - self.shade;
        self.shade += error.clamp(-dt, dt);
        self.announcement = (self.announcement - dt).max(0.);
        self.rail_left = (self.rail_left - dt).max(0.);
        if self.rail_left == 0. {
            self.rail_stage = 0;
        }
    }

    pub fn adjust(&mut self, axis: usize, delta: i8) {
        self.equipment.mirror.tap();
        self.trim(axis, delta);
    }

    pub fn hold_adjust(&mut self, axis: usize, direction: i8, dt: f64) {
        if self.supply != Supply::Disconnected && !self.starting() {
            let steps = self.equipment.mirror.repeat(dt);
            self.trim(axis, direction.signum() * steps);
        }
    }

    fn trim(&mut self, axis: usize, delta: i8) {
        let v = &mut self.mirrors[self.right as usize][axis];
        *v = v.saturating_add(delta).clamp(-8, 8);
    }
}
impl Default for Controller {
    fn default() -> Self {
        Self {
            load: Load::default(),
            handle: 0.,
            ema: None,
            effort: 0.,
            cruise: None,
            small_brake: None,
            lever_rail: 0,
            roll_release: 0.,
            emergency_latched: false,
            rescue_latched: false,
            panel: Panel {
                night: true,
                volume: 2,
                camera: [4, 1],
                camera_auto: 4,
                monitor_level: 3,
                programmed: [[4, 5], [1, 2], [1, 3], [4, 7]],
                footrest: 2,
                ..Panel::default()
            },
            brightness: 0,
            pressed: 0,
            feedback_left: 0.,
            grade: 0.,
            emergency: false,
            wet: 0.,
            adhesion_limited: false,
            electric_n: 0.,
            mechanical_n: 0.,
            rail_n: 0.,
            acceleration: 0.,
        }
    }
}

impl Controller {
    const KEY_FEEDBACK: f64 = 0.24;
    pub fn feedback(&mut self, button: u8) {
        self.pressed = button;
        self.feedback_left = Self::KEY_FEEDBACK;
    }
    /// Pin an already depressed cap against its spring. The rising edge,
    /// click sound and any command belong to the initial contact only.
    pub fn hold_key(&mut self, button: u8, dt: f64) {
        if self.pressed == button {
            self.feedback_left = self.feedback_left.max(0.10 + dt);
        }
    }

    /// Visual stroke of a momentary switch. Make contact immediately,
    /// reach the stop in 50 ms and give the spring longer to return.
    pub fn key_pressure(&self) -> f64 {
        let age = Self::KEY_FEEDBACK - self.feedback_left;
        let t = (age / 0.05).min(self.feedback_left / 0.10).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }

    pub fn tick_panel(&mut self, dt: f64) {
        let p = &mut self.panel;
        p.tick(dt as f32);
        p.equipment.tick(
            dt as f32,
            p.supply,
            p.cab_stroke,
            p.heaters[0] > 0.,
            self.wet as f32,
        );
        p.tick_startup(dt);
        self.panel.lamp_test = (self.panel.lamp_test - dt).max(0.);
        self.feedback_left = (self.feedback_left - dt).max(0.);
        if self.feedback_left == 0. {
            self.pressed = 0;
        }
    }

    pub fn park_tick(&mut self, dt: f64, movement: f64) {
        self.panel.sand.flow(
            dt as f32,
            false,
            self.panel.supply == Supply::Traction && !self.rescue_latched,
        );
        self.panel.vigilance.step(dt, 0., movement);
        self.panel.meter(dt, 0.);
        self.park();
    }

    pub fn park(&mut self) {
        *self = Self {
            load: self.load,
            panel: self.panel,
            ema: self.ema,
            brightness: self.brightness,
            emergency_latched: self.emergency_latched,
            rescue_latched: self.rescue_latched,
            emergency: self.emergency_latched || self.rescue_latched,
            pressed: self.pressed,
            feedback_left: self.feedback_left,
            grade: self.grade,
            wet: self.wet,
            ..Self::default()
        };
    }

    pub fn step(&mut self, speed: f64, dt: f64, movement: f64, emergency: bool) -> f64 {
        self.advance(speed, dt, movement, emergency, Lever::Coast)
    }

    pub(super) fn advance(
        &mut self,
        speed: f64,
        dt: f64,
        movement: f64,
        emergency: bool,
        grip: Lever,
    ) -> f64 {
        // Keyboard commands slew through the range. Neutral returns to coast.
        self.lever_rail = if let Lever::Rail(stage) = grip {
            stage.min(2)
        } else {
            0
        };
        let mut target = if grip == Lever::Coast {
            movement
        } else {
            grip.value()
        }
        .clamp(-1., 1.);
        let vigilance = self.panel.vigilance.step(dt, speed, target);
        if speed > 0. || target > 0. {
            self.panel.gauges();
        }
        let emergency = emergency || self.emergency_latched || self.rescue_latched;
        let inhibited =
            self.panel.interlocked() || self.rail_stage() != 0 || emergency || vigilance;
        if inhibited || speed > 0. || target != 0. {
            self.roll_release = 0.;
        }
        if grip == Lever::Detent && !inhibited {
            target = self.governed_thrust(speed, dt);
        } else {
            self.cruise = None;
        }
        if grip == Lever::Feather && !inhibited && speed > 0. {
            target = self.feather(speed);
        } else {
            self.small_brake = None;
        }
        if self.panel.interlocked() {
            target = target.min(0.);
            self.handle = self.handle.min(0.);
        }
        // Selected speed is a ceiling, never a request to accelerate.
        let drives = self.panel.drives;
        let ceiling = drives.max_kmh();
        if self.panel.limit != 0 || ceiling < 60 {
            let speed_key = if self.panel.limit == 0 {
                ceiling
            } else {
                self.panel.limit.min(ceiling)
            };
            let error = f64::from(speed_key) / 3.6 - speed;
            target = target.min((error * 1.6).clamp(-1., 1.));
        }
        let rate = if target == 0. || self.handle * target < 0. {
            3.5
        } else {
            1.4
        };
        if self.rail_stage() != 0 {
            self.handle = self.handle.min(0.);
            target = target.min(0.);
        }
        self.emergency = emergency;
        self.handle = if emergency || vigilance || self.lever_rail != 0 {
            -1.
        } else {
            self.handle + (target - self.handle).clamp(-rate * dt, rate * dt)
        };
        let mass = self.mass();
        // Wheel/rail force saturates on wet rail. Magnetic track brakes don't
        // transmit force through the driven wheels.
        let wet = self.wet.clamp(0., 1.);
        let raw = mass * 9.81 * (0.20 - 0.10 * wet);
        let (command, support) = self.governed_effort(speed, raw);
        self.effort = command as f32;
        let traction = command.max(0.) * self.available(speed);
        let demand = (-command).max(0.) * 68_000.;
        let manual = self.panel.sand.manual > 0.;
        let enabled = self.panel.supply == Supply::Traction && !self.rescue_latched;
        let skid = speed > 0. && demand + support > raw;
        let boost = self.panel.sand.flow(dt as f32, skid, enabled);
        let limit = raw + mass * 9.81 * 0.032 * wet * boost;
        // SKLUZ overrides powered slip control, never slide protection.
        // The physical adhesion bound also applies with protection disabled.
        let drive_limit = limit * drives.powered_share();
        self.adhesion_limited = enabled && (skid || (!manual && traction > drive_limit));
        (self.electric_n, self.mechanical_n) = drives.brake(demand, limit, speed, emergency);
        if support > 0. {
            // Reserve adhesion for the electric contribution first. The
            // existing disc blend already fulfils part of this request.
            self.mechanical_n = self
                .mechanical_n
                .max(support)
                .min((limit - self.electric_n).max(0.));
        }
        if self.rescue_latched {
            // Independent rescue circuit, no electric blending.
            self.mechanical_n = demand.min(limit);
            self.electric_n = 0.;
        }
        self.rail_n = if emergency {
            75_000.
        } else {
            37_500. * f64::from(self.rail_stage())
        };
        let resistance = self.resistance(speed);
        let wheel = traction.min(drive_limit);
        let force = wheel - self.electric_n - self.mechanical_n - self.rail_n - resistance;
        let a = force / mass - 9.81 * self.grade;
        // At zero only an explicit lateral release permits a downhill roll.
        let release = self.roll_release > 0.;
        self.roll_release = (self.roll_release - dt).max(0.);
        let next = if speed == 0. && self.handle <= 0. && !release {
            0.
        } else {
            (speed + a * dt).clamp(0., f64::from(ceiling) / 3.6)
        };
        self.acceleration = if dt > 0. { (next - speed) / dt } else { 0. };
        // At the absolute speed cap only pay for the tractive effort
        // overcoming drag and gradient. Track and disc brakes never feed
        // power back. A stalled controller still consumes auxiliary power.
        let used = wheel - ((a - self.acceleration) * mass).clamp(0., wheel);
        self.panel
            .meter(dt, (used - self.electric_n) * (speed + next) * 0.5);
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wiper_finishes_a_stroke_and_washer_parks() {
        let mut w = Wiper::default();
        w.select(2);
        w.tick(0.5);
        assert!(w.position() > 0.5);
        w.select(0);
        for _ in 0..120 {
            w.tick(1. / 60.);
        }
        assert_eq!(w.position(), 0.);
        w.single();
        assert_eq!(w.spray, 0.);
        w.wash();
        assert!(w.spray > 0.);
        for _ in 0..300 {
            w.tick(1. / 60.);
        }
        assert_eq!((w.position(), w.washes), (0., 0));
        w.select(1);
        for _ in 0..120 {
            w.tick(1. / 60.);
        }
        assert!(w.wait > 0. && w.position() == 0.);
    }
    #[test]
    fn selector_grid_and_maximum_speed() {
        let mut c = Controller::default();
        c.panel.trim_speed(4., 1);
        assert_eq!(c.panel.limit, 0);
        c.panel.trim_speed(21., 1);
        assert_eq!(c.panel.limit, 25);
        for _ in 0..20 {
            c.panel.trim_speed(23., 1);
        }
        assert_eq!(c.panel.limit, 55);
        c.panel.select_speed(55);
        assert_eq!(c.panel.limit, 0);
        c.grade = -0.08;
        assert!(c.step(60. / 3.6, 0.2, 1., false) * 3.6 <= 60.0001);
    }
    #[test]
    fn sprung_switch_pulse_returns_without_resetting_a_latch() {
        let mut c = Controller::default();
        c.emergency_latched = true;
        c.feedback(3);
        assert_eq!(c.key_pressure(), 0.);
        c.tick_panel(0.025);
        assert!((c.key_pressure() - 0.5).abs() < 1e-8);
        c.tick_panel(0.06);
        assert_eq!(c.key_pressure(), 1.);
        c.tick_panel(0.105);
        assert!((c.key_pressure() - 0.5).abs() < 1e-8);
        c.tick_panel(0.06);
        assert_eq!((c.pressed, c.key_pressure()), (0, 0.));
        assert!(c.emergency_latched);
    }

    #[test]
    fn sprung_switch_stays_down_without_repeating_the_attack() {
        let mut c = Controller::default();
        c.feedback(102);
        let dt = 1. / 60.;
        for _ in 0..240 {
            c.hold_key(102, dt);
            c.tick_panel(dt);
        }
        assert_eq!((c.pressed, c.key_pressure()), (102, 1.));
        c.hold_key(7, dt);
        c.tick_panel(0.05);
        assert!((c.key_pressure() - 0.5).abs() < 1e-8);
        c.tick_panel(0.06);
        assert_eq!((c.pressed, c.key_pressure()), (0, 0.));
    }

    #[test]
    fn cctv_is_independent_of_mirror_trim_and_follows_operating_phase() {
        let mut c = Controller::default();
        let p = &mut c.panel;
        assert_eq!(p.camera_auto, 4);
        for n in 1..=3 {
            p.next_auto();
            assert_eq!(p.camera_auto, n);
        }
        p.adjust(0, 1);
        p.next_pair(1, 0., true);
        assert_eq!(p.camera_pair(0., true), [1, 3]);
        assert_eq!(p.camera_pair(0., false), [4, 5]);
        assert_eq!(p.camera_pair(1.7, false), [1, 3]);
        assert_eq!(p.camera_pair(2.1, false), [4, 7]);
        p.next_auto();
        p.next_pair(0, 0., false);
        assert_eq!(p.camera_auto, 0);
        assert_eq!(p.camera, [5, 1]);
        assert_eq!(p.mirrors, [[1, 0], [0, 0]]);
        p.next_display(0.2);
        assert_eq!(p.camera_lcd, 0);
        p.next_display(0.);
        assert_eq!(p.camera_lcd, 1);
        c.step(0., 0.1, 1., false);
        assert_eq!(c.panel.camera_lcd, 0);
    }
    #[test]
    fn desk_supply_door_and_points_cannot_create_uncommanded_traction() {
        let mut c = Controller::default();
        c.panel.power(Supply::Off, 0.);
        c.panel.power(Supply::Disconnected, 0.);
        c.panel.power(Supply::Traction, 0.);
        assert_eq!(c.panel.supply, Supply::Disconnected);
        c.panel.hold_battery(BatteryKey::On, true, 5.);
        c.tick_panel(60.);
        for state in [Supply::Off, Supply::Standby] {
            c.panel.power(state, 0.);
            assert_eq!(c.step(0., 0.2, 1., false), 0.);
        }
        c.panel.power(Supply::Traction, 0.);
        c.panel.cab_open = true;
        c.tick_panel(0.8);
        c.panel.cab_open = false;
        c.tick_panel(0.2);
        assert_eq!(c.step(0., 0.2, 1., false), 0.);
        c.tick_panel(1.);
        assert!(c.step(0., 0.2, 1., false) > 0.);
        c.panel.power(Supply::Off, 2.);
        assert_eq!(c.panel.supply, Supply::Traction);
        c.panel.point_pulse(true);
        assert!(c.step(2., 0.1, 1., false) < 2.);
        c.tick_panel(1.);
        assert!(c.step(2., 0.1, 1., false) > 2.);
        for i in 0..3 {
            c.panel.heat(i);
        }
        c.tick_panel(598.);
        assert!(c.panel.heaters.iter().all(|v| *v > 0.));
        c.tick_panel(2.);
        assert_eq!(c.panel.heaters, [0.; 3]);
    }
    #[test]
    fn held_point_keys_cut_power_without_retriggering_a_protected_contact() {
        let mut c = Controller::default();
        let dt = 1. / 60.;
        assert!(c.panel.point_pulse(true));
        for n in 1..=450 {
            c.panel.hold_point(true, dt);
            c.tick_panel(dt);
            assert!(c.panel.interlocked());
            assert_eq!(c.panel.point, if n < 120 { 2 } else { 0 });
            if n == 120 {
                assert!(c.panel.point_cooldown_s > 4.9);
            }
        }
        // Cooling has finished, but a switch held down is not a new
        // rising edge. Only release and press can energise I again.
        assert_eq!(c.panel.point_cooldown_s, 0.);
        c.tick_panel(0.1);
        assert!(!c.panel.interlocked());
        assert!(c.panel.point_pulse(true));
        for _ in 0..122 {
            c.panel.hold_point(true, dt);
            c.tick_panel(dt);
        }
        c.tick_panel(0.1);
        assert!(!c.panel.interlocked());
        assert!(!c.panel.point_pulse(true));
        assert_eq!(c.panel.point, 0);
        // Currentless passage is still possible while I is protected.
        assert!(c.panel.point_pulse(false));
        for _ in 0..180 {
            c.panel.hold_point(false, dt);
            c.tick_panel(dt);
            assert_eq!(c.panel.point, 1);
            assert!(c.panel.interlocked());
        }
        assert!(!c.panel.point_pulse(true));
        assert_eq!(c.panel.point, 1);
        c.tick_panel(3.);
        assert!(c.panel.point_pulse(true));
        c.panel.power(Supply::Off, 0.);
        assert_eq!(c.panel.point, 0);
        assert!(!c.panel.point_pulse(true));
        c.panel.power(Supply::Standby, 0.);
        c.panel.power(Supply::Traction, 0.);
        c.panel.equipment.collector_up = false;
        assert!(!c.panel.point_pulse(true));
        assert_eq!(c.panel.point_left, 0.);
    }

    #[test]
    fn two_track_brake_stages_and_rescue_latch() {
        let mut c = Controller::default();
        c.panel.rail_button(1);
        let first = c.step(9., 0.1, 0., false);
        c.panel.rail_button(2);
        assert!(c.step(9., 0.1, 0., false) < first);
        c.tick_panel(0.7);
        assert_eq!(c.panel.rail_stage, 0);
        c.rescue_latched = true;
        c.step(9., 0.2, 1., false);
        assert!(c.mechanical_n > 0. && c.electric_n == 0. && c.rail_n > 0.);
        c.park();
        assert_eq!(c.step(0., 0.1, 1., false), 0.);
    }
    #[test]
    fn mirror_motor_travels_between_clicks_and_respects_power_and_both_limits() {
        let mut p = Panel::default();
        p.supply = Supply::Standby;
        p.adjust(0, -1);
        p.tick(0.06);
        assert!((p.equipment.mirror.trim[0][0] + 0.5).abs() < 1e-5);
        p.hold_adjust(0, -1, 0.30);
        p.tick(0.06);
        assert_eq!(p.mirrors[0][0], -1);
        p.hold_adjust(0, -1, 0.02);
        assert_eq!(p.mirrors[0][0], -2);
        p.supply = Supply::Disconnected;
        p.hold_adjust(0, -1, 0.72);
        p.tick(0.72);
        assert_eq!(p.mirrors[0][0], -2);
        assert_eq!(p.equipment.mirror.trim[0][0], -1.);
        p.supply = Supply::Standby;
        p.right = true;
        p.adjust(1, 1);
        for _ in 0..96 {
            p.hold_adjust(1, 1, 1. / 60.);
            p.tick(1. / 60.);
        }
        assert_eq!(p.equipment.mirror.trim, [[-2., 0.], [0., 8.]]);
        p.adjust(1, -1);
        for _ in 0..180 {
            p.hold_adjust(1, -1, 1. / 60.);
            p.tick(1. / 60.);
        }
        assert_eq!(p.equipment.mirror.trim, [[-2., 0.], [0., -8.]]);
    }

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
