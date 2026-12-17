//! Source audio event/recipe math. No movement, audio device or guessed events.
use serde::{Deserialize, Serialize};
mod context_clock;
pub mod motion_impact;
pub mod radio;
pub mod tram_actor;
pub use context_clock::{ContextInstallError, ContextRequest, ContextState, SourceContextClock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Footing {
    Hard,
    Grass,
    Snow,
    Gravel,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Contact {
    Step,
    Land,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarRight {
    pub x: f64,
    pub z: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventStamp {
    pub epoch: u64,
    pub sequence: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub running: bool,
    pub on: bool,
    pub playing: bool,
}
impl Gate {
    pub fn active(self) -> bool {
        self.running && self.on && self.playing
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub east: f64,
    pub north: f64,
    pub right: Option<EarRight>,
}
#[derive(Clone, Copy, Debug)]
pub struct DoorSpatial {
    pub distance: f64,
    pub east: f64,
    pub north: f64,
    pub right: Option<EarRight>,
}
impl DoorSpatial {
    pub fn from_positions(listener: Listener, source: [f64; 2]) -> Self {
        let east = source[0] - listener.east;
        let north = source[1] - listener.north;
        Self {
            distance: east.hypot(north),
            east,
            north,
            right: listener.right,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleId {
    Door,
    Footfalls,
}
#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub sample: SampleId,
    pub offset: f64,
    pub duration: f64,
    pub rate: f64,
    pub gain: f64,
    /// None is mono speaker upmix; Some uses source StereoPanner equal-power law.
    pub pan: Option<f64>,
    pub lowpass: Option<f64>,
    pub q_db: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPlayed {
    Inactive,
    NotReady,
    OutOfRange,
    MissingFooting,
    MissingShelter,
    ReflectionsNotReady,
    Invalid,
}
pub fn source_pan(
    dx: f64,
    dy: f64,
    distance: f64,
    width: f64,
    right: Option<EarRight>,
    limit: f64,
) -> f64 {
    let denom = if distance.is_nan() {
        f64::NAN
    } else {
        3.0f64.max(distance)
    };
    let value = right.map_or(dx / width, |r| (r.x * dx - r.z * dy) / denom * limit);
    value.clamp(-limit, limit)
}

pub fn door_recipe(
    gate: Gate,
    sample_seconds: Option<f64>,
    spatial: DoorSpatial,
    mut random: impl FnMut() -> f64,
) -> Result<Recipe, NotPlayed> {
    if !gate.active() {
        return Err(NotPlayed::Inactive);
    }
    let duration = sample_seconds
        .filter(|n| n.is_finite() && *n > 0.0)
        .ok_or(NotPlayed::NotReady)?;
    if !spatial.distance.is_finite()
        || spatial.distance < 0.0
        || !spatial.east.is_finite()
        || !spatial.north.is_finite()
        || spatial
            .right
            .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite())
    {
        return Err(NotPlayed::Invalid);
    }
    if spatial.distance > 80.0 {
        return Err(NotPlayed::OutOfRange);
    }
    let pan = source_pan(
        spatial.east,
        spatial.north,
        spatial.distance,
        30.0,
        spatial.right,
        0.85,
    );
    let draw = random();
    if !(0.0..1.0).contains(&draw) {
        return Err(NotPlayed::Invalid);
    }
    Ok(Recipe {
        sample: SampleId::Door,
        offset: 0.0,
        duration,
        rate: 0.92 + draw * 0.16,
        gain: 10.0 / (10.0 + spatial.distance) * 0.66,
        pan: Some(pan),
        lowpass: Some(12000.0 - spatial.distance * 110.0),
        q_db: 0.7,
    })
}

#[derive(Clone, Copy, Debug)]
pub struct FootfallInput {
    pub kind: Contact,
    pub strength: f64,
    pub footing: Option<Footing>,
    pub shelter: Option<f64>,
    pub third: bool,
    pub reflections_ready: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct FootfallPicker {
    pub last_step: i32,
}
impl Default for FootfallPicker {
    fn default() -> Self {
        Self { last_step: -1 }
    }
}
impl FootfallPicker {
    pub fn recipe(
        &mut self,
        gate: Gate,
        sample_seconds: Option<f64>,
        input: FootfallInput,
        mut random: impl FnMut() -> f64,
    ) -> Result<Recipe, NotPlayed> {
        if !gate.active() {
            return Err(NotPlayed::Inactive);
        }
        let seconds = sample_seconds
            .filter(|n| n.is_finite() && *n > 0.0)
            .ok_or(NotPlayed::NotReady)?;
        let footing = input.footing.ok_or(NotPlayed::MissingFooting)?;
        let shelter = input.shelter.ok_or(NotPlayed::MissingShelter)?;
        if !shelter.is_finite() || !input.strength.is_finite() {
            return Err(NotPlayed::Invalid);
        }
        if shelter > 0.01 && !input.reflections_ready {
            return Err(NotPlayed::ReflectionsNotReady);
        }
        let hard = seconds < 7.24 || footing == Footing::Hard;
        let (offset, length, takes) = if hard {
            (0.0, 0.25, 6)
        } else {
            match footing {
                Footing::Hard => unreachable!(),
                Footing::Grass => (1.75, 0.5, 5),
                Footing::Snow => (4.25, 0.5, 5),
                Footing::Gravel => (6.75, 0.5, 1),
            }
        };
        let draw = random();
        if !(0.0..1.0).contains(&draw) {
            return Err(NotPlayed::Invalid);
        }
        let take = (self.last_step + 1 + (draw * f64::from(takes - 1)).floor() as i32) % takes;
        self.last_step = take;
        let pitch = random();
        if !(0.0..1.0).contains(&pitch) {
            return Err(NotPlayed::Invalid);
        }
        let land = input.kind == Contact::Land;
        Ok(Recipe {
            sample: SampleId::Footfalls,
            offset: if land && hard {
                1.5
            } else {
                offset + f64::from(take) * length
            },
            duration: length,
            rate: (if land {
                0.82
            } else {
                0.94 + input.strength * 0.12
            }) + pitch * 0.05,
            gain: (if land {
                0.38
            } else {
                0.14 + 0.14 * input.strength
            }) * if input.third { 0.35 } else { 0.7 },
            pan: None,
            lowpass: None,
            q_db: 0.7,
        })
    }
}

/// Actual streetView.ts WalkingGait contact producer. Host advances it only for
/// admitted street-view on-foot movement, including while sound is off. Reset on
/// leaving that view/context.
#[derive(Clone, Copy, Debug, Default)]
pub struct WalkingGait {
    pub phase: f64,
    pub strength: f64,
    pub landing: f64,
    air: f64,
    foot: u8,
}
impl WalkingGait {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn advance(&mut self, dt: f64, metres: f64, airborne: bool) -> Option<Contact> {
        if dt <= 0.0 {
            return None;
        }
        let speed = if airborne {
            0.0
        } else {
            source_min(8.0, metres / dt)
        };
        self.strength +=
            (source_min(1.0, speed / 5.0) - self.strength) * (1.0 - (-12.0 * dt).exp());
        self.landing *= (-13.0 * dt).exp();
        if airborne {
            self.air += dt;
            return None;
        }
        if self.air > 0.12 {
            self.landing = source_min(0.075, self.air * 0.07);
            self.air = 0.0;
            self.phase = 0.0;
            return Some(Contact::Land);
        }
        self.air = 0.0;
        if speed < 0.12 {
            return None;
        }
        self.phase += speed * dt / (0.8 + 0.2 * speed);
        if self.phase < 1.0 {
            return None;
        }
        self.phase %= 1.0;
        self.foot ^= 1;
        Some(Contact::Step)
    }
    pub fn rise(&self) -> f64 {
        -(self.phase * 2.0 * std::f64::consts::PI).cos() * self.strength * 0.025 - self.landing
    }
    pub fn sway(&self) -> f64 {
        ((self.phase + f64::from(self.foot)) * std::f64::consts::PI).sin() * self.strength * 0.014
    }
}
fn source_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}
