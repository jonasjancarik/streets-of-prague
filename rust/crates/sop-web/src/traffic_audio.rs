//! Browser Source passing traffic (audio.ts PassingVoice, soundmix.ts
//! PASSING): the cars driving around you, the nearest four within 60 m, each
//! a soft engine whose note climbs through the gears and the whoosh of its
//! tyres, panned to its side and Doppler-shifted. Bikes and the car you are in
//! make no sound of their own.
//!
//! Rust owns every rule and every sample. The nearest-four selection, slot
//! identity, Source gears/levels/falloff/pan/Doppler and the retained
//! oscillator/noise/filter DSP are the native `audio/passing.rs`, compiled here
//! unchanged through #[path]. `foreground_audio::Synth` renders it into two
//! more block channels (left and right) that the page routes into the Source
//! `traffic` bus (volume, ANC shelf, crash duck). No WebAudio node does any of
//! the work.
//!
//! The input is the actual shared Traffic: `city.runtime.traffic.agents()`,
//! borrowed for one call. Each agent's `vehicle()` gives the real CityActorId,
//! position, velocity and body (class, variant, Bike/Moto). Nothing is copied
//! between frames. There is no second movement source, no RNG and no clock.
//! Detached loose cars are not in Source `SoundState.traffic` (main.ts passes
//! `traffic.agents`), so they are not heard here either (native
//! `native_traffic_audio.rs` says the same). The occupied car is excluded by
//! identity: `owner.player.city_id()` when you drive a city car, the Original's
//! lifetime key otherwise. Its velocity sets the Doppler, as Source `me.vx`.
//!
//! Known or unknown: traffic is known only when the City exists and its
//! genuine constructors have finished. An empty agent list is then a real
//! empty street, and it releases every voice. A Legacy world, a Source world
//! without a City, or a City still running its initial cursor is unknown.
//! Unknown submits nothing, so it never becomes silence-as-fact.
//!
//! Horns (`Traffic.onHonk` -> `Sound.toot`) are not here. See `HORNS`.
use anyhow::{Context, Result};
use sop_app::sound::{EarRight, Gate};
use sop_core::{
    Camera,
    driving::{Car, VehicleKind},
    interaction::distance,
    play::{Game, View},
    traffic::Agent,
    two_wheel::Kind as TwoWheel,
    vehicle::FourWheelClass,
};
use std::sync::Arc;

#[allow(
    dead_code,
    reason = "shared native module; the browser uses its Control, Dsp and Frame types"
)]
#[path = "../../sop-native/src/audio/passing.rs"]
mod passing;
#[allow(
    dead_code,
    reason = "shared native module; passing.rs uses its oscillator phase advance"
)]
#[path = "../../sop-native/src/audio/wave.rs"]
mod wave;
#[allow(
    dead_code,
    reason = "shared native command slots; the browser pushes through push_with"
)]
#[path = "../../sop-native/src/audio/mixer/queue.rs"]
mod queue;
/// The native command slots under the name passing.rs imports. The shared
/// queue compiles its `push` only off wasm32 (the browser weather pushes
/// through `push_with`), so this forwards `push` to `push_with` with the same
/// words: the same slot, ordering and refusal as native.
mod mixer {
    pub(super) struct Queue(super::queue::Queue);
    impl Queue {
        pub(super) fn new() -> Self {
            Self(super::queue::Queue::new())
        }
        pub(super) fn push(&self, words: [u64; 12]) -> bool {
            self.0.push_with(|| words)
        }
        pub(super) fn pop(&self) -> Option<[u64; 12]> {
            self.0.pop()
        }
    }
}
pub use passing::{Input, Listener, Occupied, Submit, Traits, Two};

/// passing.rs `LIMIT`: the most sources one snapshot may name (the City's
/// primary actor capacity is 1,024 too).
pub const SOURCES: usize = 1024;
/// Updates admitted with no rendered audio in between. Each update queues at
/// most 9 commands (8 voice operations and a commit) into 64 slots, which one
/// rendered block drains. Past this, updates are deferred as native Held
/// (nothing queued, the committed slots unchanged) until audio renders again.
const UNRENDERED: u32 = 7;
/// The heap passing.rs `Prepared::new` builds, fixed by its own ranges: the
/// 4,096-sample engine wave (f32), 1,745 tone and 21,981 road lowpass
/// coefficient sets (`Coeff {b: [f64; 3], a: [f64; 2]}`, 40 B) and 1,025 pan
/// pairs ([f32; 2]). The shared Source noise is the foreground's own Arc.
const TABLES: usize = 4096 * 4 + 1745 * 40 + 21_981 * 40 + 1025 * 8;
/// The two Arc allocations, bounded for a 64-bit usize: each has two
/// counters. `Shared` holds the 64-slot queue (a sequence word and 12 u64
/// each, plus head and tail) and seven counters. `Prepared` holds the noise
/// Arc, four Vec headers and one Coeff.
const ARCS: usize = 2 * 16 + (64 * (8 + 96) + 16 + 4 + 6 * 8 + 4) + (16 + 4 * 24 + 40);

/// The shared Source passing voices and their DSP, owned by the synth so they
/// render on its audio clock.
pub struct Voices {
    control: passing::Control,
    dsp: passing::Dsp,
    unrendered: u32,
    submissions: u64,
    deferred: u64,
    last: Option<Submit>,
    peak: f32,
    sounding: u64,
}
impl Voices {
    pub fn retained_bytes_bound() -> usize {
        TABLES + ARCS
    }
    /// What this retains (fixed by construction, same parts as the bound).
    pub fn retained_bytes(&self) -> usize {
        TABLES + ARCS
    }
    /// Source Sound.start: four PassingVoices reading the shared noise.
    pub fn new(noise: Arc<[f32]>) -> Result<Self> {
        let (control, dsp) = passing::Control::new(noise)
            .map_err(|e| anyhow::anyhow!("Source passing traffic preparation: {e:?}"))?;
        Ok(Self {
            control,
            dsp,
            unrendered: 0,
            submissions: 0,
            deferred: 0,
            last: None,
            peak: 0.,
            sounding: 0,
        })
    }
    pub fn set_state(&self, gate: Gate) {
        self.control.set_state(gate);
    }
    /// A Source load: every voice is retired and the slots are forgotten.
    pub fn begin_epoch(&mut self, epoch: u64) {
        self.control.begin_epoch(epoch);
    }
    /// One Source Sound.update for the cars around you.
    fn submit(&mut self, frame: passing::Frame<'_>) -> Submit {
        let s = if self.unrendered >= UNRENDERED {
            self.deferred += 1;
            Submit::Held
        } else {
            let s = self.control.submit(frame);
            if matches!(s, Submit::Queued { .. }) {
                self.unrendered += 1;
            }
            s
        };
        self.submissions += 1;
        self.last = Some(s);
        s
    }
    /// One stereo frame on the synth clock.
    pub fn frame(&mut self) -> [f32; 2] {
        let out = self.dsp.frame();
        let peak = out[0].abs().max(out[1].abs());
        if peak > 0. {
            self.sounding += 1;
            self.peak = self.peak.max(peak);
        }
        out
    }
    /// A block was rendered: the queued commands were consumed.
    pub fn rendered(&mut self) {
        self.unrendered = 0;
    }
    pub fn status(&self) -> serde_json::Value {
        let s = self.control.stats();
        serde_json::json!({"submissions":self.submissions,"deferred":self.deferred,"unrendered":self.unrendered,
            "last":self.last.map(|v|format!("{v:?}")),"dsp_frames":self.dsp.frames,"sounding_frames":self.sounding,"peak":self.peak,
            "retained_bytes":self.retained_bytes(),
            "stats":{"queue_full":s.queue_full,"invalid":s.invalid,"retired":s.retired,"incomplete":s.incomplete}})
    }
}

/// The paid per-update scratch: one Input per actual agent, at most SOURCES.
pub fn scratch_bytes() -> usize {
    SOURCES * std::mem::size_of::<Input>()
}
pub fn scratch() -> Result<Vec<Input>> {
    let mut v = Vec::new();
    v.try_reserve_exact(SOURCES)
        .context("Source passing traffic scratch")?;
    Ok(v)
}

/// Why the cars around you are not known this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// Not the Source world: the browser has no traffic there.
    LegacyWorld,
    /// The Source world without a City Traffic owner.
    NoCity,
    /// The City's genuine initial constructors have not finished.
    Initializing,
}
pub enum Sources<'a> {
    Unavailable(Unknown),
    Known(&'a [Agent]),
}
/// Native `native_traffic_audio::Error`, less UnsupportedClass: every body
/// has a Source spec, so every class has a definite passing kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Capacity,
    InvalidListener,
    InvalidMotion,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Unavailable(Unknown),
    /// No synth yet (before the first trusted gesture): nothing to drive.
    NoDevice,
    Submitted(Submit),
    Invalid(Error),
}
/// What the last known snapshot held, by Source passing kind.
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
struct Kinds {
    car: u32,
    electric: u32,
    heavy: u32,
    moto: u32,
    bike: u32,
}

/// The adapter: counters and receipts only (no heap; the scratch is paid with
/// the synth). Reading the status never submits or renders anything.
#[derive(Default)]
pub struct State {
    calls: u64,
    submitted: u64,
    unavailable: u64,
    no_device: u64,
    invalid: u64,
    max_heard: u8,
    sources: Option<usize>,
    nearest: Option<f64>,
    kinds: Kinds,
    last: Option<Outcome>,
}
impl State {
    /// Once per render frame, after the city Ambience (Source Sound.update
    /// order: ambience, the traffic bus, sirens, then the passing cars).
    pub fn update(
        &mut self,
        sources: Sources<'_>,
        listener: Listener,
        device: Option<(&mut Vec<Input>, &mut Voices)>,
    ) -> Outcome {
        self.calls += 1;
        self.sources = None;
        self.nearest = None;
        self.kinds = Kinds::default();
        let outcome = match sources {
            Sources::Unavailable(why) => {
                self.unavailable += 1;
                Outcome::Unavailable(why)
            }
            Sources::Known(agents) => {
                let (mut scratch, voices) = match device {
                    Some((s, v)) => (Some(s), Some(v)),
                    None => (None, None),
                };
                match self.map(agents, listener, scratch.as_deref_mut()) {
                    Err(e) => {
                        if let Some(s) = scratch {
                            s.clear();
                        }
                        self.sources = None;
                        self.nearest = None;
                        self.invalid += 1;
                        Outcome::Invalid(e)
                    }
                    Ok(()) => match (scratch, voices) {
                        (Some(inputs), Some(voices)) => {
                            let s = voices.submit(passing::Frame {
                                sources: inputs.as_slice(),
                                listener,
                            });
                            if let Submit::Queued { heard } = s {
                                self.max_heard = self.max_heard.max(heard);
                            }
                            self.submitted += 1;
                            Outcome::Submitted(s)
                        }
                        _ => {
                            self.no_device += 1;
                            Outcome::NoDevice
                        }
                    },
                }
            }
        };
        self.last = Some(outcome);
        outcome
    }
    /// Native `map`: every agent with its actual id, pose, motion and body.
    /// Without a synth the agents are still read and checked (for status),
    /// but nothing is stored.
    fn map(
        &mut self,
        agents: &[Agent],
        listener: Listener,
        mut scratch: Option<&mut Vec<Input>>,
    ) -> Result<(), Error> {
        if let Some(s) = scratch.as_deref_mut() {
            s.clear();
        }
        if agents.len() > SOURCES {
            return Err(Error::Capacity);
        }
        if ![listener.x, listener.y].into_iter().all(f64::is_finite)
            || listener
                .right
                .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite())
            || listener
                .occupied
                .is_some_and(|c| !c.vx.is_finite() || !c.vy.is_finite())
        {
            return Err(Error::InvalidListener);
        }
        let mut nearest: Option<f64> = None;
        let mut kinds = Kinds::default();
        for a in agents {
            let vehicle = a.vehicle();
            let car = &vehicle.car;
            if ![car.x, car.y, car.vx, car.vy].into_iter().all(f64::is_finite) {
                return Err(Error::InvalidMotion);
            }
            let input = Input {
                key: vehicle.id().encoded(),
                x: car.x,
                y: car.y,
                vx: car.vx,
                vy: car.vy,
                traits: traits(car),
            };
            match (input.traits.two, input.traits.electric_variant, input.traits.heavy) {
                (Some(Two::Bike), ..) => kinds.bike += 1,
                (Some(Two::Moto), ..) => kinds.moto += 1,
                (None, true, _) => kinds.electric += 1,
                (None, false, true) => kinds.heavy += 1,
                (None, false, false) => kinds.car += 1,
            }
            // Heard candidates only: not the car you are in, not a bicycle.
            if !listener.occupied.is_some_and(|c| c.key == input.key)
                && input.traits.two != Some(Two::Bike)
            {
                let d = distance(input.x - listener.x, input.y - listener.y);
                if !d.is_finite() {
                    return Err(Error::InvalidListener);
                }
                nearest = Some(nearest.map_or(d, |old| old.min(d)));
            }
            if let Some(s) = scratch.as_deref_mut() {
                // Capacity is SOURCES and agents.len() <= SOURCES: no growth.
                s.push(input);
            }
        }
        self.sources = Some(agents.len());
        self.nearest = nearest;
        self.kinds = kinds;
        Ok(())
    }
    pub fn status(&self, scratch: Option<usize>) -> serde_json::Value {
        serde_json::json!({"scope":"source_traffic_agents","known":matches!(self.last,Some(Outcome::Submitted(_)|Outcome::NoDevice)),
            "sources":self.sources,"nearest_m":self.nearest,"kinds":self.kinds,"range_m":60,"voices":4,
            "calls":self.calls,"submitted":self.submitted,"unavailable":self.unavailable,"no_device":self.no_device,"invalid":self.invalid,"max_heard":self.max_heard,
            "last":self.last.map(|o|format!("{o:?}")),"scratch_bytes":scratch,
            "excluded":["detached_loose_cars","bikes_silent","occupied_car"],
            "horns":HORNS})
    }
}

/// Source PassingVoice kind: `variant.id === 'electric'`, then `spec.heavy`,
/// then `spec.two === 'moto'`, else an ordinary car. Native traits(), except
/// that every Source body has its kind. Source car.ts SPECS mark truck, artic,
/// bus, minibus, fire and garbage `heavy: true`; police and ambulance are
/// not. Nothing is inferred from mass, model or paint.
fn traits(car: &Car) -> Traits {
    match car.kind() {
        VehicleKind::TwoWheel(kind) => Traits {
            electric_variant: false,
            heavy: false,
            two: Some(match kind {
                TwoWheel::Bike => Two::Bike,
                TwoWheel::Moto => Two::Moto,
            }),
        },
        VehicleKind::FourWheel(class) => Traits {
            electric_variant: car
                .four_wheel()
                .and_then(|p| p.variant.as_ref())
                .is_some_and(|v| v.id == "electric"),
            heavy: matches!(
                class,
                FourWheelClass::Bus
                    | FourWheelClass::Minibus
                    | FourWheelClass::Fire
                    | FourWheelClass::Truck
                    | FourWheelClass::Artic
                    | FourWheelClass::Garbage
            ),
            two: None,
        },
    }
}

/// The listener of this update (native `traffic_listener`): the car while
/// driving, else the walker. The occupied car's lifetime key and velocity
/// exclude it and set the Doppler. Ears turn with the camera only in an eye
/// view (Source `sound.right`, null overhead).
pub fn listener(game: &Game, camera: Option<Camera>, key: u64) -> Listener {
    let (x, y) = if game.driving {
        (game.car.x, game.car.y)
    } else {
        (game.walker.x, game.walker.y)
    };
    let right: Option<EarRight> = (game.view != View::Overhead)
        .then_some(camera)
        .flatten()
        .and_then(|c| crate::foreground_audio::ear_right(&c));
    Listener {
        x,
        y,
        occupied: game.driving.then_some(Occupied {
            key,
            vx: game.car.vx,
            vy: game.car.vy,
        }),
        right,
    }
}

/// Source `Traffic.onHonk` -> `Sound.toot` is still required in the browser.
/// The shared Traffic already exposes what native consumes
/// (`NativeTraffic::{events, honk_origins, cycle_honk_origins,
/// step_sequence}`). Two things are missing. First, a consumer inside the
/// accepted fixed step: a render frame can hold two steps, and each step's
/// events are replaced by the next. Native `consume_vehicle_honks` runs there
/// with the step stamp, once per accepted step. Second, the toot DSP
/// (`audio/toot.rs` with `horn.rs` and `oneshot.rs`) on a `horns` block
/// channel.
pub const HORNS: &str = "required: per-accepted-step honk consumer (traffic lane) + toot DSP on the horns bus";
