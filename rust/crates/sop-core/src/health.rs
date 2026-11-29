//! Actual `src/guns.ts` Health arithmetic, independent of damage producers and
//! recovery/death application flow. Uses game simulation seconds, not wall time.
use crate::money::{js_max, js_min};

pub const MAX_HEALTH: f64 = 100.0;
pub const HEAL_AFTER: f64 = 7.0;
pub const HEAL_RATE: f64 = 5.0;

#[derive(Clone, Copy, Debug)]
pub struct Health {
    pub value: f64,
    pub quiet: f64,
    pub flash: f64,
}

impl Default for Health {
    fn default() -> Self {
        Self::new()
    }
}

impl Health {
    pub fn new() -> Self {
        Self {
            value: MAX_HEALTH,
            quiet: 0.0,
            flash: 0.0,
        }
    }
    pub fn dead(&self) -> bool {
        self.value <= 0.0
    }

    /// True only if this blow kills. All state changes finish before returning;
    /// there is no callback. The application owns damage guards and death flow.
    pub fn hurt(&mut self, points: f64) -> bool {
        if self.dead() || points <= 0.0 {
            return false;
        }
        self.value = js_max(0.0, self.value - points);
        self.quiet = 0.0;
        self.flash = js_min(1.0, self.flash + 0.25 + points / 40.0);
        self.dead()
    }

    pub fn update(&mut self, dt: f64) {
        self.flash = js_max(0.0, self.flash - dt * 1.6);
        if self.dead() {
            return;
        }
        self.quiet += dt;
        if self.quiet > HEAL_AFTER {
            self.value = js_min(MAX_HEALTH, self.value + HEAL_RATE * dt);
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Source main.ts resume assignment only; quiet/flash are not reset and the
    /// authoritative raw save document is not changed.
    pub fn resume_value(&mut self, saved_health: f64) {
        self.value = js_max(1.0, js_min(100.0, saved_health));
    }
}

/// Pure guard extracted from main.ts's hurt closure. The caller checks this
/// before invoking Health::hurt and then dispatches death if hurt returned true.
pub fn damage_allowed(unhurt: bool, wasted_t: f64) -> bool {
    !unhurt && wasted_t <= 0.0
}
