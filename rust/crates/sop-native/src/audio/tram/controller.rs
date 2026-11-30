//! Source TramVoice state and complete nearest-tram snapshots. No transit motion,
//! path queries, actor identities, clocks or randomness are invented here.
use super::recordings::{Name, RATE};
use sop_app::sound::{EarRight, source_pan};
use sop_core::interaction::distance;
pub const VOICES: usize = 4;
pub const MAX_ACTORS: usize = 1024;
pub const MAX_SHOTS: usize = 40;
pub const MAX_OPS: usize = 52;
const SECTION: f64 = 10.2;
const STEP: f64 = SECTION + 0.25;
const HALF: f64 = STEP + SECTION / 2.;
const BOGIE: f64 = SECTION / 2. - 1.6;
const BOGIES: [f64; 6] = [
    HALF - STEP - BOGIE,
    HALF - STEP + BOGIE,
    HALF - BOGIE,
    HALF + BOGIE,
    HALF - (-STEP) - BOGIE,
    HALF - (-STEP) + BOGIE,
];
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    /// Actual nonrecycled object lifetime; zero is valid.
    pub key: u64,
    pub parts: [Part; 3],
    pub speed: f64,
    pub dwell: f64,
    pub halt: u32,
    /// Actual frontOf(v) and next-halt path.ahead outcomes, not linear estimates.
    pub front: f64,
    pub halt_ahead: Option<f64>,
    pub ring: Option<u64>,
    pub spotted: f64,
    pub for_player: bool,
    pub blocker: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub x: f64,
    pub y: f64,
    pub right: Option<EarRight>,
}
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub dt: f64,
    pub listener: Listener,
    pub sources: &'a [Actor],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    TooMany,
    DuplicateKey,
    KeyBudget,
    Clock,
    Random,
    Full,
    Voices,
    MissingBank,
    AlreadyAttached,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    Recording(Name),
    Clack,
}
#[derive(Clone, Copy, Debug)]
pub enum Op {
    Inert,
    Release {
        slot: usize,
        at: u64,
    },
    Place {
        slot: usize,
        at: u64,
        gain: f64,
        pan: f64,
    },
    Bed {
        slot: usize,
        at: u64,
        motor_rate: f64,
        motor: f64,
        roll_rate: f64,
        roll: f64,
        hum: f64,
        squeal_rate: f64,
        squeal: f64,
    },
    Play {
        slot: usize,
        sample: Sample,
        at: f64,
        gain: f64,
        rate: f64,
    },
}
#[derive(Clone, Copy)]
pub struct Plan {
    pub ops: [Op; MAX_OPS],
    pub count: usize,
    pub shots: usize,
    pub heard: usize,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            ops: [Op::Inert; MAX_OPS],
            count: 0,
            shots: 0,
            heard: 0,
        }
    }
}
pub(super) trait Effects {
    fn clock(&mut self) -> Result<u64, Error>;
    fn random(&mut self) -> Result<f64, Error>;
    fn emit(&mut self, op: Op) -> Result<(), Error>;
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Voice {
    pub key: Option<u64>,
    pub last_speed: f64,
    pub joint: f64,
    pub bell_t: f64,
    pub rung: u64,
    pub dwelling: bool,
    pub halt: i64,
    pub arrived: bool,
    pub clip_t: f64,
}
impl Default for Voice {
    fn default() -> Self {
        Self {
            key: None,
            last_speed: 0.,
            joint: 0.,
            bell_t: 0.,
            rung: 0,
            dwelling: false,
            halt: -1,
            arrived: false,
            clip_t: 0.,
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Model {
    pub voices: [Voice; VOICES],
}
#[derive(Clone, Copy)]
pub(super) struct Heard {
    actor: usize,
    distance: f64,
    pan: f64,
}
pub(super) struct Selection {
    near: [Option<Heard>; VOICES],
    pub heard: usize,
}
impl Selection {
    pub fn new(frame: Frame<'_>) -> Result<Self, Error> {
        if frame.sources.len() > MAX_ACTORS {
            return Err(Error::TooMany);
        }
        if !frame.dt.is_finite()
            || frame.dt < 0.
            || ![frame.listener.x, frame.listener.y]
                .into_iter()
                .all(f64::is_finite)
            || frame
                .listener
                .right
                .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite())
        {
            return Err(Error::Invalid);
        }
        let mut keys = [None; 2048];
        let mut probes = 0usize;
        for actor in frame.sources {
            if ![actor.speed, actor.dwell, actor.front, actor.spotted]
                .into_iter()
                .all(f64::is_finite)
                || actor.speed < 0.
                || actor.front < 0.
                || actor
                    .parts
                    .iter()
                    .any(|p| ![p.x, p.y, p.angle].into_iter().all(f64::is_finite))
                || actor.halt_ahead.is_some_and(|v| !v.is_finite() || v < 0.)
                || actor.ring.is_some_and(|v| v > 9_007_199_254_740_991)
            {
                return Err(Error::Invalid);
            }
            let mut at = (actor.key.wrapping_mul(11400714819323198485) >> 53) as usize;
            loop {
                probes += 1;
                if probes > 16384 {
                    return Err(Error::KeyBudget);
                }
                match keys[at] {
                    Some(key) if key == actor.key => return Err(Error::DuplicateKey),
                    Some(_) => at = (at + 1) % keys.len(),
                    None => {
                        keys[at] = Some(actor.key);
                        break;
                    }
                }
            }
        }
        let mut near = [None::<Heard>; VOICES];
        let mut heard = 0;
        for (i, actor) in frame.sources.iter().enumerate() {
            let mut d = f64::INFINITY;
            let mut dx = 0.;
            let mut dy = 0.;
            for p in actor.parts {
                let x = p.x - frame.listener.x;
                let y = p.y - frame.listener.y;
                let e = distance(x, y);
                if e < d {
                    d = e;
                    dx = x;
                    dy = y;
                }
            }
            if d >= 170. {
                continue;
            }
            let mut candidate = Heard {
                actor: i,
                distance: d,
                pan: source_pan(dx, dy, d, 45., frame.listener.right, 0.85),
            };
            for slot in &mut near {
                if slot.is_none_or(|old| {
                    candidate.distance < old.distance
                        || (candidate.distance == old.distance && candidate.actor < old.actor)
                }) {
                    if let Some(old) = slot.replace(candidate) {
                        candidate = old;
                    } else {
                        heard = (heard + 1).min(VOICES);
                        break;
                    }
                }
            }
        }
        Ok(Self { near, heard })
    }
}
fn braking(v: Actor) -> bool {
    v.halt_ahead
        .is_some_and(|d| d < v.speed * v.speed / (2. * 1.2) + 4.)
}
fn seconds(at: u64) -> f64 {
    at as f64 / f64::from(RATE)
}
fn pick(out: &mut impl Effects, names: &[Name]) -> Result<Name, Error> {
    let r = out.random()?;
    if !(0.0..1.0).contains(&r) {
        return Err(Error::Random);
    }
    Ok(names[(r * names.len() as f64).floor() as usize])
}
fn play(
    out: &mut impl Effects,
    slot: usize,
    sample: Sample,
    requested: f64,
    gain: f64,
    rate: f64,
) -> Result<(), Error> {
    // Exact Sound.play late clamp read, after any pick/playback-rate RNG.
    let now = seconds(out.clock()?);
    out.emit(Op::Play {
        slot,
        sample,
        at: requested.max(now),
        gain,
        rate,
    })
}
impl Model {
    pub fn apply(
        &mut self,
        frame: Frame<'_>,
        selection: &Selection,
        out: &mut impl Effects,
    ) -> Result<(), Error> {
        for (slot, voice) in self.voices.iter_mut().enumerate() {
            if voice.key.is_some_and(|key| {
                !selection
                    .near
                    .iter()
                    .flatten()
                    .any(|n| frame.sources[n.actor].key == key)
            }) {
                voice.key = None;
                let at = out.clock()?;
                out.emit(Op::Release { slot, at })?;
            }
        }
        for near in selection.near.into_iter().flatten() {
            let actor = frame.sources[near.actor];
            let slot = self
                .voices
                .iter()
                .position(|v| v.key == Some(actor.key))
                .or_else(|| self.voices.iter().position(|v| v.key.is_none()))
                .expect("complete nearest4 selection reserves a retained slot");
            let voice = &mut self.voices[slot];
            let at = out.clock()?;
            let t = seconds(at);
            if voice.key != Some(actor.key) {
                *voice = Voice {
                    key: Some(actor.key),
                    last_speed: actor.speed,
                    joint: (actor.front / 24.).floor(),
                    bell_t: 0.,
                    rung: actor.ring.unwrap_or(0),
                    dwelling: actor.dwell > 0.,
                    halt: i64::from(actor.halt),
                    arrived: braking(actor),
                    clip_t: 0.,
                };
            }
            out.emit(Op::Place {
                slot,
                at,
                gain: 15. / (15. + near.distance) * (1. - near.distance / 170.).clamp(0., 1.),
                pan: near.pan,
            })?;
            let speed = actor.speed;
            let accel = if frame.dt > 0. {
                (speed - voice.last_speed) / frame.dt
            } else {
                0.
            };
            voice.last_speed = speed;
            let moving = (speed / 1.5).clamp(0., 1.);
            voice.clip_t -= frame.dt;
            let dwelling = actor.dwell > 0.;
            if voice.dwelling && !dwelling {
                let clip = pick(out, &[Name::Depart1, Name::Depart2])?;
                play(out, slot, Sample::Recording(clip), t, 0.8, 1.)?;
                voice.clip_t = clip.source_frames() as f64 / f64::from(RATE);
            }
            voice.dwelling = dwelling;
            if i64::from(actor.halt) != voice.halt {
                voice.halt = i64::from(actor.halt);
                voice.arrived = false;
            }
            if !voice.arrived && speed > 3. && braking(actor) {
                voice.arrived = true;
                play(out, slot, Sample::Recording(Name::Arrive), t, 0.8, 1.)?;
                voice.clip_t = Name::Arrive.source_frames() as f64 / f64::from(RATE);
            }
            let recorded = if voice.clip_t > 0. { 0.35 } else { 1. };
            let a = actor.parts[0].angle - actor.parts[2].angle;
            let bend = a.sin().atan2(a.cos()).abs();
            out.emit(Op::Bed {
                slot,
                at,
                motor_rate: (speed / 12.).clamp(0.35, 1.3),
                motor: recorded * moving * (0.25 + accel.abs() * 0.5).clamp(0., 0.9),
                roll_rate: 0.75 + 0.35 * (speed / 12.).clamp(0., 1.),
                roll: recorded * (speed / 12.).clamp(0., 1.) * 1.1,
                hum: 0.025,
                squeal_rate: 1. + (t * 0.7).sin() * 0.04,
                squeal: ((bend - 0.35) * 2.).clamp(0., 1.)
                    * ((speed - 1.5) / 3.).clamp(0., 1.)
                    * 1.2,
            })?;
            let joint = (actor.front / 24.).floor();
            if joint != voice.joint {
                voice.joint = joint;
                if speed > 1. {
                    let loud = (speed / 10.).clamp(0.3, 1.) * 0.25;
                    for back in BOGIES {
                        if back / speed < 5. {
                            let r = out.random()?;
                            if !(0.0..1.0).contains(&r) {
                                return Err(Error::Random);
                            }
                            play(
                                out,
                                slot,
                                Sample::Clack,
                                t + back / speed,
                                loud,
                                0.9 + r * 0.2,
                            )?;
                        }
                    }
                }
            }
            voice.bell_t -= frame.dt;
            if actor.ring.unwrap_or(0) != voice.rung {
                voice.rung = actor.ring.unwrap_or(0);
                let clip = pick(out, &[Name::Bell1, Name::Bell2, Name::Bell3])?;
                play(out, slot, Sample::Recording(clip), t, 0.9, 1.)?;
            }
            if (actor.spotted > 0. || actor.for_player || (actor.blocker && speed < 1.))
                && voice.bell_t < 0.
            {
                let clip = pick(out, &[Name::Bell1, Name::Bell2, Name::Bell3])?;
                play(out, slot, Sample::Recording(clip), t, 0.7, 1.)?;
                voice.bell_t = if actor.for_player { 2. } else { 4. };
            }
        }
        Ok(())
    }
}
#[cfg(test)]
pub(super) mod tests;
