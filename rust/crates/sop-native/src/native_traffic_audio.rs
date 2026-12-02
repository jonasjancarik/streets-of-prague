//! Real native traffic-cohort input to the existing source passing-car backend.
//! Main supplies the actual listener/current occupied identity, cached street
//! right (None overhead) and aloft. This owns no context, clock, RNG or assets.
//! Missing cohort data never becomes known-empty; detached loose cars are not
//! members of source SoundState.traffic and therefore do not belong in this list.
use crate::audio;
use crate::native_traffic::{CycleHonkOrigin, Event, HonkOrigin};
use sop_app::sound::EventStamp;
use sop_core::traffic::TrafficEvent;
use sop_core::{interaction::distance, traffic::Agent, vehicle::FourWheelClass};
const SOURCES: usize = 1024;
const EVENTS: usize = 2048;
#[derive(Clone, Copy)]
struct SoundOrigin {
    id: sop_core::city_identity::CityActorId,
    x: f64,
    y: f64,
    kind: Option<audio::HornKind>,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct HonkReceipt {
    pub observed: u64,
    pub queued: u64,
    pub inactive: u64,
    pub out_of_range: u64,
    pub unsupported: u64,
    pub missing_origin: u64,
    pub full: u64,
    pub invalid: u64,
    pub no_device: u64,
    pub refused: bool,
    pub duplicate: bool,
}
pub enum Sources<'a> {
    Unavailable,
    Known(&'a [Agent]),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Capacity,
    InvalidListener,
    InvalidMotion,
    UnsupportedClass,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Unavailable,
    NoDevice,
    Submitted,
    Invalid(Error),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub outcome: Outcome,
    pub environment: Option<audio::MixSubmit>,
    pub passing: Option<audio::PassingSubmission>,
}
pub struct State {
    inputs: Vec<audio::PassingInput>,
    last: Option<Receipt>,
    nearest: Option<f64>,
    calls: u64,
    submitted: u64,
    unavailable: u64,
    no_device: u64,
    invalid: u64,
    max_heard: u8,
    origins: Vec<Option<SoundOrigin>>,
    honk_step: Option<EventStamp>,
    honks: HonkReceipt,
    last_honks: Option<HonkReceipt>,
    duplicate_steps: u64,
    refused_steps: u64,
}
impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}
impl State {
    pub fn new() -> Self {
        Self {
            inputs: Vec::with_capacity(SOURCES),
            last: None,
            nearest: None,
            calls: 0,
            submitted: 0,
            unavailable: 0,
            no_device: 0,
            invalid: 0,
            max_heard: 0,
            origins: vec![None; SOURCES],
            honk_step: None,
            honks: HonkReceipt::default(),
            last_honks: None,
            duplicate_steps: 0,
            refused_steps: 0,
        }
    }
    pub fn last(&self) -> Option<Receipt> {
        self.last
    }
    /// Consume a successful native controller step once, including when the
    /// context is missing/muted/full. The stamp is native event transport only;
    /// it does not change source Sound.toot or retry an audio refusal.
    pub fn consume_honks(
        &mut self,
        step: EventStamp,
        events: &[Event],
        origins: &[HonkOrigin],
        listener: audio::PassingListener,
        sound: Option<&mut audio::Sound>,
    ) -> HonkReceipt {
        self.consume_vehicle_honks(step, events, origins, &[], listener, sound)
    }
    /// Vehicle-aware transport uses the exact pre-controller cycle origins;
    /// it never substitutes a car class or a later render pose.
    pub fn consume_vehicle_honks(
        &mut self,
        step: EventStamp,
        events: &[Event],
        origins: &[HonkOrigin],
        cycles: &[CycleHonkOrigin],
        listener: audio::PassingListener,
        mut sound: Option<&mut audio::Sound>,
    ) -> HonkReceipt {
        let mut receipt = HonkReceipt::default();
        if self.honk_step.is_some_and(|old| {
            step.epoch < old.epoch || (step.epoch == old.epoch && step.sequence <= old.sequence)
        }) {
            receipt.duplicate = true;
            self.duplicate_steps = self.duplicate_steps.saturating_add(1);
            self.last_honks = Some(receipt);
            return receipt;
        }
        self.honk_step = Some(step);
        self.origins.fill(None);
        let mut refused =
            origins.len().saturating_add(cycles.len()) > SOURCES || events.len() > EVENTS;
        if !refused {
            let four = origins.iter().map(|o| SoundOrigin {
                id: o.id,
                x: o.x,
                y: o.y,
                kind: if matches!(o.class,FourWheelClass::Bus|FourWheelClass::Minibus){Some(audio::HornKind::Heavy)}else{ordinary(o.class).then_some(audio::HornKind::Car)},
            });
            let two = cycles.iter().map(|o| SoundOrigin {
                id: o.id,
                x: o.x,
                y: o.y,
                kind: Some(match o.kind {
                    sop_core::two_wheel::Kind::Bike => audio::HornKind::Bike,
                    sop_core::two_wheel::Kind::Moto => audio::HornKind::Moto,
                }),
            });
            for origin in four.chain(two) {
                let Some(slot) = self.origins.get_mut(origin.id.slot() as usize) else {
                    refused = true;
                    break;
                };
                if slot.is_some() {
                    refused = true;
                    break;
                }
                *slot = Some(origin);
            }
        }
        if refused {
            receipt.refused = true;
            self.refused_steps = self.refused_steps.saturating_add(1);
            self.last_honks = Some(receipt);
            return receipt;
        }
        let listener_valid = [listener.x, listener.y].into_iter().all(f64::is_finite)
            && !listener
                .right
                .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite());
        for event in events {
            let Event::Controller(TrafficEvent::Honk { actor, long }) = event else {
                continue;
            };
            receipt.observed += 1;
            let origin = self
                .origins
                .get(actor.slot() as usize)
                .copied()
                .flatten()
                .filter(|o| o.id == *actor);
            let Some(origin) = origin else {
                receipt.missing_origin += 1;
                continue;
            };
            let Some(kind) = origin.kind else {
                receipt.unsupported += 1;
                continue;
            };
            let east = origin.x - listener.x;
            let north = origin.y - listener.y;
            let distance = distance(east, north);
            if !listener_valid
                || ![origin.x, origin.y, distance]
                    .into_iter()
                    .all(f64::is_finite)
            {
                receipt.invalid += 1;
                continue;
            }
            let Some(sound) = sound.as_deref_mut() else {
                receipt.no_device += 1;
                continue;
            };
            match sound.toot(audio::TootInput {
                distance,
                east,
                north,
                right: listener.right,
                kind,
                long: *long,
            }) {
                audio::TootSubmission::Queued => receipt.queued += 1,
                audio::TootSubmission::Inactive => receipt.inactive += 1,
                audio::TootSubmission::OutOfRange => receipt.out_of_range += 1,
                audio::TootSubmission::UnsupportedKind => receipt.unsupported += 1,
                audio::TootSubmission::Invalid => receipt.invalid += 1,
                audio::TootSubmission::Full => receipt.full += 1,
            }
        }
        macro_rules! sum {($($field:ident),*)=>{$(self.honks.$field=self.honks.$field.saturating_add(receipt.$field);)*}}
        sum!(
            observed,
            queued,
            inactive,
            out_of_range,
            unsupported,
            missing_origin,
            full,
            invalid,
            no_device
        );
        self.last_honks = Some(receipt);
        receipt
    }
    /// One ordinary Sound.update cadence. Actual backend running/on admission
    /// governs both operations; Game.paused/playing is not a second clock gate.
    /// Separate queues have independent receipts, never cross-queue atomicity.
    pub fn update(
        &mut self,
        sources: Sources<'_>,
        listener: audio::PassingListener,
        aloft: f64,
        sound: Option<&mut audio::Sound>,
    ) -> Receipt {
        self.calls = self.calls.saturating_add(1);
        self.inputs.clear();
        self.nearest = None;
        let receipt = match sources {
            Sources::Unavailable => {
                self.unavailable = self.unavailable.saturating_add(1);
                Receipt {
                    outcome: Outcome::Unavailable,
                    environment: None,
                    passing: None,
                }
            }
            Sources::Known(agents) => match self.map(agents, listener, aloft) {
                Err(error) => {
                    self.inputs.clear();
                    self.nearest = None;
                    self.invalid = self.invalid.saturating_add(1);
                    Receipt {
                        outcome: Outcome::Invalid(error),
                        environment: None,
                        passing: None,
                    }
                }
                Ok(()) => {
                    if let Some(sound) = sound {
                        // Actual source bus retarget precedes nearest-car selection.
                        let environment = sound.traffic_environment(aloft);
                        let passing = sound.passing(audio::PassingFrame {
                            sources: &self.inputs,
                            listener,
                        });
                        if let audio::PassingSubmission::Queued { heard } = passing {
                            self.max_heard = self.max_heard.max(heard);
                        }
                        self.submitted = self.submitted.saturating_add(1);
                        Receipt {
                            outcome: Outcome::Submitted,
                            environment: Some(environment),
                            passing: Some(passing),
                        }
                    } else {
                        self.no_device = self.no_device.saturating_add(1);
                        Receipt {
                            outcome: Outcome::NoDevice,
                            environment: None,
                            passing: None,
                        }
                    }
                }
            },
        };
        self.last = Some(receipt);
        receipt
    }
    fn map(
        &mut self,
        agents: &[Agent],
        listener: audio::PassingListener,
        aloft: f64,
    ) -> Result<(), Error> {
        if agents.len() > SOURCES {
            return Err(Error::Capacity);
        }
        if ![listener.x, listener.y, aloft]
            .into_iter()
            .all(f64::is_finite)
            || !(0. ..=1.).contains(&aloft)
            || listener
                .right
                .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite())
            || listener
                .occupied
                .is_some_and(|c| !c.vx.is_finite() || !c.vy.is_finite())
        {
            return Err(Error::InvalidListener);
        }
        for a in agents {
            let vehicle = a.vehicle();
            let car = &vehicle.car;
            let traits = traits(car)?;
            if ![car.x, car.y, car.vx, car.vy]
                .into_iter()
                .all(f64::is_finite)
            {
                return Err(Error::InvalidMotion);
            }
            let input = audio::PassingInput {
                key: vehicle.id().encoded(),
                x: car.x,
                y: car.y,
                vx: car.vx,
                vy: car.vy,
                traits,
            };
            if !listener.occupied.is_some_and(|c| c.key == input.key) {
                let d = distance(input.x - listener.x, input.y - listener.y);
                if !d.is_finite() {
                    return Err(Error::InvalidListener);
                }
                self.nearest = Some(self.nearest.map_or(d, |old| old.min(d)));
            }
            self.inputs.push(input);
        }
        Ok(())
    }
    /// Diagnostics only; reading status never replays a frame or starts output.
    pub fn status(&self, sound: Option<&audio::Sound>) -> serde_json::Value {
        let backend = sound.map(audio::Sound::passing_stats);
        serde_json::json!({"scope":"native_known_traffic_agents","sources":self.inputs.len(),"nearest_m":self.nearest,
            "calls":self.calls,"submitted":self.submitted,"unavailable":self.unavailable,"no_device":self.no_device,"invalid":self.invalid,"max_heard":self.max_heard,
            "last":self.last().map(|r|serde_json::json!({"outcome":format!("{:?}",r.outcome),"environment":r.environment.map(|v|format!("{v:?}")),"passing":r.passing.map(|v|format!("{v:?}"))})),
            "scratch_bytes":self.inputs.capacity()*std::mem::size_of::<audio::PassingInput>(),
            "backend":backend.map(|s|serde_json::json!({"queue_full":s.queue_full,"invalid":s.invalid,"retired":s.retired,"incomplete":s.incomplete})),
            "honks":{"total":self.honks,"last":self.last_honks,"duplicate_steps":self.duplicate_steps,"refused_steps":self.refused_steps,
                "scratch_bytes":self.origins.capacity()*std::mem::size_of::<Option<SoundOrigin>>(),
                "backend":sound.map(|s|{let b=s.toot_stats();serde_json::json!({"retained_bytes":b.retained_bytes,"admitted":b.admitted,"queue_full":b.queue_full,"tails_full":b.tails_full,"invalid":b.invalid,"retired":b.retired,"reserved":b.reserved})})}})
    }
}
fn traits(car: &sop_core::driving::Car) -> Result<audio::PassingTraits, Error> {
    use sop_core::driving::VehicleKind;
    let two = match car.kind() {
        VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike) => Some(audio::PassingTwo::Bike),
        VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Moto) => Some(audio::PassingTwo::Moto),
        _ => None,
    };
    if let Some(two) = two {
        return Ok(audio::PassingTraits {
            electric_variant: false,
            heavy: false,
            two: Some(two),
        });
    }
    let Some(profile) = car.four_wheel() else {
        return Err(Error::UnsupportedClass);
    };
    if matches!(profile.class,FourWheelClass::Bus|FourWheelClass::Minibus){return Ok(audio::PassingTraits{electric_variant:false,heavy:true,two:None});}
    // The admitted eight ordinary source classes have no heavy/two flags.
    // Never infer those flags from mass, Physics presence, model or paint.
    if !ordinary(profile.class) {
        return Err(Error::UnsupportedClass);
    }
    Ok(audio::PassingTraits {
        electric_variant: profile.variant.as_ref().is_some_and(|v| v.id == "electric"),
        heavy: false,
        two: None,
    })
}
fn ordinary(class: FourWheelClass) -> bool {
    matches!(
        class,
        FourWheelClass::Hatch
            | FourWheelClass::Sedan
            | FourWheelClass::Suv
            | FourWheelClass::Van
            | FourWheelClass::Coupe
            | FourWheelClass::Estate
            | FourWheelClass::Taxi
            | FourWheelClass::Pickup
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bus_audio_uses_actual_heavy_traits_without_a_new_engine(){
        for class in [FourWheelClass::Bus,FourWheelClass::Minibus]{let car=sop_core::driving::Car::from_profile(sop_core::vehicle::profile(class,None).unwrap(),1.,2.,0.).unwrap();let actual=traits(&car).unwrap();assert!(actual.heavy&&!actual.electric_variant&&actual.two.is_none());assert!(car.physical.is_none());}
    }
    use serde_json::Value;
    use sop_app::sound::{EarRight, Gate};
    use sop_core::{
        city_identity::CityIds,
        network::DriveGraph,
        traffic::{SpawnKind, SpawnOutcome, SpawnSampler, Traffic, TrafficLimits},
    };
    fn traffic(kind: &str) -> (DriveGraph, sop_core::network::DriveBatch, CityIds, Traffic) {
        let fixture: Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
        let mut graph = DriveGraph::default();
        let batch = graph
            .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
            .unwrap();
        let ids = CityIds::new(graph.budget(), 1024).unwrap();
        let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
        let sampler = SpawnSampler::new(
            &graph,
            vec![graph.edges()[0].clone()],
            SpawnKind::Explicit(kind.into()),
        )
        .unwrap();
        let draws = [0.02, 0.75, 0.29, 0., 0.11, 0.68, 0.5, 0.02, 0.43];
        let mut n = 0;
        let mut rng = || {
            let value = draws.get(n).copied().unwrap_or(0.5);
            n += 1;
            value
        };
        assert!(matches!(
            traffic
                .spawn(&graph, &sampler, &mut rng, &mut |_, _, _| true, &mut |_| {
                    true
                })
                .unwrap(),
            SpawnOutcome::Spawned(_)
        ));
        (graph, batch, ids, traffic)
    }
    fn listener(t: &Traffic) -> audio::PassingListener {
        let car = &t.agents()[0].vehicle().car;
        audio::PassingListener {
            x: car.x - 5.,
            y: car.y,
            occupied: None,
            right: Some(EarRight { x: 1., z: 0. }),
        }
    }
    fn sound() -> (audio::Sound, audio::Voice) {
        let (sound, voice) = audio::traffic_test_support::context();
        sound.sync_source_state(
            Gate {
                running: true,
                on: true,
                playing: false,
            },
            false,
        );
        (sound, voice)
    }
    fn render(voice: &mut audio::Voice, frames: usize) -> f64 {
        let mut energy = 0.;
        for _ in 0..frames * 2 {
            let v = voice.next().unwrap();
            assert!(v.is_finite());
            energy += f64::from(v).powi(2);
        }
        (energy / (frames * 2) as f64).sqrt()
    }
    #[test]
    fn actual_agent_ids_motion_variant_and_ownership_map_without_physics_or_device() {
        let (_graph, _batch, ids, traffic) = traffic("suv");
        let mut state = State::default();
        let actor = traffic.agents()[0].vehicle();
        assert!(actor.car.physical.is_none());
        let key = actor.id().encoded();
        let available = ids.available();
        let result = state.update(
            Sources::Known(traffic.agents()),
            listener(&traffic),
            0.,
            None,
        );
        assert_eq!(result.outcome, Outcome::NoDevice);
        assert_eq!(state.last(), Some(result));
        assert_eq!(state.inputs.len(), 1);
        let p = state.inputs[0];
        assert_eq!(p.key, key);
        assert_eq!(
            [p.x, p.y, p.vx, p.vy],
            [actor.car.x, actor.car.y, actor.car.vx, actor.car.vy]
        );
        assert!(p.traits.electric_variant);
        assert!(!p.traits.heavy && p.traits.two.is_none());
        assert_eq!(ids.available(), available);
        assert!(ids.is_live(actor.id()));
        assert!(state.status(None)["scratch_bytes"].as_u64().unwrap() < 128 * 1024);
        assert_eq!(
            state
                .update(Sources::Unavailable, listener(&traffic), 0., None)
                .outcome,
            Outcome::Unavailable
        );
        assert_eq!(state.status(None)["sources"], 0);
        assert_eq!(ids.available(), available);
        let police = sop_core::driving::Car::from_profile(
            sop_core::vehicle::profile(FourWheelClass::Police, None).unwrap(),
            0.,
            0.,
            0.,
        )
        .unwrap();
        assert!(matches!(traits(&police), Err(Error::UnsupportedClass)));
    }
    #[test]
    fn actual_sound_receives_complete_frames_excludes_occupied_and_empty_releases_without_rng() {
        let (_g, _b, _ids, t) = traffic("hatch");
        let mut state = State::new();
        let (mut sound, mut voice) = sound();
        let original_rng = audio::traffic_test_support::random(&sound);
        let l = listener(&t);
        let result = state.update(Sources::Known(t.agents()), l, 0., Some(&mut sound));
        assert_eq!(result.environment, Some(audio::MixSubmit::Queued));
        assert_eq!(
            result.passing,
            Some(audio::PassingSubmission::Queued { heard: 1 })
        );
        render(&mut voice, 44100);
        assert!(render(&mut voice, 4410) > 1e-5);
        let mut occupied = l;
        let c = &t.agents()[0].vehicle();
        occupied.occupied = Some(audio::PassingOccupied {
            key: c.id().encoded(),
            vx: c.car.vx,
            vy: c.car.vy,
        });
        assert_eq!(
            state
                .update(Sources::Known(t.agents()), occupied, 0., Some(&mut sound))
                .passing,
            Some(audio::PassingSubmission::Queued { heard: 0 })
        );
        assert_eq!(state.status(Some(&sound))["max_heard"], 1);
        assert!(state.status(Some(&sound))["nearest_m"].is_null());
        assert_eq!(
            state
                .update(Sources::Known(&[]), l, 0., Some(&mut sound))
                .passing,
            Some(audio::PassingSubmission::Queued { heard: 0 })
        );
        render(&mut voice, 44100 * 4);
        assert!(render(&mut voice, 4410) < 1e-6);
        assert_eq!(audio::traffic_test_support::random(&sound), original_rng);
        let status = state.status(Some(&sound));
        for _ in 0..10 {
            assert_eq!(state.status(Some(&sound)), status);
        }
    }
    #[test]
    fn source_context_hold_mute_and_traffic_volume_use_existing_actual_callback() {
        let (_g, _b, _ids, t) = traffic("hatch");
        let mut state = State::new();
        let l = listener(&t);
        let (mut sound, mut voice) = sound();
        state.update(Sources::Known(t.agents()), l, 0., Some(&mut sound));
        render(&mut voice, 44100);
        let audible = render(&mut voice, 4410);
        assert!(audible > 1e-5);
        let clock = sound.clock_frames();
        sound.sync_source_state(
            Gate {
                running: false,
                on: true,
                playing: false,
            },
            false,
        );
        let held = state.update(Sources::Known(t.agents()), l, 0., Some(&mut sound));
        assert_eq!(held.environment, Some(audio::MixSubmit::Held));
        assert_eq!(held.passing, Some(audio::PassingSubmission::Held));
        assert_eq!(render(&mut voice, 4410), 0.);
        assert_eq!(sound.clock_frames(), clock);
        assert_eq!(sound.set_source_on(false), audio::MixSubmit::Queued);
        sound.sync_source_state(
            Gate {
                running: true,
                on: false,
                playing: false,
            },
            false,
        );
        assert_eq!(
            state
                .update(Sources::Known(t.agents()), l, 0., Some(&mut sound))
                .passing,
            Some(audio::PassingSubmission::Held)
        );
        render(&mut voice, 44100);
        assert!(render(&mut voice, 4410) < audible * 0.001);
        assert!(sound.clock_frames() > clock);
        assert_eq!(sound.set_source_on(true), audio::MixSubmit::Queued);
        sound.sync_source_state(
            Gate {
                running: true,
                on: true,
                playing: false,
            },
            false,
        );
        state.update(Sources::Known(t.agents()), l, 0., Some(&mut sound));
        render(&mut voice, 44100);
        assert_eq!(
            sound.set_volume(audio::Bus::Traffic, 0.),
            audio::MixSubmit::Queued
        );
        state.update(Sources::Known(t.agents()), l, 0., Some(&mut sound));
        render(&mut voice, 44100 * 4);
        assert!(render(&mut voice, 4410) < audible * 0.01);
        assert_eq!(sound.passing_stats().invalid, 0);
        assert_eq!(sound.passing_stats().queue_full, 0);
    }
    #[test]
    fn invalid_inputs_touch_neither_queue_and_steady_update_callback_has_no_heap_work() {
        let (_g, _b, _ids, t) = traffic("hatch");
        let mut state = State::new();
        let l = listener(&t);
        let (mut sound, mut voice) = sound();
        let invalid = state.update(Sources::Known(t.agents()), l, f64::NAN, Some(&mut sound));
        assert_eq!(invalid.outcome, Outcome::Invalid(Error::InvalidListener));
        assert!(invalid.environment.is_none() && invalid.passing.is_none());
        state.update(Sources::Known(t.agents()), l, 0., Some(&mut sound));
        render(&mut voice, 1024);
        audio::traffic_test_support::audit_allocations(|| {
            let result = state.update(Sources::Known(t.agents()), l, 0., Some(&mut sound));
            assert!(matches!(
                result.passing,
                Some(audio::PassingSubmission::Queued { heard: 1 })
            ));
            render(&mut voice, 1024);
        });
    }
    fn origin(t: &Traffic) -> HonkOrigin {
        let v = t.agents()[0].vehicle();
        HonkOrigin {
            id: v.id(),
            x: v.car.x,
            y: v.car.y,
            class: v.car.four_wheel().unwrap().class,
        }
    }
    fn honk(origin: HonkOrigin, long: bool) -> Event {
        Event::Controller(TrafficEvent::Honk {
            actor: origin.id,
            long,
        })
    }
    fn stamp(sequence: u64) -> EventStamp {
        EventStamp { epoch: 1, sequence }
    }
    #[test]
    fn cycle_origins_keep_actual_kind_rng_identity_and_once_only_delivery() {
        use sop_core::{driving::Car, two_wheel::Kind};
        let (_graph, _batch, ids, traffic) = traffic("hatch");
        let listener = listener(&traffic);
        let lease = ids.allocate().unwrap();
        let mut state = State::new();
        let (mut sound, mut voice) = sound();
        for (index, kind) in [Kind::Bike, Kind::Moto].into_iter().enumerate() {
            let car = Car::from_two_wheel(kind, listener.x + 5., listener.y, 0.).unwrap();
            let passing = traits(&car).unwrap();
            assert_eq!(
                passing.two,
                Some(match kind {
                    Kind::Bike => audio::PassingTwo::Bike,
                    Kind::Moto => audio::PassingTwo::Moto,
                })
            );
            assert!(!passing.heavy && !passing.electric_variant);
            let origin = CycleHonkOrigin {
                id: lease.id(),
                x: car.x,
                y: car.y,
                kind,
            };
            let events = [Event::Controller(TrafficEvent::Honk {
                actor: origin.id,
                long: true,
            })];
            let step = stamp(index as u64 + 1);
            let rng = audio::traffic_test_support::random(&sound);
            audio::traffic_test_support::audit_allocations(|| {
                let result = state.consume_vehicle_honks(
                    step,
                    &events,
                    &[],
                    &[origin],
                    listener,
                    Some(&mut sound),
                );
                assert_eq!(
                    (result.observed, result.queued, result.unsupported),
                    (1, 1, 0)
                );
                assert_eq!(
                    audio::traffic_test_support::random(&sound) == rng,
                    kind == Kind::Bike
                );
                let after = audio::traffic_test_support::random(&sound);
                assert!(
                    state
                        .consume_vehicle_honks(
                            step,
                            &events,
                            &[],
                            &[origin],
                            listener,
                            Some(&mut sound)
                        )
                        .duplicate
                );
                assert_eq!(audio::traffic_test_support::random(&sound), after);
                assert!(render(&mut voice, 4410) > 1e-5);
                render(&mut voice, 88200);
            });
            assert!(ids.is_live(origin.id));
            assert_eq!(sound.toot_stats().reserved, 0);
        }
    }
    #[test]
    fn precontroller_owned_origin_survives_retirement_and_step_consumption_does_not_replay() {
        let (_g, _b, ids, t) = traffic("hatch");
        let o = origin(&t);
        let l = listener(&t);
        let events = [
            honk(o, false),
            Event::Controller(TrafficEvent::Retired { actor: o.id }),
        ];
        drop(t);
        assert!(!ids.is_live(o.id));
        let mut state = State::new();
        let (mut sound, mut voice) = sound();
        let r = state.consume_honks(stamp(1), &events, &[o], l, Some(&mut sound));
        assert_eq!((r.observed, r.queued, r.missing_origin), (1, 1, 0));
        let rng = audio::traffic_test_support::random(&sound);
        assert!(
            state
                .consume_honks(stamp(1), &events, &[o], l, Some(&mut sound))
                .duplicate
        );
        assert_eq!(audio::traffic_test_support::random(&sound), rng);
        assert!(render(&mut voice, 4410) > 1e-4);
        let no_device = state.consume_honks(stamp(2), &events, &[o], l, None);
        assert_eq!(no_device.no_device, 1);
        assert!(
            state
                .consume_honks(stamp(2), &events, &[o], l, Some(&mut sound))
                .duplicate
        );
        assert_eq!(sound.toot_stats().admitted, 1);
        let r = state.consume_honks(
            EventStamp {
                epoch: 2,
                sequence: 0,
            },
            &events,
            &[o],
            l,
            Some(&mut sound),
        );
        assert_eq!(r.queued, 1);
        assert!(
            state
                .consume_honks(stamp(3), &events, &[o], l, Some(&mut sound))
                .duplicate
        );
        assert_eq!(state.status(Some(&sound))["honks"]["total"]["observed"], 3);
    }
    #[test]
    fn missing_unsupported_and_duplicate_origins_never_invent_a_horn_or_pitch_draw() {
        let (_g, _b, _ids, t) = traffic("hatch");
        let o = origin(&t);
        let l = listener(&t);
        let e = [honk(o, true)];
        let mut state = State::new();
        let (mut sound, _voice) = sound();
        let rng = audio::traffic_test_support::random(&sound);
        assert_eq!(
            state
                .consume_honks(stamp(1), &e, &[], l, Some(&mut sound))
                .missing_origin,
            1
        );
        let bad = HonkOrigin {
            class: FourWheelClass::Police,
            ..o
        };
        assert_eq!(
            state
                .consume_honks(stamp(2), &e, &[bad], l, Some(&mut sound))
                .unsupported,
            1
        );
        assert!(
            state
                .consume_honks(stamp(3), &e, &[o, o], l, Some(&mut sound))
                .refused
        );
        assert_eq!(audio::traffic_test_support::random(&sound), rng);
        assert_eq!(sound.toot_stats().admitted, 0);
    }
    #[test]
    fn held_full_and_invalid_honk_outcomes_are_once_only_and_transport_has_no_heap_work() {
        let (_g, _b, _ids, t) = traffic("hatch");
        let o = origin(&t);
        let l = listener(&t);
        let e = [honk(o, true)];
        let mut state = State::new();
        let (mut sound, mut voice) = sound();
        sound.sync_source_state(
            Gate {
                running: false,
                on: true,
                playing: false,
            },
            false,
        );
        assert_eq!(
            state
                .consume_honks(stamp(1), &e, &[o], l, Some(&mut sound))
                .inactive,
            1
        );
        sound.sync_source_state(
            Gate {
                running: true,
                on: true,
                playing: false,
            },
            false,
        );
        assert!(
            state
                .consume_honks(stamp(1), &e, &[o], l, Some(&mut sound))
                .duplicate
        );
        let mut invalid = l;
        invalid.x = f64::NAN;
        assert_eq!(
            state
                .consume_honks(stamp(2), &e, &[o], invalid, Some(&mut sound))
                .invalid,
            1
        );
        audio::traffic_test_support::audit_allocations(|| {
            assert_eq!(
                state
                    .consume_honks(stamp(3), &e, &[o], l, Some(&mut sound))
                    .queued,
                1
            );
            assert!(render(&mut voice, 4410) > 1e-4);
        });
        for _ in 0..15 {
            assert_eq!(
                sound.toot(audio::TootInput {
                    distance: 5.,
                    east: 5.,
                    north: 0.,
                    right: None,
                    kind: audio::HornKind::Car,
                    long: true
                }),
                audio::TootSubmission::Queued
            );
        }
        let rng = audio::traffic_test_support::random(&sound);
        assert_eq!(
            state
                .consume_honks(stamp(4), &e, &[o], l, Some(&mut sound))
                .full,
            1
        );
        assert!(
            state
                .consume_honks(stamp(4), &e, &[o], l, Some(&mut sound))
                .duplicate
        );
        assert_eq!(audio::traffic_test_support::random(&sound), rng);
        render(&mut voice, 44100 * 2);
        assert_eq!(sound.toot_stats().reserved, 0);
    }
}
